//! The evidence records and the opinions as backup parts. One answer holds at
//! most 1 MiB, so they do not fit in `exchange.export`; each part here is a
//! signed bundle of its own.

mod times;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::QueryOptions};
use syneroym_roym_core::{
    backup::{self, Bundle},
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{
            ExportEvidenceInput, ExportEvidenceOutput, ImportEvidenceInput, ImportEvidenceOutput,
        },
    },
    record::Envelope,
};

use super::{
    is_removed_signer,
    opinion_rows::OpinionRow,
    refused_because, removed_at,
    rows::{
        self, DEAL_TIMES, EvidenceRow, KEYS, KeyRow, Kind, OPINIONS, REMOVED_SIGNERS, REPLACED,
        ROWS, ReplacedRow, TEXTS, TextRow, is_opinion_key, key_row_id,
    },
    store,
};
use crate::app::{SCHEMA_VERSION, owner_did_or_node, put_json};

/// The most JSON bytes of rows in one part.
pub(super) const PART_BYTES: usize = 512 * 1024;
/// Rows read with one query.
const PAGE: u32 = 100;

/// Where the next part starts: among the times of the deals, after a key, or
/// inside the replaced ids of one. An empty key means the first one.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Cursor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    times_after: Option<String>,
    #[serde(default)]
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced_after: Option<String>,
}

pub(crate) async fn export_evidence<H: AppHost>(
    host: &H,
    input: ExportEvidenceInput,
) -> Reply<ExportEvidenceOutput> {
    // No settings are needed: a node that was never an exchange answers one
    // empty part, so a backup of it works.
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let cursor = match &input.cursor {
        Some(text) => Some(
            serde_json::from_str::<Cursor>(text)
                .map_err(|_| refused_because("bad-cursor", "cursor is not from this exchange"))?,
        ),
        None => None,
    };
    let mut part = Part::default();
    let next = fill_part(host, &mut part, cursor).await?;
    let subject = owner_did_or_node(host).await;
    let bundle = backup::export_signed_bundle(
        host,
        subject,
        SCHEMA_VERSION,
        part.sections,
        clock::now_secs(),
    )
    .await?;
    let next_cursor = next
        .map(|cursor| serde_json::to_string(&cursor))
        .transpose()
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(ExportEvidenceOutput { bundle, next_cursor })
}

/// The rows of one part, by section.
struct Part {
    sections: BTreeMap<String, Vec<Value>>,
    bytes: usize,
}

/// The sections that a part has.
const SECTIONS: [&str; 6] = [DEAL_TIMES, KEYS, ROWS, OPINIONS, TEXTS, REPLACED];

impl Default for Part {
    fn default() -> Self {
        let sections = SECTIONS.into_iter().map(|name| (name.to_string(), Vec::new())).collect();
        Self { sections, bytes: 0 }
    }
}

impl Part {
    fn add(&mut self, rows: Vec<(&str, Value)>) {
        for (section, row) in rows {
            self.bytes += row.to_string().len();
            self.sections.entry(section.to_string()).or_default().push(row);
        }
    }

    /// Whether `rows` still go in. The first rows of a part always do.
    fn has_room(&self, rows: &[(&str, Value)]) -> bool {
        let more: usize = rows.iter().map(|(_, row)| row.to_string().len()).sum();
        self.bytes == 0 || self.bytes + more <= PART_BYTES
    }
}

/// Adds the times of the deals, then whole keys in the order of the key rows,
/// which also hold the keys that retention removed.
async fn fill_part<H: AppHost>(
    host: &H,
    part: &mut Part,
    cursor: Option<Cursor>,
) -> Result<Option<Cursor>, Response> {
    let mut last = String::new();
    let mut after = None;
    let times_after = match &cursor {
        None => Some(None),
        Some(cursor) => cursor.times_after.clone().map(Some),
    };
    if let Some(times_after) = times_after {
        if let Some(next) = times::fill(host, part, times_after).await? {
            return Ok(Some(Cursor { times_after: Some(next), ..Cursor::default() }));
        }
    } else if let Some(Cursor { key, replaced_after, .. }) = cursor {
        if let Some(replaced_after) = replaced_after {
            let rest = add_key(host, part, &key, Some(replaced_after)).await?;
            if rest.is_some() {
                return Ok(rest);
            }
        }
        if !key.is_empty() {
            after = Some(key_row_id(&key, Kind::Withdrawal));
            last = key;
        }
    }
    loop {
        let (found, next) = page::<H, KeyRow>(host, KEYS, None, after).await?;
        for (_, row) in found {
            if row.key == last {
                continue;
            }
            if let Some(cursor) = add_key(host, part, &row.key, None).await? {
                return Ok(Some(cursor));
            }
            last = row.key;
        }
        match next {
            Some(next) => after = Some(next),
            None => return Ok(None),
        }
    }
}

