### `get_installation_info` inspects installed guidance on each call (patch release)

`get_installation_info` now inspects the installed skills, agents and hooks
again on every call, so a change made while the server runs, such as
`copperpour init`, shows in the same session. Its `guidance.<client>` entries
always carry per-file `files` and `hooks` detail, and `checked` is always
`"now"`; `"earlier"` is no longer returned. The `initialize` notice, the
once-per-session `guidance_notice` and the record that keeps later starts quiet
are unchanged. Callers that read `checked: "earlier"` as "no per-file detail"
can drop that case.
