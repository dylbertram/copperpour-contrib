//! SQLite backend for KiCad database libraries (#139). The database is opened
//! read-only: nothing here can write to it.

use copperpour_tool_api::tools::dblib::{DatabaseRow, DbLibConnection, DbLibProvider};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::io::Read;
use std::path::Path;

pub(crate) struct SqliteDbLibProvider;

impl DbLibProvider for SqliteDbLibProvider {
    fn open(&self, database: &Path) -> Result<Box<dyn DbLibConnection>, String> {
        // SQLite keeps the log beside the file a symbolic link names.
        let database = &std::fs::canonicalize(database).map_err(|error| error.to_string())?;
        let immutable = match write_ahead_log(database) {
            WriteAheadLog::Unused | WriteAheadLog::Shared => false,
            WriteAheadLog::Empty => true,
            WriteAheadLog::LeftOver => {
                return Err(
                    "its -wal file holds changes that no program has merged into it; open and \
                     close it in the program that writes it"
                        .to_owned(),
                );
            }
        };
        let open = || {
            let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
            let connection = match immutable {
                true => Connection::open_with_flags(
                    immutable_uri(database),
                    flags | OpenFlags::SQLITE_OPEN_URI,
                )?,
                false => Connection::open_with_flags(database, flags)?,
            };
            connection.pragma_update(None, "query_only", "ON")?;
            // SQLite opens any file; reading the schema shows it is a database.
            connection.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
            Ok(connection)
        };
        open()
            .map(|connection| Box::new(SqliteDbLib(connection)) as Box<dyn DbLibConnection>)
            // The full error names the path, which comes from a connection
            // string that can hold a password.
            .map_err(|error: rusqlite::Error| match error.sqlite_error() {
                Some(error) => error.to_string(),
                None => "SQLite cannot use its path".to_owned(),
            })
    }
}

/// The state of a database's write-ahead log, whose rows are not yet in the
/// database file. SQLite creates the `-wal` and `-shm` files of a database
/// that uses one even to read it, unless it is opened as immutable, which
/// skips the log: only for a log that holds nothing.
enum WriteAheadLog {
    /// The database keeps none, or is no database.
    Unused,
    /// Every row is in the database file.
    Empty,
    /// It holds rows, and SQLite can read them without creating a file.
    Shared,
    /// It holds rows, and reading them would create the `-shm` file.
    LeftOver,
}

fn write_ahead_log(database: &Path) -> WriteAheadLog {
    let beside = |suffix: &str| {
        let mut path = database.as_os_str().to_owned();
        path.push(suffix);
        std::fs::metadata(path).ok()
    };
    match beside("-wal") {
        Some(log) if log.len() > 0 && beside("-shm").is_some() => WriteAheadLog::Shared,
        Some(log) if log.len() > 0 => WriteAheadLog::LeftOver,
        Some(_) => WriteAheadLog::Empty,
        None => {
            let mut header = [0; 20];
            let read =
                std::fs::File::open(database).and_then(|mut file| file.read_exact(&mut header));
            // Byte 19 is the file format's read version: 2 for such a log.
            match read.is_ok() && header[19] == 2 {
                true => WriteAheadLog::Empty,
                false => WriteAheadLog::Unused,
            }
        }
    }
}

/// The SQLite URI that opens `database` as immutable.
fn immutable_uri(database: &Path) -> String {
    let mut path = database.to_string_lossy().into_owned();
    if cfg!(windows) {
        path = path.replace('\\', "/");
    }
    let path = path
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    let root = if path.starts_with('/') { "" } else { "/" };
    format!("file://{root}{path}?immutable=1")
}

struct SqliteDbLib(Connection);

/// `name` as an SQL identifier.
fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `column` of `table`, both quoted. SQLite reads a quoted name that is no
/// column as a string unless its table qualifies it.
fn column_of(table: &str, column: &str) -> String {
    format!("{}.{}", identifier(table), identifier(column))
}

/// Whether the SQLite ODBC driver reports a column declared as `declared` as
/// one of floating-point numbers (`mapsqltype`, `sqlite3odbc.c`, 0.99991).
fn is_float(declared: &str) -> bool {
    let declared = declared.to_ascii_lowercase();
    ["numeric", "float", "double", "real"]
        .iter()
        .any(|name| declared.starts_with(name))
}

/// A value as KiCad reads it through ODBC: a number of a floating-point column
/// as [`number_text`], anything else as text
/// (`DATABASE_CONNECTION::SelectOne`, `common/database/database_connection.cpp`,
/// 10.0.8).
fn text_of(value: ValueRef<'_>, float: bool) -> String {
    match value {
        ValueRef::Null => String::new(),
        ValueRef::Integer(integer) if float => number_text(integer as f64, runs_kicad_11()),
        ValueRef::Real(real) if float => number_text(real, runs_kicad_11()),
        ValueRef::Integer(integer) => integer.to_string(),
        ValueRef::Real(real) => number_text(real, true),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
    }
}

