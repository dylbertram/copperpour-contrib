### `get_project_info` refuses directories and malformed project files by kind (minor release)

`get_project_info` used to return a generic `handler_error` when `path` named a directory,
a non-UTF-8 file, or invalid JSON, and accepted non-object JSON roots such as `[]` with a
null `project_file_version`. It now reads `path` directly without a pre-read existence
check and returns typed refusals:

- **Directory `path`:** returns `invalid_argument` with `error.field` set to `path`. Pass
  the `.kicad_pro` file path instead of its folder.
- **Missing file:** returns `file_not_found` (`error.path`, `error.absolute_path`),
  matching existing missing-file behavior without masking unreadable parent directories.
- **Non-UTF-8, invalid JSON, or non-object JSON root:** returns `malformed_file`
  (`error.path`, `error.reason`). Verify the path names a `.kicad_pro` JSON file or repair
  the file before retrying.

Other I/O failures on a regular file (such as permission denial) remain `handler_error`
with the project path in the message. Valid JSON objects (including `{}`) and optional
sibling schematic/PCB version reads are unchanged.
