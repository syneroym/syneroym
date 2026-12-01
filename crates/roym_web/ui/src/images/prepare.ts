/// The browser part of an image upload.
///
/// Drawing a picture onto a canvas and encoding it again drops every piece of
/// metadata a phone wrote, such as a GPS position. The node checks the type,
/// the size and the header, so this file and the node's header walk together
/// carry the "no metadata" promise.

import { dataUrl } from "./codec";
import { stripRefusedSegments } from "./strip";

/// The most bytes one picture may be.
export const MAX_IMAGE_BYTES = 2_000_000;
/// The most bytes one thumbnail may be.
export const MAX_THUMB_BYTES = 32_768;
/// The longest side a stored picture may have.
export const MAX_IMAGE_SIDE = 2_048;
/// The longest side a thumbnail has.
export const MAX_THUMB_SIDE = 320;

const QUALITIES = [0.85, 0.7, 0.5];

export type PrepareErrorReason = "unreadable" | "too-large";

const UNREADABLE: PrepareErrorReason = "unreadable";
const TOO_LARGE: PrepareErrorReason = "too-large";

export class ImagePrepareError extends Error {
  constructor(readonly reason: PrepareErrorReason) {
    super(reason);
    this.name = "ImagePrepareError";
  }
}

export interface PreparedImage {
  /// The picture, as JPEG bytes.
  image: Uint8Array;
  /// Its thumbnail, as JPEG bytes.
  thumbnail: Uint8Array;
  /// The preview the form shows, before the node has stored anything.
  preview: string;
}

async function draw(
  bitmap: ImageBitmap,
  maxSide: number,
): Promise<HTMLCanvasElement> {
  const scale = Math.min(1, maxSide / Math.max(bitmap.width, bitmap.height));
  const width = Math.max(1, Math.round(bitmap.width * scale));
  const height = Math.max(1, Math.round(bitmap.height * scale));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) throw new ImagePrepareError(UNREADABLE);
  // A transparent PNG gets a white background, because the output is JPEG.
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, width, height);
  context.drawImage(bitmap, 0, 0, width, height);
  return canvas;
}

function toBlob(canvas: HTMLCanvasElement, quality: number): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new ImagePrepareError(UNREADABLE))),
      "image/jpeg",
      quality,
    );
  });
}

async function encodeUnder(
  canvas: HTMLCanvasElement,
  limit: number,
): Promise<Uint8Array> {
  for (const quality of QUALITIES) {
    const blob = await toBlob(canvas, quality);
    if (blob.size <= limit) return new Uint8Array(await blob.arrayBuffer());
  }
  throw new ImagePrepareError(TOO_LARGE);
}

/// Re-encodes a picked file and makes its thumbnail.
export async function prepareImage(file: Blob): Promise<PreparedImage> {
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    throw new ImagePrepareError(UNREADABLE);
  }
  try {
    // A browser engine writes segments of its own: the node's allowed list
    // does not change for one engine, so the refusals are dropped here.
    const image = stripRefusedSegments(
      await encodeUnder(await draw(bitmap, MAX_IMAGE_SIDE), MAX_IMAGE_BYTES),
    );
    const thumbnail = stripRefusedSegments(
      await encodeUnder(await draw(bitmap, MAX_THUMB_SIDE), MAX_THUMB_BYTES),
    );
    return { image, thumbnail, preview: dataUrl("image/jpeg", thumbnail) };
  } finally {
    bitmap.close();
  }
}
