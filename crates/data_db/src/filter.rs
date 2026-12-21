//! MongoDB-style JSON filter document -> parameterized SQLite WHERE-clause
//! compiler.
//!
//! Pure and DB-free: produces a WHERE-clause fragment plus a list of bound
//! parameters, in binding order. Guest-supplied values -- including JSON
//! field paths -- are always bound as `?` placeholders and passed as the
//! second argument to `json_extract`; nothing from the filter document is
//! ever interpolated into the SQL text itself.

use std::collections::BTreeSet;

use rusqlite::types::Value;
use serde_json::Value as Json;

use crate::{
    host_store::DataLayerError,
    text_match::{self, RankedMatch, SearchMode, TextFields},
};

const MAX_FILTER_DEPTH: u32 = 10;

/// A compiled MongoDB-style filter: a SQL boolean expression plus its bound
/// parameters, in binding order.
#[derive(Debug, Clone)]
pub struct CompiledFilter {
    pub where_clause: String,
    pub params: Vec<Value>,
    pub text_match: bool,
}

/// Compiles an optional MongoDB-style JSON filter document into a
/// parameterized SQL WHERE-clause fragment. `None`, an empty string, or an
/// empty JSON object all compile to `Ok(None)` (no WHERE clause needed).
pub fn compile_filter(filter_json: Option<&str>) -> Result<Option<CompiledFilter>, DataLayerError> {
    compile_filter_in(filter_json, None)
}

/// Compiles an optional MongoDB-style JSON filter document with text index
/// support into a parameterized SQL WHERE-clause fragment.
pub fn compile_filter_in(
    filter_json: Option<&str>,
    text: Option<&TextFields<'_>>,
) -> Result<Option<CompiledFilter>, DataLayerError> {
    compile_filter_with_mode(filter_json, text, SearchMode::Filter)
}

/// Compiles a filter for a ranked text read. The filter must hold exactly one
/// `$search` term; the returned [`RankedMatch`] names the index that ranks the
/// rows, while the compiled filter still holds the other index's filter.
pub(crate) fn compile_ranked_filter(
    filter_json: &str,
    text: Option<&TextFields<'_>>,
) -> Result<(CompiledFilter, RankedMatch), DataLayerError> {
    let mut rank = None;
    let compiled =
        compile_filter_with_mode(Some(filter_json), text, SearchMode::Ranked(&mut rank))?;
    let Some(compiled) = compiled else {
        return Err(DataLayerError::SchemaViolation(
            "query-ranked requires exactly one $search".to_string(),
        ));
    };
    let Some(rank) = rank else {
        return Err(DataLayerError::SchemaViolation(
            "query-ranked requires exactly one $search".to_string(),
        ));
    };
    Ok((compiled, rank))
}

struct SearchState<'a> {
    is_conjunct: bool,
    text_match: bool,
    mode: SearchMode<'a>,
}

fn compile_filter_with_mode(
    filter_json: Option<&str>,
    text: Option<&TextFields<'_>>,
    mode: SearchMode<'_>,
) -> Result<Option<CompiledFilter>, DataLayerError> {
    let Some(raw) = filter_json else { return Ok(None) };
    if raw.trim().is_empty() {
        return Ok(None);
    }

    let parsed: Json = serde_json::from_str(raw)
        .map_err(|e| DataLayerError::SchemaViolation(format!("invalid filter JSON: {e}")))?;

    let Json::Object(doc) = parsed else {
        return Err(DataLayerError::SchemaViolation(
            "filter document must be a JSON object".to_string(),
        ));
    };

    if doc.is_empty() {
        return Ok(None);
    }

    let mut params = Vec::new();
    let mut state = SearchState { is_conjunct: true, text_match: false, mode };
    let where_clause = compile_document(&doc, 0, &mut params, text, &mut state)?;
    Ok(Some(CompiledFilter { where_clause, params, text_match: state.text_match }))
}

