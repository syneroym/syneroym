/// Reading another node's image in parts.
///
/// The bytes come from a node that a stranger chose, so nothing in an answer
/// is trusted: the loop is bounded by the size the owner signed, every part is
/// checked, and only a joined picture whose SHA-256 equals the signed hash
/// becomes an image. The type in the `data:` URL is the signed media type of
/// a full image, and `image/jpeg` for a thumbnail, never an answer's.

import { call } from "../rpc";
import { base64urlToBytes, dataUrl, hexOf } from "./codec";

/// One part of about 256 KiB, inside a 2-second limit.
export const READ_PART_BYTES = 262_144;
/// The largest thumbnail an owner may sign.
export const MAX_THUMB_BYTES = 32_768;

/// One answer of `shop.image` or `intent.image-get`.
export interface ImagePartAnswer {
  hash: string;
  media_type: string;
  bytes: number;
  offset: number;
  data: string;
  done: boolean;
}

/// Reads one part from `offset` bytes in.
export type FetchPart = (offset: number) => Promise<ImagePartAnswer>;

export interface ReadRequest {
  /// The SHA-256 the record signs, 64 lowercase hex characters.
  hash: string;
  /// The signed size of a full image, or `MAX_THUMB_BYTES` for a thumbnail.
  expectedBytes: number;
  /// The signed media type of a full image, or `image/jpeg` for a thumbnail.
  mediaType: string;
  /// A full image's size is signed exactly; a thumbnail's is only a bound.
  exactBytes: boolean;
}

/// Reads a whole picture and answers a `data:` URL when every check holds,
/// or `null` when anything is wrong.
export async function readImage(
  fetchPart: FetchPart,
  request: ReadRequest,
): Promise<string | null> {
  const limit = Math.ceil(request.expectedBytes / READ_PART_BYTES) + 1;
  const joined: Uint8Array[] = [];
  let total = 0;
  let offset = 0;
  for (let calls = 0; calls < limit; calls += 1) {
    let answer: ImagePartAnswer;
    try {
      answer = await fetchPart(offset);
    } catch {
      return null;
    }
    if (answer.hash !== request.hash) return null;
    if (answer.offset !== offset) return null;
    if (answer.bytes > request.expectedBytes) return null;
    if (request.exactBytes && answer.bytes !== request.expectedBytes) return null;
    let part: Uint8Array;
    try {
      part = base64urlToBytes(answer.data);
    } catch {
      return null;
    }
    if (part.length > READ_PART_BYTES) return null;
    if (part.length === 0 && !answer.done) return null;
    total += part.length;
    if (total > request.expectedBytes) return null;
    if (answer.done && total !== answer.bytes) return null;
    joined.push(part);
    offset = total;
    if (answer.done) {
      const hash = await sha256Hex(joined);
      if (hash !== request.hash) return null;
      return dataUrl(request.mediaType, join(joined));
    }
  }
  return null;
}

function join(parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

async function sha256Hex(parts: Uint8Array[]): Promise<string> {
  const bytes = join(parts);
  const digest = await crypto.subtle.digest("SHA-256", bytes as unknown as BufferSource);
  return hexOf(digest);
}

/// One part of the owner's own image, draft or not.
export function localPart(hash: string): FetchPart {
  return (offset) => call<ImagePartAnswer>("intent.image-get", { hash, offset });
}

/// One part of another person's image, through this node's shop call. The
/// node that `shopAddress` names is chosen by whoever signed the offering,
/// so a caller contacts it only when the person asks.
export function shopPart(shopAddress: string, hash: string): FetchPart {
  return (offset) =>
    call<ImagePartAnswer>("directory.shop-call", {
      shop_address: shopAddress,
      method: "shop.image",
      input: { hash, offset },
    });
}
