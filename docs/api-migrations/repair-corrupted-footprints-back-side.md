### `repair_corrupted_footprints` mirrors back-side repairs onto back layers (patch release)

`repair_corrupted_footprints` previously rebuilt a back-side (`B.Cu`) footprint with its
library pads and drawing shapes left on front layers, and refused back-side footprints
whose library pads carried extra metadata such as drill offsets or custom pad stacks.

It now mirrors back-side library pads (including pad metadata and custom pad stacks
trimmed and remapped to the board's copper layer stack) and drawing shapes onto back
layers inside one checked KiCad undo commit (`run_commit_checked`), reusing the same
mirroring helpers as `update_footprints_from_library`. The prior back-side pad-metadata
refusal is removed. A back-side library footprint referencing an inner copper layer that
the board lacks now returns `status: "conflict"` with `unsupported_library_footprint`.

Post-commit readback now verifies `footprint.layer` as well as phantom-pad and
drawing-shape counts, returning `mutation_outcome_uncertain` on readback failure or
mismatch. Plan revisions change for back-side repairs because the hash now includes
`expected_layer` and the mirrored repaired footprint; rerun the dry run before applying.
