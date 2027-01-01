### `annotate_schematic` stops splitting multi-unit parts in file scope (patch release)

In default `"file"` scope, `annotate_schematic` used to give an unnumbered unit of an
already numbered multi-unit part a new designator (such as `U2` beside `U1`), turning one
physical part into two. When file scope wrote nothing because every unnumbered symbol was
unresolved, its summary message also said `"no designator needed a number"` instead of
`"no designator could be numbered"`.

Now `"file"` scope runs the same incomplete-package check as `"hierarchy"` scope, using
numbered placements from the project's other sheets as well. An unnumbered unit that could
belong to an incomplete numbered part is left unnumbered, listed under `unresolved`, and
returns outcome `partial`. Other symbols in the same call are still numbered, and the
no-write message now matches `"hierarchy"` scope.

As a consequence, a complete new set of unnumbered units (such as A, B, and C all `U?`)
placed beside an incomplete numbered part is now also reported as `unresolved` in `"file"`
scope, matching `"hierarchy"` scope, because one of those units could be the missing unit.
Beside complete parts, a new set is numbered as before.

Arguments, defaults, response keys, `"hierarchy"` scope results, and `resolve_duplicates`
are unchanged. To resolve an `unresolved` unit, assign its designator explicitly (for
example with `edit_schematic_component`, setting `reference` to `U?` and `new_reference`
to `U1` when it is the only `U?` on the sheet) or run Annotate in KiCad.
