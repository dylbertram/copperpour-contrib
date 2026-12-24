# KiCad 11 DRC exclusions fixtures

A project file with DRC exclusions as KiCad 11 stores them, and the report kicad-cli wrote
for its board:

- `drc_exclusions_kicad11.kicad_pro`, SHA-256
  `378b6eec321fd6f749eab07baaa054fd4883fb8934381ef5fd2e2b6bc90c172e`
- `drc_exclusions_kicad11.drc.json`, SHA-256
  `6ed0e077626b51a78337b78b9cf853fe9cab955770169a60360e1d424878b8b0`

The board is KiCad 10.0.8's `qa/data/pcbnew/issue17429.kicad_pcb` (GPL-3.0-or-later). It
was opened beside an empty project (`{}`), so the project holds only what KiCad 11.0.0-rc1
writes itself. In `kicad-cli api-server` on Linux, four findings returned by
`StartDrcTask` were set as exclusions through `SetBoardDesignRules`, and `SaveDocument`
saved the project before any further DRC. kicad-cli 11.0.0-rc1 then wrote the report for
the saved board:

```text
kicad-cli pcb drc --output <report> --format json --schematic-parity \
    --severity-exclusions <board>
```

The board is not copied. As KiCad 11 saved it, its SHA-256 is
`23cf5e5495757efc81ec01ed5f96b025ac352db58e37ee329eb3af02b345ac96`.

The report lists four excluded findings, one per stored exclusion:

| Check | Exclusions | Stored comment |
|---|---|---|
| `unconnected_items` | 2 | None, since KiCad 11 omits an empty one |
| `annular_width` | 1 | None, for the same reason |
| `solder_mask_bridge` | 1 | "reviewed and accepted" |

Each `unconnected_items` exclusion names the items of its finding, unlike KiCad 10's keys.
The error type of `solder_mask_bridge` is `DRCET_SOLDERMASK_BRIDGE`, so a check's name is
not simply its error type in lower case.

`list_drc_exclusions`' tests in `crates/copperpour-tools-pcb/src/tools/drc_exclusions.rs`
return the report from a fake kicad-cli.
