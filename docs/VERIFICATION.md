# Verification log

Every claim here comes from a command run in this environment. Raw output is in `docs/evidence/`.

## What was verified

| Claim | How | Evidence |
| --- | --- | --- |
| The schema of a real SQLite file is read correctly | two fixture databases created with Python's `sqlite3`, then `sqlsnap dump` | `docs/evidence/e2e.txt` check 02 |
| The diff finds added columns and dropped tables | `sqlsnap diff` on the two fixtures | `docs/evidence/e2e.txt` checks 03-04 |
| A generated migration really produces the target schema | `sqlsnap migrate --apply-to` on a copy, which re-introspects and diffs again | `docs/evidence/e2e.txt` check 05 |
| Rows survive a table rebuild | a changed column forces the rebuild path; the test reads the rows back and checks the converted value | `tests/migration.rs`, `docs/evidence/tests.txt` |
| Applying the same migration twice is a no-op | render again after applying and assert the statement list is empty | `tests/migration.rs::applying_the_same_migration_twice_changes_nothing` |
| A dropped table takes its index with it | fixture with a table and an index, migrated, then re-diffed | `tests/migration.rs` |
| Seeded rows are deterministic and anonymized | same seed twice gives identical statements; a real address in the source never appears; different seeds differ; the statements run against the schema | `tests/seeding.rs`, `docs/evidence/e2e.txt` checks 07-08 |
| A composite primary key survives a rebuild | table with `PRIMARY KEY (a, b)`, rebuilt, then re-diffed and its row counted | `tests/hardening.rs` |
| Identifiers with spaces and SQL keywords round-trip | `"order lines"`, `"select"`, `"group"` migrated and re-diffed | `tests/hardening.rs` |
| An empty schema migrates into a full one, defaults included | empty file against a schema with `DEFAULT 'x'` and an index, applied then re-diffed | `tests/hardening.rs` |
| Adding a `NOT NULL` column without a default fails loudly | SQLite refuses it; the test asserts an error that names the column, not a panic | `tests/hardening.rs` |
| The published v0.1.0 Linux artifact works | downloaded `sqlsnap-x86_64-unknown-linux-musl.tar.gz` from the release, diffed two SQLite files, migrated one and verified, then seeded a copy | `docs/evidence/release.txt` |
| A missing database fails cleanly with exit 2 | `sqlsnap diff` on a path that does not exist | `docs/evidence/e2e.txt` check 09 |

## Not verified yet

- **Postgres.** The backlog item covers SQLite and Postgres; only SQLite is implemented so far. This
  machine has the Postgres 14 *client* tools only (`psql`, `pg_dump`, `pg_restore` and friends in
  `/usr/lib/postgresql/14/bin`) with no `initdb`, `pg_ctl` or `postgres` binary, so no local server
  can be started and no migration can be applied to one. Postgres support stays unimplemented until
  it can be written and verified against a real server, rather than guessed at.
- **Views, triggers, CHECK constraints, composite indexes with expressions.** Not read, so not
  diffed. `docs/VERIFICATION.md` will list them as covered only once a test shows it.
- **Large schemas.** Everything here was measured on two- and three-table fixtures.

## Research Protocol notes

- **The rebuild path is why `--apply-to` exists.** SQLite refuses to change a column type, so the
  honest way to check the generator is to apply it and re-read the schema instead of comparing SQL
  text. That is what the `--apply-to` flag does, and what the integration test asserts.
- **Seeding a populated table was tried and rejected.** The first e2e attempt seeded a table that
  already held rows and failed on the primary key. Rather than paper over it, the limit is documented
  and the e2e seeds an empty database.
- **Two bugs the audit found.** A composite primary key was rendered twice, once inline per column
  and once as a table constraint, which SQLite rejects; the inline form is now used only for a
  single-column key. And SQLite's implicit indexes for `UNIQUE` and primary-key constraints
  (`sqlite_autoindex_*`) were being re-created by hand, which fails because that name is reserved;
  they are skipped now, since the constraint that owns them is already in the table definition.
- **No optimisation loop yet.** The work is `PRAGMA` reads and string building; there is no measured
  hot path to improve at this stage, so no changes were made under the "only keep gains above 5%"
  rule.
