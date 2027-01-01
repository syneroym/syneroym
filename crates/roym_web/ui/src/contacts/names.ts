// The names that the person gave their contacts.

import { shortAddress } from "../groups/words";
import { call } from "../rpc";
import type { ContactRow } from "./types";

export type NameOf = (did: string) => string;

/// The list is only for the names, so a failure to read it stops nothing.
async function fetchNames(): Promise<Map<string, string>> {
  const names = new Map<string, string>();
  try {
    for (const c of await call<ContactRow[]>("contacts.list", {})) {
      if (c.display_name) names.set(c.person_did, c.display_name);
    }
  } catch (err) {
    console.error("could not read the contact names", err);
  }
  return names;
}

let reading: Promise<Map<string, string>> | undefined;

/// Many cards of one chat ask at once, so they share the read that is running.
/// A later caller reads again, so that a new name shows.
function namesByDid(): Promise<Map<string, string>> {
  reading ??= fetchNames().finally(() => {
    reading = undefined;
  });
  return reading;
}

/// A person with no name, or who is not a contact, is shown by their address.
export async function readContactNames(): Promise<NameOf> {
  const names = await namesByDid();
  return (did) => names.get(did) ?? shortAddress(did);
}

/// As `readContactNames`, with the address after the name, for a place where
/// taking one person for another does harm.
export async function readContactNamesWithAddress(): Promise<NameOf> {
  const names = await namesByDid();
  return (did) => {
    const name = names.get(did);
    return name ? `${name} (${shortAddress(did)})` : shortAddress(did);
  };
}
