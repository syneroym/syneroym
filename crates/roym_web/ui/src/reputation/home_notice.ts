// The notice a person reads before they agree to a deal: where opinions about
// it will be published, and who can remove them there.

import { text } from "../dom";
import { exchangeName, sourceLabels } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { call } from "../rpc";

export interface HomeNoticeInput {
  /// The exchange the deal names, when it names one.
  homeExchange?: string;
  /// The exchange where the person found what they agree to, when known.
  foundAt?: string;
  otherDid: string;
}

interface ExchangeAnswer {
  name: string;
  issuer_did?: string | null;
}

/// One answer for each exchange while the page is open.
const answers = new Map<string, Promise<ExchangeAnswer | null>>();

/// The read of the person's own exchange labels, once while the page is open.
let labelsRead: Promise<void> | null = null;

function readOwnLabels(): Promise<void> {
  labelsRead ??= call<{ sources?: Array<{ did: string; label?: string }> }>("exchange.sources").then(
    (res) => {
      for (const row of res.sources ?? []) sourceLabels.set(row.did, row.label ?? "");
    },
    () => {
      labelsRead = null;
    },
  );
  return labelsRead;
}

/// What the exchange says about itself, or `null` when nothing usable came
/// back. Such an answer is not kept, so the next notice asks again.
function askExchange(did: string): Promise<ExchangeAnswer | null> {
  const known = answers.get(did);
  if (known) return known;
  const asked = call<ExchangeAnswer | null>("exchange.probe-info", { did }).then(
    (answer) => {
      if (!answer) answers.delete(did);
      return answer;
    },
    () => {
      answers.delete(did);
      return null;
    },
  );
  answers.set(did, asked);
  return asked;
}

/// The person's own label first: the name an exchange gives itself can be a
/// copy of a name the person trusts, so it always stands with the address.
function nameOf(did: string, answer: ExchangeAnswer | null): string {
  if (sourceLabels.get(did) || !answer?.name) return exchangeName(did);
  return `${answer.name} (${shortAddress(did)})`;
}

/// A line that names the exchange but could not say who runs it.
function unknownOwnerLine(content: string): HTMLElement {
  return text("p", content, "home-notice-where home-notice-unchecked");
}

function publishedLine(name: string, answer: ExchangeAnswer | null): HTMLElement {
  if (!answer) return unknownOwnerLine(t("home-notice-unchecked", { name }));
  if (!answer.issuer_did) return unknownOwnerLine(t("home-notice-no-owner", { name }));
  const owner = shortAddress(answer.issuer_did);
  const line = text("p", t("home-notice-where", { name, owner }), "home-notice-where");
  line.title = answer.issuer_did;
  return line;
}

/// The lines of the notice for a deal at `home`, once the exchange has
/// answered or has failed to.
export async function homeNoticeLines(
  home: string,
  input: HomeNoticeInput,
): Promise<HTMLElement[]> {
  const [answer] = await Promise.all([askExchange(home), readOwnLabels()]);
  const lines = [publishedLine(nameOf(home, answer), answer)];
  if (input.foundAt && input.foundAt !== home) {
    lines.push(text("p", t("home-notice-elsewhere"), "home-notice-elsewhere"));
  }
  if (answer?.issuer_did && answer.issuer_did === input.otherDid) {
    lines.push(text("p", t("home-notice-other-runs"), "home-notice-warning"));
  }
  return lines;
}
