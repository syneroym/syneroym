//! Method dispatch table for the catalog service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    backup::{Bundle, ImportInput},
    intent::IntentVerdict,
    method::{
        EnvelopeHistoryOutput, MethodInfo, NoParams, PingOutput, PublicationLimitsInput, Reply,
        VerifyInput,
        catalog::{IntentGetOutput, IntentKeyInput},
    },
    safety::PublicationLimits,
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
};

use crate::app::{backup, intent_ops, limits};

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::CATALOG.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "listing.ping": ping [NoParams => PingOutput],
    "listing.set": intent_ops::set [intent_ops::SetIntentInput => intent_ops::IntentWriteOutput],
    "listing.withdraw": intent_ops::withdraw [IntentKeyInput => intent_ops::IntentWriteOutput],
    "listing.get": intent_ops::get [IntentKeyInput => Option<IntentGetOutput>],
    "listing.list": intent_ops::list [intent_ops::IntentListInput => intent_ops::IntentListOutput],
    "listing.history": intent_ops::history [IntentKeyInput => EnvelopeHistoryOutput],
    "listing.verify": intent_ops::verify [VerifyInput => IntentVerdict],
    "listing.limits": limits::limits [NoParams => PublicationLimits],
    "listing.set-limits": limits::set_limits [PublicationLimitsInput => PublicationLimits],
    "catalog.export": backup::export [NoParams => Bundle],
    "catalog.import": backup::import [ImportInput => backup::CatalogImportOutput],
    "catalog.signing-status": signing_status [NoParams => SigningStatusOutput],
    "catalog.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
