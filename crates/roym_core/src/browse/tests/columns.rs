use super::payload;
use crate::{
    browse::BrowseColumns,
    intent::{
        AcceptEntry, AddressDisclosure, GiveEntry, LocationTerms, ServiceLocation,
        price::stated_returns,
    },
};

fn columns_and_item(
    payload: &crate::intent::IntentPayload,
) -> (BrowseColumns, crate::browse::BrowseItem) {
    (BrowseColumns::from_payload(payload), crate::browse::BrowseItem::from_payload(payload, 1_000))
}

#[test]
fn columns_and_item_carry_remote_and_stated_returns() {
    let mut offering = payload(&["clothing"]);
    offering.location = Some(LocationTerms {
        where_: ServiceLocation::Remote,
        service_area: Vec::new(),
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    offering.accepts = vec![
        AcceptEntry::Currency { methods: vec!["cash".to_string()], payee: "Seller".to_string() },
        AcceptEntry::Eep,
        AcceptEntry::GoodsOrService { categories: vec!["grain".to_string()] },
    ];
    let (columns, item) = columns_and_item(&offering);
    assert!(columns.remote);
    assert!(item.remote);
    assert!(columns.return_tokens.contains("|currency|"));
    assert!(columns.return_tokens.contains("|eep|"));
    assert!(columns.return_tokens.contains("|goods-or-service|"));
    assert!(columns.return_tokens.contains("|g:grain|"));
    assert_eq!(item.returns, stated_returns(&offering));

    let mut priced = payload(&["clothing"]);
    priced.accepts.clear();
    let (columns, item) = columns_and_item(&priced);
    assert_eq!(columns.return_tokens, "|currency|");
    assert_eq!(item.returns, vec![GiveEntry::Currency { methods: vec![] }]);

    let mut neither = payload(&["clothing"]);
    neither.price = None;
    neither.accepts.clear();
    let (columns, item) = columns_and_item(&neither);
    assert!(columns.return_tokens.is_empty());
    assert!(item.returns.is_empty());
    assert!(!columns.remote);

    let mut want = payload(&["clothing"]);
    want.kind = crate::intent::IntentKind::Want;
    want.price = None;
    want.want = Some(crate::intent::WantTerms {
        description: crate::deal::LocalText::plain(
            crate::lang::LangTag::parse("en").unwrap(),
            "Need grain",
        ),
        required_attributes: vec![],
        area: crate::area::Area::Named { label: "Kothrud".to_string(), code: None },
        window: crate::transaction::TimeWindow { earliest_secs: 0, latest_secs: 10 },
        closes_at_secs: 100,
        gives: vec![GiveEntry::GoodsOrService { categories: vec!["wheat".to_string()] }],
        budget: None,
    });
    let (columns, item) = columns_and_item(&want);
    assert!(!columns.remote);
    assert!(columns.return_tokens.contains("|g:wheat|"));
    assert_eq!(item.returns.len(), 1);
}
