### `repair_corrupted_footprints` flips back-side repairs via KiCad (patch release)

`repair_corrupted_footprints` previously rebuilt a back-side (`B.Cu`) footprint with its
library pads and drawing shapes left on front layers, and refused back-side footprints
whose library pads carried extra metadata such as drill offsets or custom pad stacks.

It now rebuilds back-side footprints on `F.Cu` at the negated rotation, trims custom pad
stacks to the board's copper layers before staging, creates a temporary unlocked `F.Cu`
copy (`CreateItems`), flips it with KiCad's native `FlipItems` command
(`BFD_TOP_BOTTOM`), deletes the temporary item (`DeleteItems`), and merges the flipped
pads and drawing shapes back onto the live footprint instance (`UpdateItems`) so its
KIID, nets, locks, fields and non-shape children stay intact. All steps run inside one
checked KiCad undo commit (`run_commit_checked`).

Back-side repairs require KiCad 10.0.6 or newer; on older KiCad builds that answer
`AS_UNHANDLED` or `AS_UNIMPLEMENTED` for `FlipItems` and cleanly roll back the staged
commit (`CmaDrop`), the tool returns `unsupported_capability` (`capability`:
`"repair_corrupted_footprints on B.Cu"`). A failed rollback returns
`ipc_outcome_unknown` instead. Post-commit readback now checks that no temporary staging
footprint remains and verifies the footprint layer as well as phantom-pad and
drawing-shape counts, returning `mutation_outcome_uncertain` on readback failure or
mismatch.

Plan revisions for existing dry runs change because the hash now includes side, expected
layer, current instance bytes and staged front item bytes. Rerun the dry run before
applying.
