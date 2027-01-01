//! `obligation.can-issue` and `obligation.issue`.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self, EepError, IssueFacts, MAX_EEP_LIFE_SECS, MAX_FACE_VALUE_MINOR, MIN_EEP_LIFE_SECS,
        check_issued_version,
    },
    envelope::Response,
    method::{
        Reply, call_sibling,
        obligation::{
            CanIssueInput, CanIssueOutput, IssueInput, IssueOutput, OfferedCurrenciesOutput,
        },
    },
    money,
    record::VerifiedRecord,
    services, signing,
};

use super::{
    records,
    store::{self, EEPS, VersionRow, version_key},
};
use crate::app::refused;

/// `obligation.can-issue`: may this node's person give an EEP in a currency?
/// An offering with no price offers no currency.
pub(crate) async fn can_issue<H: AppHost>(host: &H, input: CanIssueInput) -> Reply<CanIssueOutput> {
    signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let offer: OfferedCurrenciesOutput =
        call_sibling(host, services::CATALOG, "intent.offered-currencies", &serde_json::json!({}))
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
    if offer.active_offers == 0 {
        return Err(refused("no-active-offering"));
    }
    if !offer.currencies.contains(&input.currency) {
        return Err(refused("currency-not-offered"));
    }
    Ok(CanIssueOutput { ok: true })
}

pub(crate) async fn issue<H: AppHost>(host: &H, input: IssueInput) -> Reply<IssueOutput> {
    let now = clock::now_secs();
    let issuer =
        signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let issuer_address = admit::service_id(host).await;
    if !(MIN_EEP_LIFE_SECS..=MAX_EEP_LIFE_SECS).contains(&input.expires_in_secs) {
        return Err(refused("eep-life-range"));
    }
    if !(1..=MAX_FACE_VALUE_MINOR).contains(&input.face_value_minor) {
        return Err(EepError::FaceValue(input.face_value_minor).into_response());
    }
    if money::currency_minor_exponent(&input.currency).is_none() {
        return Err(EepError::UnknownCurrency(input.currency.clone()).into_response());
    }
    if input.holder_did == issuer {
        return Err(EepError::SelfHeld.into_response());
    }
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;

    let facts = IssueFacts {
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        issuer_did: issuer.clone(),
        holder_did: input.holder_did.clone(),
        currency: input.currency.clone(),
        face_value_minor: input.face_value_minor,
        expires_in_secs: input.expires_in_secs,
        transferable: input.transferable,
        home_exchange: input.home_exchange.clone(),
    };
    let id = eep::eep_id(
        &issuer,
        &eep::Origin::Issued { agreement: &facts.agreement, commitment_id: &facts.commitment_id },
    )
    .map_err(EepError::into_response)?;

    // Issuing twice signs nothing new: the stored version is the answer.
    if let Some(row) = load_version(host, &version_key(&id, 1)).await? {
        return Ok(IssueOutput { envelope: row.envelope });
    }

    let (envelope, verified) = if let Some(card) = input.found_card {
        let (verified, _payload) = records::verify_eep(host, &card, now)
            .await
            .map_err(|_| refused("eep-terms-mismatch"))?;
        check_issued_version(&verified, &facts).map_err(|_| refused("eep-terms-mismatch"))?;
        (card, verified)
    } else {
        sign_and_check(host, &facts, &issuer_address, now).await?
    };

    let row = build_row(&envelope, &verified)?;
    let stored = store_under_fence(host, &row).await?;
    Ok(IssueOutput { envelope: stored })
}

async fn load_version<H: AppHost>(host: &H, key: &str) -> Reply<Option<VersionRow>> {
    store::get_row(host, EEPS, key).await.map_err(Response::internal_error)
}

/// The row a stored version gets. Its revocation status is the one the
/// verification that admitted it gave.
pub(crate) fn build_row(envelope: &str, verified: &VerifiedRecord) -> Reply<VersionRow> {
    let payload = eep::parse_payload(&verified.payload).map_err(EepError::into_response)?;
    Ok(VersionRow {
        envelope: envelope.to_string(),
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        holder_did: payload.holder_did.clone(),
        status: payload.status.as_str().to_string(),
        expires_at_secs: payload.expires_at_secs,
        issued_at_secs: verified.issued_at_secs,
        revocation: records::revocation_word(verified.revocation_status),
        caught_up: false,
    })
}

/// Stores one version under the unique `(eep_id, version)` fence. On a race
/// the winner's envelope is the answer, and this signature is never sent.
pub(crate) async fn store_under_fence<H: AppHost>(host: &H, row: &VersionRow) -> Reply<String> {
    let bytes = store::row_bytes(row).map_err(Response::internal_error)?;
    let key = version_key(&row.eep_id, row.version);
    let clash = store::create_rows(host, EEPS, vec![(key.clone(), bytes)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_none() {
        return Ok(row.envelope.clone());
    }
    let stored = load_version(host, &key)
        .await?
        .ok_or_else(|| Response::internal_error("the winning version row disappeared"))?;
    Ok(stored.envelope)
}

/// Signs version 1, verifies it, and, when the host's stamp puts the life
/// outside its window, signs once more from that stamp. A second miss is
/// `issue-clock-gap`: the next sync tries again.
async fn sign_and_check<H: AppHost>(
    host: &H,
    facts: &IssueFacts,
    issuer_address: &str,
    now: u64,
) -> Reply<(String, VerifiedRecord)> {
    let first =
        records::sign_eep_version(host, facts, issuer_address, now + facts.expires_in_secs).await?;
    // The life rule is checked here, not by `verify_issued`, so a stamp
    // outside it is the retry case rather than a refusal.
    let (verified, payload) = records::verify_eep(host, &first, now).await?;
    if eep::life_is_inside(verified.issued_at_secs, payload.expires_at_secs, facts.expires_in_secs)
    {
        check_issued_version(&verified, facts).map_err(EepError::into_response)?;
        return Ok((first, verified));
    }

    let expires_at_secs = verified.issued_at_secs.saturating_add(facts.expires_in_secs);
    let second = records::sign_eep_version(host, facts, issuer_address, expires_at_secs).await?;
    let (verified, payload) = records::verify_eep(host, &second, now).await?;
    if !eep::life_is_inside(verified.issued_at_secs, payload.expires_at_secs, facts.expires_in_secs)
    {
        return Err(refused("issue-clock-gap"));
    }
    check_issued_version(&verified, facts).map_err(EepError::into_response)?;
    Ok((second, verified))
}

/// Verifies one signed version and applies the one "matches" rule.
#[cfg(test)]
pub(crate) async fn verify_issued<H: AppHost>(
    host: &H,
    envelope: &str,
    facts: &IssueFacts,
    now: u64,
) -> Reply<VerifiedRecord> {
    let (verified, _payload) = records::verify_eep(host, envelope, now).await?;
    check_issued_version(&verified, facts).map_err(EepError::into_response)?;
    Ok(verified)
}

#[cfg(test)]
mod tests;
