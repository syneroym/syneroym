// Personal ranking on the person's own node: contacts, past counterparties,
// language and distance reorder only the merged page the find returned.

import { call } from "../rpc";
import type { MergedHit } from "./search";

export interface ContactSignal {
  person_did: string;
  favourite?: boolean;
}

export interface PersonalSignals {
  contacts: ContactSignal[];
  pastCounterparties: string[];
}

export async function loadPersonalSignals(): Promise<PersonalSignals> {
  const [contacts, counterparties] = await Promise.all([
    call<ContactSignal[]>("contacts.list", {}).catch(() => []),
    call<{ dids?: string[] }>("transaction.counterparties", {}).catch(() => ({ dids: [] })),
  ]);
  return {
    contacts: Array.isArray(contacts) ? contacts : [],
    pastCounterparties: counterparties?.dids ?? [],
  };
}

export function rank(
  hits: MergedHit[],
  signals: PersonalSignals,
  language: string,
): MergedHit[] {
  const contacts = new Map(signals.contacts.map((contact) => [contact.person_did, contact]));
  const past = new Set(signals.pastCounterparties);
  return hits
    .map((hit, index) => {
      let points = 0;
      const contact = contacts.get(hit.issuer);
      if (contact) points += contact.favourite ? 4 : 2;
      if (past.has(hit.issuer)) points += 3;
      if (
        hit.lang === language ||
        (hit.translations ?? []).some((translation) => translation.lang === language)
      ) {
        points += 1;
      }
      if (typeof hit.distance_m === "number") {
        if (hit.distance_m <= 5_000) points += 2;
        else if (hit.distance_m <= 25_000) points += 1;
      }
      return { hit, index, points };
    })
    .sort((a, b) => b.points - a.points || a.index - b.index)
    .map((entry) => entry.hit);
}
