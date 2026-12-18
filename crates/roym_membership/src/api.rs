//! Method dispatch table for the membership service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    backup::{Bundle, ImportInput},
    method::{
        MethodInfo, NoParams, PingOutput, Reply, WireNoParams,
        membership::{
            AuthoritySettings, MembershipChangesInput, MembershipChangesOutput,
            MembershipInfoOutput, ReaderAddInput, ReaderListOutput, ReaderRemoveInput,
            ReaderRemoveOutput, ReaderRow, StatusInput, StatusOutput,
        },
    },
    services,
    signing::verbs::{
        InstallCertificateInput, InstallCertificateOutput, SigningStatusOutput,
        install_signing_certificate, signing_status,
    },
};

use crate::app::{self, backup, changes, credential_ops, moderation_ops, readers, status, synorg};

pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("membership.info", WireRule::Open),
    ("membership.status", WireRule::Open),
    ("membership.changes", WireRule::VerifiedOnly),
];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::MEMBERSHIP.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "membership.ping": ping [NoParams => PingOutput],
    "membership.settings": synorg::get_settings [NoParams => Option<AuthoritySettings>],
    "membership.set-settings": synorg::set_settings [AuthoritySettings => AuthoritySettings],
    "membership.info": synorg::info [WireNoParams => Option<MembershipInfoOutput>],
    "member.add": synorg::member_add [synorg::MemberAddInput => syneroym_roym_core::membership::Member],
    "member.remove": synorg::member_remove [app::DidInput => app::RemovedOutput],
    "member.list": synorg::member_list [NoParams => synorg::MemberListOutput],
    "credential.issue": credential_ops::issue [credential_ops::CredentialIssueInput => app::SignedRecordOutput],
    "credential.list": credential_ops::list [app::MemberFilterInput => app::IssuedRecordsOutput],
    "revocation.issue": credential_ops::revoke [credential_ops::RevokeInput => app::SignedRecordOutput],
    "revocation.list": credential_ops::list_revocations [app::MemberFilterInput => app::IssuedRecordsOutput],
    "member.suspend": moderation_ops::suspend [moderation_ops::SuspendInput => app::SignedRecordOutput],
    "member.lift": moderation_ops::lift [moderation_ops::LiftInput => app::SignedRecordOutput],
    "member.decisions": moderation_ops::list [app::MemberFilterInput => app::IssuedRecordsOutput],
    "membership.status": status::standing_verb [StatusInput => StatusOutput],
    "membership.changes": changes::changes [MembershipChangesInput => MembershipChangesOutput],
    "membership.readers": readers::list [NoParams => ReaderListOutput],
    "membership.add-reader": readers::add_reader [ReaderAddInput => ReaderRow],
    "membership.remove-reader": readers::remove_reader [ReaderRemoveInput => ReaderRemoveOutput],
    "membership.export": backup::export [NoParams => Bundle],
    "membership.import": backup::import [ImportInput => backup::MembershipImportOutput],
    "membership.signing-status": signing_status [NoParams => SigningStatusOutput],
    "membership.install-signing-certificate": install_signing_certificate [InstallCertificateInput => InstallCertificateOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