/// Adds one key with all its rows, or as many replaced ids as fit. Answers
/// where to go on when the part is full.
async fn add_key<H: AppHost>(
    host: &H,
    part: &mut Part,
    key: &str,
    replaced_after: Option<String>,
) -> Result<Option<Cursor>, Response> {
    let rows = key_rows(host, key, replaced_after.is_none()).await?;
    if !part.has_room(&rows) {
        return Ok(Some(Cursor { key: previous_key(part), ..Cursor::default() }));
    }
    part.add(rows);
    // Empty means before the first replaced id.
    let mut after = replaced_after.unwrap_or_default();
    loop {
        let filter = json!({ "key": key });
        let (found, next) =
            page::<H, ReplacedRow>(host, REPLACED, Some(&filter), Some(after.clone())).await?;
        for (id, row) in found {
            let row = vec![(REPLACED, document(&id, &row)?)];
            if !part.has_room(&row) {
                let key = key.to_string();
                return Ok(Some(Cursor { key, replaced_after: Some(after), ..Cursor::default() }));
            }
            part.add(row);
            after = id;
        }
        if next.is_none() {
            return Ok(None);
        }
    }
}

/// The key of the last evidence key row in the part.
fn previous_key(part: &Part) -> String {
    let rows = part.sections.get(KEYS).map(Vec::as_slice).unwrap_or_default();
    rows.last().and_then(|row| row["payload"]["key"].as_str()).unwrap_or_default().to_string()
}

/// The key rows of a key. The first time also its list row and texts.
async fn key_rows<H: AppHost>(
    host: &H,
    key: &str,
    with_texts: bool,
) -> Result<Vec<(&'static str, Value)>, Response> {
    let mut rows = Vec::new();
    let mut row_id = None;
    for kind in [Kind::Record, Kind::Response, Kind::Withdrawal] {
        let id = key_row_id(key, kind);
        if let Some(row) = store::read::<H, KeyRow>(host, KEYS, &id).await? {
            row_id.get_or_insert_with(|| row.row_id.clone());
            rows.push((KEYS, document(&id, &row)?));
        }
    }
    if !with_texts {
        return Ok(rows);
    }
    // An opinion can be written during an export, for a deal that was not here
    // when the times were read. So each one brings the times of its deal.
    if is_opinion_key(key) {
        let deal_key = rows::deal_of_key(key);
        if let Some(times) = store::read::<H, Value>(host, DEAL_TIMES, deal_key).await? {
            rows.push((DEAL_TIMES, document(deal_key, &times)?));
        }
    }
    let list = if is_opinion_key(key) { OPINIONS } else { ROWS };
    if let Some(row_id) = row_id
        && let Some(row) = store::read::<H, Value>(host, list, &row_id).await?
    {
        rows.push((list, document(&row_id, &row)?));
    }
    let filter = json!({ "key": key });
    let (texts, _) = page::<H, TextRow>(host, TEXTS, Some(&filter), None).await?;
    for (id, text) in texts {
        rows.push((TEXTS, document(&id, &text)?));
    }
    Ok(rows)
}

fn document<T: Serialize>(id: &str, row: &T) -> Result<Value, Response> {
    let payload = serde_json::to_value(row).map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(json!({ "id": id, "payload": payload }))
}

async fn page<H: AppHost, T: DeserializeOwned>(
    host: &H,
    collection: &str,
    filter: Option<&Value>,
    cursor: Option<String>,
) -> Result<(Vec<(String, T)>, Option<String>), Response> {
    let options = QueryOptions { filter: filter.map(Value::to_string), limit: Some(PAGE), cursor };
    let page = AppDataLayer::query(host, collection.to_string(), options)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let mut rows = Vec::with_capacity(page.records.len());
    for record in page.records {
        let row = serde_json::from_slice(&record.payload)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        rows.push((record.id, row));
    }
    Ok((rows, page.next_cursor))
}