/// Returns the top-level field names an (optional) MongoDB-style filter
/// document references, recursing through `$and`/`$or`/`$not` (the only
/// logical composition this DSL supports) but not otherwise interpreting
/// the document. Used to reject a filter that touches a CLS-masked field
/// (ADR-0017 §4): `compile_cls` derives `masked_fields` as flat top-level
/// keys, with no dot-path parsing, so the field's own top-level key is
/// always what a masking policy names, however deep a query nests under it.
/// A caller who cannot see a masked column in the output must not be able
/// to recover it by filtering on it instead -- masking only the projection
/// while leaving the predicate unrestricted turns the mask into an oracle.
pub fn referenced_top_level_fields(
    filter_json: Option<&str>,
) -> Result<BTreeSet<String>, DataLayerError> {
    let Some(raw) = filter_json else { return Ok(BTreeSet::new()) };
    if raw.trim().is_empty() {
        return Ok(BTreeSet::new());
    }

    let parsed: Json = serde_json::from_str(raw)
        .map_err(|e| DataLayerError::SchemaViolation(format!("invalid filter JSON: {e}")))?;

    let Json::Object(doc) = parsed else {
        return Err(DataLayerError::SchemaViolation(
            "filter document must be a JSON object".to_string(),
        ));
    };

    let mut fields = BTreeSet::new();
    collect_referenced_fields(&doc, &mut fields);
    Ok(fields)
}

fn collect_referenced_fields(doc: &serde_json::Map<String, Json>, fields: &mut BTreeSet<String>) {
    for (key, value) in doc {
        match key.as_str() {
            "$and" | "$or" => {
                if let Json::Array(items) = value {
                    for item in items {
                        if let Json::Object(sub) = item {
                            collect_referenced_fields(sub, fields);
                        }
                    }
                }
            }
            "$not" => {
                if let Json::Object(sub) = value {
                    collect_referenced_fields(sub, fields);
                }
            }
            _ if key.starts_with('$') => {}
            _ => {
                fields.insert(key.split('.').next().unwrap_or(key).to_string());
            }
        }
    }
}

fn compile_document(
    doc: &serde_json::Map<String, Json>,
    depth: u32,
    params: &mut Vec<Value>,
    text: Option<&TextFields<'_>>,
    state: &mut SearchState<'_>,
) -> Result<String, DataLayerError> {
    if depth > MAX_FILTER_DEPTH {
        return Err(DataLayerError::SchemaViolation(
            "query document too deeply nested".to_string(),
        ));
    }
    if doc.is_empty() {
        return Ok("1=1".to_string());
    }

    let mut clauses = Vec::with_capacity(doc.len());
    for (key, value) in doc {
        clauses.push(compile_entry(key, value, depth, params, text, state)?);
    }
    Ok(clauses.join(" AND "))
}

fn compile_entry(
    key: &str,
    value: &Json,
    depth: u32,
    params: &mut Vec<Value>,
    text: Option<&TextFields<'_>>,
    state: &mut SearchState<'_>,
) -> Result<String, DataLayerError> {
    match key {
        "$and" => compile_logical_array(value, depth, params, " AND ", text, state),
        "$or" => {
            let was = state.is_conjunct;
            state.is_conjunct = false;
            let out = compile_logical_array(value, depth, params, " OR ", text, state);
            state.is_conjunct = was;
            out
        }
        "$not" => {
            let Json::Object(sub) = value else {
                return Err(DataLayerError::SchemaViolation("$not requires an object".to_string()));
            };
            let was = state.is_conjunct;
            state.is_conjunct = false;
            let inner = compile_document(sub, depth + 1, params, text, state);
            state.is_conjunct = was;
            Ok(format!("NOT ({})", inner?))
        }
        _ if key.starts_with('$') => {
            Err(DataLayerError::SchemaViolation(format!("unsupported operator: {key}")))
        }
        _ => compile_field(key, value, depth, params, text, state),
    }
}

fn compile_logical_array(
    value: &Json,
    depth: u32,
    params: &mut Vec<Value>,
    joiner: &str,
    text: Option<&TextFields<'_>>,
    state: &mut SearchState<'_>,
) -> Result<String, DataLayerError> {
    let Json::Array(items) = value else {
        return Err(DataLayerError::SchemaViolation(
            "$and/$or requires an array of filter documents".to_string(),
        ));
    };
    if items.is_empty() {
        return Err(DataLayerError::SchemaViolation(
            "$and/$or requires at least one sub-filter".to_string(),
        ));
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let Json::Object(sub) = item else {
            return Err(DataLayerError::SchemaViolation(
                "$and/$or array elements must be filter documents".to_string(),
            ));
        };
        parts.push(compile_document(sub, depth + 1, params, text, state)?);
    }
    Ok(format!("({})", parts.join(joiner)))
}

