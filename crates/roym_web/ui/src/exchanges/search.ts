import { errText } from "../dom";
import { HubError } from "../hub-error";
import { t } from "../i18n/i18n";
import { call, RpcError } from "../rpc";
import type { MembershipLabel } from "./membership";

export interface ListingTranslation {
  lang: string;
  title: string;
  summary?: string | null;
}

/// One merged search hit, as `exchange.find` returns it. Every field the
/// exchange could not vouch for is still present -- an absent field is
/// what a UI turns into a positive default, so the node fills all of them.
export interface MergedHit {
  intent_id: string;
  record_id: string;
  issuer: string;
  title: string;
  summary: string;
  lang: string;
  translations: ListingTranslation[];
  categories: string[];
  conversation_address: string;
  status: string;
  verified: boolean;
  revocation_status: string;
  age_secs: number;
  /// One entry per exchange that served this listing. `membership` is this
  /// node's label from the pairs that exchange carried; `null` only for a
  /// source whose reply carried none.
  sources: Array<{
    source: string;
    record_id: string;
    received_at_secs: number;
    membership?: MembershipLabel | null;
    /// The exchange that passed the search on. Set when `source` is one of
    /// its friend exchanges.
    via?: string | null;
  }>;
  versions_differ: boolean;
  /// Whether "Agree as listed" can succeed for this offering without a
  /// slot. An older node omits it, so a missing value reads as false.
  can_agree_as_listed?: boolean;
  /// The shop address the signed offering carries. A stranger chooses it,
  /// so the Hub contacts that node only when the person asks.
  shop_address?: string;
  /// The first image's thumbnail hash, verified with the offering.
  thumb_hash?: string;
  /// The signed price, read from the verified payload.
  price?: {
    currency: string;
    model: string;
    amount_minor?: number;
  };
  /// The product's unit code, read from the verified payload.
  unit?: string;
  /// Whether the hit is an offering or a want.
  kind?: "offer" | "want";
  /// The area match from the query, when the node computed one.
  area_match?: { kind: string } | null;
  /// Metres from the query area's centre to the nearest stated area.
  distance_m?: number;
  /// The signed want view, present on a want hit.
  want?: {
    description: { lang: string; text: string };
    area: unknown;
    window: { earliest_secs: number; latest_secs: number };
    closes_at_secs: number;
    gives: unknown[];
    budget?: { currency: string; max_minor: number };
  } | null;
}

export interface RefusedHit {
  intent_id: string;
  reason: string;
  sources: string[];
}

/// Why one source contributed nothing, as the client saw it. `not-started`
/// means this node refused to start the batch (e.g. proxy call-all busy)
/// -- deliberately not folded into `timed-out`, because this node being
/// busy is not that exchange's fault.
export type SourceOutcomeKind =
  | "ok"
  | "not-started"
  | "timed-out"
  | "not-found"
  | "refused"
  | "unreadable";

/// A friend exchange of an exchange that was asked.
export interface FriendRef {
  address: string;
  label: string;
}

/// What one friend exchange gave to the exchange that passed the search on.
export interface PartReport {
  source: string;
  outcome: string;
  /// The friend said it had more matches than it returned.
  truncated: boolean;
}

export interface SourceOutcome {
  source: string;
  kind: SourceOutcomeKind;
  verified: number;
  refused: number;
  /// The exchange said it had more matches for this query than it would
  /// return -- its own statement, distinct from the merged page cap.
  truncated: boolean;
  message?: string;
  friends: FriendRef[];
  parts: PartReport[];
}

export interface FindResult {
  runId: string;
  outcomes: SourceOutcome[];
  hits: MergedHit[];
  hitsTruncated: boolean;
  refused: RefusedHit[];
  refusedTruncated: boolean;
}

interface FindReply {
  run_id: string;
  outcomes: Array<{
    source: string;
    verified: number;
    refused: number;
    truncated?: boolean;
    error?: { kind: string; code?: number; message?: string; reason?: string } | null;
    friends?: FriendRef[];
    parts?: PartReport[];
  }>;
  hits: MergedHit[];
  hits_truncated: boolean;
  refused: RefusedHit[];
  refused_truncated: boolean;
}

export async function findListings(
  query: Record<string, unknown>,
  askFriends = true,
): Promise<FindResult> {
  let reply: FindReply;
  try {
    const params = askFriends ? { query } : { query, hops: 0 };
    reply = await call<FindReply>("exchange.find", params);
  } catch (err) {
    if (err instanceof RpcError && err.code === 503) {
      throw new HubError(t("exchanges-search-not-started", { button: t("exchanges-search-button") }));
    }
    throw new HubError(
      t("exchanges-search-failed", {
        detail: errText(err),
        button: t("exchanges-search-button"),
      }),
    );
  }

  const outcomes: SourceOutcome[] = (reply.outcomes ?? []).map((o) => {
    let kind: SourceOutcomeKind = "ok";
    let message: string | undefined;
    if (o.error) {
      kind = (o.error.kind as SourceOutcomeKind) || "unreadable";
      message = o.error.message ?? o.error.reason;
    }
    return {
      source: o.source,
      kind,
      verified: o.verified ?? 0,
      refused: o.refused ?? 0,
      truncated: o.truncated ?? false,
      message,
      friends: o.friends ?? [],
      parts: o.parts ?? [],
    };
  });

  return {
    runId: reply.run_id,
    outcomes,
    hits: reply.hits ?? [],
    hitsTruncated: reply.hits_truncated ?? false,
    refused: reply.refused ?? [],
    refusedTruncated: reply.refused_truncated ?? false,
  };
}

export async function runEnvelope(runId: string, recordId: string): Promise<string | null> {
  const res = await call<{ envelope?: string } | null>("exchange.run-envelope", {
    run_id: runId,
    record_id: recordId,
  });
  return res?.envelope ?? null;
}
