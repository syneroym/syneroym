use serde_json::Value;
use syneroym_roym_core::{
    area::{self, Area, MAX_NAMED_LABEL_LEN},
    browse::{self, AreaMatch, BrowseQuery, Skip},
    clock,
    deal::LocalText,
    image::{ImageRef, MediaType},
    intent::{
        AcceptEntry, Acceptance, AddressDisclosure, AttributeValue, Budget, DEFAULT_INSTANT_CAP,
        GiveEntry, IntentKind, IntentPayload, IntentStatus, IntentTranslation, LocationTerms,
        MAX_CATEGORIES, MAX_CATEGORY_LEN, MAX_SUMMARY_LEN, MAX_TITLE_LEN, PaymentModel, Price,
        ServiceLocation, Variant, WantTerms,
        attributes::{
            AttributeScalar, MAX_ATTRIBUTE_VALUE_LEN, MAX_ATTRIBUTES, MAX_VARIANT_ATTRIBUTES,
        },
        derive_intent_id,
        variants::MAX_VARIANTS,
    },
    lang::{LangTag, MAX_TRANSLATIONS},
    store,
    storefront::MAX_SHOP_NAME_LEN,
    taxonomy,
    testing::TestHost,
    transaction::TimeWindow,
};

use super::{build_index_rows, index_text, search_index_key};

fn signed_envelope(
    payload: &IntentPayload,
    key: &syneroym_identity::Identity,
    issued_at: u64,
) -> String {
    let issuer = syneroym_identity::substrate::derive_did_key(&key.public_key());
    let draft = syneroym_roym_core::record::RecordDraft {
        version: syneroym_roym_core::intent::INTENT_VERSION,
        record_type: syneroym_roym_core::record::RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: serde_json::to_value(payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        syneroym_roym_core::record::Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

pub(in crate::app) fn sample_payload() -> IntentPayload {
    IntentPayload {
        intent_id: derive_intent_id("did:key:zIssuer", IntentKind::Offer, "pipe-fix").unwrap(),
        kind: IntentKind::Offer,
        slug: "pipe-fix".to_string(),
        title: "नल वाला".to_string(),
        summary: "काम अच्छा".to_string(),
        lang: LangTag::parse("hi").unwrap(),
        translations: vec![IntentTranslation {
            lang: LangTag::parse("en").unwrap(),
            title: "Tap fixer".to_string(),
            summary: "Good work".to_string(),
            includes: None,
            excludes: None,
            prerequisites: None,
        }],
        categories: vec!["plumbing".to_string(), "repair".to_string()],
        conversation_address: "did:key:zListingOwnerConv".to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "INR".to_string(),
            model: PaymentModel::PerHour,
            amount_minor: Some(50000),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: vec![AcceptEntry::Currency {
            methods: vec!["cash".to_string()],
            payee: "A. Plumber".to_string(),
        }],
        product: None,
        service: None,
        location: None,
        relationship: None,
        service_record: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want: None,
    }
}

#[test]
fn index_text_joins_title_summary_categories_translations() {
    let payload = sample_payload();
    let text = index_text(&payload, None);
    assert_eq!(text, "नल वाला काम अच्छा plumbing repair Tap fixer Good work");
}

#[test]
fn browse_index_row_serializes_its_columns() {
    let mut payload = sample_payload();
    payload.categories = vec!["kurta".to_string()];
    payload.attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".into()),
    }];
    let rows = build_index_rows(&payload, "rec_1", "did:key:zIssuer", 10, 20, None, (5, 50, None));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].columns.categories, "|kurta|");
    assert_eq!(rows[0].columns.attr_tokens, "|fabric=cotton|");
    assert_eq!(rows[0].columns.price_currency.as_deref(), Some("INR"));
    assert_eq!(rows[0].browse.categories, vec!["kurta"]);

    let json_bytes = serde_json::to_vec(&rows[0]).unwrap();
    let value: Value = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(value["categories"], "|kurta|");
    assert_eq!(value["intent_id"], payload.intent_id);
}

