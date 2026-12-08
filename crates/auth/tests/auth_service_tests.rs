#![allow(clippy::cognitive_complexity, clippy::unwrap_used, clippy::expect_used)]

use std::{fs, sync::Arc};

use serde_json::json;
use syneroym_app_host::types::http::HttpRequest;
use syneroym_auth::{
    AUTH_METHOD_DELEGATED_KEY, AUTH_METHOD_LOCAL, AuthService, DelegatedKeyLoginParams,
    SessionToken,
};
use syneroym_core::{
    dht_registry::{RevocationReason, RevokedKey},
    protocol_utils::gateway_session_assertion,
};
use syneroym_identity::{
    DelegationCertificate, Identity,
    delegation::{SCOPE_ROUTING, SCOPE_SERVICE_INSTANCE, SCOPE_SESSION_AUTH},
    substrate,
};
use syneroym_rpc::NativeHttpService;
use tempfile::tempdir;

mod common;

use common::{MockAnchorResolver, now_secs};

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "linear delegated key login and refusal scenarios")]
async fn delegated_key_login_flow_and_refusals() {
    let auth_id = Identity::generate().unwrap();
    let auth_did = substrate::derive_did_key(&auth_id.public_key());
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());

    let master_id = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master_id.public_key());

    let temp_id = Identity::generate().unwrap();
    let temp_did = substrate::derive_did_key(&temp_id.public_key());

    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });

    let service = AuthService::new(auth_id, node_did.clone(), 3600, 60, None, resolver.clone());

    // 1. Issue challenge
    let challenge = service.issue_challenge(None);
    assert_eq!(challenge.node_did, node_did);

    // 2. Mint delegation certificate with session-auth scope
    let delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        7200,
        SCOPE_SESSION_AUTH.to_string(),
    )
    .unwrap();

    // 3. Sign challenge
    let assertion = gateway_session_assertion(&node_did, &challenge.nonce, &master_did);
    let signature = temp_id.sign_json(&assertion).unwrap();

    // 4. Successful login
    let params = DelegatedKeyLoginParams {
        temp_did: temp_did.clone(),
        delegation: delegation.clone(),
        nonce: challenge.nonce.clone(),
        signature: signature.clone(),
    };
    let res = service.login_delegated_key(&params).await.unwrap();
    assert_eq!(res.person_did, master_did);

    // Verify minted token binds to master DID, not temp DID
    let claims = SessionToken::verify(&res.token, &auth_did).unwrap();
    assert_eq!(claims.person_did, master_did);
    assert_eq!(claims.auth_method(), Some(AUTH_METHOD_DELEGATED_KEY));

    // 5. Replaying used nonce fails
    let err = service.login_delegated_key(&params).await.unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "unknown or already used nonce");

    // 6. Routing scope refused (Finding 3)
    let ch2a = service.issue_challenge(None);
    let routing_scope_delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        7200,
        SCOPE_ROUTING.to_string(),
    )
    .unwrap();
    let sig2a =
        temp_id.sign_json(&gateway_session_assertion(&node_did, &ch2a.nonce, &master_did)).unwrap();
    let err = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: routing_scope_delegation,
            nonce: ch2a.nonce,
            signature: sig2a,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "invalid delegation certificate");

    // 6b. Service instance scope refused
    let ch2 = service.issue_challenge(None);
    let wrong_scope_delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        7200,
        SCOPE_SERVICE_INSTANCE.to_string(),
    )
    .unwrap();
    let sig2 =
        temp_id.sign_json(&gateway_session_assertion(&node_did, &ch2.nonce, &master_did)).unwrap();
    let err = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: wrong_scope_delegation,
            nonce: ch2.nonce,
            signature: sig2,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "invalid delegation certificate");

    // 7. Revoked key refused
    let rev_resolver = Arc::new(MockAnchorResolver {
        resolvable: true,
        revoked: vec![
            RevokedKey::new(
                temp_did.clone(),
                9_999_999_999,
                9_999_999_999,
                RevocationReason::Compromised,
            )
            .unwrap(),
        ],
    });
    let auth_id_rev = Identity::generate().unwrap();
    let rev_service = AuthService::new(auth_id_rev, node_did.clone(), 3600, 60, None, rev_resolver);
    let ch3 = rev_service.issue_challenge(None);
    let sig3 =
        temp_id.sign_json(&gateway_session_assertion(&node_did, &ch3.nonce, &master_did)).unwrap();
    let err = rev_service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: delegation.clone(),
            nonce: ch3.nonce,
            signature: sig3,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "delegated key is in master revoked_keys list");

    // 7b. The same key, listed by its hex public key, is refused too.
    let hex_resolver = Arc::new(MockAnchorResolver {
        resolvable: true,
        revoked: vec![
            RevokedKey::new(
                hex::encode(temp_id.public_key().as_bytes()),
                9_999_999_999,
                9_999_999_999,
                RevocationReason::Compromised,
            )
            .unwrap(),
        ],
    });
    let auth_id_hex = Identity::generate().unwrap();
    let hex_service = AuthService::new(auth_id_hex, node_did.clone(), 3600, 60, None, hex_resolver);
    let ch_hex = hex_service.issue_challenge(None);
    let sig_hex = temp_id
        .sign_json(&gateway_session_assertion(&node_did, &ch_hex.nonce, &master_did))
        .unwrap();
    let err = hex_service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: delegation.clone(),
            nonce: ch_hex.nonce,
            signature: sig_hex,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "delegated key is in master revoked_keys list");

    // 8. Expired delegation refused
    let ch4 = service.issue_challenge(None);
    let mut expired_delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        100,
        SCOPE_SESSION_AUTH.to_string(),
    )
    .unwrap();
    expired_delegation.expires_at_secs = now_secs() - 10;
    let sig4 =
        temp_id.sign_json(&gateway_session_assertion(&node_did, &ch4.nonce, &master_did)).unwrap();
    let err = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: expired_delegation,
            nonce: ch4.nonce,
            signature: sig4,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);

    // 9. Bad signature refused
    let ch5 = service.issue_challenge(None);
    let other_temp = Identity::generate().unwrap();
    let bad_sig = other_temp
        .sign_json(&gateway_session_assertion(&node_did, &ch5.nonce, &master_did))
        .unwrap();
    let err = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did,
            delegation,
            nonce: ch5.nonce,
            signature: bad_sig,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "invalid signature");
}

