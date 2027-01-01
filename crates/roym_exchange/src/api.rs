//! Method dispatch table for the exchange service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    browse::BrowseOutput,
    method::{
        MethodInfo, NoParams, PingOutput, PublicationLimitsInput, Reply, WireNoParams,
        catalog::IntentKeyInput,
        exchange::{
            AuthorityStatesOutput, BrowseSourceInput, BrowseSourceOutput, ExchangeInfoOutput,
            ExchangeSettings, HideDecisionsInput, HideInput, PublishInput, PublishOutput,
            SearchInput, ShopBrowseInput, UnhideInput,
            friends::{ForwardWantInput, ForwardedMatchInput},
            opinions::{
                DealWatchesInput, DealWatchesOutput, OpinionStateInput, OpinionStateOutput,
                ReadOpinionStateInput, ReadOpinionStateOutput, WatchDealsInput,
            },
            reputation::{
                CounterpartySetsInput, CounterpartySetsOutput, EvidenceInput, EvidenceOutput,
                ExportEvidenceInput, ExportEvidenceOutput, ImportEvidenceInput,
                ImportEvidenceOutput, ReadCounterpartySetsInput, ReadCounterpartySetsOutput,
                ReadEvidenceInput, ReadEvidenceOutput, ReceiptOutput, RemoveSignerInput,
                RemoveSignerOutput, ReputationSend, ReputationSendsInput, ReputationSendsOutput,
                SendReputationInput, WriteRecordInput,
            },
        },
        inbox::OkOutput,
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
    self, backup, browse_ops, client_find, client_find_for_want, client_runs, client_sources,
    drive,
    evidence::{
        backup as evidence_backup, opinion_state, publish, read, remove, report_final, respond,
        sets, withdraw, write_opinion,
    },
    forward_search,
    friends::{matches, wants},
    held, hide_ops, publication_ops,
    reputation_client::{
        opinion_state as client_opinion_state, read as evidence_read, sends, watches,
    },
    search_ops, shop_browse, shop_call, synorg, trust,
};

/// The wire methods whose passed-on calls have their own limit: a read that a
/// friend exchange sends on is counted by the minute, not by the hour.
pub const COUNTED_APART: &[&str] = &["exchange.search", "exchange.evidence"];

/// The wire-reachable exchange methods. `exchange.search` and
/// `exchange.info` admit a stranger with no identity at all -- reading
/// something this installation publishes on purpose costs nothing to leave
/// open. `exchange.publish` records who asked, because a publication is
/// durable and must name a party.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("exchange.search", WireRule::Open),
    ("exchange.info", WireRule::Open),
    ("exchange.publish", WireRule::VerifiedOnly),
    ("exchange.forward-want", WireRule::VerifiedOnly),
    ("exchange.forwarded-match", WireRule::VerifiedOnly),
    ("exchange.evidence", WireRule::Open),
    ("exchange.counterparty-sets", WireRule::VerifiedOnly),
    ("exchange.publish-evidence", WireRule::VerifiedOnly),
    ("exchange.write-opinion", WireRule::VerifiedOnly),
    ("exchange.report-final", WireRule::VerifiedOnly),
    ("exchange.opinion-state", WireRule::VerifiedOnly),
    ("exchange.respond", WireRule::VerifiedOnly),
    ("exchange.withdraw", WireRule::VerifiedOnly),
];

