### Schematic bus tools name all faulty fields and type file read/parse refusals (minor release)

All four `sch_bus` tools (`add_bus`, `batch_add_bus`, `add_bus_entry`, and
`connect_pins_to_bus`) now return typed refusals when the schematic read fails
for a missing or non-UTF-8 file, `add_bus_entry` refuses S-expression parse
errors before writing, and multi-field argument refusals name every involved
field and document their `error.field` contract:

- **Multi-field `invalid_argument` diagnostics:** `add_bus` keeps
  `error.field` set to `x2` (now documented in its tool description for
  segments whose X and Y deltas both exceed `0.01` mm) and names `x1`, `y1`,
  `x2`, and `y2` in `error.reason`. `connect_pins_to_bus` keeps `error.field`
  set to `bus_y` (now documented in its tool description for post-schema
  both/neither checks) and names `bus_y` and `bus_x` in `error.reason`.
- **Missing or non-UTF-8 schematics:** once argument validation reaches the
  schematic read, all four bus tools now return `file_not_found` (with `path`
  and `absolute_path`) when the read fails with `NotFound` and `malformed_file`
  when it fails with `InvalidData` (non-UTF-8 bytes), instead of generic
  `handler_error`. Other I/O errors (such as permission denials, directory
  paths, or lock-setup failures) remain `handler_error`. Check the schematic
  path or repair the file before retrying.
- **S-expression parse errors in `add_bus_entry` and `connect_pins_to_bus`:**
  `add_bus_entry` now parses the schematic before writing and returns
  `malformed_file` when Copperpour's S-expression parser rejects the file,
  leaving the file untouched instead of writing to it and falling back to
  default side labels. Both `add_bus_entry` and `connect_pins_to_bus` (which
  already returned `malformed_file` on parse errors) now format `message` as
  `Cannot parse schematic '<path>': <parser diagnostic>` without duplicating
  `Parse error:`.
