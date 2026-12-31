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
- `move_schematic_objects_between_sheets` and `apply_schematic_split` now work when
  several projects in one folder place both the source and destination sheets, each
  exactly once (they used to return `plan_blocked`). Every project is checked with
  `kicad-cli`, its symbol records and same-named PCB are updated in one transaction,
  `affected_files` and `plan_revision` cover all of them, and the new `shared_with` lists
  each other project with `project`, `source_sheet_instance`,
  `destination_sheet_instance`, `path_mapping`, `pcb_present`, `pcb_path_mapping`,
  `pcb_net_name_mapping` and `connectivity_impacts` (absent for one project). Moves stay
  refused with `plan_blocked` when only one of the two sheets is placed by one of the
  projects, any project places either sheet more than once, a moved part is not annotated
  or shares its reference with an unselected symbol in any project, or projects in
  different folders share a sheet.

A sheet missing one project's records, as KiCad leaves it until that project is opened
and saved, now returns `stale_target` where it returned `conflict`. Run
`repair_instance_metadata`, then retry.

These still return `conflict` for a shared sheet: adding, editing or deleting a sheet
inside it, and tools that read one project's hierarchy from it, such as
`rename_schematic_net_label`. The message now says that more than one project places the
sheet. Projects in different folders that share a sheet are refused as before.

A `conflict` returned because a candidate project's sheet hierarchy cannot be read now
names that project's `.kicad_pro` in its message. Restore the project's schematics, then
retry.
