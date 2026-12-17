//! Error type for the whole crate.

use thiserror::Error;

/// Everything that can go wrong.
#[derive(Debug, Error)]
pub enum Error {
    /// A database could not be read.
    #[error("reading the schema: {0}")]
    Database(#[from] rusqlite::Error),
    /// A schema cannot be represented or diffed.
    #[error("{0}")]
    Schema(String),
    /// A statement we generated did not apply.
    #[error("applying {statement}: {source}")]
    Apply {
        /// The statement that failed.
        statement: String,
        /// What the database said.
        #[source]
        source: rusqlite::Error,
    },
}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, Error>;
