# Contributing

Small, focused changes are welcome. This crate is one binary with no runtime dependencies beyond a
Rust toolchain.

## Before you open a pull request

Run what CI runs, from the repository root:

```
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo build --release
./scripts/e2e.sh
```

`scripts/e2e.sh` builds two real SQLite databases, migrates one into the other, and checks the result
by re-reading the schema. A change to the diff or the SQL renderer that unit tests accept can still
fail there, which is the point of running it.

## Claims need evidence

Every claim in `README.md` or `docs/VERIFICATION.md` should name the command or test that produced
it, and the output belongs in `docs/evidence/`. If something could not be verified, say so in
`docs/VERIFICATION.md` and list it under Roadmap instead of leaving the claim implied.

## Adding a database

The schema model in `src/model.rs` and the diff in `src/diff.rs` carry nothing specific to SQLite.
A new backend is one module that fills a `Schema` from its own catalog, plus a test that applies a
generated migration to a real instance of that database. Do not add a backend without that test:
an unverified backend is worse than a documented gap.
