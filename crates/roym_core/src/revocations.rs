//! Builds a record verifier's revocation source from master anchors.
//!
//! A failed read leaves that master out of the set, so its records verify
//! with status `unknown` instead of a false "not revoked".

use std::collections::BTreeSet;

use syneroym_app_host::{AppRevocations, types::revocations::RevocationReason as WitReason};

use crate::record::{AnchorRevocations, RevocationReason, RevocationSet, RevokedKey};

/// Reads each distinct master once and builds the set the verifier uses.
pub async fn load<H: AppRevocations>(host: &H, masters: &[&str], now_secs: u64) -> RevocationSet {
    let mut set = RevocationSet::new(now_secs);
    let mut seen = BTreeSet::new();
    for master in masters {
        if !seen.insert(*master) {
            continue;
        }
        let Ok(anchor) = host.revoked_keys((*master).to_string()).await else {
            continue;
        };
        let entries = anchor
            .entries
            .into_iter()
            .map(|entry| RevokedKey {
                key: entry.key,
                revoked_at_secs: entry.revoked_at_secs,
                effective_from_secs: entry.effective_from_secs,
                reason: match entry.reason {
                    WitReason::Retired => RevocationReason::Retired,
                    WitReason::Compromised => RevocationReason::Compromised,
                },
            })
            .collect();
        set.add_anchor(
            master,
            AnchorRevocations { entries, signed_at_secs: anchor.signed_at_secs },
        );
    }
    set
}

#[cfg(test)]
mod tests;
