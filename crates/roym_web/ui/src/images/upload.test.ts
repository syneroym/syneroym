import { describe, expect, it } from "vitest";
import { RpcError } from "../rpc";
import { IMAGE_PART_BYTES, splitParts, uploadAll, uploadImage, type ImageCall } from "./upload";

interface Recorded {
  method: string;
  params: Record<string, unknown>;
}

/// A fake node that answers every part and every put, and records the order.
function fakeNode(options: { failFirstPut?: boolean } = {}) {
  const recorded: Recorded[] = [];
  let putCount = 0;
  let inflight = 0;
  let maxInflight = 0;
  const call: ImageCall = async <T>(method: string, params: Record<string, unknown>) => {
    recorded.push({ method, params });
    inflight += 1;
    maxInflight = Math.max(maxInflight, inflight);
    await Promise.resolve();
    inflight -= 1;
    if (method === "intent.image-part") {
      const data = String(params.data);
      return { part_hash: `${data.length.toString(16)}`.padEnd(64, "0"), bytes: 1 } as T;
    }
    putCount += 1;
    if (options.failFirstPut && putCount === 1) {
      throw new RpcError(-32602, "gone", "Other", { code: "image-part-unknown" });
    }
    return {
      hash: "a".repeat(64),
      media_type: "image/jpeg",
      width: 2,
      height: 2,
      bytes: 3,
      thumb_hash: "b".repeat(64),
    } as T;
  };
  return { call, recorded, maxInflight: () => maxInflight };
}

function bytes(size: number): Uint8Array {
  return new Uint8Array(size);
}

describe("splitParts", () => {
  it("splits into parts of 512 KiB", () => {
    const parts = splitParts(bytes(IMAGE_PART_BYTES + 1));
    expect(parts).toHaveLength(2);
    expect(parts[0]).toHaveLength(IMAGE_PART_BYTES);
    expect(parts[1]).toHaveLength(1);
  });
});

describe("uploadImage", () => {
  it("sends each part then put", async () => {
    const node = fakeNode();
    const reference = await uploadImage(node.call, bytes(10), bytes(3));
    expect(reference.hash).toBe("a".repeat(64));
    const methods = node.recorded.map((r) => r.method);
    expect(methods).toEqual(["intent.image-part", "intent.image-part", "intent.image-put"]);
  });

  it("retries once when a part is unknown", async () => {
    const node = fakeNode({ failFirstPut: true });
    const reference = await uploadImage(node.call, bytes(10), bytes(3));
    expect(reference.thumb_hash).toBe("b".repeat(64));
    const puts = node.recorded.filter((r) => r.method === "intent.image-put");
    expect(puts).toHaveLength(2);
    const parts = node.recorded.filter((r) => r.method === "intent.image-part");
    // The picture, the thumbnail, then both again.
    expect(parts).toHaveLength(4);
  });

  it("gives up after a second unknown part", async () => {
    let puts = 0;
    const call: ImageCall = async <T>(method: string) => {
      if (method === "intent.image-part") return { part_hash: "c".repeat(64) } as T;
      puts += 1;
      throw new RpcError(-32602, "gone", "Other", { code: "image-part-unknown" });
    };
    await expect(uploadImage(call, bytes(10), bytes(3))).rejects.toBeInstanceOf(RpcError);
    expect(puts).toBe(2);
  });
});

describe("uploadAll", () => {
  it("uploads images one after the other", async () => {
    const node = fakeNode();
    const references = await uploadAll(node.call, [
      { image: bytes(10), thumbnail: bytes(3) },
      { image: bytes(11), thumbnail: bytes(4) },
    ]);
    expect(references).toHaveLength(2);
    expect(node.maxInflight()).toBe(1);
  });
});
