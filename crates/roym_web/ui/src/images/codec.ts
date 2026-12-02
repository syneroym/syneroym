/// Unpadded base64url, as a part travels on the wire, the standard base64 of
/// a `data:` URL, and the hex of a digest. Pure: no DOM, no crypto state.

const BASE64URL = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const NOT_BASE64URL = "not-base64url";

const DECODE = new Map<string, number>();
for (let i = 0; i < BASE64URL.length; i += 1) DECODE.set(BASE64URL[i], i);

function encode(bytes: Uint8Array, alphabet: string): string {
  let out = "";
  let buffer = 0;
  let bits = 0;
  for (const byte of bytes) {
    buffer = (buffer << 8) | byte;
    bits += 8;
    while (bits >= 6) {
      bits -= 6;
      out += alphabet[(buffer >> bits) & 0x3f];
    }
  }
  if (bits > 0) out += alphabet[(buffer << (6 - bits)) & 0x3f];
  return out;
}

/// The bytes an unpadded base64url string carries.
export function base64urlToBytes(value: string): Uint8Array {
  const text = value.replace(/=+$/, "");
  const out = new Uint8Array(Math.floor((text.length * 6) / 8));
  let buffer = 0;
  let bits = 0;
  let at = 0;
  for (const ch of text) {
    const digit = DECODE.get(ch);
    if (digit === undefined) throw new Error(NOT_BASE64URL);
    buffer = (buffer << 6) | digit;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      out[at] = (buffer >> bits) & 0xff;
      at += 1;
    }
  }
  return out;
}

/// The unpadded base64url spelling of some bytes.
export function bytesToBase64url(bytes: Uint8Array): string {
  return encode(bytes, BASE64URL);
}

/// The standard base64 spelling a `data:` URL needs, padded.
export function bytesToBase64(bytes: Uint8Array): string {
  const out = encode(bytes, BASE64);
  return out + "=".repeat((4 - (out.length % 4)) % 4);
}

/// The lowercase hex of a digest.
export function hexOf(buffer: ArrayBuffer): string {
  return Array.from(new Uint8Array(buffer), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/// A `data:` URL for a picture whose type the caller knows. The type never
/// comes from another node's answer.
export function dataUrl(mediaType: string, bytes: Uint8Array): string {
  return `data:${mediaType};base64,${bytesToBase64(bytes)}`;
}