/// The wire methods a friend exchange calls through its queue. A refusal must
/// reach that queue as a failed call, not as a delivered answer.
pub const QUEUED_WIRE: &[(&str, WireRule)] = &[
    ("exchange.forward-want", WireRule::VerifiedOnly),
    ("exchange.forwarded-match", WireRule::VerifiedOnly),
];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::EXCHANGE.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "exchange.ping": ping [NoParams => PingOutput],
    "exchange.settings": synorg::get_settings [NoParams => Option<ExchangeSettings>],
    "exchange.set-settings": synorg::set_settings [synorg::ExchangeSettingsInput => ExchangeSettings],
    "exchange.info": synorg::info [WireNoParams => Option<ExchangeInfoOutput>],
    "exchange.authority-states": synorg::authority_states [NoParams => AuthorityStatesOutput],
    "exchange.drive": drive::drive [NoParams => drive::DriveOutput],
    "exchange.hide": hide_ops::hide [HideInput => app::SignedRecordOutput],
    "exchange.unhide": hide_ops::unhide [UnhideInput => app::SignedRecordOutput],
    "exchange.decisions": hide_ops::decisions [HideDecisionsInput => hide_ops::HideDecisionsOutput],
    "exchange.publish": publication_ops::publish [PublishInput => PublishOutput],
    "exchange.unpublish": publication_ops::unpublish [IntentKeyInput => publication_ops::UnpublishOutput],
    "exchange.publications": publication_ops::publications [NoParams => publication_ops::PublicationsOutput],
    "exchange.forward-want": wants::forward_want [ForwardWantInput => OkOutput],
    "exchange.forwarded-match": matches::forwarded_match [ForwardedMatchInput => OkOutput],
    "exchange.search": forward_search::search [SearchInput => BrowseOutput],
    "exchange.evidence": read::evidence [EvidenceInput => EvidenceOutput],
    "exchange.counterparty-sets": sets::counterparty_sets [CounterpartySetsInput => CounterpartySetsOutput],
    "exchange.publish-evidence": publish::publish [WriteRecordInput => ReceiptOutput],
    "exchange.respond": respond::respond [WriteRecordInput => ReceiptOutput],
    "exchange.withdraw": withdraw::withdraw [WriteRecordInput => ReceiptOutput],
    "exchange.write-opinion": write_opinion::write_opinion [WriteRecordInput => ReceiptOutput],
    "exchange.report-final": report_final::report_final [WriteRecordInput => ReceiptOutput],
    "exchange.opinion-state": opinion_state::opinion_state [OpinionStateInput => OpinionStateOutput],
    "exchange.remove-signer": remove::remove_signer [RemoveSignerInput => RemoveSignerOutput],
    "exchange.send-reputation": sends::send_reputation [SendReputationInput => ReputationSend],
    "exchange.reputation-sends": sends::reputation_sends [ReputationSendsInput => ReputationSendsOutput],
    "exchange.read-evidence": evidence_read::read_evidence [ReadEvidenceInput => ReadEvidenceOutput],
    "exchange.read-counterparty-sets": evidence_read::read_counterparty_sets [ReadCounterpartySetsInput => ReadCounterpartySetsOutput],
    "exchange.read-opinion-state": client_opinion_state::read_opinion_state [ReadOpinionStateInput => ReadOpinionStateOutput],
    "exchange.watch-deals": watches::watch_deals [WatchDealsInput => DealWatchesOutput],
    "exchange.deal-watches": watches::deal_watches [DealWatchesInput => DealWatchesOutput],
    "exchange.browse-source": browse_ops::browse_source [BrowseSourceInput => BrowseSourceOutput],
    "exchange.shop-browse": shop_browse::shop_browse [ShopBrowseInput => BrowseSourceOutput],
    "exchange.shop-call": shop_call::shop_call [ShopCallInput => ShopAnswer],
    "exchange.limits": publication_ops::limits [NoParams => PublicationLimits],
    "exchange.set-limits": publication_ops::set_limits [PublicationLimitsInput => PublicationLimits],
    "exchange.reindex": search_ops::reindex [NoParams => search_ops::ReindexOutput],
    "exchange.export": backup::export [NoParams => Bundle],
    "exchange.import": backup::import [ImportInput => backup::ExchangeImportOutput],
    "exchange.export-evidence": evidence_backup::export_evidence [ExportEvidenceInput => ExportEvidenceOutput],
    "exchange.import-evidence": evidence_backup::import_evidence [ImportEvidenceInput => ImportEvidenceOutput],

    "exchange.add-source": client_sources::add_source [client_sources::AddSourceInput => client_sources::AddSourceOutput],
    "exchange.probe-info": client_sources::probe_info_verb [app::DidInput => Option<ExchangeInfoOutput>],
    "exchange.remove-source": client_sources::remove_source [app::DidInput => app::RemovedOutput],
    "exchange.sources": client_sources::sources [NoParams => client_sources::SourcesOutput],
    "exchange.find": client_find::find [client_find::FindInput => client_find::FindOutput],
    "exchange.find-for-want": client_find_for_want::find_for_want [client_find_for_want::FindForWantInput => client_find::FindOutput],
    "exchange.run-envelope": client_runs::run_envelope [client_runs::RunEnvelopeInput => Option<client_runs::RunEnvelopeOutput>],
    "exchange.check-status": held::check_status [held::CheckStatusInput => held::CheckStatusOutput],
    "exchange.memberships": held::memberships [app::MemberFilterInput => held::MembershipsOutput],
    // Not `publication_ops::publish` -- this fetches one of this node's own
    // catalog offerings and calls `exchange.publish` on a remote source;
    // `publication_ops::publish` is the inbound side that remote call lands on.
    "exchange.publish-to-source": client_sources::publish_to_source [client_sources::PublishToSourceInput => PublishOutput],
    "exchange.published-to": app::published_to::published_to [app::published_to::PublishedToInput => app::published_to::PublishedToOutput],
    "trust.list": trust::list [NoParams => TrustListOutput],
    "trust.probe": trust::probe [TrustProbeInput => TrustProbeOutput],
    "trust.add": trust::add [TrustAddInput => TrustAddOutput],
    "trust.remove": trust::remove [TrustRemoveInput => TrustRemoveOutput],
    "exchange.signing-status": signing_status [NoParams => SigningStatusOutput],
    "exchange.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
