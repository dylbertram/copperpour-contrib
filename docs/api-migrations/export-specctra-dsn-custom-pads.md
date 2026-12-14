### `export_specctra_dsn` exports custom-shape pads through KiCad's native exporter (patch release)

`export_specctra_dsn` used to refuse any board with a custom-shape pad in every
`native_bridge_mode`, with `error.kind: "handler_error"`, before the native
exporter was asked. Custom pads now pass the shared checks:

- `native_bridge_mode: "prefer"` or `"require"` exports the board with KiCad's
  native exporter, which writes each custom pad as a polygon. Adoption checks
  each custom pad's pin, net and placement as before, and that its copper is one
  polygon on each of the pad's layers. The manifest lists such a padstack with
  `shape: "custom"` and the anchor's size.
- `native_bridge_mode: "disable"`, and `"prefer"` when it falls back to the Rust
  writer, now refuses with `error.kind: "plan_blocked"`
  (`operation: "export_specctra_dsn"`), naming the pad. The Rust writer still
  cannot draw custom pads. Retry with `native_bridge_mode: "prefer"` or
  `"require"` on KiCad 10 with the native bridge installed.
