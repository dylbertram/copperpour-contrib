### `list_schematic_components` sheet read failures are typed refusals (patch release)

`list_schematic_components` propagated sheet read and parse failures as the
generic `handler_error` (#1419). A schematic that cannot be found now returns
`file_not_found` (with `path` and `absolute_path`); check the path and retry.
A directory given as the schematic now returns `invalid_argument` naming the
`schematic` field; pass a file instead. A schematic that is not valid UTF-8 or
does not parse now returns `malformed_file` with the reason; restore a good
copy of the sheet and retry. A file that is not a `(kicad_sch ...)` document,
such as a board, also returns `malformed_file`; before, it was listed as a
sheet with no components. When Copperpour's document lock directory cannot be
prepared, the call now returns `conflict` naming that directory, as the other
schematic readers do; fix the directory or `COPPERPOUR_STATE_DIR` and retry.
Successful responses are unchanged.
