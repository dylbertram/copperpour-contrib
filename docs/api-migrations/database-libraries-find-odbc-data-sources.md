### SQLite database libraries can name an ODBC data source (minor release)

Issue #139 (part 3). A `.kicad_dbl` with an empty `connection_string` and a `dsn` naming
an ODBC data source now works in `search_symbols`, `get_symbol_info`,
`add_schematic_component`, `batch_place_components`, `replace_component`, and
`update_symbols_from_library` when that data source uses a SQLite driver. No tool,
argument, setting, or response key changes.

Lookup order (user before system): on Windows, `HKEY_CURRENT_USER\Software\ODBC\ODBC.INI`
then 64-bit `HKEY_LOCAL_MACHINE\Software\ODBC\ODBC.INI`; on Linux and macOS, `$ODBCINI`
(or `.odbc.ini` in the account's home folder), then `odbc.ini` in `$ODBCSYSINI` (or `/etc`
or `/etc/unixODBC` on Linux, `/opt/homebrew/etc` on Apple-chip Macs, `/usr/local/etc` on
Intel Macs). Only `Driver` (containing `sqlite`, case-insensitive) and `Database` (a whole
path, without `%` on Windows) are read. The driver, database path, user name, and password
are never shown or logged; the data source name is shown unless it has `=`, `;`, or `@`.

Refusals say whether the user or system entry is at fault. A missing database file returns
`file_not_found` (with the `.kicad_dbl` in `error.path`). `plan_blocked` is returned when
the name is not found (listing where it looked, or on Windows noting a 32-bit-only system
entry), appears in both Linux system files, lacks `Driver` or `Database`, names another
driver, gives a non-whole path (or `%` on Windows), sits in a read-only user file (KiCad's
ODBC manager ignores `Database` there; make the file writable, or name `Driver` and
`Database` in `connection_string`), or has indented lines in a system `odbc.ini` that
change the entry (KiCad's unixODBC reads those only when the user file is not writable;
remove the leading spaces). Indented lines in the user file are read, as KiCad does.

Limits: `DSN=` or `FILEDSN=` in `connection_string` (it must hold both `Driver` and
`Database` itself), a driver alias without `sqlite` in its name, other databases,
`ODBCINI`/`ODBCSYSINI` set for only one of KiCad or Copperpour, and system files inside
KiCad's Flatpak are not supported.
