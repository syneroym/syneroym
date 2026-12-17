//! Checks that only the services allowed to call another node's service do
//! so, and that the federated query library is linked only by `exchange`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

/// Crates whose non-test source may construct a `CallTarget::Service`.
const ALLOWED_OUTBOUND_CRATES: &[&str] =
    &["roym_exchange", "roym_obligation", "roym_federated_query"];
const EXCHANGE_CRATE: &str = "syneroym-roym-exchange";
const FEDERATED_QUERY_CRATE: &str = "syneroym-roym-federated-query";

fn is_skipped_path(rel: &Path) -> bool {
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name == "bindings.rs" || name == "tests.rs" {
        return true;
    }
    if rel.components().any(|c| c.as_os_str() == "tests") {
        return true;
    }
    // `roym_core::testing` is the test proxy, not production code.
    rel.ends_with("roym_core/src/testing.rs") || rel.ends_with("roym_core/src/testing")
}

fn scan_source_text(rel: &Path, content: &str) -> Vec<String> {
    if is_skipped_path(rel) {
        return Vec::new();
    }
    let mut violations = Vec::new();
    if content.contains("CallTarget::Service") {
        violations.push(format!("{}: CallTarget::Service", rel.display()));
    }
    if content.contains("CallTarget") && content.contains("Service(") {
        violations.push(format!("{}: bare Service( in a file importing CallTarget", rel.display()));
    }
    violations
}

fn walk_src(rel_dir: &Path, root: &Path, violations: &mut Vec<String>) -> Result<()> {
    let dir = root.join(rel_dir);
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> =
        fs::read_dir(&dir)?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let rel = path.strip_prefix(root).map_err(|e| anyhow!("{e}"))?.to_path_buf();
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) == Some("tests") {
                continue;
            }
            walk_src(&rel, root, violations)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            let content = fs::read_to_string(&path)?;
            violations.extend(scan_source_text(&rel, &content));
        }
    }
    Ok(())
}

fn roym_crate_names(root: &Path) -> Result<Vec<String>> {
    let crates_dir = root.join("crates");
    let mut roym_crates: Vec<String> = fs::read_dir(&crates_dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("roym_"))
        .collect();
    roym_crates.sort();
    if roym_crates.is_empty() {
        bail!("no roym_* crate folders found under {}", crates_dir.display());
    }
    Ok(roym_crates)
}

fn scan_source_crates(root: &Path, roym_crates: &[String]) -> Result<Vec<String>> {
    let mut violations = Vec::new();
    for name in roym_crates {
        if ALLOWED_OUTBOUND_CRATES.contains(&name.as_str()) {
            continue;
        }
        let rel_src = Path::new("crates").join(name).join("src");
        walk_src(&rel_src, root, &mut violations)?;
    }
    Ok(violations)
}

fn check_source(root: &Path, roym_crates: &[String]) -> Result<()> {
    let violations = scan_source_crates(root, roym_crates)?;
    if !violations.is_empty() {
        for v in &violations {
            eprintln!("ERROR: {v}");
        }
        bail!("outbound-call source scan found {} violation(s)", violations.len());
    }
    Ok(())
}

fn metadata_violations(metadata: &Value) -> Vec<String> {
    let mut violations = Vec::new();
    let Some(packages) = metadata.get("packages").and_then(Value::as_array) else {
        return vec!["cargo metadata has no packages array".to_string()];
    };
    for pkg in packages {
        let Some(name) = pkg.get("name").and_then(Value::as_str) else { continue };
        if name == FEDERATED_QUERY_CRATE {
            continue;
        }
        let Some(deps) = pkg.get("dependencies").and_then(Value::as_array) else { continue };
        let depends = deps
            .iter()
            .any(|dep| dep.get("name").and_then(Value::as_str) == Some(FEDERATED_QUERY_CRATE));
        if depends && name != EXCHANGE_CRATE {
            violations.push(format!("{name} depends on {FEDERATED_QUERY_CRATE}"));
        }
    }
    violations
}