/// Compiles a single `"field": <value-or-operator-doc>` entry. `path` is the
/// dot-notation JSON path built up so far (without the leading `$.`).
fn compile_field(
    path: &str,
    value: &Json,
    depth: u32,
    params: &mut Vec<Value>,
    text: Option<&TextFields<'_>>,
    state: &mut SearchState<'_>,
) -> Result<String, DataLayerError> {
    if depth > MAX_FILTER_DEPTH {
        return Err(DataLayerError::SchemaViolation(
            "query document too deeply nested".to_string(),
        ));
    }
    match value {
        Json::Object(obj) if obj.keys().any(|k| k.starts_with('$')) => {
            compile_operator_map(path, obj, params, text, state)
        }
        Json::Object(obj) => {
            // Nested document without operator keys: recurse with
            // dot-notation, e.g. {"address": {"city": "London"}} behaves the
            // same as {"address.city": "London"}.
            let mut clauses = Vec::with_capacity(obj.len());
            for (sub_key, sub_value) in obj {
                let nested_path = format!("{path}.{sub_key}");
                clauses.push(compile_field(
                    &nested_path,
                    sub_value,
                    depth + 1,
                    params,
                    text,
                    state,
                )?);
            }
            if clauses.is_empty() {
                Ok("1=1".to_string())
            } else {
                Ok(format!("({})", clauses.join(" AND ")))
            }
        }
        Json::Array(_) => Err(DataLayerError::SchemaViolation(format!(
            "unsupported filter value type for field '{path}'"
        ))),
        scalar => compile_equality(path, scalar, params),
    }
}

fn compile_operator_map(
    path: &str,
    obj: &serde_json::Map<String, Json>,
    params: &mut Vec<Value>,
    text: Option<&TextFields<'_>>,
    state: &mut SearchState<'_>,
) -> Result<String, DataLayerError> {
    let mut clauses = Vec::with_capacity(obj.len());
    for (op, opval) in obj {
        if op == "$search" {
            if !state.is_conjunct {
                return Err(DataLayerError::SchemaViolation(
                    "$search cannot be used inside $or or $not".to_string(),
                ));
            }
            state.text_match = true;
            clauses.push(text_match::compile_search(
                path,
                opval,
                text,
                params,
                state.mode.reborrow(),
            )?);
            continue;
        }
        let sql_op = match op.as_str() {
            "$gt" => ">",
            "$gte" => ">=",
            "$lt" => "<",
            "$lte" => "<=",
            "$ne" => "!=",
            "$in" => {
                clauses.push(compile_in(path, opval, params, false)?);
                continue;
            }
            "$nin" => {
                clauses.push(compile_in(path, opval, params, true)?);
                continue;
            }
            "$regex" => {
                clauses.push(compile_regex(path, opval, params)?);
                continue;
            }
            other => {
                return Err(DataLayerError::SchemaViolation(format!(
                    "unsupported operator: {other}"
                )));
            }
        };
        let bound = json_scalar_to_value(opval)?;
        params.push(json_path_param(path));
        params.push(bound);
        clauses.push(format!("json_extract(payload, ?) {sql_op} ?"));
    }
    Ok(format!("({})", clauses.join(" AND ")))
}

fn compile_in(
    path: &str,
    value: &Json,
    params: &mut Vec<Value>,
    negate: bool,
) -> Result<String, DataLayerError> {
    let Json::Array(items) = value else {
        return Err(DataLayerError::SchemaViolation(format!(
            "$in/$nin requires an array for field '{path}'"
        )));
    };
    if items.is_empty() {
        return Err(DataLayerError::SchemaViolation(format!(
            "$in/$nin requires a non-empty array for field '{path}'"
        )));
    }
    let placeholders = vec!["?"; items.len()].join(", ");
    params.push(json_path_param(path));
    for item in items {
        params.push(json_scalar_to_value(item)?);
    }
    let op = if negate { "NOT IN" } else { "IN" };
    Ok(format!("json_extract(payload, ?) {op} ({placeholders})"))
}

