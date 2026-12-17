//! Edge cases found while auditing: awkward identifiers, composite keys,
//! empty schemas, defaults, and a migration SQLite cannot do.

use std::path::Path;

use rusqlite::Connection;
use sqlsnap::diff::diff;
use sqlsnap::migrate::render;
use sqlsnap::sqlite;

fn create(path: &Path, sql: &str) {
    let connection = Connection::open(path).expect("open");
    connection.execute_batch(sql).expect("fixture");
}

fn apply(path: &Path, statements: &[String]) -> Result<(), String> {
    let connection = Connection::open(path).expect("open");
    for statement in statements {
        connection
            .execute_batch(statement)
            .map_err(|err| format!("{err} while running {statement}"))?;
    }
    Ok(())
}

#[test]
fn identifiers_with_spaces_and_keywords_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(
        &v1,
        "CREATE TABLE \"order lines\" (\"id\" INTEGER PRIMARY KEY, \"select\" TEXT);
         INSERT INTO \"order lines\" VALUES (1, 'a');",
    );
    create(
        &v2,
        "CREATE TABLE \"order lines\" (\"id\" INTEGER PRIMARY KEY, \"select\" TEXT, \"group\" TEXT);",
    );
    let before = sqlite::introspect(&v1).expect("v1");
    let after = sqlite::introspect(&v2).expect("v2");
    let statements = render(&diff(&before, &after), &before, &after);
    apply(&v1, &statements).expect("applies");
    assert_eq!(diff(&sqlite::introspect(&v1).expect("v1"), &after), vec![]);
}

#[test]
fn a_composite_primary_key_survives_a_rebuild() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(
        &v1,
        "CREATE TABLE pairs (a INTEGER, b INTEGER, note TEXT, PRIMARY KEY (a, b));
         INSERT INTO pairs VALUES (1, 2, 'keep');",
    );
    create(
        &v2,
        "CREATE TABLE pairs (a INTEGER, b INTEGER, note TEXT NOT NULL, PRIMARY KEY (a, b));",
    );
    let before = sqlite::introspect(&v1).expect("v1");
    let after = sqlite::introspect(&v2).expect("v2");
    let statements = render(&diff(&before, &after), &before, &after);
    apply(&v1, &statements).expect("applies");
    assert_eq!(diff(&sqlite::introspect(&v1).expect("v1"), &after), vec![]);
    let kept: i64 = Connection::open(&v1)
        .expect("open")
        .query_row("SELECT count(*) FROM pairs", [], |row| row.get(0))
        .expect("count");
    assert_eq!(kept, 1);
}

#[test]
fn an_empty_schema_diffs_into_a_full_one() {
    let dir = tempfile::tempdir().expect("temp dir");
    let empty = dir.path().join("empty.db");
    let full = dir.path().join("full.db");
    create(&empty, "");
    create(
        &full,
        "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT DEFAULT 'x');
         CREATE INDEX idx_t_name ON t(name);",
    );
    let before = sqlite::introspect(&empty).expect("empty");
    let after = sqlite::introspect(&full).expect("full");
    assert!(before.tables.is_empty());
    let statements = render(&diff(&before, &after), &before, &after);
    apply(&empty, &statements).expect("applies");
    let migrated = sqlite::introspect(&empty).expect("migrated");
    assert_eq!(diff(&migrated, &after), vec![]);
    assert_eq!(
        migrated
            .table("t")
            .expect("t")
            .column("name")
            .expect("name")
            .default
            .as_deref(),
        Some("'x'"),
        "the default survives introspection and regeneration"
    );
}

#[test]
fn adding_a_not_null_column_without_a_default_fails_loudly() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(
        &v1,
        "CREATE TABLE t (id INTEGER PRIMARY KEY);
         INSERT INTO t VALUES (1);",
    );
    create(
        &v2,
        "CREATE TABLE t (id INTEGER PRIMARY KEY, must TEXT NOT NULL);",
    );
    let before = sqlite::introspect(&v1).expect("v1");
    let after = sqlite::introspect(&v2).expect("v2");
    let statements = render(&diff(&before, &after), &before, &after);
    let outcome = apply(&v1, &statements);
    assert!(
        outcome.is_err(),
        "SQLite cannot add a NOT NULL column to a table with rows, and the tool must say so"
    );
    let message = outcome.expect_err("error");
    assert!(
        message.contains("must"),
        "the error names the column: {message}"
    );
}
