//! `deposit` answers a `stored` receipt signed by the mailbox's node key.

use std::sync::Arc;

use serde_json::{from_value, json};
use syneroym_core::{
    config::MailboxRole,
    mailbox::{METHOD_DEPOSIT, METHOD_REGISTER},
};
use syneroym_identity::Identity;
use syneroym_mailbox_format::{Receipt, StoredFacts};
use tempfile::tempdir;

use super::{HOST, invocation, node_did, test_service};
use crate::{
    service::MailboxService,
    test_support::{Anchors, Member, record, sealed_deposit},
};

#[tokio::test]
async fn a_deposit_answers_a_receipt_signed_by_the_node_key() {
    let (_dir, service, anchors) = test_service(MailboxRole::default());
    let sender = Member::new(3600);
    let receiver = Member::new(3600);
    anchors.publish(&sender.service_id());
    anchors.publish(&receiver.service_id());
    let now = syneroym_passport::now_secs();

    let rec = record(&receiver, node_did());
    let reg = invocation(METHOD_REGISTER, json!({ "record": rec }), receiver.caller());
    service.dispatch_at(reg, now).await.unwrap();

    let dep = sealed_deposit(&sender, &receiver, 3600, now).deposit;
    let facts = StoredFacts::for_deposit(node_did(), &sender.service_id(), &dep);

    let first = invocation(METHOD_DEPOSIT, json!(dep), sender.caller());
    let first = service.dispatch_at(first, now).await.unwrap();
    let first: Receipt = from_value(first.payload).unwrap();
    assert_eq!(first.verify_stored(&facts), Ok(now));

    let second = invocation(METHOD_DEPOSIT, json!(dep), sender.caller());
    let second = service.dispatch_at(second, now + 10).await.unwrap();
    let second: Receipt = from_value(second.payload).unwrap();
    assert_eq!(serde_json::to_value(&second).unwrap(), serde_json::to_value(&first).unwrap());
}

#[test]
fn opening_with_a_key_that_is_not_the_nodes_key_fails() {
    let dir = tempdir().unwrap();
    let anchors = Arc::new(Anchors::new());
    let wrong = Arc::new(Identity::generate().unwrap());
    let err = MailboxService::open(&MailboxRole::default(), dir.path(), &HOST, wrong, anchors)
        .unwrap_err();
    assert!(err.to_string().contains("the mailbox node key is not the key of node DID"));
}
