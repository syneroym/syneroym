use super::*;

fn hide(record_id: &str, until_secs: Option<u64>, supersedes: Option<&str>) -> HideEntry {
    HideEntry {
        record_id: record_id.to_string(),
        action: ModerationAction::Suspend,
        intent_id: Some("int_1".to_string()),
        until_secs,
        supersedes: supersedes.map(str::to_string),
        issued_at_secs: 100,
    }
}

fn lift(record_id: &str, about: &str) -> HideEntry {
    HideEntry {
        record_id: record_id.to_string(),
        action: ModerationAction::Lift,
        intent_id: Some("int_1".to_string()),
        until_secs: None,
        supersedes: Some(about.to_string()),
        issued_at_secs: 200,
    }
}

#[test]
fn hide_cut_permanent_timed_lifted_and_expired() {
    let base = (0, 1_000);
    assert_eq!(hide_cut(0, 1_000, &[hide("d1", None, None)], 50), (0, 0));
    assert_eq!(hide_cut(0, 1_000, &[hide("d1", Some(200), None)], 50), (200, 1_000));
    assert_eq!(hide_cut(0, 1_000, &[hide("d1", Some(200), None)], 200), (0, 1_000));
    assert_eq!(hide_cut(0, 1_000, &[hide("d1", None, None), lift("l1", "d1")], 50), (0, 1_000));
    assert_eq!(
        hide_cut(
            0,
            1_000,
            &[hide("d1", Some(200), None), hide("d2", None, None), lift("l1", "d2")],
            50
        ),
        (200, 1_000)
    );
    assert_eq!(hide_cut(0, 1_000, &[hide("d1", Some(1_000), None)], 50), (0, 0));
    let _ = base;
}
