//! Which agreement first issued an EEP.
//!
//! Version 1 of an EEP names its cause. A part of a split names its parent
//! instead, so the walk follows parents until it finds an issued version.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{self, Cause},
    method::obligation::IssuedIn,
    record::Envelope,
};

use super::store::{self, EEPS, HELD, HeldRow, VersionRow, held_key, version_key};

#[cfg(test)]
mod tests;

/// Each split makes parts of a smaller value, so an honest chain is short.
const MAX_SPLIT_STEPS: usize = 64;

/// Which of this node's stores holds the versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Issuer,
    Holder,
}

/// The deal that issued `eep_id`, or `None` when this node does not hold the
/// first version of the chain. Stored rows were verified when they were
/// stored, so this checks no signature.
pub(crate) async fn issued_in<H: AppHost>(
    host: &H,
    side: Side,
    eep_id: &str,
) -> Result<Option<IssuedIn>, String> {
    let mut id = eep_id.to_string();
    for _ in 0..MAX_SPLIT_STEPS {
        let Some(envelope) = first_version(host, side, &id).await? else {
            return Ok(None);
        };
        match cause_of(&envelope) {
            Some(Cause::Issued { agreement, commitment_id }) => {
                return Ok(Some(IssuedIn { agreement, commitment_id }));
            }
            Some(Cause::SplitPart { parent, .. }) => id = parent,
            _ => return Ok(None),
        }
    }
    Ok(None)
}

async fn first_version<H: AppHost>(
    host: &H,
    side: Side,
    eep_id: &str,
) -> Result<Option<String>, String> {
    Ok(match side {
        Side::Issuer => store::get_row::<H, VersionRow>(host, EEPS, &version_key(eep_id, 1))
            .await?
            .map(|row| row.envelope),
        Side::Holder => store::get_row::<H, HeldRow>(host, HELD, &held_key(eep_id, 1))
            .await?
            .map(|row| row.envelope),
    })
}

fn cause_of(envelope: &str) -> Option<Cause> {
    let envelope = Envelope::from_json(envelope).ok()?;
    eep::parse_payload(&envelope.payload).ok().map(|payload| payload.cause)
}
