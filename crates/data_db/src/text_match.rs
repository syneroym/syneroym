use rusqlite::types::Value as SqlValue;
use serde_json::Value as Json;
use syneroym_text_lang::{
    fts::{MAX_SEARCH_BYTES, MAX_SEARCH_TERMS, match_exprs},
    query_terms,
};

use crate::host_store::DataLayerError;

/// The text index of one collection, as the filter compiler needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFields<'a> {
    pub collection: &'a str,
    pub fields: &'a [String],
}

/// Which index ranks a ranked text read and the MATCH expression it uses.
#[derive(Debug, Clone)]
pub(crate) struct RankedMatch {
    pub table: String,
    pub expr: String,
}

/// How a `$search` term contributes to a query filter.
pub(crate) enum SearchMode<'a> {
    Filter,
    Ranked(&'a mut Option<RankedMatch>),
}

impl SearchMode<'_> {
    pub(crate) fn reborrow(&mut self) -> SearchMode<'_> {
        match self {
            SearchMode::Filter => SearchMode::Filter,
            SearchMode::Ranked(ranked) => SearchMode::Ranked(ranked),
        }
    }
}

/// Compiles `{"<path>": {"$search": <value>}}` to a SQL condition on the
/// collection's rowid, and pushes its bound parameters. In ranked mode the
/// rank table's match is recorded in `mode` and only the other table is
/// emitted as a rowid `IN` filter.
pub(crate) fn compile_search(
    path: &str,
    value: &Json,
    text: Option<&TextFields<'_>>,
    params: &mut Vec<SqlValue>,
    mode: SearchMode<'_>,
) -> Result<String, DataLayerError> {
    let Some(text) = text else {
        return Err(DataLayerError::SchemaViolation(
            "$search is not available in this filter".to_string(),
        ));
    };

    if !text.fields.iter().any(|f| f == path) {
        return Err(DataLayerError::SchemaViolation(format!(
            "'{path}' is not a text field of collection '{}'",
            text.collection
        )));
    }

    let Json::String(raw_text) = value else {
        return Err(DataLayerError::SchemaViolation(format!(
            "$search requires a string for field '{path}'"
        )));
    };

    if raw_text.contains('\0') {
        return Err(DataLayerError::SchemaViolation(
            "$search text must not contain NUL".to_string(),
        ));
    }

    if raw_text.len() > MAX_SEARCH_BYTES {
        return Err(DataLayerError::SchemaViolation(
            "$search text is longer than 1024 bytes".to_string(),
        ));
    }

    let terms = query_terms(raw_text);
    let total_terms = terms.long.len() + terms.short.len();
    if total_terms == 0 {
        return Err(DataLayerError::SchemaViolation("$search needs at least one word".to_string()));
    }
    if total_terms > MAX_SEARCH_TERMS {
        return Err(DataLayerError::SchemaViolation("$search has more than 16 words".to_string()));
    }

    let coll = text.collection;
    let (tri_expr, word_expr) = match_exprs(&format!("f_{path}"), &terms);

    let filter_clause = |table: &str, expr: String, params: &mut Vec<SqlValue>| {
        params.push(SqlValue::Text(expr));
        format!(
            "{coll}.rowid IN (SELECT rowid FROM _text_{coll}_{table} WHERE _text_{coll}_{table} \
             MATCH ?)"
        )
    };

    match mode {
        SearchMode::Filter => {
            let tri_clause = tri_expr.map(|expr| filter_clause("tri", expr, params));
            let word_clause = word_expr.map(|expr| filter_clause("word", expr, params));
            match (tri_clause, word_clause) {
                (Some(tri), Some(word)) => Ok(format!("({tri} AND {word})")),
                (Some(tri), None) => Ok(tri),
                (None, Some(word)) => Ok(word),
                (None, None) => unreachable!("checked total_terms > 0"),
            }
        }
        SearchMode::Ranked(selected) => {
            if selected.is_some() {
                return Err(DataLayerError::SchemaViolation(
                    "query-ranked filter has more than one $search".to_string(),
                ));
            }
            if let Some(expr) = tri_expr {
                *selected = Some(RankedMatch { table: format!("_text_{coll}_tri"), expr });
                Ok(word_expr
                    .map(|expr| filter_clause("word", expr, params))
                    .unwrap_or_else(|| "1=1".to_string()))
            } else if let Some(expr) = word_expr {
                *selected = Some(RankedMatch { table: format!("_text_{coll}_word"), expr });
                Ok("1=1".to_string())
            } else {
                Err(DataLayerError::Internal("a ranked filter had no text term".to_string()))
            }
        }
    }
}
