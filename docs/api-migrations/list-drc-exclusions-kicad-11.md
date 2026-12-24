### `list_drc_exclusions` reads KiCad 11 exclusions (minor release)

`list_drc_exclusions` refused a project with exclusions saved by KiCad 11 as
`malformed_file` ([#33](https://github.com/Copperpour/Copperpour/issues/33)). It now reads
the `{"marker": {...}, "comment": "..."}` objects KiCad 11 stores in `.kicad_pro` under
`board.design_settings.drc_exclusions`.

For such an entry:

- `exclusion` is the stored `marker` object as is. For a KiCad 10 entry it stays the key
  string, so callers that read `exclusion` should accept both.
- `comment` is the stored comment, or `""` when KiCad left it out because it is empty.
- `finding_indexes` of an `unconnected_items` exclusion names only the findings with its
  items, because KiCad 11 matches on them as well. KiCad 10 keys are matched as before.

The arguments and the results for KiCad 10 projects do not change.

The tool still changes no exclusions. KiCad 10 has no supported API for it, and in KiCad
11.0.0-rc1 the next DRC run drops exclusions added through the API and restores removed
ones. That stays open in #33.
