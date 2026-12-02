/// Uploading one picture in parts.
///
/// A part is at most 512 KiB, because the Hub's route to its own node caps a
/// request at 1 MiB. Images are uploaded one after the other, never in
/// parallel: two uploads of the same photo would then share a part row, and
/// the first join would delete it under the second.

import { bytesToBase64url } from "./codec";

/// The most bytes one upload part carries.
export const IMAGE_PART_BYTES = 524_288;

/// The most parts one image needs.
export const MAX_IMAGE_PARTS = 4;

/// A call to the owner's own node.
export type ImageCall = <T>(method: string, params: Record<string, unknown>) => Promise<T>;

/// The reference the owner puts in the offering.
export interface ImageReference {
  hash: string;
  media_type: string;
  width: number;
  height: number;
  bytes: number;
  thumb_hash: string;
}

interface PartAnswer {
  part_hash: string;
  bytes: number;
}

/// Splits a picture into parts of at most `partBytes` bytes.
export function splitParts(bytes: Uint8Array, partBytes = IMAGE_PART_BYTES): Uint8Array[] {
  const parts: Uint8Array[] = [];
  for (let at = 0; at < bytes.length; at += partBytes) {
    parts.push(bytes.subarray(at, at + partBytes));
  }
  return parts;
}

function isUnknownPart(err: unknown): boolean {
  const data = (err as { data?: { code?: unknown } } | null)?.data;
  return data?.code === "image-part-unknown";
}

async function sendParts(call: ImageCall, parts: Uint8Array[]): Promise<string[]> {
  const hashes: string[] = [];
  for (const part of parts) {
    const answer = await call<PartAnswer>("intent.image-part", {
      data: bytesToBase64url(part),
    });
    hashes.push(answer.part_hash);
  }
  return hashes;
}

/// Uploads one image and its thumbnail. On `image-part-unknown` it uploads
/// every part once more and joins again: the node may have joined and
/// deleted the parts after a stopped call, and the image row it wrote keeps
/// its owners.
export async function uploadImage(
  call: ImageCall,
  image: Uint8Array,
  thumbnail: Uint8Array,
): Promise<ImageReference> {
  const parts = splitParts(image);
  const thumbPart = await call<PartAnswer>("intent.image-part", {
    data: bytesToBase64url(thumbnail),
  });
  let hashes = await sendParts(call, parts);
  try {
    return await call<ImageReference>("intent.image-put", {
      parts: hashes,
      thumb_part: thumbPart.part_hash,
    });
  } catch (err) {
    if (!isUnknownPart(err)) throw err;
    hashes = await sendParts(call, parts);
    return call<ImageReference>("intent.image-put", {
      parts: hashes,
      thumb_part: (await call<PartAnswer>("intent.image-part", {
        data: bytesToBase64url(thumbnail),
      })).part_hash,
    });
  }
}

/// Uploads several pictures, one after the other.
export async function uploadAll(
  call: ImageCall,
  images: Array<{ image: Uint8Array; thumbnail: Uint8Array }>,
): Promise<ImageReference[]> {
  const out: ImageReference[] = [];
  for (const { image, thumbnail } of images) {
    out.push(await uploadImage(call, image, thumbnail));
  }
  return out;
}
