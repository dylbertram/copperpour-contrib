### `save_project` refusals are typed (patch release)

`save_project` returned the generic `handler_error` when KiCad did not save the
board (#1467). These cases now return a typed error with `recovery` guidance,
and no bug report is captured:

- KiCad's IPC endpoint cannot be reached (nothing listening, no address
  configured, access refused): `editor_unavailable`. Start KiCad with its API
  enabled, or fix the configured address, and retry.
- KiCad answers that no PCB editor is open at the endpoint, for example with
  only the Project Manager or the Schematic Editor open: `editor_unavailable`
  with `recovery.cause: "no_pcb_editor_at_endpoint"`. Open the board in
  KiCad's PCB Editor and retry. `save_project` saves only the board, not
  schematics.
- KiCad reports no open board: `wrong_document`. Open the board in KiCad's PCB
  Editor and retry.
- KiCad answers the board lookup or the save with any other error status,
  such as `AS_BUSY` while a dialog, an interactive tool or a zone fill holds
  the editor: `editor_unavailable`, with KiCad's status in
  `recovery.evidence.status`. KiCad gives these before it writes, so the board
  was not saved; clear the cause and retry.

A save whose reply was lost keeps its existing handling: it succeeds when the
saved file matches the open board, and otherwise returns
`mutation_outcome_uncertain`. A lost or unreadable reply to the board lookup
before the save still returns a reportable `handler_error`. Successful
responses are unchanged.
