//! Method dispatch table for the inbox service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    method::{
        MethodInfo, NoParams, PingOutput, Reply,
        inbox::{
            AddressOutput, ListInput, ListOutput, MarkSeenInput, MuteInput, MutesOutput,
            NotifyInput, OkOutput, SetAllowedInput,
        },
    },
    services,
};

use crate::app::{allowed, list, mutes, notify};

/// The one method another node may call. Every other method answers `-32013`
/// from off this node.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[("inbox.notify", WireRule::VerifiedOnly)];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::INBOX.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "inbox.ping": ping [NoParams => PingOutput],
    "inbox.notify": notify::notify [NotifyInput => OkOutput],
    "inbox.address": allowed::address [NoParams => AddressOutput],
    "inbox.list": list::list [ListInput => ListOutput],
    "inbox.mark-seen": list::mark_seen [MarkSeenInput => OkOutput],
    "inbox.mute": mutes::mute [MuteInput => OkOutput],
    "inbox.unmute": mutes::unmute [MuteInput => OkOutput],
    "inbox.mutes": mutes::mutes [NoParams => MutesOutput],
    "inbox.set-allowed": allowed::set_allowed [SetAllowedInput => OkOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
