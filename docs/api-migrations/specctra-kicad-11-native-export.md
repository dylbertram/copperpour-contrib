### Native Specctra export uses KiCad 11 IPC (minor release)

`export_specctra_dsn` with `native_bridge_mode` set to `prefer` or `require` now first
asks the connected KiCad 11 PCB Editor to run its own Specctra exporter over IPC
(`RunBoardJobExportSpecctraDsn`). The PCB Editor exports the open board, including
unsaved edits, with no plugin or setting. On a KiCad without that command (KiCad 10),
the opt-in ActionPlugin bridge runs as before. `disable` (Copperpour's Rust writer)
remains the default.

What callers see:

- A KiCad 11 IPC export succeeds with `method: "kicad11_native_ipc"`,
  `native_bridge_pid: null`, and `native_bridge_protocol_version: null`. KiCad writes to
  a temporary directory, normally beside the board, which Copperpour removes after
  reading the DSN and setting its name line to the requested output path.
- If the KiCad 11 export fails, if the connected KiCad runs without the PCB Editor
  (`kicad-cli api-server`, which exports a saved file instead of the open board), or if
  the DSN does not match the captured board: `require` returns `plan_blocked` and
  publishes no DSN or manifest, while `prefer` falls back to the Rust writer with the
  reason in `native_bridge_diagnostics`.
- The board revision is read again after export; a change during export returns
  `conflict` in both `prefer` and `require`.
- Native DSN validation accepts both KiCad 10 and KiCad 11 formats: KiCad 11's copper
  zones as `(wire (polygon ...) (type protect))` with windows for fill-forbidding rule
  areas (each polygon must match a board zone and each window a rule area), board-edge
  keep-outs, rounded pad corners drawn outside the arc at the pad's nominal size, and
  fill-only rule areas without keep-outs (`native_keepouts_dropped` is `0`).
- When Freerouting repeats those zone polygons in its session, `plan_specctra_ses_import`
  and `apply_specctra_ses` accept a polygon when the board has a zone on that net and
  layer (adding no copper) and refuse any other as `malformed_file`.

What to do:

- Accept `"kicad11_native_ipc"` in `export_specctra_dsn`'s `method` field alongside
  `"kicad10_native_actionplugin"` and `"kicad_ipc_snapshot"`, and treat
  `native_bridge_pid` and `native_bridge_protocol_version` as nullable.
- On KiCad 11, open the board in PCB Editor (not a headless `kicad-cli api-server`) and
  pass `native_bridge_mode: "prefer"` or `"require"`; no ActionPlugin configuration is
  needed. Pass `native_bridge_mode: "disable"` to keep using only the Rust writer.
