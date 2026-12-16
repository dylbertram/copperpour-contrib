### `set_footprint_metadata` sets net-tie pad groups (minor release)

`set_footprint_metadata` accepts `net_tie_pad_groups`, an array of strings, each the
numbers of the pads one net tie joins, separated by commas, such as `["1, 2"]`. It
replaces the footprint's `(net_tie_pad_groups …)` block, writing each group as KiCad
does: its pad numbers trimmed and joined with `", "`, after `attr`. An empty array
removes the block. A group that placement and `update_footprints_from_library` would
refuse is refused as `invalid_argument` on `net_tie_pad_groups` before anything is
written, for example one naming a pad the footprint does not have, a pad in two groups,
or an empty pad number between commas. The response reports `previous` and `current`
groups under `changes.net_tie_pad_groups` when they change.

`get_footprint_info` now always returns `net_tie_pad_groups`, the groups the file's
`(net_tie_pad_groups …)` block lists, or an empty array.

`set_footprint_graphics`' description now lists the fields each item type takes and says
that an item has no `layer`; its behavior is unchanged.
