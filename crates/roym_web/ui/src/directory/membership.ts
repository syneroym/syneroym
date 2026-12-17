// A SynOrg's membership verdict, mirrored from `roym_core::membership`
// (Rust is the source of truth). The two notices the Hub shows with a verdict
// are the messages `membership-no-instant-removal` and
// `membership-withheld-revocation` in the string catalog; a Rust-side test
// reads `en.ftl` and compares them verbatim.

import { RpcError } from "../rpc";
import { formatAge, formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";

export type ModerationScope = { kind: "membership" } | { kind: "intent"; intent_id: string };

export interface MembershipScope {
  categories: string[];
  area: unknown[];
}

/// The verdict *this installation* reached from a group's signed evidence.
/// Never a claim the directory made about itself.
export type MembershipVerdict =
  | { state: "none" }
  | {
      state: "valid";
      credential_record_id: string;
      issuer: string;
      synorg_name: string;
      scope: MembershipScope;
      expires_at_secs: number;
      revocations_checked_as_of_secs: number;
    }
  | { state: "expired"; credential_record_id: string; expires_at_secs: number }
  | { state: "out-of-scope"; credential_record_id: string; outside: string[] }
  | {
      state: "revoked";
      credential_record_id: string;
      revocation_record_id: string;
      revoked_at_secs: number;
      reason: string;
    }
  | {
      state: "suspended";
      decision_record_id: string;
      scope: ModerationScope;
      rule: string;
      reason: string;
      since_secs: number;
      until_secs?: number;
    }
  | { state: "refused"; reason: string }
  | { state: "unknown"; reason: string };

/// A result's membership label from the client: a trusted authority's
/// verdict, an authority the person does not trust, or no credential.
export type MembershipLabel =
  | ({ kind: "verdict"; issuer_did: string } & MembershipVerdict)
  | { kind: "unknown-authority"; issuer_did: string }
  | { kind: "no-credential" };

/// The arguments of a message that ends with an optional reason.
function reasonArgs(reason: string): { has_reason: string; reason: string } {
  return { has_reason: reason ? "yes" : "no", reason };
}

/// One line about one source's membership evidence, in words. A missing
/// verdict reads as unknown, never as a positive default, and no line
/// uses the word "verified": the Hub says what was checked and where.
export function membershipWords(
  v: MembershipVerdict | null | undefined,
  sourceLabel: string,
  nowSecs: number = Math.floor(Date.now() / 1000),
): string {
  if (!v) return t("membership-unknown-no-answer", { source: sourceLabel });
  switch (v.state) {
    case "valid":
      return t("membership-valid", {
        name: v.synorg_name,
        age: formatAge(Math.max(0, nowSecs - v.revocations_checked_as_of_secs)),
      });
    case "none":
      return t("membership-none", { source: sourceLabel });
    case "unknown":
      return t("membership-unknown", { reason: v.reason });
    case "refused":
      return t("membership-refused");
    case "expired":
      return t("membership-expired", { date: formatUtcDate(v.expires_at_secs) });
    case "out-of-scope":
      return t("membership-out-of-scope", { outside: v.outside.join(", ") });
    case "revoked":
      return t("membership-revoked", {
        date: formatUtcDate(v.revoked_at_secs),
        ...reasonArgs(v.reason),
      });
    case "suspended":
      return t("membership-suspended", {
        scope: v.scope.kind,
        rule: v.rule,
        since: formatUtcDate(v.since_secs),
        until: v.until_secs ? "date" : "lifted",
        date: v.until_secs ? formatUtcDate(v.until_secs) : "",
        ...reasonArgs(v.reason),
      });
  }
}

/// One line about one result's membership label, in words.
export function labelWords(
  label: MembershipLabel | null | undefined,
  sourceLabel: string,
  nowSecs: number = Math.floor(Date.now() / 1000),
): string {
  if (!label) return membershipWords(null, sourceLabel, nowSecs);
  switch (label.kind) {
    case "verdict":
      return membershipWords(label, sourceLabel, nowSecs);
    case "unknown-authority":
      return t("membership-unknown-authority");
    case "no-credential":
      return t("membership-no-credential");
  }
}

/// Why a publish was refused, from the refusal's own `data.verdicts`. The
/// person publishing is asking a different question from a searcher reading
/// a result: not "who shows a membership" but "does this group admit me".
export function refusalWords(v: MembershipVerdict | null | undefined): string {
  if (!v || v.state === "none") return t("membership-refusal-none");
  return membershipWords(v, t("membership-this-group"));
}

/// Why a publish was refused. A group that does not admit a listing says
/// why in a structured detail, which becomes a sentence about the person's
/// own membership; any other refusal (over the limit, a draft) keeps the
/// text `otherwise` carries.
export function publishRefusalWords(err: unknown, otherwise: string): string {
  if (err instanceof RpcError) {
    const data = err.data as
      | { admission?: string; verdicts?: Array<{ verdict?: MembershipVerdict }> }
      | undefined;
    if (data?.admission === "not-admitted") {
      return t("membership-publish-not-admitted", {
        why: refusalWords(data.verdicts?.[0]?.verdict),
      });
    }
  }
  return otherwise;
}

/// How old a held check is, from the time this node fetched it.
export function checkedWords(asOfSecs: number, nowSecs: number = Math.floor(Date.now() / 1000)): string {
  if (!asOfSecs) return t("membership-never-checked");
  return t("membership-checked", { age: formatAge(Math.max(0, nowSecs - asOfSecs)) });
}

/// What `directory.check-status` answers. `refreshed: false` means the
/// verdict is not fresh: the authority could not be reached and the held
/// copy is shown, with `error`.
export interface CheckStatusReply {
  verdict: MembershipVerdict;
  as_of_secs?: number;
  refreshed: boolean;
  error?: string;
}
