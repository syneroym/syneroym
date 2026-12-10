//! Method dispatch table for the catalog service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    browse::{BrowseOutput, BrowseQuery},
    intent::IntentVerdict,
    method::{
        EnvelopeHistoryOutput, MethodInfo, NoParams, PingOutput, PublicationLimitsInput, Reply,
        VerifyInput,
        catalog::{IntentGetOutput, IntentKeyInput},
        obligation::OfferedCurrenciesOutput,
        shop::{
            ImagePartInput, ImagePartOutput, ImagePutInput, ImagePutOutput, ImageReadInput,
            ImageReadOutput, ResolveInput, ResolveOutput,
        },
        storefront::{
            StorefrontGetOutput, StorefrontSetInput, StorefrontVerdict, StorefrontWriteOutput,
        },
    },
    safety::PublicationLimits,
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
};

use crate::app::{backup, browse_ops, image_ops, intent_ops, limits, shop_ops, storefront_ops};

/// The methods another node may call: a read of an image that a current
/// active offering or the current storefront names, a read of one active
/// offering or the current storefront by record link, and a browse query over
/// the current active offerings. Everything else here is the owner's own.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("shop.image", WireRule::Open),
    ("shop.resolve", WireRule::Open),
    ("shop.browse", WireRule::Open),
];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::CATALOG.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "intent.ping": ping [NoParams => PingOutput],
    "intent.set": intent_ops::set [intent_ops::SetIntentInput => intent_ops::IntentWriteOutput],
    "intent.withdraw": intent_ops::withdraw [IntentKeyInput => intent_ops::IntentWriteOutput],
    "intent.get": intent_ops::get [IntentKeyInput => Option<IntentGetOutput>],
    "intent.list": intent_ops::list [intent_ops::IntentListInput => intent_ops::IntentListOutput],
    "intent.offered-currencies": intent_ops::offered_currencies [NoParams => OfferedCurrenciesOutput],
    "intent.history": intent_ops::history [IntentKeyInput => EnvelopeHistoryOutput],
    "intent.verify": intent_ops::verify [VerifyInput => IntentVerdict],
    "intent.limits": limits::limits [NoParams => PublicationLimits],
    "intent.set-limits": limits::set_limits [PublicationLimitsInput => PublicationLimits],
    "intent.image-part": image_ops::image_part [ImagePartInput => ImagePartOutput],
    "intent.image-put": image_ops::image_put [ImagePutInput => ImagePutOutput],
    "intent.image-get": image_ops::image_get [ImageReadInput => ImageReadOutput],
    "shop.image": shop_ops::image [ImageReadInput => ImageReadOutput],
    "shop.resolve": shop_ops::resolve [ResolveInput => ResolveOutput],
    "shop.browse": browse_ops::browse [BrowseQuery => BrowseOutput],
    "storefront.set": storefront_ops::set [StorefrontSetInput => StorefrontWriteOutput],
    "storefront.get": storefront_ops::get [NoParams => Option<StorefrontGetOutput>],
    "storefront.verify": storefront_ops::verify [VerifyInput => StorefrontVerdict],
    "catalog.export": backup::export [NoParams => Bundle],
    "catalog.import": backup::import [ImportInput => backup::CatalogImportOutput],
    "catalog.signing-status": signing_status [NoParams => SigningStatusOutput],
    "catalog.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
