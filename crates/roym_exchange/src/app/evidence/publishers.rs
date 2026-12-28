//! Who had a publication at this exchange. A record about a deal is taken only
//! when one of its two parties is here, so two free identities cannot fill an
//! exchange that they only named.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::exchange::MAX_RETENTION_SECS;

use super::{
    super::{ensure_coll, get_json, put_json, warning_log},
    rows::PUBLISHERS,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PublisherRow {
    pub last_published_at_secs: u64,
}

async fn write<H: AppHost>(host: &H, issuer: &str, at_secs: u64) -> Result<(), String> {
    ensure_coll(host, PUBLISHERS, &[]).await?;
    let stored: Option<PublisherRow> = get_json(host, PUBLISHERS, issuer).await?;
    if stored.is_some_and(|row| row.last_published_at_secs >= at_secs) {
        return Ok(());
    }
    put_json(host, PUBLISHERS, issuer, &PublisherRow { last_published_at_secs: at_secs }).await
}

/// Notes that `issuer` held a publication here at `at_secs`. The publication
/// is already stored, so a failed note is only a warning for the next drive.
pub(in crate::app) async fn note<H: AppHost>(host: &H, issuer: &str, at_secs: u64) {
    if let Err(e) = write(host, issuer, at_secs).await {
        warning_log::record(host, format!("publisher note: {e}")).await;
    }
}

/// Whether one of `parties` holds a publication here, or held one within the
/// longest retention.
pub(super) async fn any_listed<H: AppHost>(
    host: &H,
    parties: [&str; 2],
    now: u64,
) -> Result<bool, String> {
    ensure_coll(host, PUBLISHERS, &[]).await?;
    for party in parties {
        let row: Option<PublisherRow> = get_json(host, PUBLISHERS, party).await?;
        if row
            .is_some_and(|row| row.last_published_at_secs.saturating_add(MAX_RETENTION_SECS) >= now)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
