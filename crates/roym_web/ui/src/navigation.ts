export interface RequestPreFill {
  listingId?: string;
  categories?: string[];
  description?: string;
  foundAt?: string;
}

export interface ShopTabState {
  ownerDid: string;
  shopAddress: string;
  intentId?: string;
  envelope?: string;
  /// The node's verdict on "Agree as listed" for this version, when the
  /// caller already holds it. A page loaded by id reads it from
  /// `intent.verify`.
  canAgreeAsListed?: boolean;
  /// The exchange where the person found this shop or offering, when it was
  /// reached from an exchange's answer. An enquiry and a tap carry it on.
  foundAt?: string;
}

export interface MessagesInitialState {
  conversationId?: string;
  preFill?: RequestPreFill;
}

export interface TabStateMap {
  profile: void;
  contacts: void;
  messages: MessagesInitialState | undefined;
  groups: void;
  listings: void;
  wants: void;
  matches: void;
  exchanges: void;
  shop: ShopTabState;
  memberships: void;
  synorg: void;
  safety: void;
  statement: void;
  wallet: void;
  backup: void;
  components: void;
}

export type TabKey = keyof TabStateMap;

export type TabOpener = <K extends TabKey>(tab: K, initial?: TabStateMap[K]) => Promise<void>;

let activeOpener: TabOpener | null = null;

export function setTabOpener(opener: TabOpener | null): void {
  activeOpener = opener;
}

export async function openTab<K extends TabKey>(tab: K, initial?: TabStateMap[K]): Promise<void> {
  if (activeOpener) {
    await activeOpener(tab, initial);
  }
}
