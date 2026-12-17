//! Reading a SQLite schema into the model.

use std::path::Path;

use rusqlite::Connection;

use crate::error::{Error, Result};
use crate::model::{Column, Index, Schema, Table};

/// Read the schema of the SQLite database at `path`.
///
/// # Errors
///
/// Returns an error when the file cannot be opened or a `PRAGMA` fails.
pub fn introspect(path: &Path) -> Result<Schema> {
    let connection = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    introspect_connection(&connection)
}

/// Read the schema from an open connection.
///
/// # Errors
///
/// Returns an error when a `PRAGMA` fails.
pub fn introspect_connection(connection: &Connection) -> Result<Schema> {
    let mut statement = connection.prepare(
        "SELECT name FROM sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
         ORDER BY name",
    )?;
    let names: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<_, _>>()?;

    let mut tables = Vec::with_capacity(names.len());
    for name in names {
        tables.push(read_table(connection, &name)?);
    }
    Ok(Schema { tables })
}

fn read_table(connection: &Connection, name: &str) -> Result<Table> {
    let mut columns = Vec::new();
    {
        let mut statement = connection
            .prepare("SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info(?1)")?;
        let rows = statement.query_map([name], |row| {
            let pk: u32 = row.get(4)?;
            Ok(Column {
                name: row.get(0)?,
                ty: row.get(1)?,
                not_null: row.get::<_, i64>(2)? != 0,
                default: row.get(3)?,
                pk_position: (pk > 0).then_some(pk),
            })
        })?;
        for column in rows {
            columns.push(column?);
        }
    }

    let mut indexes = Vec::new();
    {
        let mut statement = connection
            .prepare("SELECT name, \"unique\" FROM pragma_index_list(?1) ORDER BY name")?;
        let listed = statement
            .query_map([name], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? != 0))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (index_name, unique) in listed {
            // SQLite creates an implicit index for every UNIQUE and PRIMARY KEY
            // constraint and gives it a reserved name; it cannot be created by
            // hand and the constraint that owns it is already in the schema.
            if index_name.starts_with("sqlite_autoindex_") {
                continue;
            }
            let mut column_statement =
                connection.prepare("SELECT name FROM pragma_index_info(?1) ORDER BY seqno")?;
            let columns: Vec<String> = column_statement
                .query_map([&index_name], |row| row.get::<_, Option<String>>(0))?
                .filter_map(|value| value.ok().flatten())
                .collect();
            indexes.push(Index {
                name: index_name,
                columns,
                unique,
            });
        }
    }
    indexes.sort_by(|a, b| a.name.cmp(&b.name));

    if columns.is_empty() {
        return Err(Error::Schema(format!(
            "table {name} has no readable columns"
        )));
    }
    Ok(Table {
        name: name.to_string(),
        columns,
        indexes,
    })
}
