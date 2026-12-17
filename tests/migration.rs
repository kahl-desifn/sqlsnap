//! A generated migration must really turn one schema into another, keep the
//! rows that survive, and be a no-op when run twice.

use std::path::Path;

use rusqlite::Connection;
use sqlsnap::diff::diff;
use sqlsnap::migrate::render;
use sqlsnap::sqlite;

fn create(path: &Path, sql: &str) {
    let connection = Connection::open(path).expect("open");
    connection.execute_batch(sql).expect("fixture");
}

fn apply(path: &Path, statements: &[String]) {
    let connection = Connection::open(path).expect("open");
    for statement in statements {
        connection
            .execute_batch(statement)
            .unwrap_or_else(|err| panic!("{err} while running {statement}"));
    }
}

#[test]
fn a_changed_column_is_rebuilt_without_losing_rows() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(
        &v1,
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT, age TEXT);
         INSERT INTO users VALUES (1, 'a@example.invalid', '30'), (2, 'b@example.invalid', '40');",
    );
    create(
        &v2,
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL, age INTEGER);",
    );

    let before = sqlite::introspect(&v1).expect("introspect v1");
    let after = sqlite::introspect(&v2).expect("introspect v2");
    let statements = render(&diff(&before, &after), &before, &after);
    assert!(statements.iter().any(|s| s.contains("__sqlsnap_new")));
    apply(&v1, &statements);

    let migrated = sqlite::introspect(&v1).expect("introspect migrated");
    assert_eq!(diff(&migrated, &after), vec![], "schema should match");

    let connection = Connection::open(&v1).expect("open");
    let rows: Vec<(i64, String, i64)> = connection
        .prepare("SELECT id, email, age FROM users ORDER BY id")
        .expect("prepare")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows");
    assert_eq!(rows.len(), 2, "rows must survive the rebuild");
    assert_eq!(rows[1].2, 40, "values are converted to the new type");
}

#[test]
fn applying_the_same_migration_twice_changes_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(&v1, "CREATE TABLE t (id INTEGER PRIMARY KEY);");
    create(&v2, "CREATE TABLE t (id INTEGER PRIMARY KEY, note TEXT);");

    let before = sqlite::introspect(&v1).expect("v1");
    let after = sqlite::introspect(&v2).expect("v2");
    let statements = render(&diff(&before, &after), &before, &after);
    apply(&v1, &statements);

    let migrated = sqlite::introspect(&v1).expect("migrated");
    let again = render(&diff(&migrated, &after), &migrated, &after);
    assert!(again.is_empty(), "nothing left to do: {again:?}");
}

#[test]
fn a_dropped_table_and_its_index_are_removed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let v1 = dir.path().join("v1.db");
    let v2 = dir.path().join("v2.db");
    create(
        &v1,
        "CREATE TABLE keep (id INTEGER PRIMARY KEY);
         CREATE TABLE gone (id INTEGER PRIMARY KEY, at TEXT);
         CREATE INDEX idx_gone_at ON gone(at);",
    );
    create(&v2, "CREATE TABLE keep (id INTEGER PRIMARY KEY);");

    let before = sqlite::introspect(&v1).expect("v1");
    let after = sqlite::introspect(&v2).expect("v2");
    apply(&v1, &render(&diff(&before, &after), &before, &after));
    assert_eq!(
        diff(&sqlite::introspect(&v1).expect("migrated"), &after),
        vec![]
    );
}
