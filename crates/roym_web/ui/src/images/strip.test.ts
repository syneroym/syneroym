import { describe, expect, it } from "vitest";
import { stripRefusedSegments } from "./strip";

function segment(marker: number, data: number[]): number[] {
  return [0xff, marker, (data.length + 2) >> 8, (data.length + 2) & 0xff, ...data];
}

const ascii = (text: string) => Array.from(text, (c) => c.charCodeAt(0));

function jpeg(parts: number[][]): Uint8Array {
  return Uint8Array.from([0xff, 0xd8, ...parts.flat(), 0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0, 0x11, 0x22, 0xff, 0xd9]);
}

function markers(bytes: Uint8Array): number[] {
  const out: number[] = [];
  let pos = 2;
  while (pos < bytes.length && bytes[pos] === 0xff) {
    const marker = bytes[pos + 1];
    out.push(marker);
    if (marker === 0xda) break;
    pos += 2 + ((bytes[pos + 2] << 8) | bytes[pos + 3]);
  }
  return out;
}

const JFIF = segment(0xe0, [...ascii("JFIF\0"), 1, 1, 0, 0, 1, 0, 1, 0, 0]);
const ICC = segment(0xe2, [...ascii("ICC_PROFILE\0"), 1, 1, 0, 0]);

describe("stripRefusedSegments", () => {
  it("drops a refused APP1 and APP13, and keeps JFIF and the ICC profile", () => {
    const input = jpeg([
      JFIF,
      segment(0xe1, [...ascii("Exif\0\0"), 1, 2]),
      segment(0xed, [...ascii("Photoshop 3.0\0"), 1]),
      ICC,
    ]);
    const out = stripRefusedSegments(input);
    expect(markers(out)).toEqual([0xe0, 0xe2, 0xda]);
  });

  it("drops a comment", () => {
    const out = stripRefusedSegments(jpeg([JFIF, segment(0xfe, ascii("taken at home"))]));
    expect(markers(out)).toEqual([0xe0, 0xda]);
  });

  it("keeps the 12-byte Adobe block and drops a longer one", () => {
    const adobe = segment(0xee, [...ascii("Adobe"), 0, 0, 0, 0, 0, 0, 0]);
    const long = segment(0xee, [...ascii("Adobe"), 0, 0, 0, 0, 0, 0, 0, 0]);
    expect(markers(stripRefusedSegments(jpeg([adobe])))).toEqual([0xee, 0xda]);
    expect(markers(stripRefusedSegments(jpeg([long])))).toEqual([0xda]);
  });

  it("drops a JFIF with a thumbnail and a JFXX block", () => {
    const withThumb = segment(0xe0, [...ascii("JFIF\0"), 1, 1, 0, 0, 1, 0, 1, 1, 1]);
    const jfxx = segment(0xe0, [...ascii("JFXX\0"), 0x10]);
    expect(markers(stripRefusedSegments(jpeg([withThumb])))).toEqual([0xda]);
    expect(markers(stripRefusedSegments(jpeg([jfxx])))).toEqual([0xda]);
  });

  it("copies the scan and its bytes unchanged", () => {
    const input = jpeg([JFIF]);
    const out = stripRefusedSegments(input);
    const scan = Array.from(input.subarray(input.length - 8));
    expect(Array.from(out.subarray(out.length - 8))).toEqual(scan);
  });

  it("copies a 1,500,000-byte scan, which is a normal photo", () => {
    // A call may pass only a limited number of arguments, so a large scan
    // cannot travel through a spread.
    const scan = new Uint8Array(1_500_000);
    for (let i = 0; i < scan.length; i += 1) scan[i] = i & 0xff;
    const app1 = segment(0xe1, [...ascii("Exif\0\0"), 1, 2]);
    const head = Uint8Array.from([
      0xff, 0xd8, ...app1, ...JFIF, 0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0,
    ]);
    const input = new Uint8Array(head.length + scan.length + 2);
    input.set(head, 0);
    input.set(scan, head.length);
    input.set([0xff, 0xd9], head.length + scan.length);

    const out = stripRefusedSegments(input);
    const expected = new Uint8Array(input.length - app1.length);
    expected.set(input.subarray(0, 2), 0);
    expected.set(input.subarray(2 + app1.length), 2);
    expect(out.length).toBe(expected.length);
    let same = true;
    for (let i = 0; same && i < out.length; i += 1) same = out[i] === expected[i];
    expect(same).toBe(true);
  });

  it("returns a structure it cannot read unchanged", () => {
    const broken = Uint8Array.from([0xff, 0xd8, 0xff, 0xe1, 0, 0x40, 1, 2]);
    expect(Array.from(stripRefusedSegments(broken))).toEqual(Array.from(broken));
    const notJpeg = Uint8Array.from([1, 2, 3, 4]);
    expect(Array.from(stripRefusedSegments(notJpeg))).toEqual([1, 2, 3, 4]);
  });
});
