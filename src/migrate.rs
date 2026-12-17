//! Turning a list of changes into SQL that SQLite and Postgres both accept.
//!
//! SQLite can add a column in place but cannot change one, so a changed or
//! dropped column is applied by rebuilding the table: create it under a
//! temporary name, copy the columns that survive, drop the old table and
//! rename. The rebuild keeps the data and is what `sqlite3` users do by hand.

use crate::diff::Change;
use crate::model::{Schema, Table};

/// Render `changes` as SQL statements to move `from` to `to`.
#[must_use]
pub fn render(changes: &[Change], from: &Schema, to: &Schema) -> Vec<String> {
    let mut statements = Vec::new();
    for change in changes {
        match change {
            Change::DroppedTable(name) => statements.push(format!("DROP TABLE \"{name}\";")),
            Change::AddedTable(table) => {
                statements.push(create_table(table));
                for index in &table.indexes {
                    statements.push(create_index(&table.name, index));
                }
            }
            Change::AddedColumn { table, column } => {
                // SQLite refuses a NOT NULL column without a default on a table
                // that may hold rows; the same statement is valid in Postgres.
                statements.push(format!(
                    "ALTER TABLE \"{table}\" ADD COLUMN {};",
                    column_sql(column, false)
                ));
            }
            Change::DroppedColumn { table, .. } | Change::ChangedColumn { table, .. } => {
                if let Some(target) = to.table(table) {
                    statements.extend(rebuild(from.table(table), target));
                }
            }
            Change::DroppedIndex { index, .. } => {
                statements.push(format!("DROP INDEX \"{}\";", index.name));
            }
            Change::AddedIndex { table, index } => {
                statements.push(create_index(table, index));
            }
        }
    }
    statements
}

/// The `CREATE TABLE` statement for `table`, without its indexes.
#[must_use]
pub fn create_table(table: &Table) -> String {
    let key_count = table
        .columns
        .iter()
        .filter(|column| column.pk_position.is_some())
        .count();
    let columns: Vec<String> = table
        .columns
        .iter()
        .map(|column| column_sql(column, key_count == 1))
        .collect();
    let mut body = columns.join(", ");
    let primary_key: Vec<&str> = {
        let mut keyed: Vec<(u32, &str)> = table
            .columns
            .iter()
            .filter_map(|column| {
                column
                    .pk_position
                    .map(|position| (position, column.name.as_str()))
            })
            .collect();
        keyed.sort_unstable();
        keyed.into_iter().map(|(_, name)| name).collect()
    };
    if primary_key.len() > 1 {
        let columns = primary_key
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ");
        body = format!("{body}, PRIMARY KEY ({columns})");
    }
    format!("CREATE TABLE \"{}\" ({body});", table.name)
}

fn create_index(table: &str, index: &crate::model::Index) -> String {
    let columns = index
        .columns
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "CREATE {}INDEX \"{}\" ON \"{}\" ({});",
        if index.unique { "UNIQUE " } else { "" },
        index.name,
        table,
        columns
    )
}

fn column_sql(column: &crate::model::Column, inline_primary_key: bool) -> String {
    let mut sql = format!("\"{}\" {}", column.name, column.ty);
    if column.not_null {
        sql.push_str(" NOT NULL");
    }
    if let Some(default) = &column.default {
        sql = format!("{sql} DEFAULT {default}");
    }
    if inline_primary_key && column.pk_position.is_some() {
        sql.push_str(" PRIMARY KEY");
    }
    sql
}

/// Statements that rebuild `table` into `target`, keeping the shared columns.
fn rebuild(current: Option<&Table>, target: &Table) -> Vec<String> {
    let temporary = format!("{}__sqlsnap_new", target.name);
    let mut statements = Vec::new();
    if let Some(current) = current {
        statements.push(format!("DROP TABLE IF EXISTS \"{temporary}\";"));
        let mut renamed = target.clone();
        renamed.name.clone_from(&temporary);
        statements.push(create_table(&renamed));

        let shared: Vec<String> = target
            .columns
            .iter()
            .filter(|column| current.column(&column.name).is_some())
            .map(|column| format!("\"{}\"", column.name))
            .collect();
        if !shared.is_empty() {
            let columns = shared.join(", ");
            statements.push(format!(
                "INSERT INTO \"{temporary}\" ({columns}) SELECT {columns} FROM \"{}\";",
                target.name
            ));
        }
        statements.push(format!("DROP TABLE \"{}\";", target.name));
    }
    statements.push(format!(
        "ALTER TABLE \"{temporary}\" RENAME TO \"{}\";",
        target.name
    ));
    for index in &target.indexes {
        statements.push(create_index(&target.name, index));
    }
    statements
}
