//! Exercise the command on disposable copies of the reviewed KiCad snapshot.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn contents(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| {
            let path = entry.path();
            (
                path.strip_prefix(root).unwrap().to_owned(),
                fs::read(path).unwrap(),
            )
        })
        .collect()
}

fn checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let proto = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/copperpour-ipc/proto");
    for (name, bytes) in contents(&proto) {
        let path = dir.path().join("api/proto").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    dir
}

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd.arg("compare-proto");
    cmd
}

fn compare(root: &Path, code: i32) -> Output {
    let before = contents(root);
    let includes = std::iter::once(root.to_owned())
        .chain(std::env::var_os("PROTOC_INCLUDE").map(PathBuf::from));
    let out = command()
        .env("PROTOC_INCLUDE", std::env::join_paths(includes).unwrap())
        .arg(root)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert_eq!(contents(root), before);
    out
}

#[test]
fn ignores_formatting_and_ordinary_comments() {
    let dir = checkout();
    let path = dir.path().join("api/proto/board/board_commands.proto");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, format!("// message NotACommand {{}}\n\n{text}")).unwrap();
    fs::write(dir.path().join("api/proto/README"), "ignored").unwrap();
    assert_eq!(
        compare(dir.path(), 0).stdout,
        b"No differences in checked IPC declarations.\n"
    );
}

#[test]
fn reports_commands_in_an_uncompiled_file_and_sorts_nested_declarations() {
    let dir = checkout();
    // Outside api/proto: only PROTOC_INCLUDE can resolve this dependency.
    fs::write(
        dir.path().join("extra.proto"),
        "syntax = \"proto3\"; message Extra {}",
    )
    .unwrap();
    let root = dir.path().join("api/proto/schematic");
    let original = root.join("schematic_commands.proto");
    let mut text = fs::read_to_string(&original).unwrap();
    fs::remove_file(original).unwrap();
    text.push_str(
        r#"
import public "common/types/base_types.proto";
import weak "extra.proto";
message FlipItemsResponse { Extra result = 1; }
// Since: 11.0
message FlipItems {
  enum Mode { AUTO = 0; }
  message Item { optional string id = 1; }
  repeated Item items = 1;
  oneof target { kiapi.common.types.KIID board = 2; }
}
"#,
    );
    fs::write(root.join("new.proto"), text).unwrap();
    let diff = compare(dir.path(), 1);
    assert_eq!(String::from_utf8(diff.stdout).unwrap(), "\
- schematic/schematic_commands.proto: package kiapi.schematic.types proto3
+ schematic/new.proto: enum kiapi.schematic.types.FlipItems.Mode
+ schematic/new.proto: field kiapi.schematic.types.FlipItems.Item.id = 1 optional string
+ schematic/new.proto: field kiapi.schematic.types.FlipItems.board = 2 oneof target .kiapi.common.types.KIID
+ schematic/new.proto: field kiapi.schematic.types.FlipItems.items = 1 repeated .kiapi.schematic.types.FlipItems.Item
+ schematic/new.proto: field kiapi.schematic.types.FlipItemsResponse.result = 1 singular .Extra
+ schematic/new.proto: import public common/types/base_types.proto
+ schematic/new.proto: import weak extra.proto
+ schematic/new.proto: message kiapi.schematic.types.FlipItems Since: 11.0
+ schematic/new.proto: message kiapi.schematic.types.FlipItems.Item
+ schematic/new.proto: message kiapi.schematic.types.FlipItemsResponse
+ schematic/new.proto: package kiapi.schematic.types proto3
+ schematic/new.proto: value kiapi.schematic.types.FlipItems.Mode.AUTO = 0
");
}

#[test]
fn distinguishes_a_map_from_a_repeated_entry_message() {
    let dir = checkout();
    let path = dir
        .path()
        .join("api/proto/common/types/project_settings.proto");
    let text = fs::read_to_string(&path).unwrap().replace(
        "map<string, string> variables = 1;",
        "message VariablesEntry { string key = 1; string value = 2; }
         repeated VariablesEntry variables = 1;",
    );
    fs::write(path, text).unwrap();
    let diff = compare(dir.path(), 1);
    assert_eq!(
        String::from_utf8(diff.stdout).unwrap(),
        "\
- common/types/project_settings.proto: map entry kiapi.common.project.TextVariables.VariablesEntry
+ common/types/project_settings.proto: message kiapi.common.project.TextVariables.VariablesEntry
"
    );
}

#[test]
fn reports_changed_fields_enum_numbers_and_since_on_their_owners() {
    let dir = checkout();
    let path = dir.path().join("api/proto/board/board_commands.proto");
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace("Since: 10.0.6", "Since: 10.0.9")
        .replace("BOT_GRID = 1;", "BOT_GRID = 3;")
        .replacen("string name = 2;", "bytes name = 2; // Since: 10.0.9", 1);
    fs::write(path, text).unwrap();
    let diff = compare(dir.path(), 1);
    assert_eq!(String::from_utf8(diff.stdout).unwrap(), "\
- board/board_commands.proto: field kiapi.board.commands.GetBoardLayerByName.name = 2 singular string
- board/board_commands.proto: message kiapi.board.commands.GetBoardLayerByName Since: 10.0.6
- board/board_commands.proto: value kiapi.board.commands.BoardOriginType.BOT_GRID = 1
+ board/board_commands.proto: field kiapi.board.commands.GetBoardLayerByName.name = 2 singular bytes Since: 10.0.9
+ board/board_commands.proto: message kiapi.board.commands.GetBoardLayerByName Since: 10.0.9
+ board/board_commands.proto: value kiapi.board.commands.BoardOriginType.BOT_GRID = 3
");
}

#[test]
fn requires_one_explicit_checkout() {
    for args in [&[][..], &[".", "."]] {
        let out = command().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8(out.stderr)
            .unwrap()
            .contains("<kicad-checkout>"));
    }
}

#[test]
fn unavailable_compiler_is_not_a_clean_comparison() {
    let dir = checkout();
    let out = command()
        .env("PROTOC", dir.path().join("missing-protoc"))
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("running protoc"));
    assert!(out.stdout.is_empty());
}

#[test]
fn missing_empty_and_invalid_sources_are_not_drift() {
    let dir = tempfile::tempdir().unwrap();
    let proto = dir.path().join("api/proto");
    let missing = compare(dir.path(), 2);
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .contains("reading KiCad schema"));
    fs::create_dir_all(&proto).unwrap();
    let empty = compare(dir.path(), 2);
    assert!(String::from_utf8(empty.stderr)
        .unwrap()
        .contains("no .proto files"));
    fs::write(proto.join("broken.proto"), "message {").unwrap();
    let invalid = compare(dir.path(), 2);
    assert!(String::from_utf8(invalid.stderr)
        .unwrap()
        .contains("broken.proto"));
    assert!(invalid.stdout.is_empty());
}
