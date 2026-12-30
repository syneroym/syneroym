//! Accepting an answer that arrived at the node of the person who asked.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::Direction,
    reputation::{
        check::{self, AnswerContent, OpenedAnswer},
        contact::AnswerKind,
    },
};

use super::{
    card_summary, receive,
    store::{self, ANSWERS, AnswerRow, SENT, SentRow, SentState},
};
use crate::app::{
    CardRow, get_row, put_row,
    sync::{FileCardResult, refuse_card},
};

/// Why an answer card was not accepted, or what is left to do with it.
enum Verdict {
    /// A rule refuses the card. The code is the reason on the card.
    Refused(&'static str),
    /// A card for a part, or a deal, that the node holds already.
    Extra,
    /// The answer row is there and the node stopped before the rest.
    OnFile(Box<SentRow>, u32),
    New(Box<SentRow>, Box<AnswerRow>),
}

/// Checks an answer card against the question it answers, and files it.
pub(crate) async fn file_answer_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    conversation: &str,
    now: u64,
) -> Result<FileCardResult, String> {
    let opened = match check::open_answer(envelope, now) {
        Ok(opened) => opened,
        Err(e) => return refuse_card(host, row, e.code()).await,
    };
    let summary = card_summary(
        &row.card_type,
        &serde_json::to_value(&opened.payload).map_err(|e| e.to_string())?,
    );
    // The owner's own card is not checked as one that arrived.
    if row.direction == Direction::Incoming {
        match judge(host, &opened, conversation, now).await? {
            Verdict::Refused(code) => return refuse_card(host, row, code).await,
            Verdict::Extra => row.repeat = true,
            Verdict::OnFile(sent, part) => mark_arrived(host, *sent, part, None).await?,
            Verdict::New(sent, answer) => {
                let id = format!("{}|{}", answer.question_id, answer.part);
                put_row(host, ANSWERS, &id, answer.as_ref()).await?;
                mark_arrived(host, *sent, answer.part, Some(answer.of)).await?;
            }
        }
    }
    row.issuer = Some(opened.signer_did);
    row.record_id = Some(opened.record_id);
    row.data = Some(summary);
    receive::store_card(host, row).await
}

async fn judge<H: AppHost>(
    host: &H,
    opened: &OpenedAnswer,
    conversation: &str,
    now: u64,
) -> Result<Verdict, String> {
    let payload = &opened.payload;
    let sent: Option<SentRow> = get_row(host, SENT, &payload.question_id).await?;
    let Some(sent) = sent
        .filter(|sent| sent.conversation == conversation && sent.contact_did == opened.signer_did)
    else {
        return Ok(Verdict::Refused("question-unknown"));
    };
    if opened.issued_at_secs > sent.expires_at_secs {
        return Ok(Verdict::Refused("question-expired"));
    }
    let kind = match check::check_answer_parts(payload) {
        Ok(kind) => kind,
        Err(e) => return Ok(Verdict::Refused(e.code())),
    };
    if sent.of.is_some_and(|of| of != payload.of) {
        return Ok(Verdict::Refused("bad-count"));
    }
    let content =
        match check::check_answer_content(opened, &sent.contact_did, &sent.subject_did, now) {
            Ok(content) => content,
            Err(e) => return Ok(Verdict::Refused(e.code())),
        };
    let held = store::answers_of(host, &sent.question_id).await?;
    if let Some(answer) = held.iter().find(|a| a.record_id == opened.record_id) {
        let part = answer.part;
        return Ok(Verdict::OnFile(Box::new(sent), part));
    }
    let agreement = content.agreement().to_string();
    let taken =
        held.iter().any(|a| a.part == payload.part || (a.kind == kind && a.agreement == agreement));
    if taken {
        return Ok(Verdict::Extra);
    }
    let answer = answer_row(opened, kind, agreement, &content, now)?;
    Ok(Verdict::New(Box::new(sent), Box::new(answer)))
}

fn answer_row(
    opened: &OpenedAnswer,
    kind: AnswerKind,
    agreement: String,
    content: &AnswerContent,
    now: u64,
) -> Result<AnswerRow, String> {
    Ok(AnswerRow {
        question_id: opened.payload.question_id.clone(),
        record_id: opened.record_id.clone(),
        part: opened.payload.part,
        of: opened.payload.of,
        kind,
        agreement,
        received_at_secs: now,
        content: serde_json::to_value(content).map_err(|e| e.to_string())?,
    })
}

/// Notes on the question that `part` arrived, once. An answer proves that the
/// question arrived, also when the send of the question gave no message id.
async fn mark_arrived<H: AppHost>(
    host: &H,
    mut sent: SentRow,
    part: u32,
    of: Option<u32>,
) -> Result<(), String> {
    sent.state = SentState::Sent;
    sent.of = sent.of.or(of);
    if !sent.arrived.contains(&part) {
        sent.arrived.push(part);
    }
    put_row(host, SENT, &sent.question_id, &sent).await
}
