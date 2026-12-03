/// Resolving a record link at its owner's node.
///
/// The client calls its own `directory.shop-call` with `shop.resolve`, then
/// checks the answer: the signature, the issuer and the id. A wrong address
/// can only make this fail.

import { call, RpcError, refusalCode } from "../rpc";
import { formatLink, storefrontLink, type RecordLink } from "./link";

export type ResolveFailure = "not-found" | "unreachable" | "mismatch";

export interface RecordVerdict<P> {
  verified: boolean;
  issuer?: string;
  payload?: P;
  [key: string]: unknown;
}

interface IntentPayloadView {
  intent_id?: string;
  status?: string;
  [key: string]: unknown;
}

interface StorefrontPayloadView {
  name?: string;
  [key: string]: unknown;
}

export interface ResolvedIntent {
  envelope: string;
  verdict: RecordVerdict<IntentPayloadView>;
}

export interface ResolvedStorefront {
  envelope: string;
  verdict: RecordVerdict<StorefrontPayloadView>;
}

type Failure = { failed: ResolveFailure };

/// One `shop.resolve` call, through the buyer's own node. A remote
/// `record-not-found` is that answer; every other failure means the shop
/// could not be reached.
async function fetchEnvelope(
  shopAddress: string,
  link: RecordLink,
): Promise<string | Failure> {
  if (!shopAddress.trim()) return { failed: "unreachable" };
  let answer: { envelope?: unknown };
  try {
    answer = await call<{ envelope?: unknown }>("directory.shop-call", {
      shop_address: shopAddress,
      method: "shop.resolve",
      input: { link: formatLink(link) },
    });
  } catch (err) {
    if (err instanceof RpcError && refusalCode(err) === "record-not-found") {
      return { failed: "not-found" };
    }
    return { failed: "unreachable" };
  }
  if (typeof answer?.envelope !== "string") return { failed: "not-found" };
  return answer.envelope;
}

/// Resolves a link to an offering and checks that it is the record the link
/// names: verified, from the link's owner, with the link's id, and active. A
/// link to the owner's own offering carries no hint, so `ownShopAddress` is
/// used then.
export async function resolveIntentLink(
  link: RecordLink,
  hint: string | undefined,
  ownShopAddress: string,
): Promise<ResolvedIntent | Failure> {
  const address = (hint ?? "").trim() || ownShopAddress;
  const envelope = await fetchEnvelope(address, link);
  if (typeof envelope !== "string") return envelope;

  let verdict: RecordVerdict<IntentPayloadView>;
  try {
    verdict = await call<RecordVerdict<IntentPayloadView>>("intent.verify", { envelope });
  } catch {
    return { failed: "mismatch" };
  }
  if (!verdict.verified) return { failed: "mismatch" };
  if (verdict.issuer !== link.owner_did) return { failed: "mismatch" };
  if (verdict.payload?.intent_id !== link.id) return { failed: "mismatch" };
  if (verdict.payload?.status !== "active") return { failed: "mismatch" };
  return { envelope, verdict };
}

/// Resolves a person's one storefront. The record id in a storefront link is
/// always `main`, which is not a signed payload field, so this checks the
/// signature and the issuer alone.
export async function resolveStorefront(
  ownerDid: string,
  shopAddress: string,
): Promise<ResolvedStorefront | Failure> {
  const envelope = await fetchEnvelope(shopAddress, storefrontLink(ownerDid));
  if (typeof envelope !== "string") return envelope;

  let verdict: RecordVerdict<StorefrontPayloadView>;
  try {
    verdict = await call<RecordVerdict<StorefrontPayloadView>>("storefront.verify", {
      envelope,
    });
  } catch {
    return { failed: "mismatch" };
  }
  if (!verdict.verified) return { failed: "mismatch" };
  if (verdict.issuer !== ownerDid) return { failed: "mismatch" };
  return { envelope, verdict };
}
