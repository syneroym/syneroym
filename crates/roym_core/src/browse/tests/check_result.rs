use sha2::{Digest, Sha256};
use syneroym_signed_record::encode_base64url;

use super::{base_taxonomy, payload, variant};
use crate::{
    backup::bytes_to_hex,
    browse::{
        AreaMatch, AttributeFilter, BrowseQuery, BrowseResult, PriceFilter, ResultCheck,
        ResultThumb, ThumbSource, check_result,
    },
    deal::LocalText,
    image::{ImageRef, MediaType},
    intent::{
        AcceptEntry, IntentKind, IntentStatus, OfferingDealTerms, attributes::AttributeScalar,
    },
    lang::LangTag,
};

fn result(intent_id: &str) -> BrowseResult {
    BrowseResult {
        intent_id: intent_id.to_string(),
        record_id: "rec_x".to_string(),
        envelope: String::new(),
        issued_at_secs: 1_000,
        variant_ids: Vec::new(),
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

#[test]
fn check_result_takes_fields_from_the_payload() {
    let mut payload = payload(&["clothing"]);
    payload.intent_id = "int_payload".to_string();
    payload.title = "The signed title".to_string();
    let mut result = result("int_wrapper");
    result.variant_ids = vec!["ghost".to_string()];
    let query = BrowseQuery::default();
    let check = check_result(&query, base_taxonomy(), &payload, 1_000, &result, None, 1_000);
    assert_eq!(check.intent_id, "int_payload");
    assert_eq!(check.title, "The signed title");
    assert!(check.matches_query);
    assert!(check.variant_ids.is_empty());
    assert!(check.verified);
}

#[test]
fn check_result_flags_a_result_that_does_not_match() {
    let payload = payload(&["footwear"]);
    let query = BrowseQuery { category: Some("clothing".to_string()), ..BrowseQuery::default() };
    let check =
        check_result(&query, base_taxonomy(), &payload, 1_000, &result("int_x"), None, 1_000);
    assert!(!check.matches_query);
}

#[test]
fn check_result_drops_an_unknown_variant_id() {
    let mut payload = payload(&["clothing"]);
    let mut large = variant("l", 1_000);
    large.attributes = vec![super::attribute("size", AttributeScalar::Text("l".to_string()))];
    let mut medium = variant("m", 1_000);
    medium.attributes = vec![super::attribute("size", AttributeScalar::Text("m".to_string()))];
    payload.variants = vec![large, medium];
    let mut result = result("int_x");
    result.variant_ids = vec!["l".to_string(), "ghost".to_string()];
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &payload,
        1_000,
        &result,
        None,
        1_000,
    );
    assert_eq!(check.variant_ids, ["l"]);
}

#[test]
fn check_result_flags_a_thumbnail_that_does_not_hash() {
    let good = b"the signed thumbnail".to_vec();
    let hash = bytes_to_hex(&Sha256::digest(&good));
    let mut payload = payload(&["clothing"]);
    payload.images = vec![ImageRef {
        hash: "a".repeat(64),
        media_type: MediaType::Jpeg,
        width: 2,
        height: 2,
        bytes: 1,
        thumb_hash: hash.clone(),
        alt: String::new(),
        lang: None,
    }];
    let mut result = result("int_x");
    result.thumb = Some(ResultThumb {
        hash,
        source: ThumbSource::Exchange,
        data: Some(encode_base64url(b"another picture")),
    });
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &payload,
        1_000,
        &result,
        None,
        1_000,
    );
    assert!(!check.thumb_ok);
}

#[test]
fn check_result_accepts_a_thumbnail_that_hashes() {
    let good = b"the signed thumbnail".to_vec();
    let hash = bytes_to_hex(&Sha256::digest(&good));
    let mut payload = payload(&["clothing"]);
    payload.images = vec![ImageRef {
        hash: "a".repeat(64),
        media_type: MediaType::Jpeg,
        width: 2,
        height: 2,
        bytes: 1,
        thumb_hash: hash.clone(),
        alt: String::new(),
        lang: None,
    }];
    let mut result = result("int_x");
    result.thumb = Some(ResultThumb {
        hash,
        source: ThumbSource::Exchange,
        data: Some(encode_base64url(&good)),
    });
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &payload,
        1_000,
        &result,
        None,
        1_000,
    );
    assert!(check.thumb_ok);
}

#[test]
fn check_result_flags_a_want_a_draft_and_a_withdrawn_version() {
    let query = BrowseQuery::default();
    for payload in [
        {
            let mut payload = payload(&["clothing"]);
            payload.kind = IntentKind::Want;
            payload
        },
        {
            let mut payload = payload(&["clothing"]);
            payload.status = IntentStatus::Draft;
            payload
        },
        {
            let mut payload = payload(&["clothing"]);
            payload.status = IntentStatus::Withdrawn;
            payload
        },
    ] {
        let check =
            check_result(&query, base_taxonomy(), &payload, 1_000, &result("int_x"), None, 1_000);
        assert!(!check.matches_query);
    }
}

#[test]
fn check_result_keeps_a_size_filter_out_of_the_variant_list() {
    let mut payload = payload(&["clothing"]);
    let mut large = variant("l", 900);
    large.attributes = vec![super::attribute("size", AttributeScalar::Text("l".to_string()))];
    let mut small = variant("s", 400);
    small.attributes = vec![super::attribute("size", AttributeScalar::Text("s".to_string()))];
    payload.variants = vec![large, small];
    let query = BrowseQuery {
        attributes: vec![AttributeFilter::Eq {
            code: "size".to_string(),
            value: AttributeScalar::Text("l".to_string()),
        }],
        price: Some(PriceFilter {
            currency: "INR".to_string(),
            min_minor: None,
            max_minor: Some(500),
        }),
        ..BrowseQuery::default()
    };
    let mut result = result("int_x");
    result.variant_ids = vec!["l".to_string()];
    let check = check_result(&query, base_taxonomy(), &payload, 1_000, &result, None, 1_000);
    assert!(!check.matches_query);
    assert!(check.variant_ids.is_empty());
}

#[test]
fn the_check_names_the_issuer() {
    let payload = payload(&["clothing"]);
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &payload,
        1_000,
        &result("int_x"),
        Some("did:key:zIssuer"),
        1_000,
    );
    assert_eq!(check.issuer.as_deref(), Some("did:key:zIssuer"));
    assert_eq!(ResultCheck::unverified("int_x").issuer, None);
}

#[test]
fn can_agree_as_listed_follows_the_payload() {
    let mut complete = payload(&["clothing"]);
    let lang = LangTag::parse("en").expect("en is a language tag");
    complete.accepts =
        vec![AcceptEntry::Currency { methods: Vec::new(), payee: "Ravi".to_string() }];
    complete.deal_terms = Some(OfferingDealTerms {
        cancellation_terms: LocalText::plain(lang.clone(), "Free until a day before"),
        refund_terms: LocalText::plain(lang.clone(), "Full refund"),
        dispute_path: LocalText::plain(lang, "Write first"),
        quote_valid_secs: 3_600,
        payment_timing: None,
    });
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &complete,
        1_000,
        &result("int_x"),
        None,
        1_000,
    );
    assert!(check.can_agree_as_listed);
    let mut incomplete = complete.clone();
    incomplete.price.as_mut().expect("a price").tax_included = false;
    let check = check_result(
        &BrowseQuery::default(),
        base_taxonomy(),
        &incomplete,
        1_000,
        &result("int_x"),
        None,
        1_000,
    );
    assert!(!check.can_agree_as_listed);
}
