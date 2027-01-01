### Schematic writes are refused while a KiCad 11 API server holds the sheet (minor release)

Issue #1883. KiCad 11's `kicad-cli api-server` opens a schematic without creating the
`~<name>.kicad_sch.lck` lock file, so Copperpour changed the file and KiCad's next save
lost the change. Every tool that changes an existing `.kicad_sch` file now first asks the
KiCad it can reach which sheets it has open. If the file is one of them, the write is
refused with `conflict`, `paths` names it, and nothing is written. Save and close the
schematic in KiCad, or stop its API server, then retry.

If KiCad 11 is running but does not answer within 2 seconds, because it is busy or frozen,
every change to an existing `.kicad_sch` file is refused with `conflict`, including files
KiCad may not have open. Wait until KiCad is done, or close or restart it, then retry.

`move_schematic_objects_between_sheets` and `apply_schematic_split` check the project's
lock file first, so they still refuse with `unsafe_file_fallback` while KiCad has the
project open.

New files, files outside the open schematic, and work with KiCad 10 or without KiCad
behave as before, except that a KiCad 10 that does not answer delays a write by 2 seconds.
A server on a socket Copperpour was not given is
[not detected](../TROUBLESHOOTING.md#a-schematic-write-is-blocked-by-kicads-api-server).
