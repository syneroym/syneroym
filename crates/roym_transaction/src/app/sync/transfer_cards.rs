//! Filing the `eep-endorsement` and `eep-reissue-refusal` cards.

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::transfer::{
        EepEndorsementPayload, EepReissueRefusalPayload, check_endorsement, check_refusal,
    },
    record::{self, VerifiedRecord, VerifyOptions},
    transaction::PairState,
};

use super::{FileCardResult, refuse_card};
use crate::app::{AGREEMENTS, AgreementRow, CardRow, get_row, hooks::HoldDeal};

fn filed() -> FileCardResult {
    FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: false,
    }
}

pub(super) async fn file_endorsement<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    let verified = {
        let result = {
            let opts = VerifyOptions::new(now).allowing_expired();
            record::verify_json(envelope, &opts)
        };
        match result {
            Ok(v) => v,
            Err(e) => return refuse_card(host, row, e.to_string()).await,
        }
    };
    if verified.record_type != record::RECORD_EEP_ENDORSEMENT
        || verified.version != syneroym_roym_core::eep::transfer::EEP_ENDORSEMENT_VERSION
    {
        return refuse_card(host, row, "not an eep-endorsement card").await;
    }
    let payload: EepEndorsementPayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => return refuse_card(host, row, format!("endorsement payload: {e}")).await,
    };
    if verified.issuer != payload.from_did {
        return refuse_card(host, row, "the endorsement is not signed by its from_did").await;
    }
    let Some(agr): Option<AgreementRow> =
        get_row(host, AGREEMENTS, &payload.agreement).await.map_err(|e| e.to_string())?
    else {
        return super::receipts::defer_or_refuse(
            host,
            row,
            envelope,
            now,
            "names an agreement this node does not hold",
        )
        .await;
    };
    if agr.conversation != conversation {
        return refuse_card(host, row, "the card came in another conversation").await;
    }
    if syneroym_roym_core::transaction::pair_state(
        agr.counterparty.as_ref(),
        agr.quote_author.as_ref(),
    ) != PairState::Complete
    {
        return super::receipts::defer_or_refuse(
            host,
            row,
            envelope,
            now,
            "the agreement is not formed on this node",
        )
        .await;
    }
    let Some(commitment) =
        agr.terms.commitments.iter().find(|c| c.commitment_id == payload.commitment_id)
    else {
        return refuse_card(host, row, "the card names no commitment of this agreement").await;
    };
    let Some(value) = commitment.eep.as_ref() else {
        return refuse_card(host, row, "the commitment has no eep terms").await;
    };
    let Ok(syneroym_roym_core::eep::CommitmentEep::Transfer(terms)) =
        syneroym_roym_core::eep::parse_commitment_eep(commitment.kind, value)
    else {
        return refuse_card(host, row, "the commitment is not an eep-transfer").await;
    };
    let version = {
        let result = {
            let opts = VerifyOptions::new(now).allowing_expired();
            record::verify_json(&terms.version_envelope, &opts)
        };
        match result {
            Ok(v) => v,
            Err(e) => return refuse_card(host, row, format!("version: {e}")).await,
        }
    };
    if let Err(e) = check_endorsement(&payload, &verified, &version) {
        return refuse_card(host, row, e.code().to_string()).await;
    }
    let deal = HoldDeal::of(&agr);
    if payload.from_did != deal.party_did(commitment.giver)
        || payload.to_did != deal.party_did(commitment.giver.other())
    {
        return refuse_card(host, row, "the endorsement names the wrong parties").await;
    }
    let _ = owner;
    store_verified(host, &mut row, envelope, &verified, &payload, now).await?;
    Ok(filed())
}

pub(super) async fn file_refusal<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    _conversation: &str,
    now: u64,
) -> Result<FileCardResult, String> {
    let verified = {
        let result = {
            let opts = VerifyOptions::new(now).allowing_expired();
            record::verify_json(envelope, &opts)
        };
        match result {
            Ok(v) => v,
            Err(e) => return refuse_card(host, row, e.to_string()).await,
        }
    };
    if verified.record_type != record::RECORD_EEP_REISSUE_REFUSAL
        || verified.version != syneroym_roym_core::eep::transfer::EEP_REISSUE_REFUSAL_VERSION
    {
        return refuse_card(host, row, "not an eep-reissue-refusal card").await;
    }
    let payload: EepReissueRefusalPayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => return refuse_card(host, row, format!("refusal payload: {e}")).await,
    };
    if let Err(e) = check_refusal(&payload, &verified) {
        return refuse_card(host, row, e.code().to_string()).await;
    }
    if verified.issuer != payload.issuer_did {
        return refuse_card(host, row, "the refusal is not signed by its issuer").await;
    }
    store_verified(host, &mut row, envelope, &verified, &payload, now).await?;
    Ok(filed())
}

async fn store_verified<H: AppHost, T: serde::Serialize>(
    host: &H,
    row: &mut CardRow,
    envelope: &str,
    verified: &VerifiedRecord,
    payload: &T,
    now: u64,
) -> Result<(), String> {
    row.verified = true;
    row.data = Some(serde_json::to_value(payload).unwrap_or(Value::Null));
    row.issuer = verified.issuer.clone().into();
    row.record_id = Some(verified.record_id.clone());
    row.revocation_status = Some(
        syneroym_roym_core::intent::revocation_status_word(verified.revocation_status).to_string(),
    );
    let _ = (envelope, now);
    crate::app::cards::store_verified_card(host, row).await
}
