//! sqlsnap: schema diff, migration generator and anonymized seeder for SQLite.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod diff;
pub mod error;
pub mod migrate;
pub mod model;
pub mod seed;
pub mod sqlite;

pub use error::{Error, Result};
