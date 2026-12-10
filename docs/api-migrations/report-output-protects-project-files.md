### `validate_for_manufacturing` and `update_pcb_from_schematic` refuse an `output` over the board's project files (patch release)

`output` is now checked as `run_drc` checks it, before the board is read.
Both tools return `invalid_argument` on `output` when it names the board's
same-stem `.kicad_pro`, `.kicad_dru`, `.kicad_sch` or `.sch`, a path with a
`.kicad_sch` or `.sch` extension, or an existing file that starts with a
schematic header, and when the destination or one of those files cannot be
resolved safely, such as a dangling link. Before, such a path could be
replaced with the report. `update_pcb_from_schematic` still refuses the
schematic hierarchy's sheets as before. Choose a separate report file, for
example a `.json` path beside the board.

When the destination or one of those files cannot be inspected, for example
because a parent directory cannot be searched, the tool now fails with
`handler_error` at this check, naming the cause, and the sync plans and
applies nothing.
