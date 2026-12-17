### `delete_graphics` types unreadable-board and unnamed-graphic refusals (patch release)

`delete_graphics` returned the generic `handler_error` for these failures, which
stop it before it deletes anything (#1575). When it edits the saved board, a board file
that cannot be found now returns `file_not_found` (with `path` and
`absolute_path`); check the path and retry. A directory given as the board now
returns `invalid_argument` naming the `board` field; pass the `.kicad_pcb` file
instead. A board file that is not valid UTF-8 now returns `malformed_file` (with
`path` and the read error); restore a good copy of the board and retry.

When KiCad holds the board, a deletion whose filter matches a graphic that KiCad
lists without an identifier now returns `plan_blocked`, worded as Copperpour's own
refusal. No matching graphics are deleted. Delete that graphic in KiCad, or narrow
`layer`, `types` or `uuids` so it no longer matches, and retry. A `dry_run` still
lists such a graphic with an empty `uuid`.

Successful responses are unchanged.
