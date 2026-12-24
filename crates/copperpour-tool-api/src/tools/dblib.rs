//! Extension-point trait for reading the SQLite database behind a KiCad
//! database library (`.kicad_dbl`), so the library crates stay free of
//! `rusqlite` and the `dblib` feature.

use std::collections::HashMap;
use std::path::Path;

/// Why no database is read in a build without the `dblib` feature.
pub const DBLIB_NOT_IN_THIS_BUILD: &str =
    "this build of Copperpour cannot read database libraries (built without the 'dblib' feature)";

/// One row of a library's table, each column's value as KiCad reads it: text,
/// empty for NULL.
pub type DatabaseRow = HashMap<String, String>;

/// Opens the databases of database libraries, read-only.
pub trait DbLibProvider: Send + Sync {
    fn open(&self, database: &Path) -> Result<Box<dyn DbLibConnection>, String>;
}

/// A database open for reading. Table and column names are quoted and values
/// bound, so any name a `.kicad_dbl` holds is safe to pass.
pub trait DbLibConnection {
    /// The row of `table` whose `key_column` is `key`.
    fn row(&self, table: &str, key_column: &str, key: &str) -> Result<Option<DatabaseRow>, String>;

    /// The keys, in order and at most `limit`, of the rows of `table` in which
    /// one of `columns` contains `text`, which is lowercase. A column the
    /// table lacks is not searched.
    fn keys_containing(
        &self,
        table: &str,
        key_column: &str,
        columns: &[&str],
        text: &str,
        limit: usize,
    ) -> Result<Vec<String>, String>;
}

/// Fallback provider used when no database backend is compiled in.
#[derive(Debug, Default)]
pub struct NoopDbLibProvider;

impl DbLibProvider for NoopDbLibProvider {
    fn open(&self, _database: &Path) -> Result<Box<dyn DbLibConnection>, String> {
        Err(DBLIB_NOT_IN_THIS_BUILD.to_owned())
    }
}
