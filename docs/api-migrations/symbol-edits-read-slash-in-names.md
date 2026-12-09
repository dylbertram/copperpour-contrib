### `create_symbol`, `rename_symbol` and the save order read `{slash}` in symbol names as `/` (patch release)

KiCad reads `{slash}` as `/` in a library symbol's name, so `D{slash}1` and `D/1` name one
symbol.

- `create_symbol` refuses a name the library already has in the other spelling
  (`invalid_argument`, field `name`). Before, it appended a second symbol of that name.
- `rename_symbol` changes the Value when it equals the old name as KiCad reads it, as
  KiCad's symbol editor does. Of a symbol stored as `D{slash}1`, a Value `D/1` now follows
  the rename and a Value `D{slash}1` is now kept. The answer's `value.previous` is the
  Value's text before the rename.
- Symbols of one inheritance depth sort by their name as KiCad reads it when
  `derive_symbol` and `copy_symbol` place a new symbol in KiCad's save order, and when
  `rename_symbol` checks whether the library is in that order and moves the renamed
  symbol. A `B{slash}1` sorts as `B/1`, before `B0`.
