import { CARD_TYPES } from "./registry";
import { renderUnknown } from "./unknown";
import { AgreementReceiptData, renderAgreementReceipt } from "./templates/agreement_receipt";
import { AgreementProgressData, renderAgreementProgress } from "./templates/agreement_progress";
import { EnquiryData, renderEnquiry } from "./templates/enquiry";
import { FulfilmentReceiptData, renderFulfilmentReceipt } from "./templates/fulfilment_receipt";
import { CommitmentFailureData, renderCommitmentFailure } from "./templates/commitment_failure";
import { DealDeclineData, renderDealDecline } from "./templates/deal_decline";
import { EepData, renderEep } from "./templates/eep";
import { EepEndorsementData, renderEepEndorsement } from "./templates/eep_endorsement";
import { EepReissueRefusalData, renderEepReissueRefusal } from "./templates/eep_reissue_refusal";
import { PaymentAcknowledgementData, renderPaymentAcknowledgement } from "./templates/payment_acknowledgement";
import { PaymentRequestData, renderPaymentRequest } from "./templates/payment_request";
import { QuoteData, renderQuote } from "./templates/quote";
import { ReputationAnswerData, renderReputationAnswer } from "./templates/reputation_answer";
import { ReputationQuestionData, renderReputationQuestion } from "./templates/reputation_question";
import { ShownDealData, renderShownDeal } from "./templates/shown_deal";
import { StandingCardData, renderStandingCard } from "./templates/standing_card";
import { StepData, renderStep } from "./templates/step";

export interface CardObject {
  type: string;
  version: number;
  data?: unknown;
  /// Sibling fields on the thread's card row (never inside the signed
  /// `data`), threaded through only for the payment-request template.
  agreement_payee?: string;
  agreement_payment_methods?: string[];
}

export function renderCard(card: CardObject): HTMLElement {
  const isKnown = CARD_TYPES.some(([t, v]) => t === card.type && v === card.version);
  if (!isKnown) {
    return renderUnknown(card.type, card.version);
  }

  switch (card.type) {
    case "enquiry":
      return renderEnquiry(card.data as EnquiryData | undefined);
    case "quote":
      return renderQuote(card.data as QuoteData | undefined);
    case "agreement-receipt":
      return renderAgreementReceipt(card.data as AgreementReceiptData | undefined);
    case "agreement-progress":
      return renderAgreementProgress(card.data as AgreementProgressData | undefined);
    case "payment-request":
      return renderPaymentRequest({
        ...(card.data as PaymentRequestData | undefined),
        agreement_payee: card.agreement_payee,
        agreement_payment_methods: card.agreement_payment_methods,
      });
    case "payment-acknowledgement":
      return renderPaymentAcknowledgement(card.data as PaymentAcknowledgementData | undefined);
    case "fulfilment-receipt":
      return renderFulfilmentReceipt(card.data as FulfilmentReceiptData | undefined);
    case "deal-decline":
      return renderDealDecline(card.data as DealDeclineData | undefined);
    case "step":
      return renderStep(card.data as StepData | undefined);
    case "commitment-failure":
      return renderCommitmentFailure(card.data as CommitmentFailureData | undefined);
    case "eep":
      return renderEep(card.data as EepData | undefined);
    case "eep-endorsement":
      return renderEepEndorsement(card.data as EepEndorsementData | undefined);
    case "eep-reissue-refusal":
      return renderEepReissueRefusal(card.data as EepReissueRefusalData | undefined);
    case "reputation-question":
      return renderReputationQuestion(card.data as ReputationQuestionData | undefined);
    case "reputation-answer":
      return renderReputationAnswer(card.data as ReputationAnswerData | undefined);
    case "shown-deal":
      return renderShownDeal(card.data as ShownDealData | undefined);
    case "standing-card":
      return renderStandingCard(card.data as StandingCardData | undefined);
    default:
      return renderUnknown(card.type, card.version);
  }
}
