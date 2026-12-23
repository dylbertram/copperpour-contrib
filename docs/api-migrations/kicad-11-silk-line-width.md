### Silkscreen text thickness settings follow KiCad 11's names (patch release)

KiCad 11 renamed `min_text_thickness` to `min_silk_line_width`, the `text_thickness` DRC
check to `line_width` (extending both to silkscreen graphics), and the `.kicad_dru`
`text_thickness` constraint to `line_width` while still reading `text_thickness`. Before
this change, `get_design_rules` returned `null` for `min_text_thickness` in a KiCad 11
project, and `set_design_rules` and `set_drc_severity` reported success while KiCad 11's
DRC ignored the value. Any value set that way on a KiCad 11 project must be set again.
KiCad 10 projects keep their keys.

- `get_design_rules` and `set_design_rules`: `min_text_thickness` reads and writes
  `min_silk_line_width` when `board.design_settings.meta.version` >= 4 (`changed` reports
  `min_silk_line_width = ...`). Writing `min_text_thickness` into a section with no
  `meta` records `meta.version` 2 so KiCad 11 migrates it. Callers keep passing
  `min_text_thickness`.
- `set_drc_severity`: accepts `text_thickness` or `line_width`, writing the key the
  project's schema reads (`line_width` for version >= 4, `text_thickness` otherwise,
  recording `meta.version` 2 if `meta` is absent). Naming both in one call is refused
  with `invalid_argument`. A reply entry adds `key` only when it differs from the name
  passed.
- `set_custom_rule`, `list_custom_rules`, `delete_custom_rule`, `set_layer_constraints`,
  and Specctra export/routing: `set_custom_rule` accepts `line_width` and writes
  `text_thickness`, which KiCad 10 and 11 both read. A `.kicad_dru` containing
  `line_width` is no longer a parser fault.
- `run_drc`: `rules` still filters by exact name; pass `line_width` on KiCad 11.
