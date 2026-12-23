# `kicad11_rounding_*`

Two captures of `Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical`, as KiCad
11.0.0-rc1 reports them from a board KiCad 10.0.9 saved. Neither was edited: a library
refresh has nothing to change (#1811).

| Capture | Placed at | What KiCad 11 reports differently |
|---|---|---|
| `kicad11_rounding_tag_connect_back_22_5_ipc.bin` | T4, 160.3702/206.2963 mm, B.Cu, -22.5 degrees (placed at 22.5, then flipped top to bottom) | The unnumbered hole at library place (2.54, -1.016) mm rounds to (162.328048, 208.206978) mm on the board, while KiCad holds (162.328049, 208.206978) mm |
| `kicad11_rounding_tag_connect_back_37_ipc.bin` | T2, 120.1234/205.4321 mm, B.Cu, -37 degrees (placed at 37, then flipped) | All four rule-area corners are held 1 nm off the library in the footprint's frame, for example (1.270001, 0.635000) for (1.270000, 0.635000) |

The library is the existing `rule_areas_tag_connect_kicad10.kicad_mod`.

## Provenance

The board was made with KiCad 10.0.9's Python on Linux: `NewBoard`,
`SetCopperLayerCount(4)`, then per footprint `FootprintLoad`, `SetFPID`, `SetReference`,
`SetPosition`, `SetOrientationDegrees`, `Add`, and `Flip` top to bottom for the back;
`SaveBoard`. `kicad-cli api-server` of the `kicad/kicad:11.0.0-rc1` Docker image opened
it on 2026-12-23, and each file is one `Any.value` of `GetItems` for
`KOT_PCB_FOOTPRINT`, written as is.

| File | SHA-256 |
|---|---|
| `kicad11_rounding_tag_connect_back_22_5_ipc.bin` | `05ab085f75ba1e41e49cfb9205f00489f51c5215a83612982c9c2f5535973acc` |
| `kicad11_rounding_tag_connect_back_37_ipc.bin` | `dee2c6f076625f21b3a53260dfa4c80013a3b36084a3ce405275e2161ffe9dd1` |

Redaction: none needed. Printable strings are UUIDs and stock names, descriptions, and
URLs.
