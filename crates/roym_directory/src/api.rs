//! Method dispatch table for the directory service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    browse::{BrowseOutput, BrowseQuery},
    method::{
        MethodInfo, NoParams, PingOutput, PublicationLimitsInput, Reply, WireNoParams,
        catalog::IntentKeyInput,
        directory::{
            BrowseSourceInput, BrowseSourceOutput, DirectoryInfoOutput, ExchangeSettings,
            HideDecisionsInput, HideInput, PublishInput, PublishOutput, ShopBrowseInput,
            UnhideInput,
        },
        shop::{ShopAnswer, ShopCallInput},
        trust::{
            TrustAddInput, TrustAddOutput, TrustListOutput, TrustProbeInput, TrustProbeOutput,
            TrustRemoveInput, TrustRemoveOutput,
        },
    },
    safety::PublicationLimits,
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
};

use crate::app::{
    self, backup, browse_ops, client_find, client_runs, client_sources, drive, held, hide_ops,
    publication_ops, search_ops, shop_browse, shop_call, synorg, trust,
};

/// The wire-reachable directory methods. `directory.browse` and
/// `directory.info` admit a stranger with no identity at all -- reading
/// something this installation publishes on purpose costs nothing to leave
/// open. `directory.publish` records who asked, because a publication is
/// durable and must name a party.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("directory.browse", WireRule::Open),
    ("directory.info", WireRule::Open),
    ("directory.publish", WireRule::VerifiedOnly),
];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::DIRECTORY.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "directory.ping": ping [NoParams => PingOutput],
    "directory.settings": synorg::get_settings [NoParams => Option<ExchangeSettings>],
    "directory.set-settings": synorg::set_settings [synorg::ExchangeSettingsInput => ExchangeSettings],
    "directory.info": synorg::info [WireNoParams => Option<DirectoryInfoOutput>],
    "directory.drive": drive::drive [NoParams => drive::DriveOutput],
    "directory.hide": hide_ops::hide [HideInput => app::SignedRecordOutput],
    "directory.unhide": hide_ops::unhide [UnhideInput => app::SignedRecordOutput],
    "directory.decisions": hide_ops::decisions [HideDecisionsInput => hide_ops::HideDecisionsOutput],
    "directory.publish": publication_ops::publish [PublishInput => PublishOutput],
    "directory.unpublish": publication_ops::unpublish [IntentKeyInput => publication_ops::UnpublishOutput],
    "directory.publications": publication_ops::publications [NoParams => publication_ops::PublicationsOutput],
    "directory.browse": browse_ops::browse [BrowseQuery => BrowseOutput],
    "directory.browse-source": browse_ops::browse_source [BrowseSourceInput => BrowseSourceOutput],
    "directory.shop-browse": shop_browse::shop_browse [ShopBrowseInput => BrowseSourceOutput],
    "directory.shop-call": shop_call::shop_call [ShopCallInput => ShopAnswer],
    "directory.limits": publication_ops::limits [NoParams => PublicationLimits],
    "directory.set-limits": publication_ops::set_limits [PublicationLimitsInput => PublicationLimits],
    "directory.reindex": search_ops::reindex [NoParams => search_ops::ReindexOutput],
    "directory.export": backup::export [NoParams => Bundle],
    "directory.import": backup::import [ImportInput => backup::DirectoryImportOutput],

    "directory.add-source": client_sources::add_source [client_sources::AddSourceInput => client_sources::AddSourceOutput],
    "directory.probe-info": client_sources::probe_info_verb [app::DidInput => Option<DirectoryInfoOutput>],
    "directory.remove-source": client_sources::remove_source [app::DidInput => app::RemovedOutput],
    "directory.sources": client_sources::sources [NoParams => client_sources::SourcesOutput],
    "directory.find": client_find::find [client_find::FindInput => client_find::FindOutput],
    "directory.run-envelope": client_runs::run_envelope [client_runs::RunEnvelopeInput => Option<client_runs::RunEnvelopeOutput>],
    "directory.check-status": held::check_status [held::CheckStatusInput => held::CheckStatusOutput],
    "directory.memberships": held::memberships [app::MemberFilterInput => held::MembershipsOutput],
    // Not `publication_ops::publish` -- this fetches one of this node's own
    // catalog offerings and calls `directory.publish` on a remote source;
    // `publication_ops::publish` is the inbound side that remote call lands on.
    "directory.publish-to-source": client_sources::publish_to_source [client_sources::PublishToSourceInput => PublishOutput],
    "trust.list": trust::list [NoParams => TrustListOutput],
    "trust.probe": trust::probe [TrustProbeInput => TrustProbeOutput],
    "trust.add": trust::add [TrustAddInput => TrustAddOutput],
    "trust.remove": trust::remove [TrustRemoveInput => TrustRemoveOutput],
    "directory.signing-status": signing_status [NoParams => SigningStatusOutput],
    "directory.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
