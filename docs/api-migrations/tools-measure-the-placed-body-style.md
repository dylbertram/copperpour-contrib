### Schematic tools measure only the placed symbol body style (patch release)

`check_schematic_overlaps`, `check_placement`, `get_schematic_layout`,
`autoplace_schematic_fields`, `add_power_symbol`, `batch_add_power_symbol`,
`preview_block_placement`, `apply_template`, and tools that reuse overlap findings
(such as `compare_schematic_layout`) previously measured placed symbols using the
drawings and pins of all body styles defined on the library symbol. They now measure
only the placed body style, matching what KiCad draws. Parts without an explicit body
style default to style 1, legacy `(convert 2)` maps to style 2, and a part naming a
style absent from its library symbol is treated as not measurable instead of measuring
other styles.

Parts with a single body style, including multi-unit parts, produce the same results as
before. In KiCad's stock libraries, alternate body styles differ by at most about 0.02
mm, so this change mainly affects custom or imported symbols whose body styles differ in
size. `add_power_symbol`, `batch_add_power_symbol`, and `apply_template` can now write a
different position or orientation for a multi-style part; arguments, reply keys, refusal
kinds, and atomic file-write behavior are unchanged.

No caller changes are needed unless you compare against stored outputs from earlier
versions for multi-style parts.
