//! Method dispatch table for the catalog service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    intent::IntentVerdict,
    method::{
        EnvelopeHistoryOutput, MethodInfo, NoParams, PingOutput, PublicationLimitsInput, Reply,
        VerifyInput,
        catalog::{IntentGetOutput, IntentKeyInput},
        shop::{
            ImagePartInput, ImagePartOutput, ImagePutInput, ImagePutOutput, ImageReadInput,
            ImageReadOutput,
        },
    },
    safety::PublicationLimits,
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
};

use crate::app::{backup, image_ops, intent_ops, limits, shop_ops};

/// The one method another node may call: a read of an image that a current,
/// active offering names. Everything else here is the owner's own.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[("shop.image", WireRule::Open)];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::CATALOG.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "intent.ping": ping [NoParams => PingOutput],
    "intent.set": intent_ops::set [intent_ops::SetIntentInput => intent_ops::IntentWriteOutput],
    "intent.withdraw": intent_ops::withdraw [IntentKeyInput => intent_ops::IntentWriteOutput],
    "intent.get": intent_ops::get [IntentKeyInput => Option<IntentGetOutput>],
    "intent.list": intent_ops::list [intent_ops::IntentListInput => intent_ops::IntentListOutput],
    "intent.history": intent_ops::history [IntentKeyInput => EnvelopeHistoryOutput],
    "intent.verify": intent_ops::verify [VerifyInput => IntentVerdict],
    "intent.limits": limits::limits [NoParams => PublicationLimits],
    "intent.set-limits": limits::set_limits [PublicationLimitsInput => PublicationLimits],
    "intent.image-part": image_ops::image_part [ImagePartInput => ImagePartOutput],
    "intent.image-put": image_ops::image_put [ImagePutInput => ImagePutOutput],
    "intent.image-get": image_ops::image_get [ImageReadInput => ImageReadOutput],
    "shop.image": shop_ops::image [ImageReadInput => ImageReadOutput],
    "catalog.export": backup::export [NoParams => Bundle],
    "catalog.import": backup::import [ImportInput => backup::CatalogImportOutput],
    "catalog.signing-status": signing_status [NoParams => SigningStatusOutput],
    "catalog.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
