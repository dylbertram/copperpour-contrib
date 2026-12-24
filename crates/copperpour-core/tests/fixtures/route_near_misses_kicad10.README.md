# Route near-misses fixture

`route_near_misses_kicad10.kicad_sch` places off-grid wire ends, pins, and undotted
T-junctions 0.005 mm from pin-to-pin routes, next to same-net and loose-wire controls. It
backs `connect_pins`, `batch_connect_pins`, and `add_schematic_connection` avoiding
undotted contacts that KiCad 11 joins and keeping junction dots off nearby wires.

## Provenance

SHA-256: `3902fb46bf2fbad55709c902fc78ab47adcdb2010f9779bab0ab8c37044385ec`

Drawn with Copperpour tools against KiCad's stock `Device` library: `create_schematic`
(A4), `batch_place_components` (`R1` to `R20`, `Device:R`, value `10k`, rotation `0`, so
pin 1 is at `y - 3.81` and pin 2 at `y + 3.81`), `batch_add_wire`, and
`add_schematic_net_label` (`SIG` twice). Off-grid items were drawn on the grid and
shifted by 0.005 mm (`R5` by 0.01 mm) with `move_region`, then the junction dots added by
the tools were removed with `batch_delete`. Resaved with `kicad-cli sch upgrade --force`
(KiCad 10.0.8), with no text edits. The sheet has no junction dots.

## Groups

| Group | Route | Nearby items |
|---|---|---|
| corner | `R1.2` (38.1, 54.61) -> `R2.1` (63.5, 67.31) | `R3`'s wire ends at (63.495, 54.61), 0.005 mm inside the horizontal-first corner |
| overlap | `R4.2` (101.6, 54.61) -> `R5.2` (127.01, 54.61), straight | wire between `R6` and `R7` runs along it, with corners at (101.605, 54.61) and (127.005, 54.61) |
| T | `R8.2` (165.1, 54.61) -> `R9.1` (190.5, 67.31) | wires of `R10` and `R11` meet at (177.8, 54.615) with no dot, 0.005 mm below the first leg |
| both corners | `R12.2` (38.1, 118.11) -> `R13.1` (63.5, 130.81) | `R14`'s wire ends at (63.495, 118.11); `R15.1` is at (38.105, 130.81) |
| same net | `R16.2` (101.6, 118.11) -> `R17.1` (127, 130.81) | `R18`'s wire ends at (126.995, 118.11); label `SIG` on it and on `R16.2` |
| loose wires | `R19.2` (165.1, 118.11) -> `R20.1` (190.5, 130.81) | wires on no pin: ending at (172.72, 118.11) and at the corner (190.5, 118.11), and lying from (180.34, 118.11) to (185.42, 118.11) |

## Netlist of the fixture

- KiCad 10.0.9: joins `R6.1`+`R7.1` and `R16.2`+`R18.2` (net `SIG`). Every other pin is
  alone.
- KiCad 11.0.0-rc1: the same, plus `R10.2`+`R11.2` (the undotted T). Every other pin is
  alone.

## Expected routes, checked with KiCad's netlist of each result

`connect_pins` on a fresh copy for each group, comparing `main` at `de9a4236` with this
change (new nets in `kicad-cli` 10.0.9 and 11.0.0-rc1 netlists):

| Group | `main` at `de9a4236` | Now |
|---|---|---|
| corner | horizontal-first; 10.0.9 `R1`+`R2`, 11.0.0-rc1 `R1`+`R2`+`R3` | vertical-first (38.1, 54.61) -> (38.1, 67.31) -> (63.5, 67.31); `R1`+`R2` on both |
| overlap | drawn; 10.0.9 `R4`+`R5`, 11.0.0-rc1 `R4`+`R5`+`R6`+`R7` | refused, file unchanged |
| T | drawn with a dot at (177.8, 54.615); 10.0.9 `R8`+`R9` and `R10`+`R11`, 11.0.0-rc1 `R8`+`R9` | same path, no dot; `R8`+`R9` only on both |
| both corners | horizontal-first; 10.0.9 `R12`+`R13`, 11.0.0-rc1 `R12`+`R13`+`R14` | refused, naming `R14`'s wire end and `R15` pin 1; with `detour: true`, (38.1, 118.11) -> (38.1, 119.38) -> (63.5, 119.38) -> (63.5, 130.81), `R12`+`R13` on both |
| same net | horizontal-first, dot at (127, 118.11); `R16`+`R17`+`R18` on both | same as `main` at `de9a4236` |
| loose wires | horizontal-first, dots at (172.72, 118.11) and (190.5, 118.11); `R19`+`R20` on both | same as `main` at `de9a4236` |

A vertical-first wire drawn past `R15.1` with no dot joins `R12`+`R13` on KiCad 10.0.9 and
`R12`+`R13`+`R15` on KiCad 11.0.0-rc1. `batch_connect_pins` and `add_schematic_connection`
draw the same routes (the tests run all three tools).
