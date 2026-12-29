//! The times of the deals in the parts of a backup. They come before the keys,
//! so that an import never holds an opinion whose times it does not have for
//! longer than it has to.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{backup::Bundle, envelope::Response, reputation::records::deal_key};

use super::{Part, document, page, section, wrong_id};
use crate::app::evidence::{rows::DEAL_TIMES, store, times::TimesRow};

/// Adds the rows after `after`. Answers the id to go on from when the part is
/// full.
pub(super) async fn fill<H: AppHost>(
    host: &H,
    part: &mut Part,
    mut after: Option<String>,
) -> Result<Option<String>, Response> {
    let mut last = after.clone();
    loop {
        let (found, next) = page::<H, TimesRow>(host, DEAL_TIMES, None, after).await?;
        for (id, row) in found {
            let rows = vec![(DEAL_TIMES, document(&id, &row)?)];
            if !part.has_room(&rows) {
                return Ok(last);
            }
            part.add(rows);
            last = Some(id);
        }
        match next {
            Some(next) => after = Some(next),
            None => return Ok(None),
        }
    }
}

/// The rows of a part, each under the key of its deal.
pub(super) fn parse(bundle: &Bundle) -> Result<Vec<(String, TimesRow)>, Response> {
    let rows = section::<TimesRow>(bundle, DEAL_TIMES)?;
    for (id, row) in &rows {
        if *id != deal_key(&row.agreement, &row.quote_author_did, &row.counterparty_did) {
            return Err(wrong_id(id));
        }
    }
    Ok(rows)
}

/// Creates the rows that are missing and changes none. Answers how many.
pub(super) async fn import<H: AppHost>(
    host: &H,
    rows: &[(String, TimesRow)],
) -> Result<u64, Response> {
    let mut created = 0;
    for (id, row) in rows {
        created += u64::from(store::create(host, DEAL_TIMES, id, row).await?);
    }
    Ok(created)
}
