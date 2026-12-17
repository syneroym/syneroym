//! Inbox application logic, target-independent. The shell answers only its
//! own ping and status until match notifications arrive.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit,
    envelope::{Request, Response},
    services,
};

use crate::api;

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": services::INBOX.name,
        "schema_version": 1,
    })
    .to_string())
}

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    if let Err(resp) = admit::admit(host, api::WIRE_REACHABLE, &req.method).await {
        return resp;
    }
    if let Some(resp) = api::dispatch(host, &req).await {
        return resp;
    }
    Response::method_not_found(&req.method)
}

#[cfg(test)]
mod tests {
    use syneroym_roym_core::{envelope::Request, testing::TestHost};

    use super::*;

    pub(crate) fn assert_no_outbound(host: &TestHost) {
        assert!(host.last_call().is_none(), "inbox made an outbound call");
        assert!(host.tracked_calls().is_empty(), "inbox queued an outbound call");
    }

    #[tokio::test]
    async fn ping_answers_and_makes_no_outbound_call() {
        let host = TestHost::default();
        let response =
            invoke(&host, Request { method: "inbox.ping".to_string(), params: json!({}) }).await;
        assert_eq!(response.result.unwrap()["service"], "inbox");
        assert_no_outbound(&host);
    }
}