#[test]
fn measure_largest_index_row() {
    let mut payload = sample_payload();
    payload.title = "t".repeat(MAX_TITLE_LEN);
    payload.summary = "x".repeat(MAX_SUMMARY_LEN);
    payload.translations = ["en", "ta", "bn", "mr"]
        .into_iter()
        .take(MAX_TRANSLATIONS)
        .map(|tag| IntentTranslation {
            lang: LangTag::parse(tag).unwrap(),
            title: "t".repeat(MAX_TITLE_LEN),
            summary: "x".repeat(MAX_SUMMARY_LEN),
            includes: None,
            excludes: None,
            prerequisites: None,
        })
        .collect();
    payload.categories = (0..MAX_CATEGORIES)
        .map(|i| format!("{i:02}-{}", "c".repeat(MAX_CATEGORY_LEN - 3)))
        .collect();
    payload.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: (0..8)
            .map(|i| Area::Named {
                label: format!("l{i}-{}", "a".repeat(MAX_NAMED_LABEL_LEN - 3)),
                code: None,
            })
            .collect(),
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    payload.images = vec![ImageRef {
        hash: "a".repeat(64),
        media_type: MediaType::Jpeg,
        width: 100,
        height: 100,
        bytes: 1_000,
        thumb_hash: "b".repeat(64),
        alt: String::new(),
        lang: None,
    }];
    payload.attributes = (0..MAX_ATTRIBUTES)
        .map(|i| AttributeValue {
            code: format!("attr-{i:02}"),
            value: AttributeScalar::Text("v".repeat(MAX_ATTRIBUTE_VALUE_LEN)),
        })
        .collect();
    payload.variants = (0..MAX_VARIANTS)
        .map(|v| Variant {
            variant_id: format!("v{v:02}"),
            label: LocalText {
                lang: LangTag::parse("en").unwrap(),
                text: format!("Variant {v:02}"),
                translations: Vec::new(),
            },
            attributes: (0..MAX_VARIANT_ATTRIBUTES)
                .map(|a| AttributeValue {
                    code: format!("a{a}"),
                    value: AttributeScalar::Text("y".repeat(MAX_ATTRIBUTE_VALUE_LEN)),
                })
                .collect(),
            amount_minor: 100_000 + v as i64,
            sku: None,
        })
        .collect();
    let shop_name = "s".repeat(MAX_SHOP_NAME_LEN);
    let rows = build_index_rows(
        &payload,
        "rec_large",
        "did:key:zIssuer",
        10,
        20,
        Some(&shop_name),
        (1, 999, None),
    );
    let len = serde_json::to_vec(&rows[0]).unwrap().len();
    eprintln!("largest BrowseIndexRow: {len} bytes (x 800 = {} bytes)", len * 800);
    assert!(len > 55_000 && len <= 65_536, "unexpected largest BrowseIndexRow size: {len} bytes");
}

pub(in crate::app) fn sample_want_payload(intent_id: &str, closes_at_secs: u64) -> IntentPayload {
    let mut payload = sample_payload();
    payload.intent_id = intent_id.to_string();
    payload.kind = IntentKind::Want;
    payload.slug = format!("want-{intent_id}");
    payload.title = "Carpenter needed".to_string();
    payload.summary = "Fix two doors.".to_string();
    payload.categories = vec!["carpentry".to_string()];
    payload.price = None;
    payload.accepts.clear();
    payload.location = None;
    payload.want = Some(WantTerms {
        description: LocalText::plain(LangTag::parse("en").unwrap(), "Fix two doors"),
        required_attributes: Vec::new(),
        area: Area::Named { label: "Kothrud".to_string(), code: None },
        window: TimeWindow { earliest_secs: 1_000, latest_secs: closes_at_secs },
        closes_at_secs,
        gives: vec![GiveEntry::Currency { methods: Vec::new() }],
        budget: Some(Budget { currency: "INR".to_string(), max_minor: 50_000 }),
    });
    payload
}

