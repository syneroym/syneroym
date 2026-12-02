import * as zlib from 'node:zlib';

// A picture the shop story uploads. It is made here, not committed as a
// binary: a smooth colour field with fine grain gives a JPEG of a few hundred
// kilobytes, the size of a phone photo. The picture is bigger than a small
// PNG on purpose, so the browser's own JPEG is a real photo size and the
// Hub's copy of a large scan before the upload (`images/strip.ts`) is
// exercised. It also carries an `eXIf` chunk,
// so the story can check that the stored bytes hold no such marker.

const WIDTH = 1600;
const HEIGHT = 1200;

const crcTable = new Int32Array(256);
for (let n = 0; n < 256; n += 1) {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  crcTable[n] = c;
}

function crc32(bytes: Buffer): number {
  let c = -1;
  for (const byte of bytes) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ -1) >>> 0;
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** The PNG bytes of a grainy 1,600 × 1,200 picture with an `eXIf` chunk. */
export function noisyPhotoPng(): Buffer {
  const raw = Buffer.alloc(HEIGHT * (1 + WIDTH * 3));
  let at = 0;
  let seed = 7;
  for (let y = 0; y < HEIGHT; y += 1) {
    raw[at] = 0;
    at += 1;
    for (let x = 0; x < WIDTH; x += 1) {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      const grain = (seed / 0xffffffff - 0.5) * 24;
      const base =
        Math.sin((x / WIDTH) * 60) * 60 + Math.cos((y / HEIGHT) * 78) * 60 + 128 + grain;
      const shade = Math.max(0, Math.min(255, base));
      raw[at] = shade;
      raw[at + 1] = Math.max(0, Math.min(255, shade * 0.9));
      raw[at + 2] = Math.max(0, Math.min(255, shade * 0.7));
      at += 3;
    }
  }

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(WIDTH, 0);
  ihdr.writeUInt32BE(HEIGHT, 4);
  ihdr[8] = 8; // bits per channel
  ihdr[9] = 2; // RGB
  // A TIFF header and a GPS tag, so the metadata the browser must drop is a
  // real block and not only a name.
  const exif = Buffer.concat([
    Buffer.from('MM\0*', 'latin1'),
    Buffer.alloc(4),
    Buffer.from('Exif\0\0GPS 52.5N 13.4E', 'latin1'),
  ]);

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('eXIf', exif),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}
