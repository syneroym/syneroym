//! Method dispatch table for the transaction service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    backup::{Bundle, ImportInput},
    fulfilment::FulfilmentReceiptPayload,
    method::{
        DisclosedVerdict, DisclosedVerifyInput, EnvelopeHistoryOutput, MethodInfo, NoParams,
        PingOutput, Reply, VerifyInput,
    },
    presentation::{Presentation, PresentationView},
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
    step::StepPayload,
    transaction::{AgreementReceiptPayload, EnquiryPayload, QuotePayload, RecordVerdict},
};

use crate::app::{
    AgreementRef, HalfRecordedOutput, ListInput, agreement_ops, as_listed_ops, backup, close_ops,
    contact_ops, counterparties, decline_ops, defaults_ops, drive, enquiry_ops, eventlog_ops,
    fulfilment_ops, outcome_ops, payment_ops, present_ops, progress_ops, quote_ops, show_ops,
    statement_ops, step_ops, sync, thread, want_bids,
};

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::TRANSACTION.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "enquiry.ping": ping [NoParams => PingOutput],
    "quote.ping": ping [NoParams => PingOutput],
    "agreement.ping": ping [NoParams => PingOutput],
    "receipt.ping": ping [NoParams => PingOutput],
    "payment.ping": ping [NoParams => PingOutput],
    "fulfilment.ping": ping [NoParams => PingOutput],
    "deal.ping": ping [NoParams => PingOutput],
    "step.ping": ping [NoParams => PingOutput],
    "eventlog.ping": ping [NoParams => PingOutput],
    "statement.ping": ping [NoParams => PingOutput],

    "enquiry.set": enquiry_ops::set [enquiry_ops::EnquirySetInput => enquiry_ops::EnquirySetOutput],
    "enquiry.get": enquiry_ops::get [enquiry_ops::EnquiryKeyInput => Option<enquiry_ops::EnquiryView>],
    "enquiry.list": enquiry_ops::list [ListInput => enquiry_ops::EnquiryListOutput],
    "enquiry.history": enquiry_ops::history [enquiry_ops::EnquiryKeyInput => EnvelopeHistoryOutput],
    "enquiry.verify": enquiry_ops::verify [VerifyInput => RecordVerdict<EnquiryPayload>],

    "quote.set": quote_ops::set [quote_ops::QuoteSetInput => quote_ops::QuoteSetOutput],
    "quote.measure": quote_ops::measure [quote_ops::QuoteMeasureInput => quote_ops::QuoteMeasureOutput],
    "quote.get": quote_ops::get [quote_ops::QuoteKeyInput => Option<quote_ops::QuoteView>],
    "quote.list": quote_ops::list [ListInput => quote_ops::QuoteListOutput],
    "quote.history": quote_ops::history [quote_ops::QuoteKeyInput => quote_ops::QuoteHistoryOutput],
    "quote.verify": quote_ops::verify [DisclosedVerifyInput => DisclosedVerdict<QuotePayload>],
    "quote.from-offering": as_listed_ops::answer_from_offering [as_listed_ops::FromOfferingInput => quote_ops::QuoteSetOutput],

    "deal.decline": decline_ops::decline [decline_ops::DealDeclineInput => decline_ops::DealDeclineOutput],
    "deal.present": present_ops::present [present_ops::PresentInput => Presentation],
    "deal.verify-presentation": present_ops::verify_presentation [Presentation => PresentationView],
    "deal.as-listed-status": as_listed_ops::as_listed_status [as_listed_ops::AsListedStatusInput => as_listed_ops::AsListedStatusOutput],
    "deal.defaults-get": defaults_ops::get [NoParams => Option<defaults_ops::DealDefaults>],
    "deal.defaults-set": defaults_ops::set [defaults_ops::DealDefaults => defaults_ops::DealDefaults],

    "agreement.accept": agreement_ops::accept [agreement_ops::AgreementAcceptInput => agreement_ops::AgreementAcceptOutput],
    "agreement.close": close_ops::close [close_ops::AgreementCloseInput => close_ops::AgreementCloseOutput],
    "agreement.get": agreement_ops::get [agreement_ops::QuoteRecordInput => Option<agreement_ops::AgreementView>],
    "agreement.list": agreement_ops::list [agreement_ops::AgreementListInput => agreement_ops::AgreementListOutput],
    "agreement.cancel": progress_ops::cancel [progress_ops::AgreementCancelInput => agreement_ops::AgreementView],
    "agreement.progress": progress_ops::progress [AgreementRef => progress_ops::AgreementProgressOutput],
    "agreement.verify": agreement_ops::verify [DisclosedVerifyInput => DisclosedVerdict<AgreementReceiptPayload>],

    "payment.request": payment_ops::request [payment_ops::PaymentRequestInput => payment_ops::PaymentRequestOutput],
    "payment.acknowledge": payment_ops::acknowledge [payment_ops::PaymentAckInput => HalfRecordedOutput],
    "payment.get": payment_ops::get [payment_ops::PaymentKeyInput => payment_ops::PaymentGetOutput],
    "payment.verify": payment_ops::verify [DisclosedVerifyInput => payment_ops::PaymentVerdict],

    "fulfilment.sign": fulfilment_ops::sign [fulfilment_ops::FulfilmentSignInput => HalfRecordedOutput],
    "fulfilment.get": fulfilment_ops::get [fulfilment_ops::FulfilmentKeyInput => fulfilment_ops::FulfilmentGetOutput],
    "fulfilment.verify": fulfilment_ops::verify [DisclosedVerifyInput => DisclosedVerdict<FulfilmentReceiptPayload>],

    "step.add": step_ops::add [step_ops::StepAddInput => HalfRecordedOutput],
    "step.list": step_ops::list [step_ops::StepListInput => step_ops::StepListOutput],
    "step.verify": step_ops::verify [DisclosedVerifyInput => DisclosedVerdict<StepPayload>],

    "eventlog.list": eventlog_ops::list [eventlog_ops::EventLogListInput => eventlog_ops::EventLogListOutput],
    "eventlog.rebuild": eventlog_ops::rebuild [NoParams => eventlog_ops::EventLogRebuildOutput],

    "statement.export": statement_ops::export [statement_ops::StatementExportInput => syneroym_roym_core::statement::Statement],

    "transaction.bids": want_bids::bids::entry [want_bids::bids::BidsInput => want_bids::bids::BidsOutput],
    "transaction.answer-contact": contact_ops::answer::answer_contact [contact_ops::answer::AnswerContactInput => contact_ops::answer::AnswerContactOutput],
    "transaction.contact-question": contact_ops::choose::contact_question [contact_ops::choose::QuestionKey => contact_ops::choose::ContactQuestionOutput],
    "transaction.contact-questions": contact_ops::choose::contact_questions [NoParams => contact_ops::choose::ContactQuestionsOutput],
    "transaction.decline-contact": contact_ops::choose::decline_contact [contact_ops::choose::QuestionKey => contact_ops::choose::DeclineContactOutput],
    "transaction.asked-contacts": contact_ops::asked::asked_contacts [contact_ops::asked::AskedContactsInput => contact_ops::asked::AskedContactsOutput],
    "transaction.contact-answers": contact_ops::asked::contact_answers [contact_ops::asked::ContactAnswersInput => contact_ops::asked::ContactAnswersOutput],
    "transaction.ask-contact": contact_ops::ask::ask_contact [contact_ops::ask::AskContactInput => contact_ops::ask::AskContactOutput],
    "transaction.contact-settings": contact_ops::settings::contact_settings [contact_ops::settings::ContactSettingsInput => contact_ops::settings::ContactSettingsOutput],
    "transaction.counterparties": counterparties::counterparties [counterparties::CounterpartiesInput => counterparties::CounterpartiesOutput],
    "transaction.close-want": want_bids::close::entry [want_bids::close::CloseWantInput => want_bids::close::CloseWantOutput],
    "transaction.show": show_ops::send::show [show_ops::send::ShowInput => show_ops::send::ShowOutput],
    "transaction.showable-deals": show_ops::read::showable_deals [show_ops::read::ShowableDealsInput => show_ops::read::ShowableDealsOutput],
    "transaction.shown-records": show_ops::read::shown_records [show_ops::read::ShownRecordsInput => show_ops::read::ShownRecordsOutput],
    "transaction.standing-card": show_ops::read::standing_card [NoParams => show_ops::read::StandingNumbers],
    "transaction.sync": sync::sync [sync::SyncInput => sync::SyncOutput],
    "transaction.drive": drive::drive [drive::DriveInput => drive::DriveOutput],
    "transaction.thread": thread::thread [thread::ThreadInput => thread::ThreadOutput],
    "transaction.outcome": outcome_ops::outcome [outcome_ops::OutcomeStatusInput => outcome_ops::OutcomeStatusOutput],
    "transaction.publish-outcome": outcome_ops::publish_outcome [outcome_ops::PublishOutcomeInput => outcome_ops::OutcomeOutput],
    "transaction.respond": outcome_ops::respond [outcome_ops::RespondInput => outcome_ops::OutcomeOutput],
    "transaction.withdraw": outcome_ops::withdraw [outcome_ops::WithdrawInput => outcome_ops::OutcomeOutput],
    "transaction.write-opinion": outcome_ops::write_opinion [outcome_ops::WriteOpinionInput => outcome_ops::OutcomeOutput],
    "transaction.delete-opinion": outcome_ops::delete_opinion [outcome_ops::DeleteOpinionInput => outcome_ops::DeleteOpinionOutput],
    "transaction.export": backup::export [NoParams => Bundle],
    "transaction.import": backup::import [ImportInput => backup::TransactionImportOutput],
    "transaction.signing-status": signing_status [NoParams => SigningStatusOutput],
    "transaction.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
