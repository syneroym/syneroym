// The answers of the node's methods for contact questions, mirrored from
// `syneroym-roym-transaction`. Only the fields the Hub reads are declared; the
// Rust types are the source of truth.

import type { LocalText, PresentationView } from "../reputation/types";

export interface ContactRow {
  person_did: string;
  display_name?: string | null;
  conversation_address: string;
  favourite: boolean;
}

export interface AskedQuestion {
  question_id: string;
  contact_did: string;
  asked_at_secs: number;
  expires_at_secs: number;
  state: "not-sent" | "sent";
  /// The number of parts of the answer, known once one arrived.
  of?: number;
  /// How many of them arrived.
  arrived: number;
}

export type AnswerContent =
  | { kind: "deal"; view: PresentationView }
  | {
      kind: "opinion";
      rating?: number | null;
      text: LocalText;
      home_exchange?: string;
      written_at_secs: number;
      view: PresentationView;
    };

export interface ContactAnswer {
  part: number;
  received_at_secs: number;
  content: AnswerContent;
}

export interface ContactAnswers {
  question_id: string;
  contact_did: string;
  answers: ContactAnswer[];
}

export type ReceivedState =
  | "waiting"
  | "no-match"
  | "begun"
  | "answered"
  | "declined"
  | "about-the-asker";

/// What a question card in a chat says about itself. `standing` is the state of
/// the node's own row, or why there is none.
export interface QuestionCardData {
  question_id?: string;
  expires_at_secs?: number;
  subject_did?: string;
  standing?: ReceivedState | "off" | "expired" | "not-a-contact" | "too-many";
}

export interface QuestionKey {
  asker_did: string;
  question_id: string;
}

export interface WaitingQuestion extends QuestionKey {
  subject_did: string;
  state: ReceivedState;
  of?: number;
  sent: number;
}

export type AnswerKind = "deal" | "opinion";

export interface AnswerContactOutput {
  part: number;
  of: number;
  /// False when the card did not go.
  sent: boolean;
}

export interface OfferedDeal {
  agreement: string;
  formed_at_secs: number;
  state?: string;
  opinion?: { at: "kept" } | { at: "at-exchange"; home_exchange: string };
}

export interface NotedItem {
  kind: AnswerKind;
  agreement: string;
  part: number;
  sent: boolean;
}

export interface ContactQuestion extends QuestionKey {
  subject_did?: string;
  expires_at_secs: number;
  state: ReceivedState;
  of?: number;
  deals: OfferedDeal[];
  items: NotedItem[];
}
