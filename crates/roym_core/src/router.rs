//! Method prefix routing table.

use crate::services::{
    CATALOG, CONVERSATION, EXCHANGE, INBOX, MEMBERSHIP, OBLIGATION, PROFILE, SCHEDULING, Service,
    TRANSACTION,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodAuth {
    /// Reachable with no session. Nothing here reads or writes anything
    /// belonging to a person.
    Public,
    /// Requires a verified person session whose subject is the DID this
    /// installation is recorded as belonging to.
    Owner,
}

/// JSON-RPC method prefix -> (sibling that owns it, auth level). The spec's own
/// API column, made executable. No default arm: an unlisted prefix is
/// `-32601`, because "which service owns this?" is a question with a
/// written answer or no answer.
///
/// `session.whoami` is handled directly by `web` and is not routed to a
/// sibling.
pub(crate) const ROUTES: &[(&str, Service, MethodAuth)] = &[
    ("conversation.", CONVERSATION, MethodAuth::Owner),
    ("group.", CONVERSATION, MethodAuth::Owner),
    ("widget.", CONVERSATION, MethodAuth::Owner),
    ("profile.", PROFILE, MethodAuth::Owner),
    ("contacts.", PROFILE, MethodAuth::Owner),
    ("block.", PROFILE, MethodAuth::Owner),
    ("report.", PROFILE, MethodAuth::Owner),
    ("intent.", CATALOG, MethodAuth::Owner),
    ("storefront.", CATALOG, MethodAuth::Owner),
    // The certificate verbs (`catalog.signing-status` /
    // `catalog.install-signing-certificate`) reach the catalog through
    // its own name; without this row `roym enrol-signing` cannot see it.
    ("catalog.", CATALOG, MethodAuth::Owner),
    ("enquiry.", TRANSACTION, MethodAuth::Owner),
    ("quote.", TRANSACTION, MethodAuth::Owner),
    ("agreement.", TRANSACTION, MethodAuth::Owner),
    ("receipt.", TRANSACTION, MethodAuth::Owner),
    ("payment.", TRANSACTION, MethodAuth::Owner),
    ("fulfilment.", TRANSACTION, MethodAuth::Owner),
    ("step.", TRANSACTION, MethodAuth::Owner),
    ("deal.", TRANSACTION, MethodAuth::Owner),
    ("eventlog.", TRANSACTION, MethodAuth::Owner),
    ("statement.", TRANSACTION, MethodAuth::Owner),
    // The certificate verbs (`transaction.signing-status` /
    // `transaction.install-signing-certificate`) reach the transaction
    // service through its own name, and `transaction.sync` / `.thread` /
    // `.export` / `.import` ride the same prefix.
    ("transaction.", TRANSACTION, MethodAuth::Owner),
    // Slots are answered by the scheduling service. Only `transaction` calls
    // its `reservation.*` hooks, through the sibling call, so no row routes
    // them.
    ("availability.", SCHEDULING, MethodAuth::Owner),
    // The certificate verbs and the bundle methods ride the service's own
    // name, as for `catalog.` and `transaction.`.
    ("scheduling.", SCHEDULING, MethodAuth::Owner),
    ("membership.ping", MEMBERSHIP, MethodAuth::Owner),
    ("membership.settings", MEMBERSHIP, MethodAuth::Owner),
    ("membership.set-settings", MEMBERSHIP, MethodAuth::Owner),
    ("membership.info", MEMBERSHIP, MethodAuth::Owner),
    ("membership.status", MEMBERSHIP, MethodAuth::Owner),
    ("membership.export", MEMBERSHIP, MethodAuth::Owner),
    ("membership.import", MEMBERSHIP, MethodAuth::Owner),
    ("membership.readers", MEMBERSHIP, MethodAuth::Owner),
    ("membership.add-reader", MEMBERSHIP, MethodAuth::Owner),
    ("membership.remove-reader", MEMBERSHIP, MethodAuth::Owner),
    ("membership.signing-status", MEMBERSHIP, MethodAuth::Owner),
    ("membership.install-signing-certificate", MEMBERSHIP, MethodAuth::Owner),
    ("trust.", EXCHANGE, MethodAuth::Owner),
    ("inbox.ping", INBOX, MethodAuth::Owner),
    ("inbox.list", INBOX, MethodAuth::Owner),
    ("inbox.mark-seen", INBOX, MethodAuth::Owner),
    ("inbox.mute", INBOX, MethodAuth::Owner),
    ("inbox.unmute", INBOX, MethodAuth::Owner),
    ("inbox.mutes", INBOX, MethodAuth::Owner),
    ("exchange.ping", EXCHANGE, MethodAuth::Owner),
    ("exchange.settings", EXCHANGE, MethodAuth::Owner),
    ("exchange.set-settings", EXCHANGE, MethodAuth::Owner),
    ("exchange.info", EXCHANGE, MethodAuth::Owner),
    ("exchange.authority-states", EXCHANGE, MethodAuth::Owner),
    ("exchange.hide", EXCHANGE, MethodAuth::Owner),
    ("exchange.unhide", EXCHANGE, MethodAuth::Owner),
    ("exchange.decisions", EXCHANGE, MethodAuth::Owner),
    ("exchange.publish", EXCHANGE, MethodAuth::Owner),
    ("exchange.unpublish", EXCHANGE, MethodAuth::Owner),
    ("exchange.publications", EXCHANGE, MethodAuth::Owner),
    ("exchange.search", EXCHANGE, MethodAuth::Owner),
    ("exchange.browse-source", EXCHANGE, MethodAuth::Owner),
    ("exchange.shop-browse", EXCHANGE, MethodAuth::Owner),
    ("exchange.shop-call", EXCHANGE, MethodAuth::Owner),
    ("exchange.limits", EXCHANGE, MethodAuth::Owner),
    ("exchange.set-limits", EXCHANGE, MethodAuth::Owner),
    ("exchange.reindex", EXCHANGE, MethodAuth::Owner),
    ("exchange.export", EXCHANGE, MethodAuth::Owner),
    ("exchange.import", EXCHANGE, MethodAuth::Owner),
    // The three writes and `counterparty-sets` have no row: the owner reaches
    // them through the methods that call another exchange.
    ("exchange.evidence", EXCHANGE, MethodAuth::Owner),
    ("exchange.remove-signer", EXCHANGE, MethodAuth::Owner),
    ("exchange.reputation-sends", EXCHANGE, MethodAuth::Owner),
    ("exchange.read-evidence", EXCHANGE, MethodAuth::Owner),
    ("exchange.read-counterparty-sets", EXCHANGE, MethodAuth::Owner),
    ("exchange.read-opinion-state", EXCHANGE, MethodAuth::Owner),
    ("exchange.deal-watches", EXCHANGE, MethodAuth::Owner),
    ("exchange.export-evidence", EXCHANGE, MethodAuth::Owner),
    ("exchange.import-evidence", EXCHANGE, MethodAuth::Owner),
    ("exchange.add-source", EXCHANGE, MethodAuth::Owner),
    ("exchange.probe-info", EXCHANGE, MethodAuth::Owner),
    ("exchange.remove-source", EXCHANGE, MethodAuth::Owner),
    ("exchange.sources", EXCHANGE, MethodAuth::Owner),
    ("exchange.find", EXCHANGE, MethodAuth::Owner),
    ("exchange.find-for-want", EXCHANGE, MethodAuth::Owner),
    ("exchange.run-envelope", EXCHANGE, MethodAuth::Owner),
    ("exchange.check-status", EXCHANGE, MethodAuth::Owner),
    ("exchange.memberships", EXCHANGE, MethodAuth::Owner),
    ("exchange.publish-to-source", EXCHANGE, MethodAuth::Owner),
    ("exchange.published-to", EXCHANGE, MethodAuth::Owner),
    ("exchange.signing-status", EXCHANGE, MethodAuth::Owner),
    ("exchange.install-signing-certificate", EXCHANGE, MethodAuth::Owner),
    ("member.", MEMBERSHIP, MethodAuth::Owner),
    ("credential.", MEMBERSHIP, MethodAuth::Owner),
    ("revocation.", MEMBERSHIP, MethodAuth::Owner),
    // Only the exact person-facing names route. A `("obligation.", …)` row
    // would also route `issue`, `receive`, `can-issue` and `drive`, whose
    // only callers are `transaction` and the wake, and `issue` signs a
    // binding EEP with no person action.
    ("obligation.ping", OBLIGATION, MethodAuth::Owner),
    ("obligation.signing-status", OBLIGATION, MethodAuth::Owner),
    ("obligation.install-signing-certificate", OBLIGATION, MethodAuth::Owner),
    ("obligation.export", OBLIGATION, MethodAuth::Owner),
    ("obligation.import", OBLIGATION, MethodAuth::Owner),
    ("eep.", OBLIGATION, MethodAuth::Owner),
    ("demand.send", OBLIGATION, MethodAuth::Owner),
    ("demand.get", OBLIGATION, MethodAuth::Owner),
    ("demand.list", OBLIGATION, MethodAuth::Owner),
    ("demand.decline", OBLIGATION, MethodAuth::Owner),
    ("split.request", OBLIGATION, MethodAuth::Owner),
    ("holdings.request", OBLIGATION, MethodAuth::Owner),
    ("evidence.verify", OBLIGATION, MethodAuth::Owner),
    ("limit.", OBLIGATION, MethodAuth::Owner),
    ("eeplog.", OBLIGATION, MethodAuth::Owner),
    ("obligation.outstanding", OBLIGATION, MethodAuth::Owner),
    ("transfer.ask-again", OBLIGATION, MethodAuth::Owner),
];

/// Methods `web` answers itself, by prefix. They are not routed to a
/// sibling. Each needs the owner: a later translation engine may be remote
/// or cost money, so an anonymous Hub page must not reach it.
const WEB_ROUTES: &[(&str, MethodAuth)] = &[("translation.", MethodAuth::Owner)];

/// Methods a person may reach before signing in. Full method names, never
/// prefixes: an exception granted to a prefix is an exception granted to
/// methods nobody has written yet.
const PUBLIC_METHODS: &[&str] = &["profile.policy"];

/// A row ending in `.` is a prefix; any other row names one exact method.
fn row_matches(pattern: &str, method: &str) -> bool {
    if pattern.ends_with('.') { method.starts_with(pattern) } else { method == pattern }
}

pub fn route(method: &str) -> Option<Service> {
    ROUTES.iter().find(|(p, _, _)| row_matches(p, method)).map(|(_, s, _)| *s)
}

/// True for a method `web` answers itself (see `WEB_ROUTES`).
pub fn answered_by_web(method: &str) -> bool {
    WEB_ROUTES.iter().any(|(p, _)| row_matches(p, method))
}

pub fn method_auth(method: &str) -> Option<MethodAuth> {
    if PUBLIC_METHODS.contains(&method) {
        return Some(MethodAuth::Public);
    }
    ROUTES
        .iter()
        .find(|(p, _, _)| row_matches(p, method))
        .map(|(_, _, a)| *a)
        .or_else(|| WEB_ROUTES.iter().find(|(p, _)| row_matches(p, method)).map(|(_, a)| *a))
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, fs, path::PathBuf};

    use super::*;
    use crate::services::SIBLINGS;

    #[test]
    fn every_prefix_maps_to_a_service_in_siblings() {
        for &(prefix, service, _) in ROUTES {
            assert!(
                SIBLINGS.contains(&service),
                "Prefix '{prefix}' mapped to service '{}' which is not in SIBLINGS",
                service.name
            );
        }
    }

    #[test]
    fn no_prefix_is_a_prefix_of_another() {
        for (i, &(p1, _, _)) in ROUTES.iter().enumerate() {
            for (j, &(p2, _, _)) in ROUTES.iter().enumerate() {
                if i != j {
                    assert!(!row_matches(p2, p1), "Route '{p1}' is shadowed by route '{p2}'");
                }
            }
        }
    }

    #[test]
    fn web_routes_do_not_overlap_sibling_routes() {
        for &(web, _) in WEB_ROUTES {
            for &(sibling, _, _) in ROUTES {
                assert!(
                    !web.starts_with(sibling) && !sibling.starts_with(web),
                    "web prefix '{web}' overlaps sibling prefix '{sibling}'"
                );
            }
        }
    }

    #[test]
    fn translation_methods_need_the_owner() {
        for method in ["translation.targets", "translation.translate", "translation.unknown"] {
            assert_eq!(method_auth(method), Some(MethodAuth::Owner), "{method}");
            assert_eq!(route(method), None, "{method}");
            assert!(answered_by_web(method), "{method}");
        }
        assert!(!answered_by_web("session.whoami"));
        assert!(!answered_by_web("transaction.sync"));
    }

    #[test]
    fn unlisted_method_returns_none() {
        assert_eq!(route("unknown.method"), None);
        assert_eq!(route("session.whoami"), None);
        assert_eq!(route(""), None);
    }

    #[test]
    fn widget_methods_route_to_conversation() {
        for method in ["widget.send", "widget.answer", "widget.list"] {
            assert_eq!(route(method), Some(CONVERSATION), "{method}");
            assert_eq!(method_auth(method), Some(MethodAuth::Owner), "{method}");
        }
    }

    #[test]
    fn reachable_services_set_equals_siblings() {
        let reachable: HashSet<&'static str> = ROUTES.iter().map(|(_, s, _)| s.name).collect();
        let expected: HashSet<&'static str> = SIBLINGS.iter().map(|s| s.name).collect();
        assert_eq!(reachable, expected);
    }

    #[test]
    fn manifest_depends_on_equals_siblings() {
        let manifest_str = include_str!("../app/roym.toml");
        let manifest: toml::Value = toml::from_str(manifest_str).expect("parse roym.toml");
        let web_deps: HashSet<&str> = manifest["services"]["web"]["depends_on"]
            .as_array()
            .expect("web depends_on is array")
            .iter()
            .map(|v| v.as_str().expect("dep is string"))
            .collect();
        let expected: HashSet<&str> = SIBLINGS.iter().map(|s| s.name).collect();
        assert_eq!(web_deps, expected);
    }

    #[test]
    fn every_declared_dependency_names_a_sibling_and_the_named_edges_are_present() {
        let manifest_str = include_str!("../app/roym.toml");
        let manifest: toml::Value = toml::from_str(manifest_str).expect("parse roym.toml");
        let services = manifest["services"].as_table().expect("services table");
        let names: HashSet<&str> = SIBLINGS.iter().map(|s| s.name).chain(["web"]).collect();

        for (svc, val) in services {
            if let Some(deps) = val.get("depends_on") {
                for dep in deps.as_array().expect("depends_on is array") {
                    let dep = dep.as_str().expect("dep is string");
                    assert!(names.contains(dep), "'{svc}' depends on unknown service '{dep}'");
                }
            }
        }
        for svc in ["conversation", "catalog"] {
            let deps: Vec<&str> = services[svc]["depends_on"]
                .as_array()
                .unwrap_or_else(|| panic!("'{svc}' must declare depends_on"))
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            assert!(deps.contains(&"profile"), "'{svc}' must declare a dependency on 'profile'");
        }
        let exchange_deps: Vec<&str> = services["exchange"]["depends_on"]
            .as_array()
            .unwrap_or_else(|| panic!("'exchange' must declare depends_on"))
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert!(
            exchange_deps.contains(&"catalog"),
            "'exchange' must declare a dependency on 'catalog'"
        );
        assert!(
            exchange_deps.contains(&"membership"),
            "'exchange' must declare a dependency on 'membership'"
        );
        let transaction_deps: Vec<&str> = services["transaction"]["depends_on"]
            .as_array()
            .unwrap_or_else(|| panic!("'transaction' must declare depends_on"))
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert!(
            transaction_deps.contains(&"conversation"),
            "'transaction' must declare a dependency on 'conversation'"
        );
        assert!(
            transaction_deps.contains(&"exchange"),
            "'transaction' must declare a dependency on 'exchange'"
        );
    }

    #[test]
    fn only_web_declares_http_routes_and_assets_in_manifest() {
        let manifest_str = include_str!("../app/roym.toml");
        let manifest: toml::Value = toml::from_str(manifest_str).expect("parse roym.toml");
        let services_table = manifest["services"].as_table().expect("services table");

        assert!(services_table["web"].get("assets").is_some());
        assert!(services_table["web"].get("custom_config").is_some());

        for (name, service_val) in services_table {
            if name != "web" {
                assert!(
                    service_val.get("assets").is_none(),
                    "Service '{name}' must not declare assets"
                );
                if let Some(custom_config) = service_val.get("custom_config") {
                    let cfg_str = custom_config.as_str().unwrap_or_default();
                    assert!(
                        !cfg_str.contains("http_routes"),
                        "Service '{name}' must not declare http_routes"
                    );
                }
            }
        }
    }

    #[test]
    fn every_public_method_is_routable() {
        for method in PUBLIC_METHODS {
            assert!(route(method).is_some(), "Public method '{method}' is not routable");
            assert_eq!(method_auth(method), Some(MethodAuth::Public));
        }
    }

    #[test]
    fn every_route_prefix_has_an_auth_classification() {
        for &(pattern, _, auth) in ROUTES {
            let sample_method =
                if pattern.ends_with('.') { format!("{pattern}test") } else { pattern.to_string() };
            assert_eq!(method_auth(&sample_method), Some(auth), "{sample_method}");
        }
    }

    #[test]
    fn method_auth_is_none_for_an_unroutable_method() {
        assert_eq!(method_auth("unknown.method"), None);
        assert_eq!(method_auth(""), None);
    }

    #[test]
    fn membership_person_methods_route_and_changes_does_not() {
        for method in [
            "membership.settings",
            "membership.set-settings",
            "membership.info",
            "membership.status",
            "membership.export",
            "membership.import",
            "membership.readers",
            "membership.add-reader",
            "membership.remove-reader",
            "membership.signing-status",
            "member.add",
            "member.list",
            "credential.issue",
            "credential.list",
            "revocation.issue",
            "revocation.list",
        ] {
            assert_eq!(route(method), Some(MEMBERSHIP), "{method}");
            assert_eq!(method_auth(method), Some(MethodAuth::Owner), "{method}");
        }
        assert_eq!(route("membership.changes"), None);
        assert_eq!(method_auth("membership.changes"), None);
    }

    #[test]
    fn public_methods_is_exactly_profile_policy() {
        // A slice that wants a second public method has to change this
        // line, not slip it past review inside a table.
        assert_eq!(PUBLIC_METHODS, &["profile.policy"]);
    }

    #[test]
    fn obligation_local_methods_are_not_routable_and_person_methods_are() {
        // A Hub session must never reach a method whose only caller is
        // `transaction` or the wake: `issue` signs a binding EEP with no
        // person action.
        for method in [
            "obligation.issue",
            "obligation.receive",
            "obligation.can-issue",
            "obligation.claim",
            "obligation.claim-confirm",
            "obligation.claim-release",
            "obligation.held-check",
            "obligation.resolve-return",
            "obligation.drive",
            "obligation.statement-part",
            "obligation.transfer-check",
            "obligation.transfer-lock",
            "obligation.transfer-unlock",
            "obligation.endorse",
            "obligation.take",
            "obligation.transfer-state",
        ] {
            assert_eq!(route(method), None, "{method} must not be routable");
            assert_eq!(method_auth(method), None, "{method} must not be routable");
        }

        for method in [
            "obligation.ping",
            "obligation.signing-status",
            "obligation.install-signing-certificate",
            "obligation.export",
            "obligation.import",
            "obligation.outstanding",
            "eep.get",
            "eep.list",
            "eep.verify",
            "eep.fork-proof",
            "eep.double-spend-proof",
            "transfer.ask-again",
            "demand.send",
            "demand.get",
            "demand.list",
            "demand.decline",
            "split.request",
            "holdings.request",
            "evidence.verify",
            "limit.set",
            "limit.list",
            "limit.check",
            "eeplog.list",
            "eeplog.rebuild",
        ] {
            assert_eq!(route(method), Some(OBLIGATION), "{method}");
            assert_eq!(method_auth(method), Some(MethodAuth::Owner), "{method}");
        }
    }

    #[test]
    fn every_certificate_mounted_service_routes_under_its_own_name() {
        // The eight services list their certificate verbs in their method
        // tables; each must have a routable `<name>.signing-status`, or
        // `roym enrol-signing` cannot reach it.
        let expected = [
            "profile",
            "catalog",
            "conversation",
            "transaction",
            "scheduling",
            "exchange",
            "obligation",
            "membership",
        ];
        for name in expected {
            let method = format!("{name}.signing-status");
            let service = route(&method).unwrap_or_else(|| panic!("{method} is not routable"));
            assert_eq!(service.name, name, "{method} must route to the '{name}' service");
        }

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let enrolment_path = manifest_dir.join("../roym_web/ui/src/session/enrolment.ts");
        assert!(enrolment_path.exists(), "missing ../roym_web/ui/src/session/enrolment.ts");

        let content = fs::read_to_string(&enrolment_path)
            .expect("Failed to read ../roym_web/ui/src/session/enrolment.ts");

        let start_idx = content
            .find("SIGNING_SERVICES")
            .and_then(|idx| content[idx..].find('['))
            .map(|offset| content.find("SIGNING_SERVICES").unwrap() + offset)
            .expect("SIGNING_SERVICES array opening bracket not found");
        let slice = &content[start_idx..];
        let end_idx = slice.find(']').unwrap_or(slice.len());
        let array_str = &slice[1..end_idx];
        let ui_services: Vec<String> = array_str
            .split(',')
            .map(|item| item.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let expected_vec: Vec<String> = expected.into_iter().map(String::from).collect();
        assert_eq!(
            ui_services, expected_vec,
            "UI SIGNING_SERVICES must match Rust certificate-mounted services"
        );
    }
}
