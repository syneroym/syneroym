//! Check that module layouts follow the sibling-file convention under `src/`.
//!
//! In `src/`, a module's entry point is always `<name>.rs` beside its `<name>/`
//! directory. This holds at every depth: `foo.rs` + `foo/`, `foo/tests.rs` +
//! `foo/tests/`, etc. `mod.rs` is never used anywhere under `src/`.
//!
//! The single exception is `tests/<name>/mod.rs` for code shared between
//! integration tests, where cargo requires it to avoid creating standalone
//! empty test binaries.

use std::{fs, path::Path, process::Command};

use anyhow::{Result, anyhow, bail};

/// Returns true if a path refers to a `mod.rs` file located under a crate's
/// `src/` directory hierarchy.
///
/// Paths within integration test or benchmark directories (where a component
/// named `tests` or `benches` appears before `src`) are permitted exceptions.
pub(crate) fn is_src_mod_rs(path: &Path) -> bool {
    if path.file_name().and_then(|n| n.to_str()) != Some("mod.rs") {
        return false;
    }

    for component in path.components() {
        let s = component.as_os_str();
        if s == "tests" || s == "benches" {
            return false;
        }
        if s == "src" {
            return true;
        }
    }

    false
}

/// Returns true if a path refers to a `tests.rs` file located under a crate's
/// `src/` directory hierarchy.
pub(crate) fn is_src_tests_rs(path: &Path) -> bool {
    if path.file_name().and_then(|n| n.to_str()) != Some("tests.rs") {
        return false;
    }
    for component in path.components() {
        let s = component.as_os_str();
        if s == "tests" || s == "benches" {
            return false;
        }
        if s == "src" {
            return true;
        }
    }
    false
}

/// Checks that a `src/**/tests.rs` file is wired by `mod tests;` in its
/// parent module file (`<name>.rs`, or `lib.rs` / `main.rs` at the crate root).
pub(crate) fn is_tests_rs_wired(workspace_root: &Path, path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let candidates = if parent.file_name().and_then(|n| n.to_str()) == Some("src") {
        vec![parent.join("lib.rs"), parent.join("main.rs")]
    } else {
        vec![parent.with_extension("rs")]
    };
    candidates.into_iter().any(|rel| {
        let full = workspace_root.join(&rel);
        fs::read_to_string(full).is_ok_and(|src| declares_mod_tests(&src))
    })
}

fn declares_mod_tests(src: &str) -> bool {
    src.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        code.contains("mod tests;")
    })
}

pub fn check_module_layout() -> Result<()> {
    println!("Checking module layout under src/...");
    let workspace_root = crate::get_workspace_root();
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "*.rs"])
        .current_dir(&workspace_root)
        .output()
        .map_err(|e| anyhow!("failed to run `git ls-files`: {e}"))?;

    if !output.status.success() {
        bail!("`git ls-files` failed");
    }

    let files = String::from_utf8_lossy(&output.stdout);
    let mut violations = Vec::new();
    let mut unwired_tests = Vec::new();
    let mut checked = 0;

    for line in files.lines() {
        let rel_path = line.trim();
        if rel_path.is_empty() {
            continue;
        }

        checked += 1;
        let path = Path::new(rel_path);
        if is_src_mod_rs(path) {
            violations.push(rel_path.to_string());
        }
        if is_src_tests_rs(path) && !is_tests_rs_wired(&workspace_root, path) {
            unwired_tests.push(rel_path.to_string());
        }
    }

    if !violations.is_empty() {
        eprintln!("\nFound {} module layout violation(s) (mod.rs under src/):", violations.len());
        for v in &violations {
            eprintln!("  ERROR: {v}");
        }
        bail!(
            "Module layout check failed: `mod.rs` is forbidden under `src/`. Use sibling files \
             instead (e.g., `<name>.rs` alongside `<name>/`)."
        );
    }

    if !unwired_tests.is_empty() {
        eprintln!(
            "\nFound {} unwired test module(s) (`tests.rs` under src/ without `mod tests;`):",
            unwired_tests.len()
        );
        for v in &unwired_tests {
            eprintln!("  ERROR: {v}");
        }
        bail!(
            "Module layout check failed: every `tests.rs` under `src/` must be declared with `mod \
             tests;` in its parent module."
        );
    }

    println!("All {checked} Rust source files adhere to the module layout convention.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn test_is_src_mod_rs_detects_under_src() {
        assert!(is_src_mod_rs(Path::new("crates/router/src/proxy/tests/mod.rs")));
        assert!(is_src_mod_rs(Path::new("crates/foo/src/mod.rs")));
        assert!(is_src_mod_rs(Path::new("src/bar/mod.rs")));
    }

    #[test]
    fn test_is_src_mod_rs_allows_tests_and_benches() {
        assert!(!is_src_mod_rs(Path::new("crates/sandbox_wasm/tests/common/mod.rs")));
        assert!(!is_src_mod_rs(Path::new("crates/substrate/tests/common/mod.rs")));
        assert!(!is_src_mod_rs(Path::new("benches/common/mod.rs")));
        assert!(!is_src_mod_rs(Path::new("crates/router/src/proxy/tests.rs")));
        assert!(!is_src_mod_rs(Path::new("crates/core/tests/src/mod.rs")));
        assert!(!is_src_mod_rs(Path::new("tests/foo/src/mod.rs")));
        assert!(!is_src_mod_rs(Path::new("crates/core/benches/src/mod.rs")));
    }

    #[test]
    fn test_is_src_tests_rs_and_declares_mod_tests() {
        assert!(is_src_tests_rs(Path::new("crates/roym_obligation/src/app/receive/tests.rs")));
        assert!(is_src_tests_rs(Path::new("crates/mqtt_broker/src/tests.rs")));
        assert!(!is_src_tests_rs(Path::new("crates/roym_obligation/tests/tests.rs")));
        assert!(declares_mod_tests("#[cfg(test)]\nmod tests;\n"));
        assert!(declares_mod_tests("#[cfg(test)] mod tests;"));
        assert!(!declares_mod_tests("// mod tests;\n"));
        assert!(!declares_mod_tests("pub(crate) mod receive;\n"));
    }
}
