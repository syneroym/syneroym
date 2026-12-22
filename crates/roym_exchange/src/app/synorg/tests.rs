use syneroym_roym_core::{
    area::Area,
    method::exchange::{ExchangeInfoOutput, MatchingCounts, PolicyMode, PublishingPolicy},
    safety::PublicationLimits,
    store,
    testing::TestHost,
};

use super::{ExchangeSettingsInput, info};
use crate::app::{SETTINGS, SETTINGS_KEY, counts};

#[test]
fn exchange_info_without_matching_counts_still_reads_with_zeroes() {
    let value = serde_json::json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": [],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "policy": { "mode": "open" }
    });
    let info: ExchangeInfoOutput = serde_json::from_value(value).unwrap();
    assert_eq!(info.matching, MatchingCounts::default());
}

#[tokio::test]
async fn exchange_info_reports_the_matching_counts() {
    let host = TestHost::default();
    let settings: syneroym_roym_core::method::exchange::ExchangeSettings =
        serde_json::from_value(serde_json::json!({
            "name": "Guild", "rules": "r", "area": [], "categories": [],
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": { "mode": "open" },
            "status_cache_secs": 900
        }))
        .unwrap();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    let counts = MatchingCounts {
        wants_cut: 2,
        offerings_cut: 3,
        notifications_cut: 4,
        notifications_oversize: 5,
        notifications_evicted: 6,
        dropped_stale: 7,
        daily_limited: 8,
        jobs_dropped: 9,
        notifications_stopped: 10,
    };
    counts::save(&host, &counts).await.unwrap();
    let out = info(&host, syneroym_roym_core::method::WireNoParams {}).await.unwrap().unwrap();
    assert_eq!(out.matching, counts);
}

#[test]
fn exchange_settings_input_matches_settings_fields() {
    let input = ExchangeSettingsInput {
        name: "Test SynOrg".to_string(),
        rules: "Be nice".to_string(),
        area: vec![Area::Circle { lat_e6: 10_000_000, lon_e6: 20_000_000, radius_m: 5000 }],
        categories: vec!["repair".to_string()],
        support_contact: "contact@example.com".to_string(),
        dispute_path: "disputes".to_string(),
        retention_secs: 86400,
        publication_limits: PublicationLimits { window_secs: 3600, max_per_window: 10 },
        policy: PublishingPolicy { mode: PolicyMode::Open, authorities: Vec::new() },
        status_cache_secs: 900,
        friends: Vec::new(),
    };
    let input_json = serde_json::to_value(&input).unwrap();
    let settings = input.into_settings();
    let settings_json = serde_json::to_value(&settings).unwrap();
    let mut expected = input_json;
    expected.as_object_mut().unwrap().remove("policy");
    expected["policy"] = settings_json["policy"].clone();
    assert_eq!(expected, settings_json);
    assert!(settings.validate().is_ok());
}
