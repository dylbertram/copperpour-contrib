# Route near-misses fixture

`route_near_misses_kicad10.kicad_sch` places off-grid wire ends, pins, undotted
T-junctions, an off-grid junction dot, and a bare wire next to pin-to-pin routes, along
with same-net and loose-wire controls. It backs `connect_pins`, `batch_connect_pins`, and
`add_schematic_connection` avoiding undotted contacts that KiCad 11 joins and keeping
junction dots off nearby wires.

## Provenance

SHA-256: `cde1bf4bfda2790cbee12046119cbc2e0c4bb069f11f4f6f6a06cae905065f64`

Drawn with Copperpour tools against KiCad's stock `Device` library: `create_schematic`
(A4), `batch_place_components` (`R1` to `R31`, `Device:R`, value `10k`, rotation `0`
except `R31` at rotation `90`, so at rotation `0` pin 1 is at `y - 3.81` and pin 2 at
`y + 3.81`), `batch_add_wire`, and `add_schematic_net_label` (`SIG` twice). Off-grid
items were drawn on the grid and shifted by 0.005 mm (`R5` by 0.01 mm) with
`move_region`, then the junction dots added by the tools were removed with
`batch_delete`. One junction dot was then added on the grid with `add_junction` and moved
with `move_region` to `(241.3, 118.115)`. Resaved with `kicad-cli sch upgrade --force`
(KiCad 10.0.8), with no text edits. The sheet has that single junction dot.

## Groups

| Group | Route | Nearby items |
|---|---|---|
| corner | `R1.2` (38.1, 54.61) -> `R2.1` (63.5, 67.31) | `R3`'s wire ends at (63.495, 54.61), 0.005 mm inside the horizontal-first corner |
| overlap | `R4.2` (101.6, 54.61) -> `R5.2` (127.01, 54.61), straight | wire between `R6` and `R7` runs along it, with corners at (101.605, 54.61) and (127.005, 54.61) |
| T | `R8.2` (165.1, 54.61) -> `R9.1` (190.5, 67.31); also `R10.2` (170.18, 49.535) -> `R8.2` (165.1, 54.61) | wires of `R10` and `R11` meet at (177.8, 54.615) with no dot, 0.005 mm below the first leg (KiCad 11 already joins `R10` to `R11` before the call, so `R10.2` -> `R8.2` is allowed) |
| both corners | `R12.2` (38.1, 118.11) -> `R13.1` (63.5, 130.81) | `R14`'s wire ends at (63.495, 118.11); `R15.1` is at (38.105, 130.81) |
| same net | `R16.2` (101.6, 118.11) -> `R17.1` (127, 130.81) | `R18`'s wire ends at (126.995, 118.11); label `SIG` on it and on `R16.2` |
| loose wires | `R19.2` (165.1, 118.11) -> `R20.1` (190.5, 130.81) | wires on no pin: ending at (172.72, 118.11) and at the corner (190.5, 118.11), and lying from (180.34, 118.11) to (185.42, 118.11) |
| other side | `R21.2` (228.6, 54.61) -> `R22.1` (254, 67.31) | `R23`'s wire has a corner at (254, 54.605), 0.005 mm above the horizontal-first corner, and runs down through it |
| dot beside | `R24.2` (228.6, 118.11) -> `R25.2` (254, 118.11), straight | `R26.2`'s wire ends on the route at (241.3, 118.11); the sheet's dot is 0.005 mm below |
| bare wire | `R27.2` (38.1, 165.1) -> `R28.2` (63.5, 165.1), straight | a wire on no pin runs from (50.8, 165.1) on the route to an undotted T on the `R29.1`–`R30.1` wire at (50.8, 172.72), over `R31.1` at (50.8, 168.91) |

## Netlist of the fixture

- KiCad 10.0.9: joins `R6`+`R7`, `R16`+`R18`, and `R29`+`R30`. Every other pin is alone.
- KiCad 11.0.0-rc1: the same, plus `R10`+`R11`, and `R31` joins `R29`+`R30`. Every other
  pin is alone.

## Expected routes, checked with KiCad's netlist of each result

`connect_pins` on a fresh copy for each route, comparing `main` with this change (new
nets in `kicad-cli` 10.0.9 / 11.0.0-rc1 netlists):

| Group / Route | `main` | Now |
|---|---|---|
| corner (`R1`–`R2`) | horizontal-first; `R1`+`R2` / `R1`+`R2`+`R3` | vertical-first (38.1, 54.61) -> (38.1, 67.31) -> (63.5, 67.31); `R1`+`R2` on both |
| overlap (`R4`–`R5`) | drawn; `R4`+`R5` / `R4`+`R5`+`R6`+`R7` | refused, naming `R6` pin 1 and `R7` pin 1, file unchanged |
| T (`R8`–`R9`) | drawn with dots at (177.8, 54.615) and (170.18, 54.615); `R8`+`R9` and `R10`+`R11` / `R8`+`R9` | same path, no dots; `R8`+`R9` on both (`R10` and `R11` stay as they were) |
| T (`R10`–`R8`) | vertical-first (170.18, 49.535) -> (170.18, 54.61) -> (165.1, 54.61) with dot at (170.18, 54.61); `R8`+`R10` / `R8`+`R10`+`R11` | same as `main` |
| both corners (`R12`–`R13`) | horizontal-first; `R12`+`R13` / `R12`+`R13`+`R14` | refused, naming `R14` pin 2 and `R15` pin 1; with `detour: true`, (38.1, 118.11) -> (38.1, 119.38) -> (63.5, 119.38) -> (63.5, 130.81), `R12`+`R13` on both |
| same net (`R16`–`R17`) | horizontal-first, dot at (127, 118.11); `R16`+`R17`+`R18` on both | same as `main` |
| loose wires (`R19`–`R20`) | horizontal-first, dots at (172.72, 118.11) and (190.5, 118.11); `R19`+`R20` on both | same as `main` |
| other side (`R21`–`R22`) | horizontal-first with stray dot at (246.38, 54.605); `R21`+`R22` / `R21`+`R22`+`R23` | vertical-first (228.6, 54.61) -> (228.6, 67.31) -> (254, 67.31); `R21`+`R22` on both |
| dot beside (`R24`–`R25`) | drawn; `R24`+`R25` / `R24`+`R25`+`R26` | refused, naming `R26` pin 2, file unchanged |
| bare wire (`R27`–`R28`) | drawn with dot at (50.8, 165.1); `R27`+`R28` / `R27`+`R28`+`R29`+`R30`+`R31` | refused, naming `R29` pin 1, `R30` pin 1, and `R31` pin 1, file unchanged |

`batch_connect_pins` and `add_schematic_connection` draw the same routes (the tests run
all three tools).
