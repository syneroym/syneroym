/// The text form of a record link:
/// `roym:<owner-did>/<record-type>/<record-id>`.
///
/// The text names no host and no address, so it stays valid when the owner
/// moves to another node. A client that resolves the link checks the answer's
/// signature, its issuer and its id.

export const MAX_LINK_LEN = 256;
export const STOREFRONT_ID = "main";
export const LINK_TYPE_INTENT = "intent";
export const LINK_TYPE_STOREFRONT = "storefront";

const MAX_DID_KEY_LEN = 120;
const MAX_RECORD_TYPE_LEN = 32;
const MAX_RECORD_ID_LEN = 80;
const DID_PREFIX = "did:key:";
const SCHEME = "roym:";

export type LinkErrorWord =
  | "too-long"
  | "scheme"
  | "parts"
  | "did"
  | "record-type"
  | "record-id";

/// One record link, parsed into its three parts.
export interface RecordLink {
  owner_did: string;
  record_type: string;
  /// The stable id: an `intent_id`, or `main` for a storefront. It is not the
  /// id of one signed version.
  id: string;
}

export interface LinkRefusal {
  error: LinkErrorWord;
}

const encoder = new TextEncoder();

function isAsciiLowerDigitOrDash(ch: string): boolean {
  return (ch >= "a" && ch <= "z") || (ch >= "0" && ch <= "9") || ch === "-";
}

function isRecordIdChar(ch: string): boolean {
  return isAsciiLowerDigitOrDash(ch) || ch === "_";
}

function checkDid(part: string): boolean {
  if (!part.startsWith(DID_PREFIX)) return false;
  const key = part.slice(DID_PREFIX.length);
  return key.length > 0 && key.length <= MAX_DID_KEY_LEN && /^[A-Za-z0-9]+$/.test(key);
}

function checkRecordType(part: string): boolean {
  return (
    part.length > 0 &&
    part.length <= MAX_RECORD_TYPE_LEN &&
    [...part].every(isAsciiLowerDigitOrDash)
  );
}

/// Whether `id` is a record id of the link grammar: 1 to 80 characters of
/// `a-z`, `0-9`, `-` and `_`.
export function isRecordId(id: string): boolean {
  return id.length > 0 && id.length <= MAX_RECORD_ID_LEN && [...id].every(isRecordIdChar);
}

/// Parses the grammar above. The errors are checked in a fixed order, so the
/// Rust parser and this one answer the same word for one text. Lengths are
/// counted in UTF-8 bytes, as the record itself is.
export function parseLink(text: string): RecordLink | LinkRefusal {
  if (encoder.encode(text).length > MAX_LINK_LEN) return { error: "too-long" };
  if (!text.startsWith(SCHEME)) return { error: "scheme" };
  const parts = text.slice(SCHEME.length).split("/");
  if (parts.length < 3) return { error: "parts" };
  // A fourth part means the DID itself holds a `/`, which no DID may.
  const id = parts[parts.length - 1];
  const recordType = parts[parts.length - 2];
  const ownerDid = parts.slice(0, -2).join("/");
  if (!checkDid(ownerDid)) return { error: "did" };
  if (!checkRecordType(recordType)) return { error: "record-type" };
  if (!isRecordId(id)) return { error: "record-id" };
  return { owner_did: ownerDid, record_type: recordType, id };
}

export function formatLink(link: RecordLink): string {
  return `${SCHEME}${link.owner_did}/${link.record_type}/${link.id}`;
}

/// A link to one offering of `ownerDid`.
export function intentLink(ownerDid: string, intentId: string): RecordLink {
  return { owner_did: ownerDid, record_type: LINK_TYPE_INTENT, id: intentId };
}

/// A link to `ownerDid`'s one storefront.
export function storefrontLink(ownerDid: string): RecordLink {
  return { owner_did: ownerDid, record_type: LINK_TYPE_STOREFRONT, id: STOREFRONT_ID };
}
