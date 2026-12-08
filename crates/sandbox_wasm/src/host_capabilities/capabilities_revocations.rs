use syneroym_core::dht_registry::ReadError;

use super::*;

impl wit_revocations::Host for HostState {
    async fn revoked_keys(
        &mut self,
        master: String,
    ) -> Result<WitAnchorRevocations, WitRevocationReadError> {
        let Some(signer) = self.record_signer.as_ref() else {
            return Err(WitRevocationReadError::Unavailable);
        };
        let Some(reader) = signer.revocation_reader() else {
            return Err(WitRevocationReadError::Unavailable);
        };
        match reader.read(&master).await {
            Ok(anchor) => Ok(anchor_out(anchor)),
            Err(ReadError::InvalidMaster(master)) => {
                Err(WitRevocationReadError::InvalidMaster(master))
            }
            Err(ReadError::Unreadable(message)) => Err(WitRevocationReadError::Unreadable(message)),
        }
    }
}

fn anchor_out(anchor: AnchorRevocations) -> WitAnchorRevocations {
    WitAnchorRevocations {
        entries: anchor.entries.into_iter().map(revoked_key_out).collect(),
        signed_at_secs: anchor.signed_at_secs,
    }
}

fn revoked_key_out(entry: syneroym_signed_record::RevokedKey) -> WitRevokedKey {
    WitRevokedKey {
        key: entry.key,
        revoked_at_secs: entry.revoked_at_secs,
        effective_from_secs: entry.effective_from_secs,
        reason: reason_out(entry.reason),
    }
}

fn reason_out(reason: syneroym_signed_record::RevocationReason) -> WitRevocationReason {
    match reason {
        syneroym_signed_record::RevocationReason::Retired => WitRevocationReason::Retired,
        syneroym_signed_record::RevocationReason::Compromised => WitRevocationReason::Compromised,
    }
}