/// A caller that cannot canonicalize JSON (a browser) asks for the assertion
/// string in the challenge response, signs those exact bytes, and logs in.
#[tokio::test]
async fn challenge_returns_the_assertion_string_a_browser_signs_verbatim() {
    let auth_id = Identity::generate().unwrap();
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());
    let master_id = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master_id.public_key());
    let temp_id = Identity::generate().unwrap();
    let temp_did = substrate::derive_did_key(&temp_id.public_key());

    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });
    let service = AuthService::new(auth_id, node_did.clone(), 3600, 60, None, resolver);

    let challenge = service.issue_challenge(Some(&master_did));
    let assertion = challenge.assertion.expect("assertion present when master_did is given");
    // It is exactly the canonical form of `gateway_session_assertion`.
    let expected = serde_json::to_string(&substrate::canonicalize_json_value(
        &gateway_session_assertion(&node_did, &challenge.nonce, &master_did),
    ))
    .unwrap();
    assert_eq!(assertion, expected);

    // Sign the bytes as given -- no local canonicalization -- z-base-32 encoded.
    let signature = z32::encode(&temp_id.sign(assertion.as_bytes()).to_bytes());
    let delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        7200,
        SCOPE_SESSION_AUTH.to_string(),
    )
    .unwrap();

    let res = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did,
            delegation,
            nonce: challenge.nonce,
            signature,
        })
        .await
        .unwrap();
    assert_eq!(res.person_did, master_did);

    // A challenge with no master_did carries no assertion.
    assert!(service.issue_challenge(None).assertion.is_none());
}

