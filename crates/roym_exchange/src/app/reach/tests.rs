use serde_json::json;
use syneroym_roym_core::method::exchange::ExchangeSettings;

use super::{JobKind, ReachWant, default_reach};

fn settings() -> ExchangeSettings {
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": [],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "status_cache_secs": 900
    }))
    .unwrap()
}

fn want(inbox_address: Option<&str>) -> ReachWant<'_> {
    ReachWant {
        issuer: "did:key:hWanter",
        inbox_address,
        closes_at_secs: 2_000,
        issued_at_secs: 1_000,
        now_secs: 1_100,
    }
}

#[test]
fn default_reach_notifies_the_other_side_and_forwards_wants() {
    let settings = settings();
    let offering = default_reach(&want(Some("did:key:hInbox")), 0, &settings, JobKind::Offering);
    assert!(offering.notify_wanter);
    assert!(!offering.notify_offerer);
    assert!(!offering.forward_to_friends);

    let want_job = default_reach(&want(Some("did:key:hInbox")), 9, &settings, JobKind::Want);
    assert!(!want_job.notify_wanter);
    assert!(want_job.notify_offerer);
    assert!(want_job.forward_to_friends);
}