fn runs_kicad_11() -> bool {
    copperpour_tool_api::kicad_install::running_version()
        .is_some_and(|(major, minor)| (major, minor) >= (10, 99))
}

/// A floating-point number as the KiCad this server runs against writes it:
/// KiCad 10 as C's `%G`, KiCad 11 as `fmt`'s `{}`, the shortest text that
/// reads back the same (`DatabaseValueToString`,
/// `common/database/database_value.cpp`). An unknown KiCad is taken as 10.
/// SQLite stores no NaN.
fn number_text(value: f64, kicad_11: bool) -> String {
    let (scientific, exponent_from) = match kicad_11 {
        true => (format!("{value:e}"), 16),
        // Rounded to six digits first: 999999.9 is 1E+06.
        false => (format!("{value:.5e}"), 6),
    };
    let Some((digits, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let trimmed = |digits: &str| match digits.contains('.') {
        true => digits
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned(),
        false => digits.to_owned(),
    };
    if (-4..exponent_from).contains(&exponent) {
        return match kicad_11 {
            true => value.to_string(),
            false => trimmed(&format!("{value:.*}", (5 - exponent) as usize)),
        };
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    let marker = if kicad_11 { 'e' } else { 'E' };
    format!(
        "{}{marker}{sign}{:02}",
        trimmed(digits),
        exponent.unsigned_abs()
    )
}

impl SqliteDbLib {
    /// The columns of `table`, each with whether it holds floating-point
    /// numbers.
    fn columns(&self, table: &str) -> rusqlite::Result<Vec<(String, bool)>> {
        self.0
            .prepare("SELECT name, type FROM pragma_table_xinfo(?1) WHERE hidden <> 1")?
            .query_map([table], |column| {
                Ok((column.get(0)?, is_float(&column.get::<_, String>(1)?)))
            })?
            .collect()
    }

    fn find_row(
        &self,
        table: &str,
        key_column: &str,
        key: &str,
    ) -> rusqlite::Result<Option<DatabaseRow>> {
        let columns = self.columns(table)?;
        self.0
            .prepare(&format!(
                "SELECT * FROM {} WHERE {} = ?1 LIMIT 1",
                identifier(table),
                column_of(table, key_column)
            ))?
            .query_row([key], |row| {
                columns
                    .iter()
                    .map(|(column, float)| {
                        let value = row.get_ref(column.as_str())?;
                        Ok((column.clone(), text_of(value, *float)))
                    })
                    .collect()
            })
            .optional()
    }

    fn find_keys(
        &self,
        table: &str,
        key_column: &str,
        columns: &[&str],
        text: &str,
        limit: usize,
    ) -> rusqlite::Result<Vec<String>> {
        let present = self.columns(table)?;
        let key = column_of(table, key_column);
        let contains: Vec<String> = columns
            .iter()
            .filter(|column| present.iter().any(|(name, _)| name == *column))
            .map(|column| {
                let column = column_of(table, column);
                format!("instr(lower(CAST({column} AS TEXT)), ?1) > 0")
            })
            .collect();
        self.0
            .prepare(&format!(
                "SELECT {key} FROM {} WHERE {key} IS NOT NULL AND ({}) ORDER BY {key} LIMIT ?2",
                identifier(table),
                match contains.is_empty() {
                    true => "FALSE".to_owned(),
                    false => contains.join(" OR "),
                }
            ))?
            .query_map(
                params![text, i64::try_from(limit).unwrap_or(i64::MAX)],
                |row| Ok(text_of(row.get_ref(0)?, false)),
            )?
            .collect()
    }
}

impl DbLibConnection for SqliteDbLib {
    fn row(&self, table: &str, key_column: &str, key: &str) -> Result<Option<DatabaseRow>, String> {
        self.find_row(table, key_column, key)
            .map_err(|error| error.to_string())
    }

    fn keys_containing(
        &self,
        table: &str,
        key_column: &str,
        columns: &[&str],
        text: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        self.find_keys(table, key_column, columns, text, limit)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// KiCad 10's texts are C's `printf("%G")`, KiCad 11's are `fmt`'s
    /// `format("{}")`.
    #[test]
    fn numbers_read_as_kicad_writes_them() {
        for (value, kicad_10, kicad_11) in [
            (0.0, "0", "0"),
            (1.0, "1", "1"),
            (-0.5, "-0.5", "-0.5"),
            (0.0001, "0.0001", "0.0001"),
            (0.00001, "1E-05", "1e-05"),
            (999999.9, "1E+06", "999999.9"),
            (1234567.0, "1.23457E+06", "1234567"),
            (1e16, "1E+16", "1e+16"),
        ] {
            assert_eq!(number_text(value, false), kicad_10);
            assert_eq!(number_text(value, true), kicad_11);
        }
    }
}
