// The names that the person gave their contacts.

import { shortAddress } from "../groups/words";
import { call } from "../rpc";
import type { ContactRow } from "./types";

export type NameOf = (did: string) => string;

/// A person with no name, or who is not a contact, is shown by their address.
/// The list is only for the names, so a failure to read it stops nothing.
export async function readContactNames(): Promise<NameOf> {
  const names = new Map<string, string>();
  try {
    for (const c of await call<ContactRow[]>("contacts.list", {})) {
      if (c.display_name) names.set(c.person_did, c.display_name);
    }
  } catch (err) {
    console.error("could not read the contact names", err);
  }
  return (did) => names.get(did) ?? shortAddress(did);
}
