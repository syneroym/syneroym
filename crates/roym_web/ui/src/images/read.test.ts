import { describe, expect, it } from "vitest";
import { bytesToBase64url, hexOf } from "./codec";
import { MAX_THUMB_BYTES, READ_PART_BYTES, readImage, type ImagePartAnswer } from "./read";

const OTHER_HASH = "b".repeat(64);

async function sha256(bytes: Uint8Array): Promise<string> {
  return hexOf(await crypto.subtle.digest("SHA-256", bytes as unknown as BufferSource));
}

/// The parts of `bytes`, ready to answer from a fake node.
async function parts(
  bytes: Uint8Array,
  mutate: (answer: ImagePartAnswer, index: number) => ImagePartAnswer = (a) => a,
): Promise<ImagePartAnswer[]> {
  const hash = await sha256(bytes);
  const out: ImagePartAnswer[] = [];
  for (let offset = 0; offset < bytes.length; offset += READ_PART_BYTES) {
    const part = bytes.subarray(offset, offset + READ_PART_BYTES);
    const done = offset + part.length >= bytes.length;
    out.push(
      mutate(
        {
          hash,
          media_type: "image/png",
          bytes: bytes.length,
          offset,
          data: bytesToBase64url(part),
          done,
        },
        out.length,
      ),
    );
  }
  return out;
}

function fetcher(answers: ImagePartAnswer[], onCall?: () => void) {
  return async (offset: number): Promise<ImagePartAnswer> => {
    onCall?.();
    const found = answers.find((a) => a.offset === offset);
    if (!found) throw new Error("no such part");
    return found;
  };
}

async function imageOf(size: number): Promise<{ bytes: Uint8Array; hash: string }> {
  const bytes = new Uint8Array(size);
  for (let i = 0; i < size; i += 1) bytes[i] = (i * 7) & 0xff;
  return { bytes, hash: await sha256(bytes) };
}

describe("readImage", () => {
  it("shows an image whose hash matches", async () => {
    const { bytes, hash } = await imageOf(300);
    const url = await readImage(fetcher(await parts(bytes)), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url?.startsWith("data:image/png;base64,")).toBe(true);
  });

  it("shows nothing when one byte changed", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    answers[0].data = bytesToBase64url(new Uint8Array([1, 2, 3]));
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("joins parts until done", async () => {
    const { bytes, hash } = await imageOf(READ_PART_BYTES + 100);
    let calls = 0;
    const url = await readImage(fetcher(await parts(bytes), () => (calls += 1)), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).not.toBeNull();
    expect(calls).toBe(2);
  });

  it("stops past the expected bytes", async () => {
    const { bytes, hash } = await imageOf(300);
    const url = await readImage(fetcher(await parts(bytes)), {
      hash,
      expectedBytes: 200,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("stops when an answer names another hash", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    answers[0].hash = OTHER_HASH;
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("stops on an empty part that is not done", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    answers[0].data = "";
    answers[0].done = false;
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("stops after the call limit", async () => {
    const { bytes, hash } = await imageOf(300);
    let calls = 0;
    const endless = async (offset: number): Promise<ImagePartAnswer> => {
      calls += 1;
      return {
        hash,
        media_type: "image/png",
        bytes: bytes.length,
        offset,
        data: bytesToBase64url(new Uint8Array([1])),
        done: false,
      };
    };
    const url = await readImage(endless, {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
    expect(calls).toBe(2);
  });

  it("stops when an answer offset is wrong", async () => {
    const { bytes, hash } = await imageOf(READ_PART_BYTES + 100);
    const answers = await parts(bytes);
    answers[1].offset = 5;
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("stops when a part is over 256 KiB", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    answers[0].data = bytesToBase64url(new Uint8Array(READ_PART_BYTES + 1));
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("stops when the answer claims more bytes than the record", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    answers[0].bytes = bytes.length + 1;
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url).toBeNull();
  });

  it("needs one call for a thumbnail", async () => {
    const { bytes, hash } = await imageOf(1_000);
    let calls = 0;
    const url = await readImage(fetcher(await parts(bytes), () => (calls += 1)), {
      hash,
      expectedBytes: MAX_THUMB_BYTES,
      mediaType: "image/jpeg",
      exactBytes: false,
    });
    expect(url?.startsWith("data:image/jpeg;base64,")).toBe(true);
    expect(calls).toBe(1);
  });

  it("never takes the type from the answer", async () => {
    const { bytes, hash } = await imageOf(300);
    const answers = await parts(bytes);
    for (const answer of answers) answer.media_type = "text/html";
    const url = await readImage(fetcher(answers), {
      hash,
      expectedBytes: bytes.length,
      mediaType: "image/png",
      exactBytes: true,
    });
    expect(url?.startsWith("data:image/png;base64,")).toBe(true);
  });
});
