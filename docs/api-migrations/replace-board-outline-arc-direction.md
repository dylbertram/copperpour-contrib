### `replace_board_outline` writes arcs in KiCad's direction (patch release)

Issue #2020. On a live board, `replace_board_outline` could return
`mutation_outcome_uncertain` even when the outline was written. When an arc ran against
KiCad's direction (from +x towards +y), KiCad swapped its ends and recalculated its mid
point from a rounded centre, which could move it past the 10 nm readback tolerance.

`replace_board_outline` now writes arcs in KiCad's direction on both the live board and
the saved file, so KiCad keeps the mid point as given. The shape is unchanged, though
`start` and `end` of an arc in the saved file may be swapped from the call, as KiCad
already stored them on a live board. No argument, response key, or error kind changes.
