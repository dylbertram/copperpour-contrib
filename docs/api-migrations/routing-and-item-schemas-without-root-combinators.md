### Five board tools state their selector rules in the handler, not the schema (minor release)

Issue #2037. `set_via_positions`, `set_routing_lock`, `delete_routing`,
`set_routing_net`, and `transform_pcb_items` no longer have top-level `oneOf` or `anyOf`
in their input schemas, which caused some clients to omit them or hide their arguments.

Tool names, arguments, valid results, and refused combinations (`invalid_argument`) are
unchanged. In refusals, `field` names the argument (for example `uuids` or `offset`)
instead of `arguments`, `reason` says what to give, and `outcome` has status `failed`,
like other refusals. Clients that read combinations from the schema now find the rule in
the tool description. `set_via_positions` reports missing `offset` instead of `x` when
`uuids` comes alone, and names both forms when neither is given.
