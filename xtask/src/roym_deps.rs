//! A Roym crate may depend only on the libraries in its allowlist. This file
//! makes one exception, for the test host of `roym_core`.
//!
//! The test host is a fake substrate for unit tests. Other crates use it in
//! their tests too, and Cargo does not give them the dev-dependencies of
//! `roym_core`. So its extra libraries are optional `[dependencies]`, turned
//! on by the `test-host` feature.
//!
//! The exception is safe only while no shipped build turns `test-host` on.
//! The check fails if a `Cargo.toml` turns it on outside
//! `[dev-dependencies]`.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use toml::{Table, Value};

const TEST_HOST_CRATE: &str = "syneroym-roym-core";
const TEST_FEATURE: &str = "test-host";

/// The `[dependencies]` of `roym_core` that only its test host turns on.
pub(crate) fn test_only_dependencies(manifest: &Value) -> HashSet<&str> {
    let package = manifest.get("package").and_then(|p| p.get("name")).and_then(Value::as_str);
    let features = manifest.get("features").and_then(Value::as_table);
    let dependencies = manifest.get("dependencies").and_then(Value::as_table);
    let (Some(TEST_HOST_CRATE), Some(features), Some(dependencies)) =
        (package, features, dependencies)
    else {
        return HashSet::new();
    };
    dependencies
        .iter()
        .filter(|(_, spec)| spec.get("optional").and_then(Value::as_bool) == Some(true))
        .map(|(name, _)| name.as_str())
        .filter(|name| only_the_test_feature_enables(features, name))
        .collect()
}

fn only_the_test_feature_enables(features: &Table, dependency: &str) -> bool {
    let marker = format!("dep:{dependency}");
    let listed_there =
        features.get(TEST_FEATURE).is_some_and(|entries| strings(entries).any(|e| e == marker));
    let listed_elsewhere = features
        .iter()
        .filter(|(feature, _)| feature.as_str() != TEST_FEATURE)
        .flat_map(|(_, entries)| strings(entries))
        .any(|entry| {
            let name = entry.strip_prefix("dep:").unwrap_or(entry);
            let name = name.split(['/', '?']).next().unwrap_or(name);
            name == dependency || entry == TEST_FEATURE
        });
    listed_there && !listed_elsewhere
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str)
}

/// Reports each manifest of the workspace that turns the test host on outside
/// `[dev-dependencies]`.
pub(crate) fn check_test_host_is_dev_only(
    workspace_root: &Path,
    violations: &mut Vec<String>,
) -> Result<()> {
    for path in manifests(workspace_root)? {
        let content =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let manifest: Value =
            toml::from_str(&content).with_context(|| format!("cannot parse {}", path.display()))?;
        for place in enabled_in_a_real_build(&manifest) {
            violations.push(format!(
                "{}: {place} turns on {TEST_HOST_CRATE}'s '{TEST_FEATURE}', which only \
                 [dev-dependencies] may do",
                path.display()
            ));
        }
    }
    Ok(())
}

fn manifests(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> =
        ["", "xtask", "tests/perf"].iter().map(|dir| root.join(dir).join("Cargo.toml")).collect();
    for parent in ["crates", "apps", "test-components"] {
        for entry in fs::read_dir(root.join(parent))? {
            found.push(entry?.path().join("Cargo.toml"));
        }
    }
    found.retain(|path| path.is_file());
    found.sort();
    Ok(found)
}

/// The sections and features of `manifest` that turn the test host on.
fn enabled_in_a_real_build(manifest: &Value) -> Vec<String> {
    let mut places = Vec::new();
    // A dependency may be renamed, and features then name the new key.
    let mut keys = HashSet::from([TEST_HOST_CRATE]);
    for (section, table) in shipping_sections(manifest) {
        for (key, spec) in table {
            let package = spec.get("package").and_then(Value::as_str).unwrap_or(key);
            if package != TEST_HOST_CRATE {
                continue;
            }
            keys.insert(key);
            if spec.get("features").is_some_and(|f| strings(f).any(|f| f == TEST_FEATURE)) {
                places.push(section.clone());
            }
        }
    }
    let features = manifest.get("features").and_then(Value::as_table);
    for (feature, entries) in features.into_iter().flatten() {
        let forwards = strings(entries).any(|entry| {
            entry.split_once('/').is_some_and(|(key, enabled)| {
                keys.contains(key.trim_end_matches('?')) && enabled == TEST_FEATURE
            })
        });
        if forwards {
            places.push(format!("feature '{feature}'"));
        }
    }
    places
}

