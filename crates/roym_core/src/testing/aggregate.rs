//! The part of `patch` and `aggregate` that Roym uses, for the in-memory data
//! layer: a merge patch, and `$match` with `$group` and `$sum`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use syneroym_app_host::types::data_layer::{DataLayerError, RawQueryResult, SqlValue};

use crate::testing::data_layer::matches_filter;

/// RFC 7396: a `null` removes a field, an object merges, anything else
/// replaces.
pub(crate) fn apply_merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(fields) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Some(object) = target.as_object_mut() else { return };
    for (name, value) in fields {
        if value.is_null() {
            object.remove(name);
        } else {
            apply_merge_patch(object.entry(name.clone()).or_insert(Value::Null), value);
        }
    }
}

fn unsupported(what: &str) -> DataLayerError {
    DataLayerError::SchemaViolation(format!("the test host does not support {what}"))
}

/// The value of the `_id` field of a group. The order of the variants is the
/// order that SQLite gives them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum GroupKey {
    Null,
    Integer(i64),
    Text(String),
}

impl GroupKey {
    fn of(value: Option<&Value>) -> Self {
        match value {
            Some(Value::String(text)) => Self::Text(text.clone()),
            Some(value) => value.as_i64().map_or(Self::Null, Self::Integer),
            None => Self::Null,
        }
    }

    fn into_sql(self) -> SqlValue {
        match self {
            Self::Null => SqlValue::Null,
            Self::Integer(n) => SqlValue::Integer(n),
            Self::Text(text) => SqlValue::Text(text),
        }
    }
}

/// The rows that pass `$match`, grouped by the `_id` field path or all in one
/// group, in the order of the group value.
fn group<'a>(
    rows: impl Iterator<Item = &'a Vec<u8>>,
    matcher: Option<&Value>,
    by: Option<&str>,
) -> BTreeMap<Option<GroupKey>, Vec<Value>> {
    let mut groups: BTreeMap<Option<GroupKey>, Vec<Value>> = BTreeMap::new();
    for payload in rows {
        if matcher.is_some_and(|filter| !matches_filter(payload, filter)) {
            continue;
        }
        let Ok(row) = serde_json::from_slice::<Value>(payload) else { continue };
        let key = by.map(|field| GroupKey::of(row.get(field)));
        groups.entry(key).or_default().push(row);
    }
    // Without `_id` there is one group even when no row matches, as in SQL.
    if by.is_none() {
        groups.entry(None).or_default();
    }
    groups
}

/// `$sum: 1` counts the rows; `$sum: "<field>"` adds a whole number field and
/// is `null` when no row has it.
fn sum(rows: &[Value], argument: &Value) -> Result<SqlValue, DataLayerError> {
    match argument {
        Value::Number(n) if n.as_i64() == Some(1) => {
            Ok(SqlValue::Integer(i64::try_from(rows.len()).unwrap_or(i64::MAX)))
        }
        Value::String(field) => {
            let mut values = rows.iter().filter_map(|row| row.get(field)?.as_i64()).peekable();
            Ok(match values.peek() {
                Some(_) => SqlValue::Integer(values.sum()),
                None => SqlValue::Null,
            })
        }
        _ => Err(unsupported("this $sum argument")),
    }
}

/// `$min` over whole numbers.
fn least(rows: &[Value], argument: &Value) -> Result<SqlValue, DataLayerError> {
    let field = argument.as_str().ok_or_else(|| unsupported("this $min argument"))?;
    let values = rows.iter().filter_map(|row| row.get(field).and_then(Value::as_i64));
    Ok(values.min().map_or(SqlValue::Null, SqlValue::Integer))
}

/// `$sort` on one column of whole numbers.
fn sort_rows(
    rows: &mut [Vec<SqlValue>],
    columns: &[String],
    sort: &Value,
) -> Result<(), DataLayerError> {
    let spec = sort.as_object().filter(|spec| spec.len() == 1);
    let (name, direction) =
        spec.and_then(|spec| spec.iter().next()).ok_or_else(|| unsupported("this $sort"))?;
    let at = columns.iter().position(|c| c == name).ok_or_else(|| unsupported("this $sort"))?;
    let number = |row: &Vec<SqlValue>| match row[at] {
        SqlValue::Integer(value) => Some(value),
        _ => None,
    };
    rows.sort_by_key(number);
    if direction.as_i64() == Some(-1) {
        rows.reverse();
    }
    Ok(())
}

pub(crate) fn aggregate<'a>(
    rows: impl Iterator<Item = &'a Vec<u8>>,
    pipeline: &str,
) -> Result<RawQueryResult, DataLayerError> {
    let document: Map<String, Value> =
        serde_json::from_str(pipeline).map_err(|e| unsupported(&e.to_string()))?;
    if let Some(stage) =
        document.keys().find(|k| !matches!(k.as_str(), "$match" | "$group" | "$sort" | "$limit"))
    {
        return Err(unsupported(stage));
    }
    let spec = document
        .get("$group")
        .and_then(Value::as_object)
        .ok_or_else(|| unsupported("a pipeline with no $group"))?;
    let by = spec.get("_id").and_then(Value::as_str);
    let accumulators: Vec<(&String, &Value)> =
        spec.iter().filter(|(alias, _)| alias.as_str() != "_id").collect();

    let mut columns: Vec<String> = by.map(|_| "_id".to_string()).into_iter().collect();
    columns.extend(accumulators.iter().map(|(alias, _)| (*alias).clone()));
    let mut out = Vec::new();
    for (key, group_rows) in group(rows, document.get("$match"), by) {
        let mut row: Vec<SqlValue> = key.map(GroupKey::into_sql).into_iter().collect();
        for (_, accumulator) in &accumulators {
            row.push(match (accumulator.get("$sum"), accumulator.get("$min")) {
                (Some(argument), _) => sum(&group_rows, argument)?,
                (None, Some(argument)) => least(&group_rows, argument)?,
                (None, None) => return Err(unsupported("this operator")),
            });
        }
        out.push(row);
    }
    if let Some(sort) = document.get("$sort") {
        sort_rows(&mut out, &columns, sort)?;
    }
    if let Some(limit) = document.get("$limit") {
        let limit = limit.as_u64().ok_or_else(|| unsupported("this $limit"))?;
        out.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
    }
    Ok(RawQueryResult { columns, rows: out })
}