#[test]
fn a_wants_index_row_holds_its_area_kind_budget_and_close_time() {
    let want = sample_want_payload("int_want_row", 5_000);
    let rows = build_index_rows(&want, "rec_want", "did:key:zWanter", 10, 20, None, (0, 500, None));
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.columns.kind, IntentKind::Want);
    assert_eq!(row.closes_at_secs, 5_000);
    assert_eq!(row.area_label.as_deref(), Some("kothrud"));
    assert_eq!(row.area, Some(Area::Named { label: "Kothrud".to_string(), code: None }));
    assert_eq!(row.columns.price_currency.as_deref(), Some("INR"));
    assert_eq!(row.columns.price_min_minor, Some(50_000));
    assert_eq!(row.columns.price_max_minor, Some(50_000));

    let offering = sample_payload();
    let rows =
        build_index_rows(&offering, "rec_offer", "did:key:zOfferer", 10, 20, None, (0, 500, None));
    assert_eq!(rows[0].columns.kind, IntentKind::Offer);
    assert_eq!(rows[0].closes_at_secs, (1u64 << 53) - 1);
}

#[test]
fn index_rows_carry_inbox_address_notify_want_query_and_members_of() {
    use syneroym_roym_core::{
        intent::{OpenTo, RelationshipTerms},
        matching::query_for_want,
    };

    let mut want = sample_want_payload("int_want_fields", 5_000);
    want.inbox_address = Some("did:key:zInbox".to_string());
    let rows = build_index_rows(&want, "rec_w", "did:key:zWanter", 10, 20, None, (0, 500, None));
    assert_eq!(rows[0].inbox_address.as_deref(), Some("did:key:zInbox"));
    assert!(rows[0].notify);
    assert_eq!(rows[0].want_query, Some(query_for_want(&want)));
    assert_eq!(rows[0].members_of, None);

    let mut offer = sample_payload();
    offer.inbox_address = Some("did:key:zInbox".to_string());
    offer.relationship = Some(RelationshipTerms {
        open_to: OpenTo::Members,
        member_of: Some("did:key:zGuild".to_string()),
    });
    let rows = build_index_rows(&offer, "rec_o", "did:key:zOfferer", 10, 20, None, (0, 500, None));
    assert!(rows[0].notify);
    assert_eq!(rows[0].members_of.as_deref(), Some("did:key:zGuild"));
    assert_eq!(rows[0].want_query, None);

    let plain = sample_payload();
    let rows = build_index_rows(&plain, "rec_o2", "did:key:zOfferer", 10, 20, None, (0, 500, None));
    assert!(!rows[0].notify);
    assert_eq!(rows[0].members_of, None);
}

#[test]
fn search_index_indexes_include_kind_and_notify() {
    let names: Vec<String> =
        crate::app::search_index_indexes().into_iter().map(|idx| idx.field_name).collect();
    assert!(names.contains(&"kind".to_string()));
    assert!(names.contains(&"notify".to_string()));
}