#[tokio::test]
async fn methods_list_local_only_when_a_key_directory_is_set() {
    let node_did = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });

    let service_no_local = AuthService::new(
        Identity::generate().unwrap(),
        node_did.clone(),
        3600,
        60,
        None,
        resolver.clone(),
    );
    assert!(!service_no_local.methods().methods.contains(&AUTH_METHOD_LOCAL.to_string()));

    let temp = tempdir().unwrap();
    let service_with_local = AuthService::new(
        Identity::generate().unwrap(),
        node_did,
        3600,
        60,
        Some(temp.path().to_path_buf()),
        resolver,
    );
    assert!(service_with_local.methods().methods.contains(&AUTH_METHOD_LOCAL.to_string()));
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "linear auth http interface endpoint scenarios")]
async fn http_interface_endpoints_and_unknown_method() {
    let auth_id = Identity::generate().unwrap();
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());

    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });

    let temp = tempdir().unwrap();
    let alice_id = Identity::generate().unwrap();
    let alice_did = substrate::derive_did_key(&alice_id.public_key());
    fs::write(temp.path().join("alice.key"), alice_id.to_bytes()).unwrap();

    let service = Arc::new(AuthService::new(
        auth_id,
        node_did,
        3600,
        60,
        Some(temp.path().to_path_buf()),
        resolver,
    ));

    // Methods endpoint (with CORS origin)
    let req = HttpRequest {
        method: "GET".to_string(),
        path: "/_syneroym/session/methods".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/methods".to_string(),
        path_params: vec![],
        headers: vec![("origin".to_string(), "http://web.localhost:7960".to_string())],
        body: vec![],
        caller: None,
    };
    let resp = service.handle_request(req, None).await.unwrap();
    assert_eq!(resp.status, 200);

    // CORS origin echo on methods endpoint (Finding 12)
    let allow_origin =
        resp.headers.iter().find(|(k, _)| k == "access-control-allow-origin").unwrap();
    assert_eq!(allow_origin.1, "http://web.localhost:7960");
    let allow_cred =
        resp.headers.iter().find(|(k, _)| k == "access-control-allow-credentials").unwrap();
    assert_eq!(allow_cred.1, "true");

    // Unknown method -> 400 (Seam 1)
    let bad_login_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/login".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/login".to_string(),
        path_params: vec![],
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: serde_json::to_vec(&json!({"method": "oauth-unknown"})).unwrap(),
        caller: None,
    };
    let bad_resp = service.handle_request(bad_login_req, None).await.unwrap();
    assert_eq!(bad_resp.status, 400);

    // Missing method -> 400 (Finding 26)
    let missing_method_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/login".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/login".to_string(),
        path_params: vec![],
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: serde_json::to_vec(&json!({"identity": "alice"})).unwrap(),
        caller: None,
    };
    let missing_resp = service.handle_request(missing_method_req, None).await.unwrap();
    assert_eq!(missing_resp.status, 400);

    // Local login via HTTP (same-machine CLI caller, no Origin header)
    let local_login_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/login".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/login".to_string(),
        path_params: vec![],
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: serde_json::to_vec(&json!({"method": "local", "identity": "alice"})).unwrap(),
        caller: None,
    };
    let node_caller = common::node_caller(&service);
    let login_resp = service.handle_request(local_login_req, Some(node_caller)).await.unwrap();
    assert_eq!(login_resp.status, 200);

    let cookie_header = login_resp.headers.iter().find(|(k, _)| k == "set-cookie").unwrap();
    assert!(cookie_header.1.contains("syneroym_session="));

    let grant: syneroym_auth::LoginResponse = serde_json::from_slice(&login_resp.body).unwrap();
    assert_eq!(grant.person_did, alice_did);

    // Whoami endpoint with cookie reports auth = local (Finding 22)
    let whoami_req = HttpRequest {
        method: "GET".to_string(),
        path: "/_syneroym/session/whoami".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/whoami".to_string(),
        path_params: vec![],
        headers: vec![("cookie".to_string(), format!("syneroym_session={}", grant.token))],
        body: vec![],
        caller: None,
    };
    let whoami_resp = service.handle_request(whoami_req, None).await.unwrap();
    assert_eq!(whoami_resp.status, 200);
    let whoami_data: syneroym_auth::WhoamiResponse =
        serde_json::from_slice(&whoami_resp.body).unwrap();
    assert_eq!(whoami_data.person_did, alice_did);
    assert_eq!(whoami_data.auth, "local");

    // Whoami endpoint with Authorization Bearer
    let whoami_bearer_req = HttpRequest {
        method: "GET".to_string(),
        path: "/_syneroym/session/whoami".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/whoami".to_string(),
        path_params: vec![],
        headers: vec![("authorization".to_string(), format!("Bearer {}", grant.token))],
        body: vec![],
        caller: None,
    };
    let whoami_bearer_resp = service.handle_request(whoami_bearer_req, None).await.unwrap();
    assert_eq!(whoami_bearer_resp.status, 200);

    // Refresh endpoint
    let refresh_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/refresh".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/refresh".to_string(),
        path_params: vec![],
        headers: vec![("cookie".to_string(), format!("syneroym_session={}", grant.token))],
        body: vec![],
        caller: None,
    };
    let refresh_resp = service.handle_request(refresh_req, None).await.unwrap();
    assert_eq!(refresh_resp.status, 200);

    // Logout endpoint
    let logout_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/logout".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/logout".to_string(),
        path_params: vec![],
        headers: vec![("cookie".to_string(), format!("syneroym_session={}", grant.token))],
        body: vec![],
        caller: None,
    };
    let logout_resp = service.handle_request(logout_req, None).await.unwrap();
    assert_eq!(logout_resp.status, 200);
    let logout_cookie = logout_resp.headers.iter().find(|(k, _)| k == "set-cookie").unwrap();
    assert!(logout_cookie.1.contains("Max-Age=0"));

    // After logout, token fails whoami (Finding 1)
    let whoami_after_logout = HttpRequest {
        method: "GET".to_string(),
        path: "/_syneroym/session/whoami".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/whoami".to_string(),
        path_params: vec![],
        headers: vec![("cookie".to_string(), format!("syneroym_session={}", grant.token))],
        body: vec![],
        caller: None,
    };
    let after_resp = service.handle_request(whoami_after_logout, None).await.unwrap();
    assert_eq!(after_resp.status, 401);
}

