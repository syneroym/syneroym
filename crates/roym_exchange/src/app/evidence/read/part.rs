//! The part that a friend exchange gives. It is small and has no cursor, so an
//! item that does not fit is made smaller instead of going to a next page.

use serde::Serialize;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    method::exchange::{
        opinions::OpinionItem,
        reputation::{AttachedItem, EvidenceInput, EvidenceItem},
    },
};

use super::{
    super::{opinion_page, opinion_rows::OpinionRow, pairs::AuthorPairs, rows::EvidenceRow},
    Answer,
};

/// Leaves out one text that an item can do without. `false` when it has none.
type Cut<T> = fn(&mut T) -> bool;

/// An item as it goes into the part, after the cuts that made it fit.
struct Fitted<T> {
    item: T,
    pairs: AuthorPairs,
    bytes: usize,
    cut: bool,
}

impl<H: AppHost> Answer<'_, H> {
    /// The newest record goes in first, then opinions up to their share, then
    /// the other records. So large opinions cannot push out the newest record.
    pub(super) async fn fill_part(
        &mut self,
        input: &EvidenceInput,
        limit: u32,
    ) -> Result<(), Response> {
        // One more row than the limit shows whether there is a next page.
        let (mut records, _) = super::page_rows(self.host, input, limit + 1).await?;
        let (mut opinions, _) =
            opinion_page::rows(self.host, &input.subject_did, self.now, limit + 1, None).await?;
        let limit = limit as usize;
        self.output.truncated |= records.len() > limit || opinions.len() > limit;
        records.truncate(limit);
        opinions.truncate(limit);

        let mut records = records.into_iter();
        if let Some((_, row)) = records.next() {
            self.fit_record(&row).await?;
        }
        let mut used = 0;
        for (_, row) in opinions {
            used += self.fit_opinion(&row, self.shape.opinion_bytes.saturating_sub(used)).await?;
        }
        for (_, row) in records {
            self.fit_record(&row).await?;
        }
        Ok(())
    }

    async fn fit_record(&mut self, row: &EvidenceRow) -> Result<(), Response> {
        let Some(record) = super::item(self.host, row).await? else { return Ok(()) };
        let pairs = self.memberships.of(&row.publisher_did).await?;
        let room = self.shape.cap.saturating_sub(self.size);
        let cuts: [Cut<EvidenceItem>; 1] = [|record| without_text(&mut record.response)];
        let Some(fitted) = fit(record, pairs, &row.publisher_did, room, &cuts)? else {
            self.output.truncated = true;
            return Ok(());
        };
        self.output.truncated |= fitted.cut;
        self.size += fitted.bytes;
        self.output.records.push(fitted.item);
        self.add_pairs(&row.publisher_did, fitted.pairs);
        Ok(())
    }

    /// Adds one opinion when it fits in `share` and in the part. Gives the
    /// bytes it took.
    async fn fit_opinion(&mut self, row: &OpinionRow, share: usize) -> Result<usize, Response> {
        let Some(opinion) = opinion_page::item(self.host, row, self.now).await? else {
            return Ok(0);
        };
        let pairs = self.memberships.of(&row.publisher_did).await?;
        let room = share.min(self.shape.cap.saturating_sub(self.size));
        let cuts: [Cut<OpinionItem>; 2] =
            [|opinion| without_text(&mut opinion.response), without_first_text];
        let Some(fitted) = fit(opinion, pairs, &row.publisher_did, room, &cuts)? else {
            self.output.truncated = true;
            return Ok(0);
        };
        self.output.truncated |= fitted.cut;
        self.size += fitted.bytes;
        self.output.opinions.push(fitted.item);
        self.add_pairs(&row.publisher_did, fitted.pairs);
        Ok(fitted.bytes)
    }
}

/// Makes an item with its author's membership pairs take at most `room` bytes:
/// first the texts that `cuts` name, one after another, and last the pairs,
/// naming the author as left out. The pairs go last because the person the item
/// is about chooses the size of an answer to it, and the pairs belong to the
/// author. `None` when it still does not fit.
fn fit<T: Serialize>(
    mut item: T,
    mut pairs: AuthorPairs,
    author: &str,
    room: usize,
    cuts: &[Cut<T>],
) -> Result<Option<Fitted<T>>, Response> {
    let mut cut = pairs.left_out.is_some();
    let mut cuts = cuts.iter();
    loop {
        let bytes = cost(&item, &pairs)?;
        if bytes <= room {
            return Ok(Some(Fitted { item, pairs, bytes, cut }));
        }
        match cuts.next() {
            Some(leave_out) => cut |= leave_out(&mut item),
            None if pairs.pairs.is_empty() => return Ok(None),
            None => {
                pairs = AuthorPairs { pairs: Vec::new(), left_out: Some(author.to_string()) };
                cut = true;
            }
        }
    }
}

fn cost<T: Serialize>(item: &T, pairs: &AuthorPairs) -> Result<usize, Response> {
    let named = pairs.left_out.as_ref().map_or(Ok(0), super::json_len)?;
    Ok(super::json_len(item)? + super::json_len(&pairs.pairs)? + named)
}

/// A response with no text and no removal time, which a reader shows as one
/// that it did not check.
fn without_text(response: &mut Option<AttachedItem>) -> bool {
    response.as_mut().is_some_and(|response| response.envelope.take().is_some())
}

fn without_first_text(opinion: &mut OpinionItem) -> bool {
    opinion.first.as_mut().is_some_and(|first| first.envelope.take().is_some())
}