/// Every dependency table that reaches a build which is not a test.
fn shipping_sections(manifest: &Value) -> Vec<(String, &Table)> {
    let mut sections = Vec::new();
    let workspace = manifest.get("workspace").and_then(|w| w.get("dependencies"));
    if let Some(table) = workspace.and_then(Value::as_table) {
        sections.push(("[workspace.dependencies]".to_string(), table));
    }
    let targets = manifest.get("target").and_then(Value::as_table);
    let scopes = targets
        .into_iter()
        .flatten()
        .map(|(target, scope)| (format!("target.{target}."), scope))
        .chain([(String::new(), manifest)]);
    for (prefix, scope) in scopes {
        for name in ["dependencies", "build-dependencies"] {
            if let Some(table) = scope.get(name).and_then(Value::as_table) {
                sections.push((format!("[{prefix}{name}]"), table));
            }
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(clippy::expect_used, reason = "a test manifest that does not parse is a test bug")]
    fn manifest(text: &str) -> Value {
        toml::from_str(text).expect("a manifest")
    }

    fn core(features: &str) -> Value {
        manifest(&format!(
            "[package]\nname = \
             \"syneroym-roym-core\"\n[features]\n{features}\n[dependencies]\nserde = \"1.0\"\nz32 \
             = {{ version = \"1.3\", optional = true }}\n"
        ))
    }

    #[test]
    fn what_only_the_test_host_turns_on_is_allowed() {
        let allowed = core("test-host = [\"dep:z32\"]");

        assert_eq!(test_only_dependencies(&allowed), HashSet::from(["z32"]));
    }

    #[test]
    fn a_second_way_to_turn_it_on_removes_the_exception() {
        for features in [
            "test-host = [\"dep:z32\"]\ndefault = [\"test-host\"]",
            "test-host = [\"dep:z32\"]\nextra = [\"dep:z32\"]",
            "test-host = []",
        ] {
            assert!(test_only_dependencies(&core(features)).is_empty(), "{features}");
        }
        let other = manifest(
            "[package]\nname = \"syneroym-roym-web\"\n[features]\ntest-host = \
             [\"dep:z32\"]\n[dependencies]\nz32 = { version = \"1.3\", optional = true }\n",
        );
        assert!(test_only_dependencies(&other).is_empty());
    }

    #[test]
    fn a_dev_dependency_may_turn_the_test_host_on() {
        let tests_only = manifest(
            "[dependencies]\nsyneroym-roym-core.workspace = \
             true\n[dev-dependencies]\nsyneroym-roym-core = { workspace = true, features = \
             [\"test-host\"] }\n",
        );

        assert!(enabled_in_a_real_build(&tests_only).is_empty());
    }

    #[test]
    fn a_build_that_ships_may_not_turn_the_test_host_on() {
        let with = "{ workspace = true, features = [\"test-host\"] }";
        let cases = [
            format!("[dependencies]\nsyneroym-roym-core = {with}"),
            format!("[build-dependencies]\nsyneroym-roym-core = {with}"),
            format!("[workspace.dependencies]\nsyneroym-roym-core = {with}"),
            format!(
                "[target.'cfg(target_arch = \"wasm32\")'.dependencies]\nsyneroym-roym-core = \
                 {with}"
            ),
            "[features]\nx = [\"syneroym-roym-core/test-host\"]".to_string(),
            "[features]\nx = [\"core?/test-host\"]\n[dependencies]\ncore = { package = \
             \"syneroym-roym-core\", optional = true }"
                .to_string(),
        ];
        for text in cases {
            assert_eq!(enabled_in_a_real_build(&manifest(&text)).len(), 1, "{text}");
        }
    }
}
