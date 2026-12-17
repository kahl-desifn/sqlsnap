//! The seeder must be deterministic, anonymized, and must never emit a value it
//! read from the source database.

use std::path::Path;

use rusqlite::Connection;
use sqlsnap::seed;
use sqlsnap::sqlite;

#[test]
fn seeded_rows_are_deterministic_and_contain_no_real_data() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("real.db");
    let connection = Connection::open(&path).expect("open");
    connection
        .execute_batch(
            "CREATE TABLE customers (
                 id INTEGER PRIMARY KEY,
                 email TEXT NOT NULL,
                 full_name TEXT,
                 created_at TEXT
             );
             INSERT INTO customers VALUES (1, 'ahmed.real@company.example', 'Ahmed Real', '2025-01-01');",
        )
        .expect("fixture");
    drop(connection);

    let schema = sqlite::introspect(&path).expect("introspect");
    let table = schema.table("customers").expect("table");
    let first = seed::statements(table, 5, 7);
    let second = seed::statements(table, 5, 7);
    assert_eq!(first, second, "same seed, same rows");
    assert_eq!(first.len(), 5);

    let joined = first.join("\n");
    assert!(
        !joined.contains("ahmed.real@company.example"),
        "real email leaked"
    );
    assert!(!joined.contains("Ahmed Real"), "real name leaked");
    assert!(joined.contains("@example.invalid"), "values look fake");

    let other = seed::statements(table, 5, 8);
    assert_ne!(first, other, "a different seed gives different data");

    let target = dir.path().join("seeded.db");
    let target_connection = Connection::open(&target).expect("open target");
    target_connection
        .execute_batch(
            "CREATE TABLE customers (id INTEGER PRIMARY KEY, email TEXT NOT NULL, full_name TEXT, created_at TEXT);",
        )
        .expect("schema");
    for statement in &first {
        target_connection.execute_batch(statement).expect("insert");
    }
    let count: i64 = target_connection
        .query_row("SELECT count(*) FROM customers", [], |row| row.get(0))
        .expect("count");
    assert_eq!(count, 5);
}

#[test]
fn an_unknown_table_is_reported_not_guessed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("empty.db");
    Connection::open(&path).expect("open");
    let schema = sqlite::introspect(Path::new(&path)).expect("introspect");
    assert!(schema.table("nothing_here").is_none());
}