pub(crate) async fn import_evidence<H: AppHost>(
    host: &H,
    input: ImportEvidenceInput,
) -> Reply<ImportEvidenceOutput> {
    let owner = owner_did_or_node(host).await;
    backup::check_signed_bundle(&input.bundle, &owner, clock::now_secs())
        .map_err(|e| bad_part(e.to_string()))?;
    let keys = parse_part(&input.bundle)?;
    let deals = times::parse(&input.bundle)?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let mut output = ImportEvidenceOutput { imported: 0, skipped: 0 };
    output.imported += times::import(host, &deals).await?;
    let mut signers = BTreeSet::new();
    for (key, rows) in keys {
        import_key(host, &key, &rows, &mut output).await?;
        if let Some(list) = &rows.list {
            signers.extend([list.publisher_did.clone(), list.subject_did.clone()]);
        }
    }
    clear_again(host, &signers).await?;
    Ok(output)
}

/// The rows of one deal and publisher in a part.
#[derive(Default)]
struct KeyPart {
    keys: Vec<(String, KeyRow)>,
    list: Option<ListPart>,
    texts: Vec<(String, TextRow)>,
    replaced: Vec<(String, ReplacedRow)>,
}

impl KeyPart {
    fn len(&self) -> u64 {
        let rows = self.keys.len() + self.texts.len() + self.replaced.len();
        (rows + usize::from(self.list.is_some())) as u64
    }
}

/// The list row of a key, in the collection that its key chooses. The row is
/// stored again exactly as the part has it.
struct ListPart {
    collection: &'static str,
    id: String,
    publisher_did: String,
    subject_did: String,
    row: Value,
}

/// Reads a part and checks that its rows belong together. The signatures
/// inside are the reader's to check.
fn parse_part(bundle: &Bundle) -> Result<BTreeMap<String, KeyPart>, Response> {
    for (name, digest) in &bundle.manifest.sections {
        if !SECTIONS.contains(&name.as_str()) {
            return Err(bad_part(format!("unknown section '{name}'")));
        }
        if digest.schema_version != SCHEMA_VERSION {
            let why = format!(
                "section '{name}' has schema version {}, this node requires {SCHEMA_VERSION}",
                digest.schema_version
            );
            return Err(refused_because("bundle-version", why));
        }
    }
    let mut parts: BTreeMap<String, KeyPart> = BTreeMap::new();
    for (id, row) in section::<KeyRow>(bundle, KEYS)? {
        let kinds = [Kind::Record, Kind::Response, Kind::Withdrawal];
        if !kinds.iter().any(|kind| key_row_id(&row.key, *kind) == id) {
            return Err(wrong_id(&id));
        }
        parts.entry(row.key.clone()).or_default().keys.push((id, row));
    }
    for (id, row, stored) in list_rows::<EvidenceRow>(bundle, ROWS)? {
        let (publisher_did, subject_did) = (row.publisher_did, row.subject_did);
        let list = ListPart { collection: ROWS, id, publisher_did, subject_did, row: stored };
        place_list(&mut parts, &row.key, false, list)?;
    }
    for (id, row, stored) in list_rows::<OpinionRow>(bundle, OPINIONS)? {
        let (publisher_did, subject_did) = (row.publisher_did, row.subject_did);
        let list = ListPart { collection: OPINIONS, id, publisher_did, subject_did, row: stored };
        place_list(&mut parts, &row.key, true, list)?;
    }
    for (id, row) in section::<TextRow>(bundle, TEXTS)? {
        // A text that was emptied has nothing that could name its id.
        if !(row.envelope.is_empty() && is_opinion_key(&row.key)) {
            let named =
                Envelope::from_json(&row.envelope).and_then(|envelope| envelope.record_id());
            if named.ok().as_deref() != Some(id.as_str()) {
                return Err(wrong_id(&id));
            }
        }
        parts.get_mut(&row.key).ok_or_else(|| wrong_id(&id))?.texts.push((id, row));
    }
    for (id, row) in section::<ReplacedRow>(bundle, REPLACED)? {
        parts.get_mut(&row.key).ok_or_else(|| wrong_id(&id))?.replaced.push((id, row));
    }
    Ok(parts)
}

