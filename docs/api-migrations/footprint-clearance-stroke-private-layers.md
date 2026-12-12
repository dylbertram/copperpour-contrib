### Placement, Update PCB and library refresh carry footprint clearance, private layers and stroke styles (patch release)

[#85](https://github.com/Copperpour/Copperpour/issues/85):

- **Now carried:** a library footprint's own `(clearance m)` override, its
  `(private_layers ...)` set, and all KiCad graphic stroke line styles (`default`,
  `solid`, `dash`, `dot`, `dash_dot`, `dash_dot_dot`) by `place_component`,
  `place_component_array`, `duplicate_component`, `add_mounting_hole`,
  `update_pcb_from_schematic` and `update_footprints_from_library` on a live board.
  Before, live placement and `update_pcb_from_schematic` additions listed them in
  `not_carried` (or dropped footprint clearance and private layers), while
  `update_footprints_from_library` and `update_pcb_from_schematic` footprint
  replacements refused the footprint with `unsupported_library_footprint`.
  `repair_corrupted_footprints` keeps the board's existing overrides and private
  layers and no longer lists these clauses in `not_carried`.
- **Reset and diff behavior:** in `update_footprints_from_library`, a footprint's
  existing copper clearance override is preserved unless `reset_clearance_overrides`
  is set, in which case a difference plans `clearance_overrides` and resets to the
  library value (preserving explicit `0` in KiCad 10 files while treating `0` as
  inherited in legacy files up to version `20240201`). Changes to `private_layers`
  plan `metadata`, and changes to graphic stroke line styles plan `graphics`.
- **Readback:** `update_footprints_from_library` verifies updated copper clearance,
  private layers, and graphic stroke styles against post-commit readback (returning
  `mutation_outcome_uncertain` if KiCad did not hold them). `update_pcb_from_schematic`
  compares added/replaced footprints' copper clearance and private layers against
  what was sent and reports a mismatch in `board_readback_differs` (`outcome: partial`).
- **Still refused:** malformed `(clearance ...)` (missing/extra arguments, non-finite
  value, or outside KiCad's 32-bit nanometre range), malformed `(private_layers ...)`
  (non-atom or unknown KiCad layer name), and malformed graphic stroke `(type ...)`
  clauses (missing or extra arguments) refuse the footprint before writing
  (`malformed_file` on placement; `unsupported_library_footprint` on refresh and sync).
  Unknown graphic stroke `(type ...)` tokens refuse with `unsupported_library_footprint`
  on `update_footprints_from_library` and `update_pcb_from_schematic` replacements, and
  are listed in `not_carried` (falling back to `solid`) on live placement and
  `update_pcb_from_schematic` additions. Fix the library `.kicad_mod` clause and retry.
  Remaining unsupported library constructs (footprint groups, copper zones, duplicate
  properties, font faces, hatch fills, `fp_text_box`, dimensions, arc-bearing
  polygons/custom primitives) remain refused before mutation on refresh and sync
  replacements (and listed in `not_carried` on placement and sync additions).
- **Observed versions:** live KiCad IPC round-trip and DRC parity were observed on
  KiCad 10.0.8 on Linux; earlier KiCad 10 patch releases and macOS/Windows editor
  builds were not observed live.
