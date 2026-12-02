/// Drops the JPEG segments the node's header walk refuses.
///
/// A browser's own encoder can add segments the node does not allow: Safari
/// writes an `APP1` Exif block and an `APP13` Photoshop block even for a
/// canvas it just drew. The node's allowed list does not change for one
/// engine, so the Hub removes those segments before the upload. Everything
/// from the first `SOS` on is copied byte for byte.

const SOI = 0xd8;
const EOI = 0xd9;
const SOS = 0xda;
const APP0 = 0xe0;
const APP2 = 0xe2;
const APP14 = 0xee;

/// Whether a segment may stay: the same three identifiers the node checks.
function keepSegment(bytes: Uint8Array, marker: number, at: number, end: number): boolean {
  const data = bytes.subarray(at, end);
  if (marker === APP0) {
    if (!startsWith(data, "JFIF\0")) return false;
    return data.length > 13 && data[12] === 0 && data[13] === 0;
  }
  if (marker === APP2) return startsWith(data, "ICC_PROFILE\0");
  if (marker === APP14) return data.length === 12 && startsWith(data, "Adobe");
  // Every other APPn, and every COM, can hold text or a second picture.
  return false;
}

function startsWith(bytes: Uint8Array, text: string): boolean {
  if (bytes.length < text.length) return false;
  for (let i = 0; i < text.length; i += 1) {
    if (bytes[i] !== text.charCodeAt(i)) return false;
  }
  return true;
}

function isAppOrComment(marker: number): boolean {
  return (marker >= 0xe0 && marker <= 0xef) || marker === 0xfe;
}

/// The same picture without the segments the node refuses. A structure the
/// walk cannot read is returned unchanged, so the node refuses it as before.
export function stripRefusedSegments(bytes: Uint8Array): Uint8Array {
  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== SOI) return bytes;
  // The kept ranges, never the bytes themselves: a scan is often hundreds of
  // kilobytes, and spreading it into a call would pass one argument per byte.
  const kept: Array<[number, number]> = [[0, 2]];
  let pos = 2;
  while (pos < bytes.length) {
    if (bytes[pos] !== 0xff) return bytes;
    const markerAt = pos;
    while (pos < bytes.length && bytes[pos] === 0xff) pos += 1;
    if (pos >= bytes.length) return bytes;
    const marker = bytes[pos];
    pos += 1;
    if (marker === SOS) {
      kept.push([markerAt, bytes.length]);
      return join(bytes, kept);
    }
    if (marker === EOI) return join(bytes, kept);
    if (pos + 2 > bytes.length) return bytes;
    const len = (bytes[pos] << 8) | bytes[pos + 1];
    if (len < 2 || pos + len > bytes.length) return bytes;
    const end = pos + len;
    const dataAt = pos + 2;
    if (!isAppOrComment(marker) || keepSegment(bytes, marker, dataAt, end)) {
      kept.push([markerAt, end]);
    }
    pos = end;
  }
  return join(bytes, kept);
}

/// One array of the kept ranges, copied in order.
function join(bytes: Uint8Array, kept: Array<[number, number]>): Uint8Array {
  const total = kept.reduce((sum, [start, end]) => sum + end - start, 0);
  const out = new Uint8Array(total);
  let at = 0;
  for (const [start, end] of kept) {
    out.set(bytes.subarray(start, end), at);
    at += end - start;
  }
  return out;
}
