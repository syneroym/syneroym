//! Method dispatch table for the inbox service.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::WireRule,
    method::{MethodInfo, NoParams, PingOutput, Reply},
    services,
};

/// The inbox wire table is empty in this shell; match notifications arrive
/// in a later slice.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[];

async fn ping<H: AppHost>(_host: &H, _: NoParams) -> Reply<PingOutput> {
    Ok(PingOutput { service: services::INBOX.name.to_string() })
}

syneroym_roym_core::service_methods! {
    "inbox.ping": ping [NoParams => PingOutput],
}

pub fn method_table() -> Vec<MethodInfo> {
    method_rows()
}
