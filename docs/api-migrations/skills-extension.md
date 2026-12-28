### The bundled skills are listed through the MCP skills extension (minor release)

Issue #2039. On MCP `2026-07-28`, `server/discover` declares
`io.modelcontextprotocol/skills` in `capabilities.extensions` with no optional features.
`skills/list` returns the six bundled skills with their `frontmatter` and resource
digests and sizes, and `skills/get` returns one entry by its `SKILL.md` `uri`; file
contents stay on `resources/read`.

Clients that support the extension list the skills without `copperpour init`. If you
also ran `init`, such a client shows both sets; run `copperpour uninstall` with the
`--client` or `--skills-dir` used for `init` to keep only the server's copies. For Claude
Code and Codex this also deletes local edits to those skills, and for Claude Code its
agents and hooks. `2025-06-18`, `get_guidance`, resources, `init`, and tool names and
counts are unchanged.
