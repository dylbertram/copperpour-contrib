### `fab_house` matches in any case, and the generic profile says so (patch release)

`export_manufacturing_package`, `validate_for_manufacturing`, `estimate_cost`
and `audit_manufacturing` now match `fab_house` against the profile ids
`jlcpcb`, `oshpark` and `pcbway` without regard to case, so `"JLCPCB"`,
`"PCBWay"` and `"OSHPark"` select the same profile as the lower case ids.
Before, any other spelling got the generic profile while the response still
named the fab house.

A call that spelled one of these ids in upper or mixed case now gets that fab
house's limits, prices and assembly format. `"JLCPCB"` with assembly now
exports as `"jlcpcb"` does: it needs the exact board open in KiCad with IPC
enabled, `position_units` `mm`, and the saved schematic for the BOM; a complete
package holds `CPL-<board>.csv`, from the open board, and `BOM-<board>.csv`,
where before it held KiCad's `positions.csv` and `bom.csv`.
`jlcpcb_cpl_corrections_path` is accepted with `"JLCPCB"` too.

When `fab_house` has no profile of its own, `generic` included, the `summary`
of a package `export_manufacturing_package` writes ends with a sentence saying
it used the generic profile, and `estimate_cost`'s `notes` say so, and that it
prices bare boards only, in place of the note on the fab house's own prices.
`estimate_cost` no longer says component costs are rough averages when its
prices include no parts, as for a generic estimate or `oshpark`.
