use serde_json::json;
use syneroym_app_host::types::proxy::{CalleeError, ProxyError};

use crate::{
    method::{SiblingError, call_sibling, profile::ResolveAddressOutput},
    services::PROFILE,
    testing::TestHost,
};

#[tokio::test]
async fn call_sibling_reads_a_wire_refusal_from_both_build_wrappers() {
    let host = TestHost::default();
    let wrappers = [
        "Internal error: {\"error\":{\"code\":-32602,\"message\":\"muted\"}}".to_string(),
        "component returned error: \
         \"{\\\"error\\\":{\\\"code\\\":-32602,\\\"message\\\":\\\"muted\\\"}}\""
            .to_string(),
    ];
    for (index, message) in wrappers.into_iter().enumerate() {
        let error = if index == 0 {
            ProxyError::Internal(message)
        } else {
            ProxyError::Callee(CalleeError { code: -32603, message, data: None })
        };
        host.set_proxy_response(Err(error));
        let res: Result<ResolveAddressOutput, _> =
            call_sibling(&host, PROFILE, "contacts.resolve-address", &json!({})).await;
        match res {
            Err(SiblingError::Refused(err)) => {
                assert_eq!(err.code, -32602);
                assert_eq!(err.message, "muted");
            }
            other => panic!("expected Refused, got {other:?}"),
        }
    }
}
