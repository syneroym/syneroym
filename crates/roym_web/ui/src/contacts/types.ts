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
