//! No Roym method name, shape file or value, production wire string, or
//! repository service constant still names the old `directory` service.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;
use syneroym_roym_core::services;

const OLD_WORD: &str = "directory";

fn old_constant() -> String {
    ["services", "::", "DIRECTORY"].concat()
}

fn old_interface() -> String {
    ["roym", ":", "directory"].concat()
}

fn has_old_word(text: &str) -> bool {
    text.to_ascii_lowercase().contains(OLD_WORD)
}

fn assert_no_old_word(where_: &str, text: &str) {
    assert!(!has_old_word(text), "the old service word is at {where_}: {text:?}");
}

fn is_wire_token(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | ':' | '-')
        })
}

fn walk_json(where_: &str, value: &Value) {
    match value {
        Value::String(text) => assert_no_old_word(where_, text),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk_json(&format!("{where_}[{i}]"), item);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                assert_no_old_word(&format!("{where_} (key)"), key);
                walk_json(&format!("{where_}.{key}"), item);
            }
        }
        _ => {}
    }
}

fn method_names() -> Vec<String> {
    let tables = [
        syneroym_roym_web::api::method_table(),
        syneroym_roym_profile::api::method_table(),
        syneroym_roym_conversation::api::method_table(),
        syneroym_roym_catalog::api::method_table(),
        syneroym_roym_transaction::api::method_table(),
        syneroym_roym_scheduling::api::method_table(),
        syneroym_roym_exchange::api::method_table(),
        syneroym_roym_membership::api::method_table(),
        syneroym_roym_obligation::api::method_table(),
        syneroym_roym_inbox::api::method_table(),
    ];
    tables.into_iter().flat_map(|rows| rows.into_iter().map(|row| row.name)).collect()
}

#[test]
fn no_method_name_holds_the_old_service_word() {
    let names = method_names();
    assert!(names.len() > 40, "the ten method tables must be read");
    for name in names {
        assert_no_old_word("method table", &name);
    }
}

fn shapes_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/method_shapes")
}

#[test]
fn no_shape_file_name_or_value_holds_the_old_service_word() {
    let mut seen = 0;
    for entry in fs::read_dir(shapes_dir()).expect("method_shapes folder") {
        let entry = entry.expect("shape entry");
        let name = entry.file_name().to_string_lossy().to_string();
        assert_no_old_word("shape file name", &name);
        let text = fs::read_to_string(entry.path()).expect("shape file");
        let value: Value = serde_json::from_str(&text).expect("valid shape JSON");
        walk_json(&name, &value);
        seen += 1;
    }
    assert!(seen >= 20, "the shape folder must be read");
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn raw_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    if bytes.get(i) == Some(&b'b') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'r') {
        return None;
    }
    i += 1;
    let mut hashes = 0;
    while bytes.get(i) == Some(&b'#') {
        hashes += 1;
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'"' && (0..hashes).all(|k| bytes.get(i + 1 + k) == Some(&b'#')) {
            return Some(i + 1 + hashes);
        }
        i += 1;
    }
    Some(bytes.len())
}

fn rust_string_literals(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
        } else if bytes[i] == b'r' || (bytes[i] == b'b' && bytes.get(i + 1) == Some(&b'r')) {
            i = raw_string_end(bytes, i).unwrap_or(i + 1);
        } else if bytes[i] == b'\'' {
            if bytes.get(i + 1) == Some(&b'\\') {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                i += 1;
            } else if bytes.get(i + 2) == Some(&b'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if bytes[i] == b'"' {
            i += 1;
            let mut text = String::new();
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                }
                text.push(bytes[i] as char);
                i += 1;
            }
            out.push(text);
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

fn check_rust_file(path: &Path) {
    let Ok(source) = fs::read_to_string(path) else {
        return;
    };
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name != "bindings.rs" && name != "tests.rs" {
        let old_constant = old_constant();
        assert!(!source.contains(&old_constant), "{} still names {old_constant}", path.display());
    }
    for literal in rust_string_literals(&source) {
        if is_wire_token(&literal) {
            assert_no_old_word(&path.display().to_string(), &literal);
        }
    }
}

fn walk_rust(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) != Some("tests") {
                walk_rust(&path);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().and_then(|n| n.to_str()) != Some("tests.rs")
        {
            check_rust_file(&path);
        }
    }
}

#[test]
fn no_production_wire_string_holds_the_old_service_word() {
    let root = workspace_root();
    let crates = fs::read_dir(root.join("crates")).expect("crates folder");
    let mut scanned = 0;
    for entry in crates.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("roym_") {
            continue;
        }
        let src = entry.path().join("src");
        if src.is_dir() {
            walk_rust(&src);
            scanned += 1;
        }
    }
    assert!(scanned >= 8, "every Roym service source must be read");
    walk_rust(&root.join("apps/roymctl/src"));
}

#[test]
fn no_service_constant_or_interface_name_holds_the_old_service_word() {
    let root = workspace_root();
    let mut checked = 0;
    for dir in ["crates", "apps", "xtask"] {
        check_token_files(&root.join(dir), &mut checked);
    }
    for file in ["mise.toml", "Cargo.toml"] {
        let path = root.join(file);
        if let Ok(text) = fs::read_to_string(&path) {
            let old_constant = old_constant();
            let old_interface = old_interface();
            assert!(!text.contains(&old_constant), "{}", path.display());
            assert!(!text.contains(&old_interface), "{}", path.display());
            checked += 1;
        }
    }
    assert!(checked > 50, "the workspace source files must be read");
    let _ = services::EXCHANGE;
}

fn check_token_files(dir: &Path, checked: &mut usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "target" && name != "node_modules" && name != "e2e-logs" {
                check_token_files(&path, checked);
            }
        } else if path
            .extension()
            .is_some_and(|e| matches!(e.to_str(), Some("rs" | "ts" | "toml" | "sh" | "json")))
        {
            if name == "old_service_word.rs" {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            *checked += 1;
            let old_constant = old_constant();
            let old_interface = old_interface();
            assert!(!text.contains(&old_constant), "{}", path.display());
            assert!(!text.contains(&old_interface), "{}", path.display());
        }
    }
}

/// Every method name the living docs and AGENTS.md name as a backticked
/// `exchange.*` or `membership.*` token must exist in the method tables, so
/// the rename cannot leave a doc naming a method off the wire.
#[test]
fn living_docs_only_name_methods_in_the_tables() {
    use std::collections::HashSet;

    let root = workspace_root();
    let docs = [
        "AGENTS.md",
        "docs/system-requirements-spec.md",
        "docs/system-architecture.md",
        "docs/developer-guide.md",
        "docs/TERMINOLOGY.md",
        "docs/roym-integrated-experience-spec.md",
    ];
    let known: HashSet<String> = method_names().into_iter().collect();
    let mut seen = 0;
    for rel in docs {
        let text = fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        for token in text.split('`').skip(1).step_by(2) {
            let Some(rest) =
                token.strip_prefix("exchange.").or_else(|| token.strip_prefix("membership."))
            else {
                continue;
            };
            if rest.is_empty()
                || !rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            seen += 1;
            assert!(
                known.contains(token),
                "{rel} names `{token}`, which is not in any Roym method table"
            );
        }
    }
    assert!(seen >= 20, "the living docs must name exchange/membership methods ({seen} seen)");
}
