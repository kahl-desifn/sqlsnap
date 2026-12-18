# sqlsnap

Compare two database schemas, generate the SQL that closes the gap, and fill an empty database with
anonymized rows. One binary, no server, no migration framework to adopt.

```
$ sqlsnap diff --from prod.db --to dev.db
- table notes
+ column users.age INTEGER
+ table tags

$ sqlsnap migrate --from prod.db --to dev.db --apply-to staging-copy.db
applied 4 statements; schema now matches

$ sqlsnap seed --db dev.db --table users --rows 100 --apply-to dev.db
inserted 100 rows into users
```

`migrate --apply-to` applies the statements and then re-reads the schema: it exits non-zero if the
result still differs from the target, so "the migration worked" is a checked fact, not a hope.

## Commands

| Command | What it does |
| --- | --- |
| `sqlsnap dump --db FILE` | Print `CREATE TABLE` statements for every table, with its indexes |
| `sqlsnap diff --from A --to B` | List added and dropped tables, columns and indexes, and changed columns |
| `sqlsnap migrate --from A --to B` | Print the SQL that turns A into B (`--out FILE` to write it) |
| `sqlsnap migrate ... --apply-to C` | Apply it to C and verify the schema now matches B |
| `sqlsnap seed --db A --table T --rows N` | Print anonymized `INSERT`s for T (`--apply-to C` to run them) |

`--seed N` on `seed` makes the data reproducible: the same seed and schema give the same rows.

### Flags

| Flag | Command | Meaning |
| --- | --- | --- |
| `--db FILE` | `dump`, `seed` | Database to read the schema from |
| `--from FILE` | `diff`, `migrate` | The current schema |
| `--to FILE` | `diff`, `migrate` | The schema you want |
| `--out FILE` | `migrate` | Write the statements to a file instead of stdout |
| `--apply-to FILE` | `migrate`, `seed` | Run the statements against this database |
| `--table NAME` | `seed` | Table to fill |
| `--rows N` | `seed` | How many rows (default 10) |
| `--seed N` | `seed` | Generator seed; the same value reproduces the same rows (default 1) |

Exit codes: `0` success, `2` any failure, including a migration whose result does not match the
target. The message goes to stderr and names the statement that failed.

### What is checked

Nine end-to-end checks run against the release binary (`scripts/e2e.sh`) and fifteen tests cover the
diff, the rebuild path, the seeder and the audit's edge cases (`cargo test --all`). Both lists, with what each one proves,
are in `docs/VERIFICATION.md`; raw output is in `docs/evidence/`.

## Install

Download the archive for your platform from the
[latest release](https://github.com/kahl-desifn/sqlsnap/releases/latest) and put the binary on your
`PATH`. Linux builds are static musl binaries; Windows builds are `x86_64-pc-windows-msvc`. macOS
builds are not published because the macOS runners for this repository are cancelled in the queue,
so those artifacts could never be produced or tested. Build from source on a Mac with
`cargo build --release`.

## Performance

Measured on one vCPU (Xeon Platinum 8375C) against a schema of 200 tables, 4200 columns and 200
indexes, wall clock for the whole process:

| Command | Time |
| --- | --- |
| `dump` | 11 ms |
| `diff` (200 tables against 200 tables) | 19 ms |
| `migrate` (20 statements printed) | 20 ms |
| `migrate --apply-to` (20 statements applied, then verified) | 61 ms |

Most of each number is fixed cost: process start and reading both schemas. The fixture and the
method are in `docs/bench.txt`.

## How a migration is built

```mermaid
flowchart LR
    A[database file] -->|PRAGMA table_info / index_list| M[schema model]
    B[target file] -->|PRAGMA table_info / index_list| M2[schema model]
    M --> D[diff]
    M2 --> D
    D --> R[SQL renderer]
    R -->|ALTER TABLE ADD COLUMN| S[statements]
    R -->|CREATE TABLE / DROP TABLE| S
    R -->|rebuild: create, copy, drop, rename| S
    S -->|--apply-to| V[apply and re-introspect]
    V -->|still different| E[exit 2 with the remaining diff]
```

SQLite can add a column in place but cannot change one, so a changed or dropped column is applied by
rebuilding the table: create it under `<name>__sqlsnap_new`, copy the surviving columns, drop the
old table, rename. Rows are kept; the integration tests check that.

## What the seeder does

Values come from the column name and its declared type, never from the data: `email` becomes
`user7.431@example.invalid`, `name` becomes `cedar-0007`, integers count rows, and dates are a fixed
timestamp. The test suite asserts that a real address present in the source never appears in the
output.

## Roadmap

- **Postgres introspection and migration.** The backlog item names SQLite and Postgres; only SQLite
  ships in 0.1.0. This was built in an environment with the Postgres 14 client tools and no server
  binary (`initdb`, `pg_ctl`, `postgres` are absent), so Postgres could not be written and verified
  against a real instance. **Postgres support is therefore unverified and not implemented**, and no
  code for it has been written rather than shipping something that was never run.
- Foreign-key aware ordering for migrations and seeding.
- Views, triggers and `CHECK` constraints in the diff.
- Seeding a table that already holds rows (needs key offsetting or conflict handling).

## Limits

- **SQLite only, so far.** Postgres introspection is the next step in this project; the schema model
  and the diff already carry no SQLite specifics.
- The seeder writes ids `1..n`, so seed an empty database or a table without a conflicting primary
  key. Seeding a table that already holds rows fails on the key rather than silently skipping rows.
- Foreign keys are not generated or ordered: a seeded child table can violate them.
- Generated SQL covers tables, columns and indexes. Views, triggers and constraints beyond
  `NOT NULL`, `DEFAULT` and `PRIMARY KEY` are not diffed yet.
- `DEFAULT` values are copied as the database reports them, which is the same text on both sides.

## Development

```
cargo test --all
cargo clippy --all-targets --all-features -- -D warnings
./scripts/e2e.sh
```

`docs/VERIFICATION.md` lists what has actually been run and what has not; raw output is in
`docs/evidence/`. MIT licensed.
