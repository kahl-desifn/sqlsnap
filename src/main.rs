//! Command line entry point.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use sqlsnap::model::Schema;
use sqlsnap::sqlite;

#[derive(Parser)]
#[command(
    name = "sqlsnap",
    version,
    about = "Schema diff, migrations and anonymized seeds for SQLite"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the schema of a SQLite database
    Dump {
        /// Database to read
        #[arg(long)]
        db: PathBuf,
    },
    /// Show what differs between two schemas
    Diff {
        /// Current schema
        #[arg(long)]
        from: PathBuf,
        /// Wanted schema
        #[arg(long)]
        to: PathBuf,
    },
    /// Print, or apply, the SQL that turns one schema into another
    Migrate {
        /// Current schema
        #[arg(long)]
        from: PathBuf,
        /// Wanted schema
        #[arg(long)]
        to: PathBuf,
        /// Write the statements here instead of stdout
        #[arg(long)]
        out: Option<PathBuf>,
        /// Apply the statements to this database and check the result
        #[arg(long)]
        apply_to: Option<PathBuf>,
    },
    /// Generate anonymized INSERT statements for a table
    Seed {
        /// Database whose schema drives the data
        #[arg(long)]
        db: PathBuf,
        /// Table to fill
        #[arg(long)]
        table: String,
        /// How many rows
        #[arg(long, default_value_t = 10)]
        rows: u32,
        /// Seed for the generator
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Run the statements against this database
        #[arg(long)]
        apply_to: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("sqlsnap: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Dump { db } => {
            let schema = read(&db)?;
            for table in &schema.tables {
                println!("{}", sqlsnap::migrate::create_table(table));
                for index in &table.indexes {
                    println!("  -- index {} on {}", index.name, index.columns.join(", "));
                }
            }
        }
        Command::Diff { from, to } => {
            let changes = sqlsnap::diff::diff(&read(&from)?, &read(&to)?);
            if changes.is_empty() {
                println!("no differences");
            }
            for change in changes {
                println!("{}", describe(&change));
            }
        }
        Command::Migrate {
            from,
            to,
            out,
            apply_to,
        } => {
            let before = read(&from)?;
            let after = read(&to)?;
            let statements =
                sqlsnap::migrate::render(&sqlsnap::diff::diff(&before, &after), &before, &after);
            let text = statements.join("\n");
            if let Some(path) = &out {
                std::fs::write(path, format!("{text}\n"))
                    .with_context(|| format!("writing {}", path.display()))?;
                println!(
                    "wrote {} statements to {}",
                    statements.len(),
                    path.display()
                );
            } else if apply_to.is_none() {
                println!("{text}");
            }
            if let Some(db) = &apply_to {
                apply(db, &statements)?;
                let result = read(db)?;
                let remaining = sqlsnap::diff::diff(&result, &after);
                if remaining.is_empty() {
                    println!(
                        "applied {} statements; schema now matches",
                        statements.len()
                    );
                } else {
                    for change in &remaining {
                        eprintln!("still different: {}", describe(change));
                    }
                    bail!(
                        "schema does not match after applying {} statements",
                        statements.len()
                    );
                }
            }
        }
        Command::Seed {
            db,
            table,
            rows,
            seed,
            apply_to,
        } => {
            let schema = read(&db)?;
            let Some(found) = schema.table(&table) else {
                bail!("no table named {table} in {}", db.display());
            };
            let statements = sqlsnap::seed::statements(found, rows, seed);
            match apply_to {
                Some(path) => {
                    apply(&path, &statements)?;
                    println!("inserted {} rows into {table}", statements.len());
                }
                None => println!("{}", statements.join("\n")),
            }
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Schema> {
    sqlite::introspect(path).with_context(|| format!("reading {}", path.display()))
}

fn apply(path: &Path, statements: &[String]) -> Result<()> {
    let mut connection =
        rusqlite::Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    let transaction = connection.transaction()?;
    for statement in statements {
        transaction
            .execute_batch(statement)
            .map_err(|err| anyhow::anyhow!("{err} while running: {statement}"))?;
    }
    transaction.commit()?;
    Ok(())
}

fn describe(change: &sqlsnap::diff::Change) -> String {
    use sqlsnap::diff::Change;
    match change {
        Change::AddedTable(table) => format!("+ table {}", table.name),
        Change::DroppedTable(name) => format!("- table {name}"),
        Change::AddedColumn { table, column } => format!("+ column {table}.{column}"),
        Change::DroppedColumn { table, column } => format!("- column {table}.{column}"),
        Change::ChangedColumn {
            table,
            before,
            after,
        } => {
            format!("~ column {table}.{before} -> {after}")
        }
        Change::AddedIndex { table, index } => format!("+ index {table}.{}", index.name),
        Change::DroppedIndex { table, index } => format!("- index {table}.{}", index.name),
    }
}
