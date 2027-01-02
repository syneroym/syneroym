//! The `eep-return` branch of `ExtensionHooks`: `obligation.claim`,
//! `.claim-confirm` and `.claim-release`.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::Commitment,
    eep::{self, CommitmentEep},
    envelope::RpcError,
    method::{
        SiblingError, call_sibling,
        obligation::{
            ClaimInput, ClaimOutput, ClaimReleaseInput, ForDeal, HeldCheckInput, HeldCheckOutput,
            ReleaseWhy, WireOk,
        },
    },
    services,
};

use super::{ConfirmOutcome, HoldDeal, ReserveOutcome, is_reason_code};

fn claim_input(deal: &HoldDeal<'_>, c: &Commitment) -> Result<ClaimInput, String> {
    let value = c
        .eep
        .as_ref()
        .ok_or_else(|| format!("commitment '{}' has no eep terms", c.commitment_id))?;
    let CommitmentEep::Return(terms) = eep::parse_commitment_eep(c.kind, value)? else {
        return Err(format!("commitment '{}' is not an eep-return", c.commitment_id));
    };
    Ok(ClaimInput {
        agreement: deal.agreement.to_string(),
        commitment_id: c.commitment_id.clone(),
        eep_id: terms.eep_id,
        version: terms.version,
        eep_record: terms.eep_record,
        face_value_minor: terms.face_value_minor,
        currency: deal.terms.currency.clone(),
        holder_did: deal.party_did(c.giver).to_string(),
        quote_expires_at_secs: deal.terms.quote_expires_at_secs,
    })
}

/// `obligation` writes its refusal code in `error.message` with no `data.code`.
fn claim_refusal_reason(error: &RpcError) -> Result<String, String> {
    if error.code == -32602 && is_reason_code(&error.message) {
        Ok(error.message.clone())
    } else {
        Err(format!("obligation answered an error with no valid reason code: {}", error.message))
    }
}

pub(crate) async fn reserve<H: AppHost>(
    host: &H,
    deal: &HoldDeal<'_>,
    commitment: &Commitment,
) -> Result<ReserveOutcome, String> {
    let input = claim_input(deal, commitment)?;
    // Mark the unfinished return so a transfer lock on the same version stops.
    let mark = HeldCheckInput {
        eep_id: input.eep_id.clone(),
        version: input.version,
        eep_record: input.eep_record.clone(),
        issuer_did: deal.party_did(commitment.giver.other()).to_string(),
        for_deal: Some(ForDeal {
            agreement: deal.agreement.to_string(),
            commitment_id: commitment.commitment_id.clone(),
            quote_expires_at_secs: deal.terms.quote_expires_at_secs,
        }),
    };
    match call_sibling::<_, _, HeldCheckOutput>(
        host,
        services::OBLIGATION,
        "obligation.held-check",
        &mark,
    )
    .await
    {
        Ok(out) if out.held => {}
        Ok(_) => {
            return Ok(ReserveOutcome::Refused { reason: "eep-not-held".to_string() });
        }
        Err(SiblingError::Refused(e)) => {
            return claim_refusal_reason(&e).map(|reason| ReserveOutcome::Refused { reason });
        }
        Err(other) => return Err(other.to_string()),
    }
    match call_sibling::<_, _, ClaimOutput>(host, services::OBLIGATION, "obligation.claim", &input)
        .await
    {
        Ok(_) => Ok(ReserveOutcome::Held),
        Err(SiblingError::Refused(e)) => {
            claim_refusal_reason(&e).map(|reason| ReserveOutcome::Refused { reason })
        }
        Err(other) => Err(other.to_string()),
    }
}

pub(crate) async fn confirm<H: AppHost>(
    host: &H,
    deal: &HoldDeal<'_>,
    commitment: &Commitment,
) -> Result<ConfirmOutcome, String> {
    let input = claim_input(deal, commitment)?;
    match call_sibling::<_, _, ClaimOutput>(
        host,
        services::OBLIGATION,
        "obligation.claim-confirm",
        &input,
    )
    .await
    {
        Ok(_) => Ok(ConfirmOutcome::Confirmed),
        Err(SiblingError::Refused(e)) => {
            claim_refusal_reason(&e).map(|reason| ConfirmOutcome::Refused { reason })
        }
        Err(other) => Err(other.to_string()),
    }
}

pub(crate) async fn release<H: AppHost>(
    host: &H,
    deal: &HoldDeal<'_>,
    commitment: &Commitment,
    why: ReleaseWhy,
) -> Result<(), String> {
    let input = ClaimReleaseInput {
        agreement: deal.agreement.to_string(),
        commitment_id: commitment.commitment_id.clone(),
        why,
    };
    call_sibling::<_, _, WireOk>(host, services::OBLIGATION, "obligation.claim-release", &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
