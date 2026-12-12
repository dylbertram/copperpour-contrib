### `import_svg_logo` sends one graphic shape per polygon over KiCad IPC (patch release)

Over live KiCad IPC, `import_svg_logo` previously packed all flattened outlines from a
multi-polygon SVG into one `BoardGraphicShape` in the `CreateItems` request. Only one
graphic shape was created on the board and KiCad's board writer serialized only its first
outline, while the response still reported `polygon_count` for all parsed polygons,
unlike the file fallback which wrote one `gr_poly` per polygon.

`import_svg_logo` now sends one `BoardGraphicShape` per flattened polygon in one
`CreateItems` request, matching the file path's one item per polygon. The arguments and
IPC success response keys (`polygon_count`, `layer`, `width_mm`, `source`) are unchanged.
Because each polygon is now created as its own item in the batch, if KiCad reports fewer
created shapes than requested, the tool returns an error instead of reporting all polygons
created; other shapes in the batch may already have applied. Callers no longer need to
split multi-polygon SVGs into separate single-polygon files to send every outline over
live IPC.
