### `search_symbols` and `get_symbol_info` read SQLite database libraries (minor release)

Issue #139 (part 1, read-only). `get_symbol_info` now resolves `lib_id` values from SQLite
database libraries (`.kicad_dbl`, type `Database`), such as `Parts:Resistors/RES-001`, and
returns the symbol KiCad builds from the row instead of `malformed_file`. Those responses
omit `revision` because no `.kicad_sym` file holds the symbol for `set_symbol_graphics`.

`search_symbols` now searches database library rows by shown name and mapped columns
(symbol, description, keywords, fields), ignoring case. Unreadable database libraries are
listed with their reason in a new `warnings` array (omitted when empty); other libraries'
matches are still returned. `search_symbols` skips libraries marked `(hidden)` and hidden
nested tables; `get_symbol_info` still reads hidden libraries by `lib_id`.

`list_symbol_libraries` and `list_footprint_libraries` rows now include `hidden` beside
`disabled`. Supported sources are read-only SQLite files via `connection_string` (SQLite
`Driver` and `Database`) or KiCad 11's `"type": "sqlite"` with `path`. No refusal,
warning, or log line quotes `source`; messages name the library and its `.kicad_dbl` file
instead.

The database file is never written and no file is created. Rows that are still only in a
`-wal` file are read when the `-shm` file is present; otherwise the library is refused and
never answered without them.

Limits:
- Not supported yet: DSN-only libraries, other databases, placing database-library
  symbols, and builds without the default `dblib` feature.
- KiCad 11 rows naming several symbols separated by `;` are refused (`plan_blocked`), and
  pin-map columns are ignored.
- An unmerged `-wal` file with no `-shm` file is refused (`plan_blocked`); open and close
  the database in the writing program first.

Callers should treat `revision` in `get_symbol_info` as optional, check `warnings` in
`search_symbols` when present, and call `get_symbol_info` by `lib_id` for hidden
libraries.