#[tokio::test]
async fn reindex_writes_the_new_index_fields() {
    use syneroym_roym_core::matching::query_for_want;

    use crate::app::{PUBLICATIONS, SEARCH_INDEX, publication_ops::PublicationRow};

    let key = syneroym_identity::Identity::from_bytes(&[11; 32]);
    let issuer = syneroym_identity::substrate::derive_did_key(&key.public_key());
    let now = clock::now_secs();
    let mut want = sample_want_payload("int_want_reindex", now + 86_400);
    want.slug = "want-reindex".to_string();
    want.intent_id =
        syneroym_roym_core::intent::derive_intent_id(&issuer, IntentKind::Want, &want.slug)
            .unwrap();
    want.inbox_address = Some("did:key:zInbox".to_string());
    let envelope = signed_envelope(&want, &key, now);
    let verdict = syneroym_roym_core::intent::verify_envelope(&envelope, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    let record_id = "rec_want_reindex";
    let host = TestHost::default();
    host.set_storage_row(
        PUBLICATIONS,
        record_id,
        &PublicationRow {
            envelope,
            record_id: record_id.to_string(),
            intent_id: want.intent_id.clone(),
            issuer,
            published_by: "did:key:zPublisher".to_string(),
            issued_at_secs: now,
            received_at_secs: now,
            shop_name: None,
            storefront_issued_at_secs: None,
        },
    );
    crate::app::search_ops::rebuild_search_index(&host, None).await.unwrap();
    let rows: Vec<super::BrowseIndexRow> =
        syneroym_roym_core::paging::query_all(&host, SEARCH_INDEX, None).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].inbox_address.as_deref(), Some("did:key:zInbox"));
    assert!(rows[0].notify);
    assert_eq!(rows[0].want_query, Some(query_for_want(&want)));
}

fn seed_published_rows(host: &TestHost, now: u64, wants: usize, offers: usize) {
    use crate::app::{PUBLICATIONS, SEARCH_INDEX, publication_ops::PublicationRow};
    let seed = |prefix: &str, count: usize, want: bool| {
        for i in 0..count {
            let id = format!("int_{prefix}_{i:05}");
            let payload = if want {
                sample_want_payload(&id, now + 86_400)
            } else {
                let mut payload = sample_payload();
                payload.intent_id = id.clone();
                payload
            };
            let record_id = format!("rec_{prefix}_{i:05}");
            for row in build_index_rows(
                &payload,
                &record_id,
                "did:key:zPublisher",
                now,
                now,
                None,
                (0, (1u64 << 53) - 1, None),
            ) {
                let key = search_index_key(&row.intent_id, row.area_index);
                host.set_storage_row(SEARCH_INDEX, &key, &row);
            }
            host.set_storage_row(
                PUBLICATIONS,
                &record_id,
                &PublicationRow {
                    envelope: "{}".to_string(),
                    record_id: record_id.clone(),
                    intent_id: payload.intent_id.clone(),
                    issuer: "did:key:zPublisher".to_string(),
                    published_by: "did:key:zPublisher".to_string(),
                    issued_at_secs: now,
                    received_at_secs: now,
                    shop_name: None,
                    storefront_issued_at_secs: None,
                },
            );
        }
    };
    seed("want", wants, true);
    seed("offer", offers, false);
}

#[tokio::test]
async fn the_kind_filter_keeps_one_kind_from_filling_the_read_limit() {
    use syneroym_roym_core::method::exchange::{ExchangeSettings, SearchInput};

    use crate::app::{SETTINGS, SETTINGS_KEY, browse_ops};

    let settings: ExchangeSettings = serde_json::from_value(serde_json::json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening", "carpentry"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "status_cache_secs": 900
    }))
    .unwrap();
    let now = clock::now_secs();

    let host = TestHost::default();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    seed_published_rows(&host, now, 1_500, 20);
    let out = browse_ops::browse(
        &host,
        SearchInput { query: serde_json::from_value(serde_json::json!({})).unwrap() },
    )
    .await
    .unwrap();
    assert_eq!(out.results.len(), 20, "all 20 offerings are found");
    assert!(!out.truncated.results, "wants do not crowd out the offering rows");

    let host2 = TestHost::default();
    store::ensure_coll(&host2, SETTINGS, &[]).await.unwrap();
    store::put_json(&host2, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    seed_published_rows(&host2, now, 20, 1_500);
    let out = browse_ops::browse(
        &host2,
        SearchInput {
            query: serde_json::from_value(serde_json::json!({ "kind": "want" })).unwrap(),
        },
    )
    .await
    .unwrap();
    assert_eq!(out.results.len(), 20, "all 20 wants are found");
    assert!(!out.truncated.results, "offerings do not crowd out the want rows");
}

