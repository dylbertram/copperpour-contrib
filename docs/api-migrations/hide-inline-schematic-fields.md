### Hiding a schematic field with an inline position (patch release)

`edit_schematic_component` and `batch_edit_schematic_components` now insert
`(hide yes)` correctly when `(at …)` shares a line with the property header.
Keep using `hide: true` in `field_placements`. You no longer need to move the
position to a separate line first.
