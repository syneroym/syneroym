use rusqlite::{Connection, types::Value as SqlValue};

use super::{
    MAX_QUERY_PAGE_SIZE, query::run_prepared_read, query_raw::map_query_raw_step_error,
    schema::RECORD_COLUMNS, text_index,
};
use crate::{
    errors::map_rusqlite_error,
    filter,
    host_store::{DataLayerError, RankedOptions, RankedRecord, RecordReadValue},
    text_match::TextFields,
};

pub(super) fn do_query_ranked(
    conn: &mut Connection,
    collection: &str,
    opts: &RankedOptions,
    sieve: Option<&syneroym_fdae::CompiledSieve>,
) -> Result<Vec<RankedRecord>, DataLayerError> {
    let limit = opts.limit.unwrap_or(MAX_QUERY_PAGE_SIZE).min(MAX_QUERY_PAGE_SIZE);

    run_prepared_read(conn, collection, Some(opts.filter.as_str()), sieve, |conn, sieve_data| {
        let text_fields_vec = text_index::fields(conn, collection)?;
        let text_fields = Some(TextFields { collection, fields: &text_fields_vec });
        let (compiled, rank) = filter::compile_ranked_filter(&opts.filter, text_fields.as_ref())?;

        let mut clauses = Vec::new();
        let mut params = Vec::with_capacity(compiled.params.len() + 3);
        params.push(SqlValue::Text(rank.expr));
        if let Some((clause, sieve_params)) = sieve_data {
            clauses.push(clause);
            params.extend(sieve_params);
        }
        clauses.push(format!("({})", compiled.where_clause));
        params.extend(compiled.params);
        params.push(SqlValue::Integer(i64::from(limit)));

        let table = rank.table;
        let sql = format!(
            "SELECT {RECORD_COLUMNS}, -r.s AS score FROM {collection} JOIN (SELECT rowid, \
             bm25({table}) AS s FROM {table} WHERE {table} MATCH ?) r ON r.rowid = \
             {collection}.rowid WHERE {} ORDER BY score DESC, +{collection}.id ASC LIMIT ?",
            clauses.join(" AND ")
        );

        let mut stmt = conn.prepare(&sql).map_err(map_rusqlite_error)?;
        stmt.query_map(rusqlite::params_from_iter(params.iter()), |row| {
            Ok(RankedRecord {
                record: RecordReadValue {
                    id: row.get::<_, String>(0)?,
                    payload: row.get::<_, String>(1)?.into_bytes(),
                    creator_id: row.get(2)?,
                    created_at: row.get::<_, i64>(3)? as u64,
                    updated_at: row.get::<_, i64>(4)? as u64,
                },
                score: row.get::<_, f64>(5)?,
            })
        })
        .map_err(map_rusqlite_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(map_query_raw_step_error)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests;