#[tokio::test]
async fn challenge_issued_for_one_master_cannot_be_used_with_delegation_for_another() {
    let auth_id = Identity::generate().unwrap();
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());
    let master_id_1 = Identity::generate().unwrap();
    let master_did_1 = substrate::derive_did_key(&master_id_1.public_key());
    let master_id_2 = Identity::generate().unwrap();
    let temp_id = Identity::generate().unwrap();
    let temp_did = substrate::derive_did_key(&temp_id.public_key());

    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });
    let service = AuthService::new(auth_id, node_did.clone(), 3600, 60, None, resolver);

    // 1. Issue challenge specifically naming master 1
    let challenge = service.issue_challenge(Some(&master_did_1));
    let assertion = challenge.assertion.expect("assertion present");

    // 2. Browser signs assertion for master 1
    let signature = z32::encode(&temp_id.sign(assertion.as_bytes()).to_bytes());

    // 3. But login presents delegation from master 2
    let delegation_from_master_2 = DelegationCertificate::issue(
        &master_id_2,
        temp_id.public_key(),
        7200,
        SCOPE_SESSION_AUTH.to_string(),
    )
    .unwrap();

    // 4. Verification fails because auth service recomputes assertion from master
    //    2's DID
    let err = service
        .login_delegated_key(&DelegatedKeyLoginParams {
            temp_did,
            delegation: delegation_from_master_2,
            nonce: challenge.nonce,
            signature,
        })
        .await
        .unwrap_err();
    assert_eq!(err.0, 401);
    assert_eq!(err.1, "invalid signature");
}

