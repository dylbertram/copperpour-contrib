### Sheets shared by projects in one folder can be written (minor release)

Several KiCad projects in one folder can place the same child `.kicad_sch`. Writes to
such a sheet were refused, most with `conflict`, and edits of a symbol recorded for
more than one project with `ambiguous_target`. No argument is needed now:

- `add_schematic_component`, `batch_place_components`, `add_power_symbol`,
  `batch_add_power_symbol` and `apply_template` record each new symbol for every
  project that places the sheet. A reference held in any of them is refused, unless the
  new symbol is another unit of the part holding it. Power symbols are numbered within
  each project.
- The replies of the component and power tools list the projects after the first, by root
  schematic path, in the new `shared_with` as `{ "project", "instance_paths" }`. It is
  absent for a sheet with one owner. With `verbose: true`, `project` and `instance_paths`
  describe the first.
- Tools that edit, move, rotate or mirror a symbol accept records of several projects
  when each one places the sheet. A numbered `new_reference` held in any owning project
  is refused, unless the renamed symbol is another unit of the part holding it.
- `edit_schematic_text`, `delete_schematic_text`, and the shape, table and title block
  tools apply their edit.
- A table's cross-reference is stored in KIID form only when it names the same symbol in
  every project. Any other stays as typed, and each project resolves it for itself.
- Every write to the sheet is refused while KiCad has any owning project's root schematic
  open. Another project of the folder no longer blocks it.
- `repair_instance_metadata` repairs the records of every owning project and reports
  the others in `shared_with`. It used to return `conflict`. It returns
  `invalid_argument` when any of them lists several top-level sheets.
- `annotate_schematic` with file scope and `project` now also keeps free the numbers
  on that project's other sheets, when the saved files prove that it places this one.
  Otherwise it keeps free only this file's numbers, and `other_sheets_consulted` is
  empty. Without `project` it is still refused.
- `rename_schematic_net_label` works from the shared sheet. It is checked in every
  project that places a sheet it edits, and `merged`, `split`, `two_names` and
  `sheet_pins_left` cover all of them. `hierarchy_root` is the first project's root;
  the new `shared_with` lists the others as `{ "hierarchy_root" }`, and is absent for one
  project.
- The same rename started from one project's root, or from a sheet only one project
  places, was not checked in the other projects and could split or join their nets
  without saying so. It now checks every project in a renamed sheet's folder and above
  it, in different folders too, lists them in `shared_with`, and returns `plan_blocked`
  for them as well. Set `allow_split` or `allow_merge` to rename anyway.
  When another project placing a renamed sheet lists several top-level sheets, the
  rename returns `invalid_argument` (also from a root where it used to succeed). When a
  renamed sheet lies in a subfolder with a project that cannot be read, it returns
  `conflict`; restore that project's schematics, then retry.
- Tools that return `text_ratios` use the projects' text ratios for a shared sheet when
  every project has the same ones. When they differ, `text_ratios.reason` is the new
  `projects_differ`, with two project files that differ in `projects`.
  `check_schematic_page_fit`, `preview_block_order` and
  `exchange_schematic_wires_and_labels` still need a sheet with one project.

A sheet missing one project's records, as KiCad leaves it until that project is opened
and saved, now returns `stale_target` where it returned `conflict`. Run
`repair_instance_metadata`, then retry.

These still return `conflict` for a shared sheet: adding, editing or deleting a sheet
inside it, moving objects between sheets, and tools that read one project's hierarchy
from it. The message now says that more than one project places the sheet. Projects in
different folders that share a sheet are still refused when a tool is called on that
sheet; for `rename_schematic_net_label`, call it on one project's root instead to check
the other projects too.

A `conflict` returned because a candidate project's sheet hierarchy cannot be read now
names that project's `.kicad_pro` in its message. Restore the project's schematics, then
retry.
