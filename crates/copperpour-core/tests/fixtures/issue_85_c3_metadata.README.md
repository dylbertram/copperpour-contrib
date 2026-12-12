# Stock footprint metadata for issue #85 C3

The `issue_85_c3_*.kicad_mod` files come from stock KiCad 10.0.8 footprints,
resaved with `kicad-cli fp upgrade --force <scratch-library.pretty>` on KiCad
10.0.8 (plus `issue_85_c3_variants.kicad_mod`, saved from
`Relay_SPDT_Fujitsu_FTR-LYCA005x_FormC_Vertical` with KiCad's
`PCB_IO_KICAD_SEXPR().FootprintSave` after setting `SetLocalClearance(0)` and
`SetPrivateLayers(User.2, User.6)`).

The corresponding `issue_85_c3_<reference>.ipc.bin` files are unmodified
`FootprintInstance` payloads from a live KiCad 10.0.8
`GetItems(KOT_PCB_FOOTPRINT)` response on a four-layer board built with
`pcbnew` Python bindings and opened in an isolated profile under headless
Weston. Two-digit references were flipped with `FLIP_DIRECTION_TOP_BOTTOM` and
rotated to 37°; single-digit references were placed on `F.Cu` at 0°.

| File suffix | Stock library entry | Captured references | Native observation |
|---|---|---|---|
| `clearance` | `Package_SO:HTSSOP-16-1EP_4.4x5mm_P0.65mm_EP3.4x5mm` | U1, U10 | Footprint `(clearance 0.2)` serializes as `overrides.copper_clearance = 200_000` nm on both sides. |
| `dash` | `Connector_Card:SD_Card_Device_16mm_SlotDepth` | J1 | Graphic `(stroke (type dash))` serializes as `SLS_DASH` (3) alongside `SLS_DEFAULT` (1) and `SLS_SOLID` (2). |
| `private_layers` | `Relay_THT:Relay_SPDT_Fujitsu_FTR-LYCA005x_FormC_Vertical` | K1, K10 | Footprint `(private_layers "User.6")` serializes as `definition.private_layers = [58]` (`BL_USER_6`) on both sides. |
| `variants` | `C3Test:C3_Variants` (from stock relay) | K2 | Explicit `(clearance 0)` in KiCad 10 serializes as `Some(0)` nm; `(private_layers "User.2" "User.6")` serializes as `[54, 58]`. |

## Live refresh

On the live KiCad 10.0.8 board, the installed binary refused all stock C3
footprints with `unsupported_library_footprint`. With C3, all six captured
references (`U1`, `U10`, `J1`, `K1`, `K10`, `K2`) planned `noop`. After
updating the scratch library files (`clearance` `0.2` → `0.35`, stroke `dash` →
`dot`, `private_layers` `User.6` → `User.2 User.6`),
`update_footprints_from_library` with `reset_clearance_overrides: true` planned
and applied all five updates in one undo commit (`outcome: complete`),
converged to `noop` on the second dry run, wrote the expected clauses to the
saved `.kicad_pcb`, and `kicad-cli pcb drc` reported zero
`lib_footprint_mismatch` violations.

The live check covered KiCad 10.0.8 on Linux. Earlier KiCad 10 patch releases
and macOS/Windows editor builds were not observed live.