#[tokio::test]
async fn local_login_refused_when_origin_header_is_present() {
    let auth_id = Identity::generate().unwrap();
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());
    let temp = tempdir().unwrap();
    let alice_id = Identity::generate().unwrap();
    fs::write(temp.path().join("alice.key"), alice_id.to_bytes()).unwrap();

    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });
    let service =
        AuthService::new(auth_id, node_did, 3600, 60, Some(temp.path().to_path_buf()), resolver);

    // Request with Origin header must be refused with 403
    let req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/login".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/login".to_string(),
        path_params: vec![],
        headers: vec![
            ("content-type".to_string(), "application/json".to_string()),
            ("origin".to_string(), "http://evil.localhost:7660".to_string()),
        ],
        body: serde_json::to_vec(&serde_json::json!({
            "method": "local",
            "identity": "alice"
        }))
        .unwrap(),
        caller: None,
    };
    let resp = service.handle_request(req, Some(common::node_caller(&service))).await.unwrap();
    assert_eq!(resp.status, 403);

    // Same request without Origin header succeeds
    let cli_req = HttpRequest {
        method: "POST".to_string(),
        path: "/_syneroym/session/login".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/login".to_string(),
        path_params: vec![],
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: serde_json::to_vec(&serde_json::json!({
            "method": "local",
            "identity": "alice"
        }))
        .unwrap(),
        caller: None,
    };
    let cli_resp =
        service.handle_request(cli_req, Some(common::node_caller(&service))).await.unwrap();
    assert_eq!(cli_resp.status, 200);
}

#[tokio::test]
async fn configured_allowed_origins_are_reflected_in_cors() {
    let auth_id = Identity::generate().unwrap();
    let node_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&node_id.public_key());
    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });
    let service = AuthService::new(auth_id, node_did, 3600, 60, None, resolver)
        .with_allowed_origins(vec!["https://hub.example.com".to_string()]);

    let req_allowed = HttpRequest {
        method: "OPTIONS".to_string(),
        path: "/_syneroym/session/challenge".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/challenge".to_string(),
        path_params: vec![],
        headers: vec![("origin".to_string(), "https://hub.example.com".to_string())],
        body: vec![],
        caller: None,
    };
    let resp_allowed = service.handle_request(req_allowed, None).await.unwrap();
    assert_eq!(resp_allowed.status, 204);
    assert_eq!(
        resp_allowed
            .headers
            .iter()
            .find(|(k, _)| k == "access-control-allow-origin")
            .map(|(_, v)| v.as_str()),
        Some("https://hub.example.com")
    );

    let req_disallowed = HttpRequest {
        method: "OPTIONS".to_string(),
        path: "/_syneroym/session/challenge".to_string(),
        query: "".to_string(),
        route: "/_syneroym/session/challenge".to_string(),
        path_params: vec![],
        headers: vec![("origin".to_string(), "https://evil.com".to_string())],
        body: vec![],
        caller: None,
    };
    let resp_disallowed = service.handle_request(req_disallowed, None).await.unwrap();
    assert_eq!(resp_disallowed.status, 204);
    assert!(
        resp_disallowed.headers.iter().find(|(k, _)| k == "access-control-allow-origin").is_none()
    );
}

#[tokio::test]
async fn login_after_logout_gets_a_token_that_is_not_logged_out() {
    let auth_id = Identity::generate().unwrap();
    let node_did = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let master_id = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master_id.public_key());
    let temp_id = Identity::generate().unwrap();
    let temp_did = substrate::derive_did_key(&temp_id.public_key());
    let resolver = Arc::new(MockAnchorResolver { resolvable: true, revoked: vec![] });
    let service = AuthService::new(auth_id, node_did.clone(), 3600, 60, None, resolver);
    let delegation = DelegationCertificate::issue(
        &master_id,
        temp_id.public_key(),
        7200,
        SCOPE_SESSION_AUTH.to_string(),
    )
    .unwrap();

    let login = || async {
        let nonce = service.issue_challenge(None).nonce;
        let signature =
            temp_id.sign_json(&gateway_session_assertion(&node_did, &nonce, &master_did)).unwrap();
        let params = DelegatedKeyLoginParams {
            temp_did: temp_did.clone(),
            delegation: delegation.clone(),
            nonce,
            signature,
        };
        service.login_delegated_key(&params).await.unwrap().token
    };

    let first = login().await;
    service.record_logout(&first);
    let second = login().await;

    assert_ne!(first, second);
    assert!(service.whoami(&first).is_err());
    assert_eq!(service.whoami(&second).unwrap().person_did, master_did);
}
