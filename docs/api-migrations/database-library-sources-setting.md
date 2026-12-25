### The `dblib_sources` setting names a database library's SQLite file (minor release)

Issue #139 (part 4). Server configuration (`copperpour.toml` or `settings.json`) now
accepts an optional `dblib_sources` table mapping a KiCad symbol-library nickname (exact
case) to its SQLite file path or SQLite ODBC connection string. All six database-library
tools (`search_symbols`, `get_symbol_info`, `add_schematic_component`,
`batch_place_components`, `replace_component`, `update_symbols_from_library`) read that
file instead of the `.kicad_dbl`'s `source`, without falling back; `.kicad_dbl` is still
read for tables, keys, fields, and number format. See
[Database library SQLite files](../CONFIGURATION.md#database-library-sqlite-files).

An invalid entry in `dblib_sources` returns `plan_blocked` (relative path, non-SQLite
driver, missing `Driver` or `Database`, or a missing file behind `${KIPRJMOD}` or a KiCad
path variable) or `file_not_found` (missing file, naming the `.kicad_dbl` in `error.path`)
and names `dblib_sources` as the fault. Without an entry, refusals about finding a
database now append a hint naming `dblib_sources` for that library. A non-table or
non-string `dblib_sources` prevents startup without quoting its value. TOML configuration
parse errors now report the line number and reason without printing the faulty line,
because any line can hold a password.

Callers parsing startup TOML errors should no longer expect the offending source line in
the message. Users who set `dblib_sources` must restart the server after changes and
verify the path matches what KiCad opens, since Copperpour does not compare the two.
