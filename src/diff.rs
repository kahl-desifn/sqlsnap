//! Comparing two schemas.

use crate::model::{Column, Index, Schema, Table};

/// One difference between two schemas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A table exists only in the target.
    AddedTable(Table),
    /// A table exists only in the source.
    DroppedTable(String),
    /// A column exists only in the target.
    AddedColumn {
        /// Table the column belongs to.
        table: String,
        /// The new column.
        column: Column,
    },
    /// A column exists only in the source.
    DroppedColumn {
        /// Table the column belonged to.
        table: String,
        /// The removed column.
        column: Column,
    },
    /// A column exists in both with a different definition.
    ChangedColumn {
        /// Table the column belongs to.
        table: String,
        /// Definition in the source schema.
        before: Column,
        /// Definition in the target schema.
        after: Column,
    },
    /// An index exists only in the target.
    AddedIndex {
        /// Table the index is on.
        table: String,
        /// The new index.
        index: Index,
    },
    /// An index exists only in the source.
    DroppedIndex {
        /// Table the index was on.
        table: String,
        /// The removed index.
        index: Index,
    },
}

/// Diff `from` into `to`. Changes are ordered so a migration can apply them in
/// sequence: dropped tables, then per table columns and indexes, then new tables.
#[must_use]
pub fn diff(from: &Schema, to: &Schema) -> Vec<Change> {
    let mut changes = Vec::new();

    for table in &from.tables {
        if to.table(&table.name).is_none() {
            changes.push(Change::DroppedTable(table.name.clone()));
        }
    }

    for table in &from.tables {
        let Some(target) = to.table(&table.name) else {
            continue;
        };
        for column in &table.columns {
            match target.column(&column.name) {
                None => changes.push(Change::DroppedColumn {
                    table: table.name.clone(),
                    column: column.clone(),
                }),
                Some(after) if after != column => changes.push(Change::ChangedColumn {
                    table: table.name.clone(),
                    before: column.clone(),
                    after: after.clone(),
                }),
                Some(_) => {}
            }
        }
        for column in &target.columns {
            if table.column(&column.name).is_none() {
                changes.push(Change::AddedColumn {
                    table: target.name.clone(),
                    column: column.clone(),
                });
            }
        }
        for index in &table.indexes {
            if !target.indexes.iter().any(|other| other.name == index.name) {
                changes.push(Change::DroppedIndex {
                    table: table.name.clone(),
                    index: index.clone(),
                });
            }
        }
        for index in &target.indexes {
            if !table.indexes.iter().any(|other| other.name == index.name) {
                changes.push(Change::AddedIndex {
                    table: target.name.clone(),
                    index: index.clone(),
                });
            }
        }
    }

    for table in &to.tables {
        if from.table(&table.name).is_none() {
            changes.push(Change::AddedTable(table.clone()));
        }
    }

    changes
}