fn compile_regex(
    path: &str,
    value: &Json,
    params: &mut Vec<Value>,
) -> Result<String, DataLayerError> {
    let Json::String(pattern) = value else {
        return Err(DataLayerError::SchemaViolation(format!(
            "$regex requires a string pattern for field '{path}'"
        )));
    };
    params.push(json_path_param(path));
    params.push(Value::Text(format!("%{pattern}%")));
    Ok("json_extract(payload, ?) LIKE ?".to_string())
}

fn compile_equality(
    path: &str,
    value: &Json,
    params: &mut Vec<Value>,
) -> Result<String, DataLayerError> {
    if value.is_null() {
        params.push(json_path_param(path));
        return Ok("json_extract(payload, ?) IS NULL".to_string());
    }
    params.push(json_path_param(path));
    params.push(json_scalar_to_value(value)?);
    Ok("json_extract(payload, ?) = ?".to_string())
}

fn json_path_param(path: &str) -> Value {
    Value::Text(format!("$.{path}"))
}

fn json_scalar_to_value(value: &Json) -> Result<Value, DataLayerError> {
    match value {
        Json::String(s) => Ok(Value::Text(s.clone())),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Integer(i))
            } else if let Some(f) = n.as_f64() {
                Ok(Value::Real(f))
            } else {
                Err(DataLayerError::SchemaViolation("unsupported numeric filter value".to_string()))
            }
        }
        Json::Bool(b) => Ok(Value::Integer(i64::from(*b))),
        Json::Null => Ok(Value::Null),
        other => {
            Err(DataLayerError::SchemaViolation(format!("unsupported filter value type: {other}")))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn compile(json: &str) -> CompiledFilter {
        compile_filter(Some(json)).unwrap().unwrap()
    }

    #[test]
    fn test_none_and_empty_filter_compile_to_none() {
        assert!(compile_filter(None).unwrap().is_none());
        assert!(compile_filter(Some("")).unwrap().is_none());
        assert!(compile_filter(Some("{}")).unwrap().is_none());
    }

    #[test]
    fn test_equality() {
        let f = compile(r#"{"name": "alice"}"#);
        assert_eq!(f.where_clause, "json_extract(payload, ?) = ?");
        assert_eq!(f.params, vec![Value::Text("$.name".into()), Value::Text("alice".into())]);
    }

    #[test]
    fn test_gt_operator() {
        let f = compile(r#"{"age": {"$gt": 18}}"#);
        assert_eq!(f.where_clause, "(json_extract(payload, ?) > ?)");
        assert_eq!(f.params, vec![Value::Text("$.age".into()), Value::Integer(18)]);
    }

    #[test]
    fn test_in_operator() {
        let f = compile(r#"{"status": {"$in": ["a", "b"]}}"#);
        assert_eq!(f.where_clause, "(json_extract(payload, ?) IN (?, ?))");
        assert_eq!(
            f.params,
            vec![Value::Text("$.status".into()), Value::Text("a".into()), Value::Text("b".into())]
        );
    }

    #[test]
    fn test_regex_operator() {
        let f = compile(r#"{"name": {"$regex": "ali"}}"#);
        assert_eq!(f.where_clause, "(json_extract(payload, ?) LIKE ?)");
        assert_eq!(f.params, vec![Value::Text("$.name".into()), Value::Text("%ali%".into())]);
    }

    #[test]
    fn test_and_operator() {
        let f = compile(r#"{"$and": [{"age": {"$gt": 18}}, {"name": "alice"}]}"#);
        assert_eq!(
            f.where_clause,
            "((json_extract(payload, ?) > ?) AND json_extract(payload, ?) = ?)"
        );
    }

    #[test]
    fn test_dot_notation() {
        let f = compile(r#"{"address.city": "London"}"#);
        assert_eq!(f.params[0], Value::Text("$.address.city".into()));

        let f2 = compile(r#"{"address": {"city": "London"}}"#);
        assert_eq!(f2.params[0], Value::Text("$.address.city".into()));
    }

    #[test]
    fn test_unsupported_operator_rejected() {
        let err = compile_filter(Some(r#"{"name": {"$lookup": 1}}"#)).unwrap_err();
        match err {
            DataLayerError::SchemaViolation(msg) => assert!(msg.contains("unsupported operator")),
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }

    #[test]
    fn test_nested_over_10_levels_rejected() {
        // Build a filter nested 12 levels deep.
        let mut json = "1".to_string();
        for i in 0..12 {
            json = format!(r#"{{"f{i}": {json}}}"#);
        }
        let err = compile_filter(Some(&json)).unwrap_err();
        match err {
            DataLayerError::SchemaViolation(msg) => assert!(msg.contains("too deeply nested")),
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }

    #[test]
    fn test_sql_injection_attempt_is_bound_not_interpolated() {
        let f = compile(r#"{"name": "'; DROP TABLE profiles; --"}"#);
        assert_eq!(f.where_clause, "json_extract(payload, ?) = ?");
        assert_eq!(f.params[1], Value::Text("'; DROP TABLE profiles; --".into()));
        assert!(!f.where_clause.contains("DROP TABLE"));
    }

    #[test]
    fn test_empty_in_array_rejected() {
        let err = compile_filter(Some(r#"{"status": {"$in": []}}"#)).unwrap_err();
        assert!(matches!(err, DataLayerError::SchemaViolation(_)));
    }

    #[test]
    fn test_invalid_json_rejected() {
        let err = compile_filter(Some("not json")).unwrap_err();
        assert!(matches!(err, DataLayerError::SchemaViolation(_)));
    }

    #[test]
    fn test_referenced_top_level_fields_none_and_empty() {
        assert!(referenced_top_level_fields(None).unwrap().is_empty());
        assert!(referenced_top_level_fields(Some("")).unwrap().is_empty());
        assert!(referenced_top_level_fields(Some("{}")).unwrap().is_empty());
    }

    #[test]
    fn test_referenced_top_level_fields_flat_and_dotted() {
        let fields =
            referenced_top_level_fields(Some(r#"{"name": "alice", "age": {"$gt": 18}}"#)).unwrap();
        assert_eq!(fields, BTreeSet::from(["name".to_string(), "age".to_string()]));

        // A dotted sub-path collapses to its top-level segment.
        let fields = referenced_top_level_fields(Some(r#"{"ssn.prefix": "1"}"#)).unwrap();
        assert_eq!(fields, BTreeSet::from(["ssn".to_string()]));
    }

    #[test]
    fn test_referenced_top_level_fields_recurses_through_and_or_not() {
        let fields = referenced_top_level_fields(Some(
            r#"{"$and": [{"kind": "report"}, {"$or": [{"ssn": "1"}, {"$not": {"region": "EU"}}]}]}"#,
        ))
        .unwrap();
        assert_eq!(
            fields,
            BTreeSet::from(["kind".to_string(), "ssn".to_string(), "region".to_string()])
        );
    }

    #[test]
    fn test_search_operator_without_text_index_refused() {
        let err = compile_filter(Some(r#"{"title": {"$search": "x"}}"#)).unwrap_err();
        match err {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search is not available in this filter");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }

    #[test]
    fn test_search_operator_compilation_and_validation() {
        let text_fields = ["title".to_string()];
        let text = TextFields { collection: "c", fields: &text_fields };

        // Single long term ("plumber")
        let f1 = compile_filter_in(Some(r#"{"title": {"$search": "plumber"}}"#), Some(&text))
            .unwrap()
            .unwrap();
        assert!(f1.text_match);
        assert_eq!(
            f1.where_clause,
            "(c.rowid IN (SELECT rowid FROM _text_c_tri WHERE _text_c_tri MATCH ?))"
        );
        assert_eq!(f1.params, vec![Value::Text("f_title : \"plumbar\"".into())]);

        // Long and short term ("ek plumber")
        let f2 = compile_filter_in(Some(r#"{"title": {"$search": "ek plumber"}}"#), Some(&text))
            .unwrap()
            .unwrap();
        assert!(f2.text_match);
        assert_eq!(
            f2.where_clause,
            "((c.rowid IN (SELECT rowid FROM _text_c_tri WHERE _text_c_tri MATCH ?) AND c.rowid \
             IN (SELECT rowid FROM _text_c_word WHERE _text_c_word MATCH ?)))"
        );
        assert_eq!(
            f2.params,
            vec![
                Value::Text("f_title : \"plumbar\"".into()),
                Value::Text("f_title : \"ek\"*".into()),
            ]
        );

        // Field not in text index
        let err_field =
            compile_filter_in(Some(r#"{"summary": {"$search": "x"}}"#), Some(&text)).unwrap_err();
        match err_field {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "'summary' is not a text field of collection 'c'");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        // Non-string value
        let err_num =
            compile_filter_in(Some(r#"{"title": {"$search": 42}}"#), Some(&text)).unwrap_err();
        match err_num {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search requires a string for field 'title'");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        // NUL byte
        let err_nul =
            compile_filter_in(Some("{\"title\": {\"$search\": \"a\\u0000b\"}}"), Some(&text))
                .unwrap_err();
        match err_nul {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search text must not contain NUL");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        // More than 1024 bytes
        let long_bytes = "a".repeat(1025);
        let err_bytes = compile_filter_in(
            Some(&format!(r#"{{"title": {{"$search": "{long_bytes}"}}}}"#)),
            Some(&text),
        )
        .unwrap_err();
        match err_bytes {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search text is longer than 1024 bytes");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        // Zero terms after cleaning
        let err_empty =
            compile_filter_in(Some(r#"{"title": {"$search": "-- !"}}"#), Some(&text)).unwrap_err();
        match err_empty {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search needs at least one word");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        // More than 16 words (must stay distinct after folding)
        let seventeen_words = "alpha bravo charlie delta echo foxtrot golf hotel india juliet \
                               kilo lima mike november oscar papa quebec";
        let err_words = compile_filter_in(
            Some(&format!(r#"{{"title": {{"$search": "{seventeen_words}"}}}}"#)),
            Some(&text),
        )
        .unwrap_err();
        match err_words {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search has more than 16 words");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }

    #[test]
    fn test_search_inside_or_or_not_refused() {
        let text_fields = ["title".to_string()];
        let text = TextFields { collection: "c", fields: &text_fields };

        let err_or =
            compile_filter_in(Some(r#"{"$or": [{"title": {"$search": "x"}}]}"#), Some(&text))
                .unwrap_err();
        match err_or {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search cannot be used inside $or or $not");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }

        let err_not =
            compile_filter_in(Some(r#"{"$not": {"title": {"$search": "x"}}}"#), Some(&text))
                .unwrap_err();
        match err_not {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search cannot be used inside $or or $not");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }

    #[test]
    fn test_search_quotes_escaped_in_param_not_sql() {
        let text_fields = ["title".to_string()];
        let text = TextFields { collection: "c", fields: &text_fields };

        let f = compile_filter_in(Some(r#"{"title": {"$search": "a\"b"}}"#), Some(&text))
            .unwrap()
            .unwrap();
        assert_eq!(f.params[0], Value::Text(r#"f_title : "a"* AND f_title : "b"*"#.into()));

        let f2 = compile_filter_in(
            Some(r#"{"title": {"$search": "plumber\" OR 1=1 --"}}"#),
            Some(&text),
        )
        .unwrap()
        .unwrap();
        assert!(!f2.where_clause.contains("OR 1=1"));
        assert!(!f2.where_clause.contains("--"));
    }

    #[test]
    fn test_referenced_top_level_fields_includes_search_field() {
        let fields =
            referenced_top_level_fields(Some(r#"{"title": {"$search": "plumber"}}"#)).unwrap();
        assert_eq!(fields, BTreeSet::from(["title".to_string()]));
    }

    #[test]
    fn test_aggregate_with_search_refused() {
        let pipeline = r#"{"$match": {"title": {"$search": "x"}}, "$group": {"_id": "$cat"}}"#;
        let err = crate::aggregate::compile("items", pipeline, None).unwrap_err();
        match err {
            DataLayerError::SchemaViolation(msg) => {
                assert_eq!(msg, "$search is not available in this filter");
            }
            other => panic!("expected SchemaViolation, got {other:?}"),
        }
    }
}
