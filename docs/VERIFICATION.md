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
- **No optimisation loop yet.** The work is `PRAGMA` reads and string building; there is no measured
  hot path to improve at this stage, so no changes were made under the "only keep gains above 5%"
  rule.
