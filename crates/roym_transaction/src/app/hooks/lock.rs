//! The `eep-transfer` branch of `ExtensionHooks`: A's transfer lock and its
//! release.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::Commitment,
    eep::{self, CommitmentEep},
    envelope::RpcError,
    method::{
        SiblingError, call_sibling,
        obligation::{
            ReleaseWhy, TransferLockInput, TransferLockOutput, TransferUnlockInput, WireOk,
        },
    },
    services,
};

use super::{ConfirmOutcome, HoldDeal, ReserveOutcome, is_reason_code};

fn lock_input(deal: &HoldDeal<'_>, c: &Commitment) -> Result<TransferLockInput, String> {
    let value = c
        .eep
        .as_ref()
        .ok_or_else(|| format!("commitment '{}' has no eep terms", c.commitment_id))?;
    let CommitmentEep::Transfer(terms) = eep::parse_commitment_eep(c.kind, value)? else {
        return Err(format!("commitment '{}' is not an eep-transfer", c.commitment_id));
    };
    Ok(TransferLockInput {
        agreement: deal.agreement.to_string(),
        commitment_id: c.commitment_id.clone(),
        terms,
        to_did: deal.party_did(c.giver.other()).to_string(),
        quote_expires_at_secs: deal.terms.quote_expires_at_secs,
    })
}

fn lock_refusal_reason(error: &RpcError) -> Result<String, String> {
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
    let input = lock_input(deal, commitment)?;
    match call_sibling::<_, _, TransferLockOutput>(
        host,
        services::OBLIGATION,
        "obligation.transfer-lock",
        &input,
    )
    .await
    {
        Ok(_) => Ok(ReserveOutcome::Held),
        Err(SiblingError::Refused(e)) => {
            lock_refusal_reason(&e).map(|reason| ReserveOutcome::Refused { reason })
        }
        Err(other) => Err(other.to_string()),
    }
}

/// A transfer lock confirms with no call: the deal's own decision is the
/// answer, and a confirm must never sign a commitment failure.
pub(crate) async fn confirm<H: AppHost>(
    _host: &H,
    _deal: &HoldDeal<'_>,
    _commitment: &Commitment,
) -> Result<ConfirmOutcome, String> {
    Ok(ConfirmOutcome::Confirmed)
}

pub(crate) async fn release<H: AppHost>(
    host: &H,
    deal: &HoldDeal<'_>,
    commitment: &Commitment,
    why: ReleaseWhy,
) -> Result<(), String> {
    let input = TransferUnlockInput {
        agreement: deal.agreement.to_string(),
        commitment_id: commitment.commitment_id.clone(),
        why: why.as_str().to_string(),
    };
    call_sibling::<_, _, WireOk>(host, services::OBLIGATION, "obligation.transfer-unlock", &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