/// The rows of a list section, read and as they stand.
fn list_rows<T: DeserializeOwned>(
    bundle: &Bundle,
    name: &str,
) -> Result<Vec<(String, T, Value)>, Response> {
    section::<Value>(bundle, name)?
        .into_iter()
        .map(|(id, stored)| {
            let row = T::deserialize(&stored)
                .map_err(|_| bad_part(format!("row '{id}' cannot be read")))?;
            Ok((id, row, stored))
        })
        .collect()
}

/// Puts a list row with the key rows that name it, when it is of the kind
/// that its key says.
fn place_list(
    parts: &mut BTreeMap<String, KeyPart>,
    key: &str,
    opinion: bool,
    list: ListPart,
) -> Result<(), Response> {
    let part = parts.get_mut(key).ok_or_else(|| wrong_id(&list.id))?;
    if is_opinion_key(key) != opinion || !part.keys.iter().any(|(_, row)| row.row_id == list.id) {
        return Err(wrong_id(&list.id));
    }
    part.list = Some(list);
    Ok(())
}

/// A part that cannot be taken as it is.
fn bad_part(why: impl Into<String>) -> Response {
    refused_because("bundle-refused", why)
}

fn wrong_id(id: &str) -> Response {
    bad_part(format!("row '{id}' does not belong to its part"))
}

fn section<T: DeserializeOwned>(bundle: &Bundle, name: &str) -> Result<Vec<(String, T)>, Response> {
    let mut rows = Vec::new();
    for document in bundle.sections.get(name).into_iter().flatten() {
        let id = document["id"].as_str().ok_or_else(|| bad_part("record missing id"))?;
        let row = T::deserialize(&document["payload"])
            .map_err(|_| bad_part(format!("row '{id}' cannot be read")))?;
        rows.push((id.to_string(), row));
    }
    Ok(rows)
}

/// Creates the rows that are missing and changes none. A record that this node
/// removed, or holds another version of, stays as it is. The text of a removed
/// signer is not stored: no later step would delete it from a row that is
/// cleared already.
async fn import_key<H: AppHost>(
    host: &H,
    key: &str,
    part: &KeyPart,
    output: &mut ImportEvidenceOutput,
) -> Result<(), Response> {
    let main_id = key_row_id(key, Kind::Record);
    let main = part.keys.iter().find(|(id, _)| *id == main_id);
    let stored = store::read::<H, KeyRow>(host, KEYS, &main_id).await?;
    if let (Some(stored), Some((_, main))) = (&stored, main)
        && (stored.removed_at_secs.is_some() || stored.record_id != main.record_id)
    {
        output.skipped += part.len();
        return Ok(());
    }
    let mut created = 0;
    for (id, row) in &part.texts {
        if by_removed_signer(host, &row.envelope).await? {
            output.skipped += 1;
            continue;
        }
        created += u64::from(store::create(host, TEXTS, id, row).await?);
    }
    for (id, row) in &part.replaced {
        created += u64::from(store::create(host, REPLACED, id, row).await?);
    }
    if let Some(list) = &part.list {
        created += u64::from(store::create(host, list.collection, &list.id, &list.row).await?);
    }
    // The main key row last: until it is there, a later run does the rest.
    let others = part.keys.iter().filter(|(id, _)| *id != main_id);
    for (id, row) in others.chain(main) {
        created += u64::from(store::create(host, KEYS, id, row).await?);
    }
    output.imported += created;
    Ok(())
}

async fn by_removed_signer<H: AppHost>(host: &H, envelope: &str) -> Result<bool, Response> {
    if envelope.is_empty() {
        return Ok(false);
    }
    let envelope = Envelope::from_json(envelope).map_err(|e| bad_part(e.to_string()))?;
    is_removed_signer(host, &envelope.issuer).await
}

/// The list rows of a removed signer can come with this part not yet cleared.
/// The drive clears them.
async fn clear_again<H: AppHost>(host: &H, signers: &BTreeSet<String>) -> Result<(), Response> {
    for did in signers {
        if let Some(removed_at_secs) = removed_at(host, did).await? {
            let marker = rows::RemovedSigner { removed_at_secs, pending: 1 };
            put_json(host, REMOVED_SIGNERS, did, &marker)
                .await
                .map_err(Response::internal_error)?;
        }
    }
    Ok(())
}
