# `kicad11_rounding_*` and `kicad10_rounding_*`

Three captures of `Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical` from a
board KiCad 10.0.9 saved: two as KiCad 11.0.0-rc1 reports them and one as KiCad 10.0.9
reports it. None was edited: a library refresh has nothing to change (#1811).

| Capture | KiCad | Placed at | What KiCad reports |
|---|---|---|---|
| `kicad11_rounding_tag_connect_back_22_5_ipc.bin` | 11.0.0-rc1 | T4, 160.3702/206.2963 mm, B.Cu, -22.5 degrees (placed at 22.5, then flipped top to bottom) | The unnumbered hole at library place (2.54, -1.016) mm rounds to (162.328048, 208.206978) mm on the board, while KiCad holds (162.328049, 208.206978) mm |
| `kicad11_rounding_tag_connect_back_37_ipc.bin` | 11.0.0-rc1 | T2, 120.1234/205.4321 mm, B.Cu, -37 degrees (placed at 37, then flipped) | All four rule-area corners are held 1 nm off the library in the footprint's frame, for example (1.270001, 0.635000) for (1.270000, 0.635000) |
| `kicad10_rounding_tag_connect_front_218_7_ipc.bin` | 10.0.9 | T5, 180.4936/206.7284 mm, F.Cu, -141.3 degrees (218.7 degrees) | Holds the rule area in board coordinates, not rounded any further |

The library is the existing `rule_areas_tag_connect_kicad10.kicad_mod`.

## Provenance

The board was made with KiCad 10.0.9's Python on Linux: `NewBoard`,
`SetCopperLayerCount(4)`, then per footprint `FootprintLoad`, `SetFPID`, `SetReference`,
`SetPosition`, `SetOrientationDegrees`, `Add`, and `Flip` top to bottom for the back;
`SaveBoard`. On 2026-12-23, `kicad-cli api-server` of the `kicad/kicad:11.0.0-rc1`
Docker image opened it for the two KiCad 11 captures (T4 and T2), and the KiCad 10.0.9
PCB editor opened the same board for the KiCad 10 capture (T5). Each file is one
`Any.value` of `GetItems` for `KOT_PCB_FOOTPRINT`, written as is.

| File | SHA-256 |
|---|---|
| `kicad11_rounding_tag_connect_back_22_5_ipc.bin` | `05ab085f75ba1e41e49cfb9205f00489f51c5215a83612982c9c2f5535973acc` |
| `kicad11_rounding_tag_connect_back_37_ipc.bin` | `dee2c6f076625f21b3a53260dfa4c80013a3b36084a3ce405275e2161ffe9dd1` |
| `kicad10_rounding_tag_connect_front_218_7_ipc.bin` | `d9bedd2cc33821a9f7d5f9685093c410a746de506b48da0c96e596fbeb1964e4` |

Redaction: none needed. Printable strings are UUIDs and stock names, descriptions, and
URLs.