fn check_metadata(root: &Path) -> Result<()> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .map_err(|e| anyhow!("failed to run cargo metadata: {e}"))?;
    if !output.status.success() {
        bail!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr));
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| anyhow!("cargo metadata output is not JSON: {e}"))?;
    let violations = metadata_violations(&metadata);
    if !violations.is_empty() {
        for v in &violations {
            eprintln!("ERROR: {v}");
        }
        bail!("only {EXCHANGE_CRATE} may depend on {FEDERATED_QUERY_CRATE}");
    }
    Ok(())
}

pub fn check_outbound_calls() -> Result<()> {
    println!("Checking outbound-call source scan and federated-query dependency rule...");
    let root = crate::get_workspace_root();
    let roym_crates = roym_crate_names(&root)?;
    check_source(&root, &roym_crates)?;
    check_metadata(&root)?;
    println!("Outbound-call and federated-query checks passed.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_each_outbound_form_and_skips_clean_files() {
        let p = Path::new("crates/roym_core/src/app.rs");
        assert!(!scan_source_text(p, "let t = CallTarget::Service(addr);").is_empty());
        assert!(!scan_source_text(p, "use foo::{CallTarget};\nlet t = Service(addr);").is_empty());
        assert!(
            scan_source_text(p, "use foo::{CallTarget};\nlet t = CallTarget::Dependency(s);")
                .is_empty()
        );
        assert!(
            scan_source_text(
                Path::new("crates/roym_core/src/bindings.rs"),
                "CallTarget::Service(x)"
            )
            .is_empty()
        );
        assert!(
            scan_source_text(
                Path::new("crates/roym_core/src/tests/foo.rs"),
                "CallTarget::Service(x)"
            )
            .is_empty()
        );
        assert!(
            scan_source_text(
                Path::new("crates/roym_core/src/testing.rs"),
                "CallTarget::Service(x)"
            )
            .is_empty()
        );
    }

    #[test]
    fn metadata_rejects_another_crate_depending_on_federated_query() {
        let good = serde_json::json!({ "packages": [
            { "name": "syneroym-roym-exchange", "dependencies": [{ "name": "syneroym-roym-federated-query" }] }
        ]});
        assert!(metadata_violations(&good).is_empty());
        let bad = serde_json::json!({ "packages": [
            { "name": "syneroym-roym-member", "dependencies": [{ "name": "syneroym-roym-federated-query" }] }
        ]});
        assert!(!metadata_violations(&bad).is_empty());
    }

    #[test]
    fn skipped_paths_are_tests_bindings_and_testing_only() {
        assert!(is_skipped_path(Path::new("roym_core/src/bindings.rs")));
        assert!(is_skipped_path(Path::new("roym_core/src/testing.rs")));
        assert!(is_skipped_path(Path::new("roym_core/src/app/tests.rs")));
        assert!(!is_skipped_path(Path::new("roym_core/src/app.rs")));
    }

    #[test]
    fn source_scan_skips_allowed_crates_and_scans_the_rest() -> Result<()> {
        let root =
            std::env::temp_dir().join(format!("xtask_outbound_calls_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let allowed_src = root.join("crates/roym_exchange/src");
        let other_src = root.join("crates/roym_membership/src");
        fs::create_dir_all(&allowed_src)?;
        fs::create_dir_all(&other_src)?;
        fs::write(allowed_src.join("lib.rs"), "let t = CallTarget::Service(addr);")?;
        fs::write(other_src.join("lib.rs"), "let t = CallTarget::Service(addr);")?;
        let names = vec!["roym_exchange".to_string(), "roym_membership".to_string()];
        let violations = scan_source_crates(&root, &names)?;
        assert!(!violations.is_empty(), "the other crate must be scanned");
        assert!(
            violations.iter().all(|v| v.contains("roym_membership")),
            "the allowed crate must be skipped: {violations:?}"
        );
        assert!(check_source(&root, &names).is_err());
        assert!(check_source(&root, &["roym_exchange".to_string()]).is_ok());
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
