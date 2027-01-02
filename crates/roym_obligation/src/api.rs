//! Method dispatch table for the obligation service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    eep::requests::PriceCheck,
    method::{
        MethodInfo, NoParams, PingOutput, Reply,
        obligation::{
            AcknowledgeInput, AskAgainInput, CanIssueInput, CanIssueOutput, ClaimInput,
            ClaimOutput, ClaimReleaseInput, DeliverInput, DemandAnsweredInput, DemandDeclineInput,
            DemandGetInput, DemandGetOutput, DemandInput, DemandListOutput, DemandSendInput,
            DemandSendOutput, DoubleSpendProofInput, DoubleSpendProofOutput, DriveOutput,
            EepGetInput, EepGetOutput, EepListOutput, EepLogListInput, EepLogListOutput,
            EepLogRebuildOutput, EepVerifyInput, EepVerifyOutput, EndorseInput, EndorseOutput,
            EvidenceVerifyInput, EvidenceVerifyOutput, ForkProofInput, ForkProofOutput,
            HeldCheckInput, HeldCheckOutput, HoldingsInput, HoldingsRequestInput,
            HoldingsRequestOutput, IssueInput, IssueOutput, LimitCheckInput, LimitCheckOutput,
            LimitListOutput, LimitSetInput, ObligationImportOutput, OutstandingOutput,
            ReceiveInput, ReceiveOutput, ReissueInput, ResolveReturnInput, ResolveReturnOutput,
            SplitInput, SplitRequestInput, SplitRequestOutput, StatementPartInput, TakeInput,
            TakeOutput, TransferCheckInput, TransferCheckOutput, TransferLockInput,
            TransferLockOutput, TransferStateInput, TransferStateOutput, TransferUnlockInput,
            WireOk,
        },
    },
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
    statement::StatementPart,
};

use crate::app::{
    backup, claim, demand, drive, eeplog, evidence, fork, holding_limit, holdings, issue, receive,
    reissue, resolve, split, statement_part, transfer, verify, views, wire,
};

/// The methods another node may call. Every entry needs a verified caller,
/// and every other method answers `-32013` from off this node.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("obligation.demand", WireRule::VerifiedOnly),
    ("obligation.split", WireRule::VerifiedOnly),
    ("obligation.acknowledge", WireRule::VerifiedOnly),
    ("obligation.holdings", WireRule::VerifiedOnly),
    ("obligation.deliver", WireRule::VerifiedOnly),
    ("obligation.reissue", WireRule::VerifiedOnly),
];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::OBLIGATION.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "obligation.ping": ping [NoParams => PingOutput],
    "obligation.issue": issue::issue [IssueInput => IssueOutput],
    "obligation.receive": receive::receive [ReceiveInput => ReceiveOutput],
    "obligation.can-issue": issue::can_issue [CanIssueInput => CanIssueOutput],
    "obligation.claim": claim::claim [ClaimInput => ClaimOutput],
    "obligation.claim-confirm": claim::claim_confirm [ClaimInput => ClaimOutput],
    "obligation.claim-release": claim::claim_release [ClaimReleaseInput => WireOk],
    "obligation.held-check": receive::held_check [HeldCheckInput => HeldCheckOutput],
    "obligation.resolve-return": resolve::resolve_return [ResolveReturnInput => ResolveReturnOutput],
    "obligation.drive": drive::drive [NoParams => DriveOutput],
    "obligation.acknowledge": wire::acknowledge [AcknowledgeInput => WireOk],
    "obligation.deliver": receive::deliver [DeliverInput => WireOk],
    "obligation.demand": wire::demand [DemandInput => WireOk],
    "obligation.split": wire::split [SplitInput => WireOk],
    "obligation.holdings": wire::holdings [HoldingsInput => WireOk],
    "obligation.reissue": reissue::receive [ReissueInput => WireOk],
    "eep.get": views::get [EepGetInput => EepGetOutput],
    "eep.list": views::list [NoParams => EepListOutput],
    "eep.verify": verify::verify [EepVerifyInput => EepVerifyOutput],
    "eep.fork-proof": fork::proof [ForkProofInput => ForkProofOutput],
    "eep.double-spend-proof": transfer::proof [DoubleSpendProofInput => DoubleSpendProofOutput],
    "evidence.verify": evidence::verify [EvidenceVerifyInput => EvidenceVerifyOutput],
    "demand.send": demand::send [DemandSendInput => DemandSendOutput],
    "demand.get": demand::get [DemandGetInput => DemandGetOutput],
    "demand.list": demand::list [NoParams => DemandListOutput],
    "demand.decline": demand::decline::decline [DemandDeclineInput => WireOk],
    "demand.answered": demand::answered [DemandAnsweredInput => PriceCheck],
    "split.request": split::request [SplitRequestInput => SplitRequestOutput],
    "holdings.request": holdings::request [HoldingsRequestInput => HoldingsRequestOutput],
    "obligation.transfer-check": transfer::transfer_check [TransferCheckInput => TransferCheckOutput],
    "obligation.transfer-lock": transfer::lock::transfer_lock [TransferLockInput => TransferLockOutput],
    "obligation.transfer-unlock": transfer::lock::transfer_unlock [TransferUnlockInput => WireOk],
    "obligation.endorse": transfer::endorse::endorse [EndorseInput => EndorseOutput],
    "obligation.take": transfer::take::take [TakeInput => TakeOutput],
    "obligation.transfer-state": transfer::state::transfer_state [TransferStateInput => TransferStateOutput],
    "transfer.ask-again": transfer::ask::ask_again [AskAgainInput => WireOk],
    "limit.set": holding_limit::set [LimitSetInput => WireOk],
    "limit.list": holding_limit::list [NoParams => LimitListOutput],
    "limit.check": holding_limit::check [LimitCheckInput => LimitCheckOutput],
    "obligation.outstanding": statement_part::outstanding [NoParams => OutstandingOutput],
    "obligation.statement-part": statement_part::statement_part [StatementPartInput => StatementPart],
    "eeplog.list": eeplog::list [EepLogListInput => EepLogListOutput],
    "eeplog.rebuild": eeplog::rebuild [NoParams => EepLogRebuildOutput],
    "obligation.export": backup::export [NoParams => Bundle],
    "obligation.import": backup::import [ImportInput => ObligationImportOutput],
    "obligation.signing-status": signing_status [NoParams => SigningStatusOutput],
    "obligation.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
