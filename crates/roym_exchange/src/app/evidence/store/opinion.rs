//! The part of a write that only opinions need: the version that stood when
//! both parties could first read it stays readable.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, reputation::records::Target};

use super::{
    super::{
        rows::{DealRecord, Kind, ListedRow, TEXTS, TextRow},
        times,
    },
    delete, read,
};

/// The id of `old` when it must stay beside the record that replaces it, which
/// arrived at `new_received_at`.
pub(super) async fn kept_first<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    kind: Kind,
    old: &str,
    new_received_at: u64,
) -> Result<Option<String>, Response> {
    if deal.target != Target::Opinion || kind != Kind::Record {
        return Ok(None);
    }
    let Some(text) = read::<H, TextRow>(host, TEXTS, old).await? else {
        return Ok(None);
    };
    let Some(reveal) = times::load(host, &deal.deal_key).await?.and_then(|t| t.reveal_at()) else {
        return Ok(None);
    };
    // Equal times count: the new record can be read from the second of the
    // reveal on, and this is only asked about a reveal that the write can see.
    let stood_at_reveal = text.about.received_at_secs <= reveal && reveal <= new_received_at;
    Ok(stood_at_reveal.then(|| old.to_string()))
}

/// Deletes the texts that a later record replaced, except the one that the list
/// row still names.
pub(super) async fn drop_replaced<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    row_id: &str,
    older: Vec<String>,
) -> Result<(), Response> {
    let kept =
        read::<H, ListedRow>(host, deal.list(), row_id).await?.and_then(|row| row.first_record_id);
    for id in older {
        if kept.as_ref() != Some(&id) {
            delete(host, TEXTS, &id).await?;
        }
    }
    Ok(())
}
