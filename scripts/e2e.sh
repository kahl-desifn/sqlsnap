#!/usr/bin/env bash
# End-to-end: build two real SQLite databases, diff them, apply the generated
# migration to a copy, and seed fake rows. Every check runs the real binary.
set -uo pipefail

BIN="${BIN:-target/release/sqlsnap}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
CHECKS=0
FAILS=0
OUT=""

check() {
  CHECKS=$((CHECKS + 1))
  if eval "$2"; then
    printf 'ok %02d  %s\n' "$CHECKS" "$1"
  else
    printf 'FAIL %02d  %s\n' "$CHECKS" "$1"
    FAILS=$((FAILS + 1))
  fi
}

echo "binary: $("$BIN" --version)"

python3 - "$WORK" <<'PY'
import sqlite3, sys
work = sys.argv[1]
old = sqlite3.connect(f"{work}/v1.db")
old.executescript("""
CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL, name TEXT);
CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL, created_at TEXT);
CREATE INDEX idx_notes_created ON notes(created_at);
INSERT INTO users (id, email, name) VALUES
  (1, 'ahmed.real@company.example', 'Ahmed Real'),
  (2, 'second@company.example', 'Second Person');
INSERT INTO notes (id, body) VALUES (1, 'a real note');
""")
old.commit()
new = sqlite3.connect(f"{work}/v2.db")
new.executescript("""
CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL, name TEXT, age INTEGER);
CREATE TABLE tags (id INTEGER PRIMARY KEY, label TEXT NOT NULL);
CREATE UNIQUE INDEX idx_tags_label ON tags(label);
""")
new.commit()
PY
check "fixtures exist" '[ -f "$WORK/v1.db" ] && [ -f "$WORK/v2.db" ]'

OUT="$("$BIN" dump --db "$WORK/v1.db")"
check "dump lists the real tables" 'printf "%s" "$OUT" | grep -q "CREATE TABLE \"users\"" && printf "%s" "$OUT" | grep -q "CREATE TABLE \"notes\""'

OUT="$("$BIN" diff --from "$WORK/v1.db" --to "$WORK/v2.db")"
check "diff finds the added column" 'printf "%s" "$OUT" | grep -q "+ column users.age"'
check "diff finds the dropped table" 'printf "%s" "$OUT" | grep -q "\- table notes"'

cp "$WORK/v1.db" "$WORK/copy.db"
OUT="$("$BIN" migrate --from "$WORK/v1.db" --to "$WORK/v2.db" --apply-to "$WORK/copy.db" 2>&1)"
STATUS=$?
check "the generated migration applies and the schema matches" '[ "$STATUS" -eq 0 ] && printf "%s" "$OUT" | grep -q "schema now matches"'

ROWS=$(python3 -c "import sqlite3;print(sqlite3.connect('$WORK/copy.db').execute('select count(*) from users').fetchone()[0])")
check "rows survive the migration" '[ "$ROWS" = "2" ]'

# Seeding targets an empty database: the seeder writes ids 1..n, so seeding a
# table that already holds rows would collide on the primary key.
cp "$WORK/v2.db" "$WORK/empty.db"
OUT="$("$BIN" seed --db "$WORK/v2.db" --table users --rows 4 --apply-to "$WORK/empty.db" 2>&1)"
SEEDED=$(python3 -c "import sqlite3;print(sqlite3.connect('$WORK/empty.db').execute('select count(*) from users').fetchone()[0])")
REAL=$(python3 -c "import sqlite3;print(sqlite3.connect('$WORK/empty.db').execute('select count(*) from users where email like \"%company.example\"').fetchone()[0])")
FAKE=$(python3 -c "import sqlite3;print(sqlite3.connect('$WORK/empty.db').execute('select count(*) from users where email like \"%example.invalid\"').fetchone()[0])")
check "seeding fills an empty table with the requested rows" '[ "$SEEDED" = "4" ] && [ "$FAKE" = "4" ]'
check "the seeded database holds no real addresses" '[ "$REAL" = "0" ]'

set +e
"$BIN" diff --from "$WORK/missing.db" --to "$WORK/v2.db" > /dev/null 2>&1
MISSING_STATUS=$?
set -e
check "a missing database is a clean failure" '[ "$MISSING_STATUS" -eq 2 ]'

echo "----"
echo "e2e: $CHECKS checks, $FAILS failures"
[ "$FAILS" -eq 0 ]