#[test]
fn refinement_keeps_one_row_with_the_better_score_and_remote_when_asked() {
    use super::{ScoredRow, refine_by_offering};

    let mut remote_payload = sample_payload();
    remote_payload.location = Some(LocationTerms {
        where_: ServiceLocation::Remote,
        service_area: Vec::new(),
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    let mut remote_row = build_index_rows(
        &remote_payload,
        "rec_remote",
        "did:key:zIssuer",
        10,
        20,
        None,
        (0, 999, None),
    )
    .remove(0);

    let circle = Area::Circle { lat_e6: 52_520_000, lon_e6: 13_405_000, radius_m: 5_000 };
    let mut local_payload = sample_payload();
    local_payload.intent_id = remote_row.intent_id.clone();
    local_payload.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: vec![circle.clone()],
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    let mut local_row = build_index_rows(
        &local_payload,
        "rec_local",
        "did:key:zIssuer",
        10,
        20,
        None,
        (0, 999, None),
    )
    .remove(0);
    let mut local_second = local_row.clone();
    local_second.area_index = 1;
    local_row.browse.remote = false;
    remote_row.browse.remote = true;

    let query: BrowseQuery = serde_json::from_value(serde_json::json!({
        "area": { "kind": "circle", "lat_e6": 52_520_000, "lon_e6": 13_405_000, "radius_m": 5_000 },
        "include_remote": true
    }))
    .unwrap();
    let refined = refine_by_offering(
        vec![
            ScoredRow { row: remote_row.clone(), score: Some(10.0) },
            ScoredRow { row: local_row.clone(), score: Some(5.0) },
            ScoredRow { row: local_second, score: Some(7.0) },
        ],
        &query,
    );
    assert_eq!(refined.len(), 1);
    assert_eq!(refined[0].1, AreaMatch::Geometric { area_index: 1 });
    assert_eq!(refined[0].2, Some(7.0), "the winning row keeps the better score");

    let only_remote =
        refine_by_offering(vec![ScoredRow { row: remote_row.clone(), score: Some(10.0) }], &query);
    assert_eq!(only_remote.len(), 1);
    assert_eq!(only_remote[0].1, AreaMatch::Remote);
    assert_eq!(only_remote[0].2, Some(10.0));

    let mut without_remote: BrowseQuery = query.clone();
    without_remote.include_remote = false;
    let dropped = refine_by_offering(
        vec![ScoredRow { row: remote_row.clone(), score: Some(10.0) }],
        &without_remote,
    );
    assert!(dropped.is_empty(), "a remote row needs include_remote");
    let items = taxonomy::base().unwrap();
    let bid = remote_row.browse.clone();
    assert_eq!(
        browse::item_area_match(&query, &bid, &[]),
        Some(AreaMatch::Remote),
        "the shared area rule reports remote"
    );
    assert!(!browse::evaluate(&without_remote, items, &bid, &[], Skip::Nothing, 30).is_match());
    assert_eq!(area::radius_m(&circle), Some(5_000));
}

#[tokio::test]
async fn relevance_without_text_reports_the_first_two_hundred_cut() {
    use syneroym_roym_core::method::exchange::{ExchangeSettings, SearchInput};

    use crate::app::{SETTINGS, SETTINGS_KEY, browse_ops};

    let settings: ExchangeSettings = serde_json::from_value(serde_json::json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "status_cache_secs": 900
    }))
    .unwrap();
    let now = clock::now_secs();
    let host = TestHost::default();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    seed_published_rows(&host, now, 0, 250);

    let out = browse_ops::browse(
        &host,
        SearchInput {
            query: serde_json::from_value(serde_json::json!({ "sort": "relevance" })).unwrap(),
        },
    )
    .await
    .unwrap();
    assert_eq!(out.results.len(), 20);
    assert!(out.truncated.results, "more than two hundred offerings were cut");
}
