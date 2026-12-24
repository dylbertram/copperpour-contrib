### `connect_pins`, `batch_connect_pins` and `add_schematic_connection` avoid near-miss joins (patch release)

`connect_pins`, `batch_connect_pins`, and `add_schematic_connection` now skip or refuse
candidate routes that touch another net's pin or a wire end within 0.01 mm of a leg end
without a junction dot, which KiCad 11 joins, and no longer place junction dots on a
T-junction of other wires lying beside the route. When every candidate is blocked by such
an undotted contact, the `plan_blocked` refusal includes a reason of the form `the
<candidate> would touch <target> without a junction dot, which KiCad 11 joins`.

Existing callers need no change unless they compare drawn paths, junction lists, or
refusal messages for exact equality.
