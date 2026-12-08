use syneroym_core::mailbox::AckEntry;
use syneroym_mailbox_format::{Deposit, Receipt, StoredFacts, open};

use crate::{
    record::CheckedRecord,
    store::MailboxStore,
    test_support::{Member, record, sealed_deposit, small_limits, test_key},
};

const NODE_DID: &str = "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";

fn facts_of(store: &MailboxStore, sender: &Member, deposit: &Deposit) -> StoredFacts {
    StoredFacts::for_deposit(store.mailbox_did(), &sender.service_id(), deposit)
}

#[test]
fn an_identical_repeat_while_queued_answers_the_same_json() {
    let store = crate::test_support::store_with(small_limits());
    let sender = Member::new(3600);
    let receiver = Member::new(3600);
    let now = receiver.cert.issued_at_secs + 10;
    let rec = record(&receiver, NODE_DID);
    let checked = CheckedRecord::check(&rec, &receiver.instance(), NODE_DID, now).unwrap();
    store.register(&receiver.instance(), &checked, now).unwrap();

    let dep = sealed_deposit(&sender, &receiver, 3600, now).deposit;
    let first = store.deposit(&sender.service_id(), &dep, now).unwrap().receipt;
    let second = store.deposit(&sender.service_id(), &dep, now + 10).unwrap().receipt;

    assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&second).unwrap());
    let facts = facts_of(&store, &sender, &dep);
    assert_eq!(first.verify_stored(&facts), Ok(now));
}

#[test]
fn a_signed_stored_receipt_survives_a_reopen_with_the_same_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mailbox.db");
    let key = test_key();
    let sender = Member::new(3600);
    let receiver = Member::new(3600);
    let now = receiver.cert.issued_at_secs + 10;
    let dep = sealed_deposit(&sender, &receiver, 3600, now).deposit;

    let deposited = {
        let store = MailboxStore::open(&path, small_limits(), None, key.clone()).unwrap();
        let rec = record(&receiver, NODE_DID);
        let checked = CheckedRecord::check(&rec, &receiver.instance(), NODE_DID, now).unwrap();
        store.register(&receiver.instance(), &checked, now).unwrap();
        // The receipt is signed with the store's own key, which the reopened
        // store has again.
        let out = store.deposit(&sender.service_id(), &dep, now).unwrap();
        let facts = facts_of(&store, &sender, &dep);
        assert_eq!(out.receipt.verify_stored(&facts), Ok(now));
        out.receipt
    };

    let reopened = MailboxStore::open(&path, small_limits(), None, key).unwrap();
    let facts = facts_of(&reopened, &sender, &dep);
    let status = reopened.status(&sender.service_id(), &[dep.deposit_id], now + 20).unwrap();
    assert_eq!(status[0].receipt, deposited);
    assert_eq!(status[0].receipt.verify_stored(&facts), Ok(now));

    let repeat = reopened.deposit(&sender.service_id(), &dep, now + 30).unwrap().receipt;
    assert_eq!(repeat, deposited);
    assert_eq!(repeat.verify_stored(&facts), Ok(now));
}

#[test]
fn a_receipt_row_with_broken_json_answers_an_unsigned_stored_receipt() {
    let store = crate::test_support::store_with(small_limits());
    let sender = Member::new(3600);
    let receiver = Member::new(3600);
    let now = receiver.cert.issued_at_secs + 10;
    let rec = record(&receiver, NODE_DID);
    let checked = CheckedRecord::check(&rec, &receiver.instance(), NODE_DID, now).unwrap();
    store.register(&receiver.instance(), &checked, now).unwrap();

    let dep = sealed_deposit(&sender, &receiver, 3600, now).deposit;
    store.deposit(&sender.service_id(), &dep, now).unwrap();
    store
        .lock()
        .execute(
            "UPDATE receipts SET receipt_json = 'not json' WHERE deposit_id = ?1",
            [dep.deposit_id.to_string()],
        )
        .unwrap();

    let again = store.deposit(&sender.service_id(), &dep, now + 10).unwrap().receipt;
    assert_eq!(again, Receipt::Stored { at_secs: now, proof: None });
}

#[test]
fn a_repeat_after_ack_answers_the_final_receipt_as_before() {
    // The signed `stored` receipt does not outlive delivery: the mailbox
    // replaces it with the receiver's final one.
    let store = crate::test_support::store_with(small_limits());
    let sender = Member::new(3600);
    let receiver = Member::new(3600);
    let now = receiver.cert.issued_at_secs + 10;
    let rec = record(&receiver, NODE_DID);
    let checked = CheckedRecord::check(&rec, &receiver.instance(), NODE_DID, now).unwrap();
    store.register(&receiver.instance(), &checked, now).unwrap();

    let sealed = sealed_deposit(&sender, &receiver, 3600, now);
    store.deposit(&sender.service_id(), &sealed.deposit, now).unwrap();
    let claimed = store.claim(&receiver.instance(), 10, now).unwrap();
    let opened = open(
        &receiver.mailbox,
        &receiver.service_id(),
        &claimed.messages[0].deposit_id,
        &claimed.messages[0].sealed,
        syneroym_mailbox_format::OpenPolicy { max_ttl_secs: 86400, max_clock_skew_secs: 3600 },
        now,
    )
    .unwrap();
    let delivered = opened.sign_delivered(&receiver.instance, &receiver.cert, now).unwrap();
    store
        .ack(
            &receiver.instance(),
            &[AckEntry {
                sender: sender.service_id(),
                deposit_id: sealed.deposit.deposit_id,
                receipt: delivered.clone(),
            }],
            now,
        )
        .unwrap();

    let repeat = store.deposit(&sender.service_id(), &sealed.deposit, now + 10).unwrap().receipt;
    assert_eq!(repeat, delivered);
}
