//! #84: a millimetre value reaches KiCad on the nanometre it names. Each test
//! drives served `tools/call` against the item-holding KiCad double and
//! decodes the protobuf KiCad would store. The expected nanometres are
//! literals, never `mm_to_nm`, so truncation inside the conversion fails them.

use crate::tools::library_footprint::test_margins::{
    expected_margins, placed_margins, NO_MARGINS, SOLDER_MARGIN_FOOTPRINTS,
};
use crate::tools::pcb_board::board_mock::{spawn_kicad_holding_items, ItemStore};
use copperpour_ipc::builders::{any_is, pack_any};
use copperpour_ipc::proto::kiapi;
use kiapi::board::types::{FootprintInstance, Pad};
use prost::Message;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// `tool` called through served dispatch on a KiCad holding `board` and
/// the items in `store`.
async fn served(
    board: &Path,
    store: Arc<Mutex<ItemStore>>,
    tool: &str,
    arguments: Value,
) -> (bool, String) {
    let server = spawn_kicad_holding_items(board, vec![], store, |_| {}, |_, _| None);
    let handler = crate::test_handler(crate::tools::ServerConfig {
        ipc_address: server.address().to_string(),
        eager_toolsets: true,
        ..Default::default()
    })
    .await
    .unwrap();
    let response = handler
        .handle_message(json!({
            "jsonrpc": "2.0", "id": 84, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }))
        .await
        .unwrap();
    let result = response.result.unwrap();
    (
        result["isError"] == json!(true),
        result["content"][0]["text"].as_str().unwrap().to_string(),
    )
}

fn held_footprint(store: &Mutex<ItemStore>) -> FootprintInstance {
    let held = store.lock().unwrap();
    assert_eq!(held.items.len(), 1, "KiCad holds one footprint");
    FootprintInstance::decode(held.items[0].value.as_slice()).unwrap()
}

/// R1 anchored at (100, 100) mm, as KiCad lists it.
fn r1_at_100_100() -> prost_types::Any {
    pack_any(
        &FootprintInstance {
            id: Some(kiapi::common::types::Kiid {
                value: "r1".to_string(),
            }),
            position: Some(kiapi::common::types::Vector2 {
                x_nm: 100_000_000,
                y_nm: 100_000_000,
            }),
            reference_field: Some(kiapi::board::types::Field {
                text: Some(kiapi::board::types::BoardText {
                    text: Some(kiapi::common::types::Text {
                        text: "R1".to_string(),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            definition: Some(kiapi::board::types::Footprint::default()),
            ..Default::default()
        },
        "kiapi.board.types.FootprintInstance",
    )
}

/// The issue's coordinate reached by arithmetic, `128.2 - 5.9`
/// (122.29999999999998), and `-4.1` (−4099999.9999999995 nm) arrive as
/// 122.3 and −4.1 mm exactly, through both tools that move a footprint.
/// Truncation sent 122299999 and −4099999.
#[tokio::test]
async fn a_moved_footprint_reaches_kicad_on_the_nanometre_asked_for() {
    let x = 128.2 - 5.9;
    let y = -4.1;
    for (tool, arguments) in [
        (
            "move_component",
            json!({ "reference": "R1", "x": x, "y": y }),
        ),
        (
            "set_component_placements",
            json!({ "placements": [{ "reference": "R1", "x": x, "y": y, "rotation": 0.0 }] }),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let board = dir.path().join("target.kicad_pcb");
        std::fs::write(&board, "(kicad_pcb (version 20260206))").unwrap();
        let store = Arc::new(Mutex::new(ItemStore {
            items: vec![r1_at_100_100()],
            ..Default::default()
        }));
        let mut arguments = arguments;
        arguments["board"] = json!(board.to_string_lossy());

        let (is_error, text) = served(&board, store.clone(), tool, arguments).await;

        assert!(!is_error, "{tool}: {text}");
        assert_eq!(store.lock().unwrap().updates, 1, "{tool}");
        let position = held_footprint(&store).position.unwrap();
        assert_eq!(
            (position.x_nm, position.y_nm),
            (122_300_000, -4_100_000),
            "{tool}"
        );
    }
}

/// #238: placing `Resistor_SMD:R_0805_2012Metric`, whose pad is
/// `(at -0.9125 0) (size 1.025 1.4)`, at x = 25.4 mm. KiCad must receive
/// the library's 1.025 mm as 1025000 nm (truncation sent 1024999, which
/// DRC reports as `lib_footprint_mismatch`), and the pad at 25.4 − 0.9125
/// = 24.4875 mm (24.487499999999997 in f64) as 24487500 nm.
#[tokio::test]
async fn a_placed_library_pad_reaches_kicad_at_the_library_size() {
    let dir = tempfile::tempdir().unwrap();
    let board = super::tests::fallback_fixture(dir.path());
    let store = Arc::new(Mutex::new(ItemStore::default()));

    let (is_error, text) = served(
        &board,
        store.clone(),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": "Resistor_SMD:R_0805_2012Metric",
            "reference": "R1",
            "x": 25.4,
            "y": 20.0,
        }),
    )
    .await;

    assert!(!is_error, "{text}");
    assert_eq!(store.lock().unwrap().creates, 1);
    let footprint = held_footprint(&store);
    let anchor = footprint.position.unwrap();
    assert_eq!((anchor.x_nm, anchor.y_nm), (25_400_000, 20_000_000));
    let pads: Vec<Pad> = footprint
        .definition
        .unwrap()
        .items
        .iter()
        .filter(|item| any_is(item, "kiapi.board.types.Pad"))
        .map(|item| Pad::decode(item.value.as_slice()).unwrap())
        .collect();
    assert_eq!(pads.len(), 1, "the fixture's one pad");
    let size = pads[0].pad_stack.as_ref().unwrap().copper_layers[0]
        .size
        .unwrap();
    assert_eq!((size.x_nm, size.y_nm), (1_025_000, 1_400_000));
    let position = pads[0].position.unwrap();
    assert_eq!((position.x_nm, position.y_nm), (24_487_500, 20_000_000));
}

/// #949: placing KiCad 10.0.8's stock PQFN-8, whose exposed-pad outline
/// repeats its first point, sends that outline open, so the reply notes that
/// the PCB Editor's DRC sees the footprint as matching only after a save and
/// reopen. The R_0805, which has no polygon, gets no note.
#[tokio::test]
async fn a_placement_notes_a_polygon_that_repeats_its_first_point() {
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_DFN_QFN",
        "PQFN-8-EP_6x5mm_P1.27mm_Generic",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/issue_300_pqfn8_kicad10.kicad_mod"
        ),
    );
    let (is_error, text) = served(
        &board,
        Arc::new(Mutex::new(ItemStore::default())),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U1",
            "x": 20.0,
            "y": 20.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let response: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        response["diagnostics"],
        json!([{
            "code": "lib_footprint_mismatch_until_reopen",
            "message": crate::tools::pcb_footprint_update::reopen_for_drc_message(1),
            "reference": "U1",
        }]),
        "{response}"
    );

    let dir = tempfile::tempdir().unwrap();
    let board = super::tests::fallback_fixture(dir.path());
    let (is_error, text) = served(
        &board,
        Arc::new(Mutex::new(ItemStore::default())),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": "Resistor_SMD:R_0805_2012Metric",
            "reference": "R1",
            "x": 25.4,
            "y": 20.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let response: Value = serde_json::from_str(&text).unwrap();
    assert!(response.get("diagnostics").is_none(), "{response}");
}

/// #949: `duplicate_component` builds the copy from the library as placement
/// does, so a duplicate of the PQFN-8 notes the new reference, and a
/// duplicate of the R_0805 carries no note.
#[tokio::test]
async fn a_duplicate_notes_a_polygon_that_repeats_its_first_point() {
    let dir = tempfile::tempdir().unwrap();
    let (pqfn8, pqfn8_id) = issue_318_fixture(
        dir.path(),
        "Package_DFN_QFN",
        "PQFN-8-EP_6x5mm_P1.27mm_Generic",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/issue_300_pqfn8_kicad10.kicad_mod"
        ),
    );
    let dir = tempfile::tempdir().unwrap();
    let r0805 = super::tests::fallback_fixture(dir.path());
    for (board, footprint, reference, copy, note) in [
        (&pqfn8, pqfn8_id.as_str(), "U1", "U2", true),
        (&r0805, "Resistor_SMD:R_0805_2012Metric", "R1", "R2", false),
    ] {
        let store = Arc::new(Mutex::new(ItemStore::default()));
        let (is_error, text) = served(
            board,
            store.clone(),
            "place_component",
            json!({
                "board": board.to_string_lossy(),
                "footprint": footprint,
                "reference": reference,
                "x": 20.0,
                "y": 20.0,
            }),
        )
        .await;
        assert!(!is_error, "{text}");
        let (is_error, text) = served(
            board,
            store.clone(),
            "duplicate_component",
            json!({
                "board": board.to_string_lossy(),
                "reference": reference,
                "new_reference": copy,
                "x": 30.0,
                "y": 20.0,
            }),
        )
        .await;
        assert!(!is_error, "{text}");
        assert_eq!(store.lock().unwrap().items.len(), 2, "{copy}");
        let response: Value = serde_json::from_str(&text).unwrap();
        if note {
            assert_eq!(
                response["diagnostics"],
                json!([{
                    "code": "lib_footprint_mismatch_until_reopen",
                    "message": crate::tools::pcb_footprint_update::reopen_for_drc_message(1),
                    "reference": copy,
                }]),
                "{response}"
            );
        } else {
            assert!(response.get("diagnostics").is_none(), "{response}");
        }
    }
}

/// #1216: placing KiCad 10.0.8's stock VQFN-29, whose four custom pads each
/// hold a polygon that repeats its first point, sends those polygons open
/// with all 157 points, so the reply carries #949's note.
#[tokio::test]
async fn a_placement_keeps_a_custom_pad_polygons_repeated_point() {
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_DFN_QFN",
        "Texas_RQM0029A_VQFN-29_4x4mm_P0.4mm",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/pad_primitives_vqfn29_kicad10.kicad_mod"
        ),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served(
        &board,
        store.clone(),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U1",
            "x": 20.0,
            "y": 20.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let response: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        response["diagnostics"],
        json!([{
            "code": "lib_footprint_mismatch_until_reopen",
            "message": crate::tools::pcb_footprint_update::reopen_for_drc_message(1),
            "reference": "U1",
        }]),
        "{response}"
    );
    let outlines: Vec<_> = held_footprint(&store)
        .definition
        .unwrap()
        .items
        .iter()
        .filter(|item| any_is(item, "kiapi.board.types.Pad"))
        .map(|item| Pad::decode(item.value.as_slice()).unwrap())
        .flat_map(|pad| pad.pad_stack.unwrap().copper_layers)
        .flat_map(|layer| layer.custom_shapes)
        .filter_map(|shape| match shape.shape.and_then(|shape| shape.geometry) {
            Some(kiapi::common::types::graphic_shape::Geometry::Polygon(set)) => Some(set),
            _ => None,
        })
        .flat_map(|set| set.polygons)
        .filter_map(|polygon| polygon.outline)
        .collect();
    assert_eq!(outlines.len(), 4, "one outline per custom pad");
    for outline in outlines {
        assert!(!outline.closed);
        assert_eq!(outline.nodes.len(), 157);
        assert_eq!(outline.nodes.first(), outline.nodes.last());
    }
}

/// Helper: write a single-footprint `.pretty` library + `fp-lib-table` + empty
/// `.kicad_pcb` in `dir`, returning `(board_path, lib_id)`.
fn issue_318_fixture(
    dir: &std::path::Path,
    nickname: &str,
    entry: &str,
    mod_source: &str,
) -> (std::path::PathBuf, String) {
    let pretty = dir.join(format!("{nickname}.pretty"));
    std::fs::create_dir_all(&pretty).unwrap();
    std::fs::write(pretty.join(format!("{entry}.kicad_mod")), mod_source).unwrap();
    std::fs::write(
        dir.join("fp-lib-table"),
        format!(
            "(fp_lib_table\n  (version 7)\n  (lib (name \"{nickname}\")(type \"KiCad\")(uri \"${{KIPRJMOD}}/{nickname}.pretty\")(options \"\")(descr \"\")))\n"
        ),
    )
    .unwrap();
    let board = dir.join("board.kicad_pcb");
    std::fs::write(
        &board,
        "(kicad_pcb (version 20241229) (generator \"pcbnew\"))\n",
    )
    .unwrap();
    (board, format!("{nickname}:{entry}"))
}

fn kicad_version_responder(
    major: u32,
    minor: u32,
    patch: u32,
) -> impl Fn(
    &prost_types::Any,
    &mut crate::tools::pcb_board::board_mock::ItemStore,
) -> Option<prost_types::Any>
       + Send
       + 'static {
    use copperpour_ipc::builders::{any_is, pack_any};
    use copperpour_ipc::proto::kiapi::common::{commands, types::KiCadVersion};
    move |cmd, _| {
        if any_is(cmd, "kiapi.common.commands.GetVersion") {
            Some(pack_any(
                &commands::GetVersionResponse {
                    version: Some(KiCadVersion {
                        major,
                        minor,
                        patch,
                        full_version: format!("{major}.{minor}.{patch}"),
                    }),
                },
                "kiapi.common.commands.GetVersionResponse",
            ))
        } else {
            None
        }
    }
}

async fn served_with_version(
    board: &std::path::Path,
    store: std::sync::Arc<std::sync::Mutex<crate::tools::pcb_board::board_mock::ItemStore>>,
    version: (u32, u32, u32),
    tool: &str,
    arguments: serde_json::Value,
) -> (bool, String) {
    use crate::tools::pcb_board::board_mock::spawn_kicad_holding_items;
    let server = spawn_kicad_holding_items(
        board,
        vec![],
        store,
        |_| {},
        kicad_version_responder(version.0, version.1, version.2),
    );
    let handler = crate::test_handler(crate::tools::ServerConfig {
        ipc_address: server.address().to_string(),
        eager_toolsets: true,
        ..Default::default()
    })
    .await
    .unwrap();
    let response = handler
        .handle_message(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }))
        .await
        .unwrap();
    let result = response.result.as_ref().unwrap();
    (
        result["isError"].as_bool().unwrap_or(false),
        result["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_string(),
    )
}

/// Oracle test (#318): placing stock WSON-6 through `place_component` on
/// KiCad 10.0.8 carries the exact `fab_property` and `zone_settings`
/// recorded in `issue_300_u4.ipc.bin`.
#[tokio::test]
async fn place_component_carries_pad_properties_and_zone_settings_matching_kicad_oracle() {
    use crate::tools::pcb_board::board_mock::ItemStore;
    use copperpour_ipc::builders::any_is;
    use copperpour_ipc::proto::kiapi::board::types::{FootprintInstance, Pad};
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_SON",
        "WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm_ThermalVias",
        include_str!("../../../../copperpour-core/tests/fixtures/issue_300_wson6_thermalvias_kicad10.kicad_mod"),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U4",
            "x": 20.0,
            "y": 30.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(out.get("not_carried").is_none(), "{out}");

    let oracle = FootprintInstance::decode(
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_300_u2.ipc.bin")
            .as_slice(),
    )
    .unwrap();
    let placed = held_footprint(&store);

    let pad_summary = |fp: &FootprintInstance| {
        let mut v: Vec<(String, i32, Option<i32>)> = fp
            .definition
            .as_ref()
            .unwrap()
            .items
            .iter()
            .filter(|item| any_is(item, "kiapi.board.types.Pad"))
            .map(|item| {
                let pad = Pad::decode(item.value.as_slice()).unwrap();
                let zone = pad
                    .pad_stack
                    .as_ref()
                    .and_then(|s| s.zone_settings.as_ref())
                    .map(|z| z.zone_connection);
                (pad.number, pad.fab_property, zone)
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(pad_summary(&placed), pad_summary(&oracle));
}

/// Oracle test (#318): placing stock DIP-8 through `place_component` on
/// KiCad 10.0.8 carries the `ReferencePoint` recorded in `issue_283_u2.ipc.bin`.
#[tokio::test]
async fn place_component_carries_reference_point_matching_kicad_oracle() {
    use crate::tools::pcb_board::board_mock::ItemStore;
    use copperpour_ipc::builders::any_is;
    use copperpour_ipc::proto::kiapi::board::types::{FootprintInstance, ReferencePoint};
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_DIP",
        "DIP-8_W7.62mm",
        include_str!("../../../../copperpour-core/tests/fixtures/issue_283_dip8_kicad10.kicad_mod"),
    );
    let oracle = FootprintInstance::decode(
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_283_u2.ipc.bin")
            .as_slice(),
    )
    .unwrap();
    let oracle_pos = oracle.position.unwrap();
    let x = copperpour_ipc::builders::nm_to_mm(oracle_pos.x_nm);
    let y = copperpour_ipc::builders::nm_to_mm(oracle_pos.y_nm);

    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U5",
            "x": x,
            "y": y,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(out.get("not_carried").is_none(), "{out}");

    let placed = held_footprint(&store);
    let ref_points = |fp: &FootprintInstance| {
        fp.definition
            .as_ref()
            .unwrap()
            .items
            .iter()
            .filter(|item| any_is(item, "kiapi.board.types.ReferencePoint"))
            .map(|item| {
                let rp = ReferencePoint::decode(item.value.as_slice()).unwrap();
                (rp.layer, rp.position, rp.size)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(ref_points(&placed).len(), 1);
    assert_eq!(ref_points(&placed), ref_points(&oracle));
}

/// On KiCad before 10.0.7, `place_component` still places the footprint
/// (with `zone_settings` carried) and names pad properties / reference
/// points in `not_carried` with `isError: false`.
#[tokio::test]
async fn place_component_before_10_0_7_places_and_reports_not_carried() {
    use crate::tools::pcb_board::board_mock::ItemStore;
    use copperpour_ipc::builders::any_is;
    use copperpour_ipc::proto::kiapi::board::types::{Pad, ZoneConnectionStyle};
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_SON",
        "WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm_ThermalVias",
        include_str!("../../../../copperpour-core/tests/fixtures/issue_300_wson6_thermalvias_kicad10.kicad_mod"),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 6),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U4",
            "x": 10.0,
            "y": 15.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    let not_carried = out["not_carried"].as_array().unwrap();
    assert_eq!(not_carried.len(), 1, "{out}");
    let msg = not_carried[0].as_str().unwrap();
    assert!(msg.contains("10.0.7") && msg.contains("10.0.6"), "{msg}");

    let placed = held_footprint(&store);
    let pads: Vec<Pad> = placed
        .definition
        .unwrap()
        .items
        .iter()
        .filter(|item| any_is(item, "kiapi.board.types.Pad"))
        .map(|item| Pad::decode(item.value.as_slice()).unwrap())
        .collect();
    // Fab properties are omitted on 10.0.6 (`PfpUnknown` = 0), but
    // zone_settings are still carried.
    assert!(pads.iter().all(|p| p.fab_property == 0));
    assert!(pads.iter().any(|p| p
        .pad_stack
        .as_ref()
        .and_then(|s| s.zone_settings.as_ref())
        .is_some_and(|z| z.zone_connection == ZoneConnectionStyle::ZcsFull as i32)));
}

/// A footprint with features typed placement cannot carry (footprint zone,
/// `fp_text user` with a font face) is still placed (`isError: false`) and
/// every uncarried feature is listed in `not_carried`.
#[tokio::test]
async fn place_component_with_unsupported_clauses_places_and_reports_not_carried() {
    use crate::tools::pcb_board::board_mock::ItemStore;
    use std::sync::{Arc, Mutex};

    let source = r#"(footprint "Test_Part"
  (version 20241229)
  (generator "pcbnew")
  (layer "F.Cu")
  (property "Reference" "REF**" (at 0 -2 0) (layer "F.SilkS") (effects (font (size 1 1) (thickness 0.15))))
  (property "Value" "Test_Part" (at 0 2 0) (layer "F.Fab") (effects (font (size 1 1) (thickness 0.15))))
  (fp_text user "NOTE" (at 0 0 0) (layer "F.SilkS") (effects (font (face "Arial") (size 1 1) (thickness 0.15)) (justify left)))
  (pad "1" smd rect (at -1 0) (size 1 1) (layers "F.Cu" "F.Mask"))
  (zone (net 0) (net_name "") (layer "F.Cu"))
)"#;
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(dir.path(), "Test", "Test_Part", source);
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U1",
            "x": 5.0,
            "y": 5.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    let not_carried: Vec<&str> = out["not_carried"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let joined = not_carried.join(" | ");
    assert!(joined.contains("font clause 'face'"), "{joined}");
    assert!(!joined.contains("justify"), "{joined}");
    assert!(joined.contains("zone"), "{joined}");
}

/// `place_component` gives the footprint the library's own solder mask
/// and paste margins, and each pad its own on both outer layers, as
/// KiCad's parser sets them; a margin of 0 is an override, and a pad
/// without one gets none. KiCad reads both since 10.0.0, unlike pad
/// fabrication properties, so the margins go to 10.0.6 too.
#[tokio::test]
async fn place_component_carries_pad_and_footprint_solder_margins() {
    for version in [(10, 0, 6), (10, 0, 8)] {
        for (name, source, own, pad_9) in SOLDER_MARGIN_FOOTPRINTS {
            let name = format!("{name} on {version:?}");
            let dir = tempfile::tempdir().unwrap();
            let (board, lib_id) = issue_318_fixture(dir.path(), "Margins", "Margins", source);
            let store = Arc::new(Mutex::new(ItemStore::default()));
            let (is_error, text) = served_with_version(
                &board,
                store.clone(),
                version,
                "place_component",
                json!({
                    "board": board.to_string_lossy(),
                    "footprint": lib_id,
                    "reference": "U1",
                    "x": 10.0,
                    "y": 10.0,
                }),
            )
            .await;
            assert!(!is_error, "{name}: {text}");
            let out: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(
                !out["not_carried"].to_string().contains("solder"),
                "{name}: {out}"
            );
            // On 10.0.6, pad 9's heatsink property, which needs 10.0.7,
            // is listed.
            if version == (10, 0, 8) {
                assert!(out.get("not_carried").is_none(), "{name}: {out}");
            }
            assert_eq!(
                placed_margins(&held_footprint(&store)),
                expected_margins(own, pad_9),
                "{name}"
            );
        }
    }
}

/// #1200: `place_component` gives KiCad's stock solder jumper its own
/// thermal zone connection, which no longer appears in `not_carried`.
#[tokio::test]
async fn place_component_carries_the_footprints_own_zone_connection() {
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Jumper",
        "Jumper",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/solder_jumper_open_kicad10.kicad_mod"
        ),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "JP1",
            "x": 10.0,
            "y": 10.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(out.get("not_carried").is_none(), "{out}");
    assert_eq!(
        held_footprint(&store).overrides.unwrap().zone_connection,
        kiapi::board::types::ZoneConnectionStyle::ZcsThermal as i32
    );
}

/// `place_component_array` and `duplicate_component` build their
/// footprints as `place_component` does, margins included.
#[tokio::test]
async fn array_and_duplicate_carry_solder_margins() {
    for (name, source, own, pad_9) in SOLDER_MARGIN_FOOTPRINTS {
        let dir = tempfile::tempdir().unwrap();
        let (board, lib_id) = issue_318_fixture(dir.path(), "Margins", "Margins", source);
        let store = Arc::new(Mutex::new(ItemStore::default()));
        for (tool, arguments) in [
            (
                "place_component_array",
                json!({
                    "board": board.to_string_lossy(),
                    "footprint": lib_id,
                    "start_x": 10.0,
                    "start_y": 10.0,
                    "count_x": 2,
                    "count_y": 1,
                    "spacing_x": 5.0,
                    "ref_prefix": "U",
                    "ref_start": 1,
                }),
            ),
            (
                "duplicate_component",
                json!({
                    "board": board.to_string_lossy(),
                    "reference": "U1",
                    "new_reference": "U9",
                    "x": 30.0,
                    "y": 10.0,
                }),
            ),
        ] {
            let (is_error, text) =
                served_with_version(&board, store.clone(), (10, 0, 8), tool, arguments).await;
            assert!(!is_error, "{name} {tool}: {text}");
            let out: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(out.get("not_carried").is_none(), "{name} {tool}: {out}");
        }
        let items = store.lock().unwrap().items.clone();
        assert_eq!(items.len(), 3, "{name}");
        for item in &items {
            let footprint = FootprintInstance::decode(item.value.as_slice()).unwrap();
            assert_eq!(
                placed_margins(&footprint),
                expected_margins(own, pad_9),
                "{name}"
            );
        }
    }
}

/// A part for B.Cu is built on F.Cu with the library's margins and then
/// turned over by KiCad's own `FlipItems`. The stand-in flip changes only
/// the side, so what this shows is that the margins are built before the
/// flip and nothing after it replaces them.
#[tokio::test]
async fn place_component_on_b_cu_carries_solder_margins() {
    for (name, source, own, pad_9) in SOLDER_MARGIN_FOOTPRINTS {
        let dir = tempfile::tempdir().unwrap();
        let (board, lib_id) = issue_318_fixture(dir.path(), "Margins", "Margins", source);
        let store = Arc::new(Mutex::new(ItemStore::default()));
        let flips = Arc::new(Mutex::new(0usize));
        let flips_in_mock = flips.clone();
        let version = kicad_version_responder(10, 0, 8);
        // KiCad's flip reduced to the side, which is all this checks.
        let server = spawn_kicad_holding_items(
            &board,
            vec![],
            store.clone(),
            |_| {},
            move |command, held| {
                if let Some(reply) = version(command, held) {
                    return Some(reply);
                }
                if !command.type_url.ends_with("kiapi.board.commands.FlipItems") {
                    return None;
                }
                *flips_in_mock.lock().unwrap() += 1;
                let request =
                    kiapi::board::commands::FlipItems::decode(command.value.as_slice()).unwrap();
                let mut flipped_items = Vec::new();
                for id in request.items {
                    let slot = held
                        .items
                        .iter_mut()
                        .find(|item| {
                            crate::tools::pcb_board::board_mock::item_kiid(item).as_deref()
                                == Some(id.value.as_str())
                        })
                        .unwrap();
                    let mut footprint = FootprintInstance::decode(slot.value.as_slice()).unwrap();
                    footprint.layer = kiapi::board::types::BoardLayer::BlBCu as i32;
                    *slot = pack_any(&footprint, "kiapi.board.types.FootprintInstance");
                    flipped_items.push(kiapi::board::commands::ItemFlipResult {
                        status: Some(kiapi::common::commands::ItemStatus {
                            code: kiapi::common::commands::ItemStatusCode::IscOk as i32,
                            error_message: String::new(),
                        }),
                        item: Some(slot.clone()),
                    });
                }
                Some(pack_any(
                    &kiapi::board::commands::FlipItemsResponse {
                        header: None,
                        status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                        flipped_items,
                    },
                    "kiapi.board.commands.FlipItemsResponse",
                ))
            },
        );
        let handler = crate::test_handler(crate::tools::ServerConfig {
            ipc_address: server.address().to_string(),
            eager_toolsets: true,
            ..Default::default()
        })
        .await
        .unwrap();
        let response = handler
            .handle_message(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "place_component",
                    "arguments": {
                        "board": board.to_string_lossy(),
                        "footprint": lib_id,
                        "reference": "U1",
                        "x": 10.0,
                        "y": 10.0,
                        "rotation": 90.0,
                        "layer": "B.Cu"
                    }
                }
            }))
            .await
            .unwrap();
        let result = response.result.unwrap();
        assert!(
            !result["isError"].as_bool().unwrap_or(false),
            "{name}: {result}"
        );
        assert_eq!(*flips.lock().unwrap(), 1, "{name}");
        let placed = held_footprint(&store);
        assert_eq!(
            placed.layer,
            kiapi::board::types::BoardLayer::BlBCu as i32,
            "{name}"
        );
        assert_eq!(
            placed_margins(&placed),
            expected_margins(own, pad_9),
            "{name}"
        );
    }
}

/// A footprint with no margins of its own or on its pads is sent as
/// before: no overrides, and no pad outer layers.
#[tokio::test]
async fn a_footprint_without_solder_margins_is_placed_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Margins",
        "Margins",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/solder_margins_none_kicad10.kicad_mod"
        ),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U1",
            "x": 10.0,
            "y": 10.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let placed = held_footprint(&store);
    assert_eq!(placed.overrides, None);
    for item in &placed.definition.unwrap().items {
        if any_is(item, "kiapi.board.types.Pad") {
            let pad = Pad::decode(item.value.as_slice()).unwrap();
            let stack = pad.pad_stack.unwrap();
            assert_eq!(stack.front_outer_layers, None, "pad '{}'", pad.number);
            assert_eq!(stack.back_outer_layers, None, "pad '{}'", pad.number);
        }
    }
}

/// Inline because KiCad writes no such clause: a pad's or a footprint's
/// margin that is not one number refuses the footprint, named, before
/// anything is sent to KiCad.
#[tokio::test]
async fn place_component_refuses_a_malformed_solder_margin() {
    for (owner, source, clause) in [
        (
            "pad",
            SOLDER_MARGIN_FOOTPRINTS[0].1,
            "(solder_mask_margin -0.05)",
        ),
        (
            "footprint",
            SOLDER_MARGIN_FOOTPRINTS[2].1,
            "(solder_mask_margin 0.05)",
        ),
    ] {
        assert_eq!(source.matches(clause).count(), 1, "{owner}");
        let source = source.replace(clause, "(solder_mask_margin x)");
        let dir = tempfile::tempdir().unwrap();
        let (board, lib_id) = issue_318_fixture(dir.path(), "Margins", "Margins", &source);
        let store = Arc::new(Mutex::new(ItemStore::default()));
        let (is_error, text) = served_with_version(
            &board,
            store.clone(),
            (10, 0, 8),
            "place_component",
            json!({
                "board": board.to_string_lossy(),
                "footprint": lib_id,
                "reference": "U1",
                "x": 10.0,
                "y": 10.0,
            }),
        )
        .await;
        assert!(is_error, "{owner}: {text}");
        assert!(
            text.contains(&format!(
                "{owner} clause 'solder_mask_margin' has an invalid value 'x'"
            )),
            "{owner}: {text}"
        );
        let held = store.lock().unwrap();
        assert_eq!((held.creates, held.items.len()), (0, 0), "{owner}");
    }
}

/// Sibling routes (#318): `place_component_array` and `duplicate_component`
/// carry pad properties, zone settings and reference points, and report
/// `not_carried` when connected to KiCad < 10.0.7.
#[tokio::test]
async fn array_and_duplicate_carry_pad_properties_and_zone_settings() {
    use crate::tools::pcb_board::board_mock::ItemStore;
    use copperpour_ipc::builders::any_is;
    use copperpour_ipc::proto::kiapi::board::types::{
        FootprintInstance, Pad, PadFabricationProperty, ZoneConnectionStyle,
    };
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "Package_SON",
        "WSON-6-1EP_2x2mm_P0.65mm_EP1x1.6mm_ThermalVias",
        include_str!("../../../../copperpour-core/tests/fixtures/issue_300_wson6_thermalvias_kicad10.kicad_mod"),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component_array",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "start_x": 10.0,
            "start_y": 10.0,
            "count_x": 2,
            "count_y": 1,
            "spacing_x": 5.0,
            "ref_prefix": "U",
            "ref_start": 1,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(out["placed_count"], 2);
    assert!(out.get("not_carried").is_none(), "{out}");

    // Now duplicate U1 as U9.
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "duplicate_component",
        json!({
            "board": board.to_string_lossy(),
            "reference": "U1",
            "new_reference": "U9",
            "x": 30.0,
            "y": 10.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(out.get("not_carried").is_none(), "{out}");

    let items = store.lock().unwrap().items.clone();
    assert_eq!(items.len(), 3);
    for item in &items {
        let fp = FootprintInstance::decode(item.value.as_slice()).unwrap();
        let pads: Vec<Pad> = fp
            .definition
            .unwrap()
            .items
            .iter()
            .filter(|child| any_is(child, "kiapi.board.types.Pad"))
            .map(|child| Pad::decode(child.value.as_slice()).unwrap())
            .collect();
        assert_eq!(
            pads.iter()
                .filter(|p| p.fab_property == PadFabricationProperty::PfpHeatsink as i32)
                .count(),
            4
        );
        assert_eq!(
            pads.iter()
                .filter(|p| p
                    .pad_stack
                    .as_ref()
                    .and_then(|s| s.zone_settings.as_ref())
                    .is_some_and(|z| z.zone_connection == ZoneConnectionStyle::ZcsFull as i32))
                .count(),
            2
        );
    }
}

/// Sibling route (#318): `repair_corrupted_footprints` preserves/restores
/// pad fabrication properties and pad zone settings from the library.
/// A KiCad holding a WSON-6 footprint with issue #244's corruption, and
/// the handler talking to it. `saved` builds, from the footprint's
/// reference, the board KiCad answers `SaveDocumentToString` with.
async fn corrupted_footprint_kicad(
    saved: Option<fn(&str) -> String>,
    fixture: Option<(&str, &[u8])>,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::sync::Arc<std::sync::Mutex<crate::tools::pcb_board::board_mock::ItemStore>>,
    crate::test_support::MockIpcServer,
    crate::mcp::handler::McpHandler,
) {
    use crate::tools::pcb_board::board_mock::{spawn_kicad_holding_items, ItemStore};
    use copperpour_ipc::builders::{any_is, pack_any};
    use copperpour_ipc::proto::kiapi;
    use copperpour_ipc::proto::kiapi::board::types::{FootprintInstance, Pad};
    use std::sync::{Arc, Mutex};

    let (source, capture) = fixture.unwrap_or((
        include_str!("../../../../copperpour-core/tests/fixtures/issue_300_wson6_thermalvias_kicad10.kicad_mod"),
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_300_u2.ipc.bin").as_slice(),
    ));
    // Introduce issue #244's corruption into the native footprint capture.
    let mut corrupted = FootprintInstance::decode(capture).unwrap();
    let id = corrupted.definition.as_ref().unwrap().id.as_ref().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (board, _) = issue_318_fixture(dir.path(), &id.library_nickname, &id.entry_name, source);
    corrupted.id = Some(copperpour_ipc::proto::kiapi::common::types::Kiid {
        value: "fp-u4".to_string(),
    });
    let def = corrupted.definition.as_mut().unwrap();
    let shape_idx = def
        .items
        .iter()
        .position(|item| any_is(item, "kiapi.board.types.BoardGraphicShape"))
        .unwrap();
    def.items.remove(shape_idx);
    let phantom = Pad {
        id: Some(copperpour_ipc::proto::kiapi::common::types::Kiid {
            value: "phantom-1".to_string(),
        }),
        number: String::new(),
        pad_stack: Some(copperpour_ipc::proto::kiapi::board::types::PadStack {
            copper_layers: vec![],
            ..Default::default()
        }),
        ..Default::default()
    };
    def.items.push(pack_any(&phantom, "kiapi.board.types.Pad"));

    let store = Arc::new(Mutex::new(ItemStore {
        items: vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        ..Default::default()
    }));
    let server = spawn_kicad_holding_items(&board, vec![], store.clone(), |_| {}, {
        let version = kicad_version_responder(10, 0, 8);
        let saved = saved.map(|saved| saved(&super::footprint_instance_reference(&corrupted)));
        move |command: &prost_types::Any, store: &mut ItemStore| {
            version(command, store).or_else(|| {
                let saved = saved
                    .as_ref()
                    .filter(|_| command.type_url.ends_with("SaveDocumentToString"))?;
                let request =
                    kiapi::common::commands::SaveDocumentToString::decode(command.value.as_slice())
                        .unwrap();
                Some(pack_any(
                    &kiapi::common::commands::SavedDocumentResponse {
                        document: request.document,
                        contents: saved.clone(),
                    },
                    "kiapi.common.commands.SavedDocumentResponse",
                ))
            })
        }
    });
    let handler = crate::test_handler(crate::tools::ServerConfig {
        ipc_address: server.address().to_string(),
        eager_toolsets: true,
        ..Default::default()
    })
    .await
    .unwrap();
    (dir, board, store, server, handler)
}

#[tokio::test]
async fn c2_pad_metadata_back_side_repair_flips_via_kicad_and_preserves_offset() {
    let fixture =
        include_str!("../../../../copperpour-core/tests/fixtures/issue_85_pad_offset.kicad_mod");
    let q1_bytes =
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_85_pad_Q1.ipc.bin");
    let q10_bytes =
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_85_pad_Q10.ipc.bin");

    let pad_1_drill_offset_y = |fp: &FootprintInstance| -> i64 {
        fp.definition
            .as_ref()
            .unwrap()
            .items
            .iter()
            .filter(|item| any_is(item, "kiapi.board.types.Pad"))
            .map(|item| Pad::decode(item.value.as_slice()).unwrap())
            .find(|pad| pad.number == "1")
            .unwrap()
            .pad_stack
            .unwrap()
            .copper_layers[0]
            .offset
            .unwrap()
            .y_nm
    };

    for (capture, on_back, expected_offset_y) in [
        (q1_bytes.as_slice(), false, 400_000),
        (q10_bytes.as_slice(), true, -400_000),
    ] {
        let oracle = FootprintInstance::decode(capture).unwrap();
        let expected_layer = oracle.layer;
        let (dir, board, corrupted) = corrupt_from_capture(fixture, capture, "fp-q");
        let id = corrupted.id.clone();
        let mut flipped_oracle = oracle.clone();
        flipped_oracle.id = id;
        let mut oracles = std::collections::HashMap::new();
        if on_back {
            oracles.insert(
                super::footprint_instance_reference(&flipped_oracle),
                flipped_oracle,
            );
        }
        // Keep the original corrupted item before dry-run.
        let before = pack_any(&corrupted, "kiapi.board.types.FootprintInstance");
        let (state, _server, handler) = spawn_repair_mock(
            &board,
            vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
            RepairMockConfig {
                version: (10, 0, 8),
                copper_layers: 4,
                flipped_oracles: oracles,
                ..Default::default()
            },
        )
        .await;

        let (dry_err, dry_out) = call_repair(
            &handler,
            1,
            json!({ "board": board.to_string_lossy(), "dry_run": true }),
        )
        .await;
        assert!(!dry_err, "{dry_out}");
        assert_eq!(dry_out["status"], "ready", "{dry_out}");
        assert_eq!(state.lock().unwrap().items, vec![before]);
        assert!(state.lock().unwrap().flip_calls.is_empty());
        assert!(state.lock().unwrap().update_batches.is_empty());

        let rev = dry_out["plan_revision"].as_str().unwrap();
        let (app_err, app_out) = call_repair(
            &handler,
            2,
            json!({
                "board": board.to_string_lossy(),
                "dry_run": false,
                "expected_plan_revision": rev
            }),
        )
        .await;
        assert!(!app_err, "{app_out}");
        assert_eq!(app_out["status"], "applied", "{app_out}");

        {
            let mock = state.lock().unwrap();
            assert_eq!(mock.begin_commits, 1);
            assert_eq!(
                mock.end_commits,
                vec![kiapi::common::commands::CommitAction::CmaCommit as i32]
            );
            if on_back {
                assert_eq!(mock.created_batches.len(), 1);
                let staged = &mock.created_batches[0][0];
                assert!(staged.id.is_none());
                assert_eq!(staged.layer, kiapi::board::types::BoardLayer::BlFCu as i32);
                // Q10 is captured at 37° per issue_85_pad_metadata.README.md.
                assert_eq!(staged.orientation.unwrap_or_default().value_degrees, -37.0);
                assert_eq!(pad_1_drill_offset_y(staged), 400_000);
                assert_eq!(mock.flip_calls.len(), 1);
                assert_eq!(
                    mock.flip_calls[0].direction(),
                    kiapi::board::commands::BoardFlipDirection::BfdTopBottom
                );
                assert_eq!(
                    mock.flip_calls[0]
                        .items
                        .iter()
                        .map(|id| id.value.as_str())
                        .collect::<Vec<_>>(),
                    vec!["staged-back-1"]
                );
                assert_eq!(mock.deleted_kiids, vec![vec!["staged-back-1".to_string()]]);
                assert_eq!(mock.update_batches.len(), 1);
            } else {
                assert!(mock.created_batches.is_empty());
                assert!(mock.flip_calls.is_empty());
                assert!(mock.deleted_kiids.is_empty());
                assert_eq!(mock.update_batches.len(), 1);
            }
            let held = FootprintInstance::decode(mock.items[0].value.as_slice()).unwrap();
            assert_eq!(held.layer, expected_layer);
            assert_eq!(pad_1_drill_offset_y(&held), expected_offset_y);
        }
        drop(dir);
    }
}

#[tokio::test]
async fn repair_corrupted_footprints_carries_pad_properties_and_zone_settings() {
    use copperpour_ipc::builders::any_is;
    use copperpour_ipc::proto::kiapi::board::types::{
        Pad, PadFabricationProperty, ZoneConnectionStyle,
    };

    let (_dir, board, store, _server, handler) = corrupted_footprint_kicad(None, None).await;
    let dry = handler
        .handle_message(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "repair_corrupted_footprints",
                "arguments": { "board": board.to_string_lossy(), "dry_run": true }
            }
        }))
        .await
        .unwrap();
    let dry_out: serde_json::Value = serde_json::from_str(
        dry.result.as_ref().unwrap()["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(dry_out["status"], "ready", "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let applied = handler
        .handle_message(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "repair_corrupted_footprints",
                "arguments": {
                    "board": board.to_string_lossy(),
                    "dry_run": false,
                    "expected_plan_revision": rev
                }
            }
        }))
        .await
        .unwrap();
    let applied_out: serde_json::Value = serde_json::from_str(
        applied.result.as_ref().unwrap()["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(applied_out["status"], "applied", "{applied_out}");

    let repaired = held_footprint(&store);
    let pads: Vec<Pad> = repaired
        .definition
        .unwrap()
        .items
        .iter()
        .filter(|child| any_is(child, "kiapi.board.types.Pad"))
        .map(|child| Pad::decode(child.value.as_slice()).unwrap())
        .collect();
    assert_eq!(
        pads.iter()
            .filter(|p| p.fab_property == PadFabricationProperty::PfpHeatsink as i32)
            .count(),
        4
    );
    assert_eq!(
        pads.iter()
            .filter(|p| p
                .pad_stack
                .as_ref()
                .and_then(|s| s.zone_settings.as_ref())
                .is_some_and(|z| z.zone_connection == ZoneConnectionStyle::ZcsFull as i32))
            .count(),
        2
    );
}

/// `repair_corrupted_footprints` gives the pads it rebuilds their
/// library's solder margins: the stock PQFN-8's paste margin on pads 1 to
/// 4, on both outer layers (`issue_300_ipc.README.md`), on KiCad 10.0.6
/// and 10.0.8. The board's pads are stripped of theirs first, so the
/// margins can only come from the library. Inline because KiCad writes no
/// such clause: a malformed margin in the library ends the call before
/// anything is sent, as a malformed `zone_connect` does.
#[tokio::test]
async fn repair_corrupted_footprints_carries_pad_solder_margins() {
    use crate::tools::pcb_board::board_mock::{spawn_kicad_holding_items, ItemStore};
    use copperpour_ipc::builders::{any_is, pack_any};
    use copperpour_ipc::proto::kiapi::board::types::{FootprintInstance, Pad, PadStack};
    use copperpour_ipc::proto::kiapi::common::types::Kiid;
    use std::sync::{Arc, Mutex};

    const PQFN8: &str = include_str!(
        "../../../../copperpour-core/tests/fixtures/issue_300_pqfn8_kicad10.kicad_mod"
    );

    /// The repair's dry run and, when it is ready, its apply, against
    /// `library`, on KiCad `version` holding its own U6 with the #244
    /// signature, as the test above builds U4, and its pads' margins
    /// removed.
    async fn repair(
        library: &str,
        version: (u32, u32, u32),
    ) -> (Arc<Mutex<ItemStore>>, Vec<(bool, String)>) {
        let dir = tempfile::tempdir().unwrap();
        let (board, _) = issue_318_fixture(
            dir.path(),
            "Package_DFN_QFN",
            "PQFN-8-EP_6x5mm_P1.27mm_Generic",
            library,
        );
        let mut corrupted = FootprintInstance::decode(
            include_bytes!("../../../../copperpour-core/tests/fixtures/issue_300_u6.ipc.bin")
                .as_slice(),
        )
        .unwrap();
        let definition = corrupted.definition.as_mut().unwrap();
        for item in &mut definition.items {
            if any_is(item, "kiapi.board.types.Pad") {
                let mut pad = Pad::decode(item.value.as_slice()).unwrap();
                let stack = pad.pad_stack.as_mut().unwrap();
                stack.front_outer_layers = None;
                stack.back_outer_layers = None;
                *item = pack_any(&pad, "kiapi.board.types.Pad");
            }
        }
        let shape = definition
            .items
            .iter()
            .position(|item| any_is(item, "kiapi.board.types.BoardGraphicShape"))
            .unwrap();
        definition.items.remove(shape);
        let phantom = Pad {
            id: Some(Kiid {
                value: "phantom-1".to_string(),
            }),
            pad_stack: Some(PadStack::default()),
            ..Default::default()
        };
        definition
            .items
            .push(pack_any(&phantom, "kiapi.board.types.Pad"));

        let store = Arc::new(Mutex::new(ItemStore {
            items: vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
            ..Default::default()
        }));
        let server = spawn_kicad_holding_items(
            &board,
            vec![],
            store.clone(),
            |_| {},
            kicad_version_responder(version.0, version.1, version.2),
        );
        let handler = crate::test_handler(crate::tools::ServerConfig {
            ipc_address: server.address().to_string(),
            eager_toolsets: true,
            ..Default::default()
        })
        .await
        .unwrap();
        let mut replies = Vec::new();
        let mut revision = None;
        for id in [1, 2] {
            let mut arguments = json!({ "board": board.to_string_lossy(), "dry_run": id == 1 });
            if let Some(revision) = &revision {
                arguments["expected_plan_revision"] = json!(revision);
            }
            let response = handler
                .handle_message(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": "repair_corrupted_footprints", "arguments": arguments }
                }))
                .await
                .unwrap();
            let result = response.result.unwrap();
            let is_error = result["isError"].as_bool().unwrap_or(false);
            let text = result["content"][0]["text"].as_str().unwrap().to_string();
            replies.push((is_error, text.clone()));
            if is_error {
                break;
            }
            let out: serde_json::Value = serde_json::from_str(&text).unwrap();
            revision = out["plan_revision"].as_str().map(str::to_string);
        }
        (store, replies)
    }

    for version in [(10, 0, 6), (10, 0, 8)] {
        let (store, replies) = repair(PQFN8, version).await;
        assert_eq!(replies.len(), 2, "{version:?}: {replies:?}");
        for ((is_error, text), status) in replies.iter().zip(["ready", "applied"]) {
            assert!(!is_error, "{version:?}: {text}");
            let out: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(out["status"], status, "{version:?}: {out}");
            assert!(
                !out["not_carried"].to_string().contains("solder"),
                "{version:?}: {out}"
            );
            // The repair restores the exposed-pad outline, which repeats its
            // first point, so only the apply that sent it notes it (#949).
            let notes = if status == "applied" {
                json!([crate::tools::pcb_footprint_update::reopen_for_drc_note(
                    "U6"
                )])
            } else {
                json!([])
            };
            assert_eq!(out["diagnostics"], notes, "{version:?}: {out}");
        }
        assert_eq!(
            placed_margins(&held_footprint(&store)),
            (
                NO_MARGINS,
                ["1", "2", "3", "4"]
                    .map(|number| (number.to_string(), (None, Some(-50_000), None)))
                    .to_vec()
            ),
            "{version:?}"
        );
    }

    let clause = "(solder_paste_margin -0.05)";
    assert_eq!(PQFN8.matches(clause).count(), 4);
    let malformed = PQFN8.replacen(clause, "(solder_paste_margin x)", 1);
    let (store, replies) = repair(&malformed, (10, 0, 8)).await;
    assert_eq!(replies.len(), 1, "{replies:?}");
    let (is_error, text) = &replies[0];
    assert!(is_error, "{text}");
    assert!(
        text.contains("pad clause 'solder_paste_margin' has an invalid value 'x'"),
        "{text}"
    );
    assert_eq!(store.lock().unwrap().updates, 0);
}

/// #701: a footprint to repair that owns a group is a conflict, at the dry
/// run, and nothing is sent: the repair sends the whole footprint back,
/// which KiCad 10.0.8 rebuilds without its groups.
#[tokio::test]
async fn repair_corrupted_footprints_refuses_a_footprint_that_owns_a_group() {
    fn grouped(reference: &str) -> String {
        format!(
            "(kicad_pcb\n\t(version 20260206)\n\t(generator \"pcbnew\")\n\t(footprint \
             \"Package_SON:WSON-6\"\n\t\t(layer \"F.Cu\")\n\t\t(uuid \"fp-u4\")\n\t\t\
             (property \"Reference\" \"{reference}\")\n\t\t(group \"\" (uuid \"g-701\") \
             (members))\n\t)\n)\n"
        )
    }
    let (_dir, board, store, _server, handler) =
        corrupted_footprint_kicad(Some(grouped), None).await;
    let dry = handler
        .handle_message(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "repair_corrupted_footprints",
                "arguments": { "board": board.to_string_lossy(), "dry_run": true }
            }
        }))
        .await
        .unwrap();
    let dry_out: serde_json::Value = serde_json::from_str(
        dry.result.as_ref().unwrap()["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(dry_out["status"], "conflict", "{dry_out}");
    let diagnostic = &dry_out["diagnostics"][0];
    assert_eq!(diagnostic["code"], "footprint_children_not_carried");
    let reference = diagnostic["reference"].as_str().unwrap();
    assert_eq!(
        diagnostic["message"],
        format!(
            "{reference} owns 1 group, which KiCad drops when its API updates a footprint; \
             update {reference} in KiCad's PCB editor instead"
        )
    );
    let store = store.lock().unwrap();
    assert_eq!((store.updates, store.creates, store.deletes), (0, 0, 0));
}

// ─── #85: net-tie pad groups ────────────────────────────────────────────

/// KiCad 10.0.8's stock net ties (`net_tie_kicad10.README.md`): each one's
/// library name, text and one group.
const NET_TIE_FOOTPRINTS: [(&str, &str, &[&str]); 3] = [
    (
        "NetTie-2_SMD_Pad0.5mm",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/net_tie_2_smd_pad0.5mm_kicad10.kicad_mod"
        ),
        &["1", "2"],
    ),
    (
        "NetTie-3_THT_Pad0.3mm",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/net_tie_3_tht_pad0.3mm_kicad10.kicad_mod"
        ),
        &["1", "2", "3"],
    ),
    (
        "NetTie-4_SMD_Pad0.5mm",
        include_str!(
            "../../../../copperpour-core/tests/fixtures/net_tie_4_smd_pad0.5mm_kicad10.kicad_mod"
        ),
        &["1", "2", "3", "4"],
    ),
];

/// Each net-tie group `footprint` holds, as pad numbers.
fn tie_groups(footprint: &FootprintInstance) -> Vec<Vec<String>> {
    footprint
        .definition
        .as_ref()
        .unwrap()
        .net_ties
        .iter()
        .map(|group| group.pad_number.clone())
        .collect()
}

/// `place_component` gives each stock net tie its library group on KiCad
/// 10.0.1 and later, and lists nothing as not carried.
#[tokio::test]
async fn place_component_carries_net_tie_pad_groups() {
    for version in [(10, 0, 1), (10, 0, 8)] {
        for (entry, source, group) in NET_TIE_FOOTPRINTS {
            let dir = tempfile::tempdir().unwrap();
            let (board, lib_id) = issue_318_fixture(dir.path(), "NetTie", entry, source);
            let store = Arc::new(Mutex::new(ItemStore::default()));
            let (is_error, text) = served_with_version(
                &board,
                store.clone(),
                version,
                "place_component",
                json!({
                    "board": board.to_string_lossy(),
                    "footprint": lib_id,
                    "reference": "NT1",
                    "x": 10.0,
                    "y": 10.0,
                }),
            )
            .await;
            assert!(!is_error, "{entry} on {version:?}: {text}");
            let out: Value = serde_json::from_str(&text).unwrap();
            assert!(
                out.get("not_carried").is_none(),
                "{entry} on {version:?}: {out}"
            );
            assert_eq!(
                tie_groups(&held_footprint(&store)),
                [group.to_vec()],
                "{entry} on {version:?}"
            );
        }
    }
}

/// Oracle test (#85, #1047): placing the stock Antenova antenna on KiCad
/// 10.0.8 sends the net-tie group and the keepout rule area KiCad reported
/// for it in `issue_300_u8.ipc.bin`, and lists neither as left out.
#[tokio::test]
async fn place_component_carries_the_net_tie_kicad_reports() {
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "RF_Antenna",
        "Antenova_SR4G013_GPS",
        include_str!("../../../../copperpour-core/tests/fixtures/issue_300_antenova_sr4g013_kicad10.kicad_mod"),
    );
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "U8",
            "x": 170.0,
            "y": 115.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: Value = serde_json::from_str(&text).unwrap();
    assert!(out.get("not_carried").is_none(), "{out}");
    let oracle = FootprintInstance::decode(
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_300_u8.ipc.bin")
            .as_slice(),
    )
    .unwrap();
    let held = held_footprint(&store).definition.unwrap();
    let oracle = oracle.definition.unwrap();
    assert_eq!(held.net_ties, oracle.net_ties);
    // Without what KiCad assigns itself: ids, the parent and the empty fill
    // it reports for a rule area.
    let zones = |definition: &kiapi::board::types::Footprint| {
        definition
            .items
            .iter()
            .filter(|item| any_is(item, "kiapi.board.types.Zone"))
            .map(|item| {
                let mut zone = kiapi::board::types::Zone::decode(item.value.as_slice()).unwrap();
                zone.id = None;
                zone.parent = None;
                zone.filled_polygons.clear();
                zone.layers.sort_unstable();
                zone
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(zones(&held).len(), 1);
    assert_eq!(zones(&held), zones(&oracle));
}

/// On KiCad 10.0.0, which would keep each group as one pad,
/// `place_component` places a net tie without its group and names the
/// group in `not_carried`, as it does pad properties before 10.0.7.
#[tokio::test]
async fn place_component_on_kicad_10_0_0_reports_net_ties_not_carried() {
    let (entry, source, _) = NET_TIE_FOOTPRINTS[1];
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(dir.path(), "NetTie", entry, source);
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 0),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "NT1",
            "x": 10.0,
            "y": 10.0,
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    let out: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        out["not_carried"],
        json!([
            "net-tie pad groups (\"1, 2, 3\") require KiCad 10.0.1 or newer (connected KiCad \
             is 10.0.0)"
        ]),
        "{out}"
    );
    assert!(tie_groups(&held_footprint(&store)).is_empty());
}

/// `place_component_array` and `duplicate_component` build their
/// footprints as `place_component` does, net ties included.
#[tokio::test]
async fn array_and_duplicate_carry_net_tie_pad_groups() {
    let (entry, source, group) = NET_TIE_FOOTPRINTS[1];
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(dir.path(), "NetTie", entry, source);
    let store = Arc::new(Mutex::new(ItemStore::default()));
    for (tool, arguments) in [
        (
            "place_component_array",
            json!({
                "board": board.to_string_lossy(),
                "footprint": lib_id,
                "start_x": 10.0,
                "start_y": 10.0,
                "count_x": 2,
                "count_y": 1,
                "spacing_x": 5.0,
                "ref_prefix": "NT",
                "ref_start": 1,
            }),
        ),
        (
            "duplicate_component",
            json!({
                "board": board.to_string_lossy(),
                "reference": "NT1",
                "new_reference": "NT9",
                "x": 30.0,
                "y": 10.0,
            }),
        ),
    ] {
        let (is_error, text) =
            served_with_version(&board, store.clone(), (10, 0, 8), tool, arguments).await;
        assert!(!is_error, "{tool}: {text}");
        let out: Value = serde_json::from_str(&text).unwrap();
        assert!(out.get("not_carried").is_none(), "{tool}: {out}");
    }
    let items = store.lock().unwrap().items.clone();
    assert_eq!(items.len(), 3);
    for item in &items {
        let footprint = FootprintInstance::decode(item.value.as_slice()).unwrap();
        assert_eq!(tie_groups(&footprint), [group.to_vec()]);
    }
}

/// A net-tie group placement could not send as the library writes it
/// refuses the part before anything reaches KiCad, naming why.
#[tokio::test]
async fn place_component_refuses_a_malformed_net_tie_group() {
    let (entry, source, _) = NET_TIE_FOOTPRINTS[1];
    let malformed = source.replace(
        "(net_tie_pad_groups \"1, 2, 3\")",
        "(net_tie_pad_groups \"1, 4\")",
    );
    assert_ne!(malformed, source, "the edit must land");
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(dir.path(), "NetTie", entry, &malformed);
    let store = Arc::new(Mutex::new(ItemStore::default()));
    let (is_error, text) = served_with_version(
        &board,
        store.clone(),
        (10, 0, 8),
        "place_component",
        json!({
            "board": board.to_string_lossy(),
            "footprint": lib_id,
            "reference": "NT1",
            "x": 10.0,
            "y": 10.0,
        }),
    )
    .await;
    assert!(is_error, "{text}");
    assert!(
        text.contains("names pad '4', which the footprint does not have"),
        "{text}"
    );
    assert!(store.lock().unwrap().items.is_empty());
}

// ─── #1657: back-side repair_corrupted_footprints via native FlipItems ────

#[derive(Default)]
struct RepairMockConfig {
    version: (u32, u32, u32),
    copper_layers: u32,
    fail_enabled_layers: bool,
    begin_commit_unhandled: bool,
    flip_unhandled: bool,
    flip_returns_front_layer: bool,
    fail_drop_commit: bool,
    untyped_drop_commit: bool,
    leave_staged_temp_on_delete: bool,
    leave_on_front_after_final_update: bool,
    /// Optional authentic KiCad flipped footprint returned by `FlipItems`, keyed by KIID or reference.
    flipped_oracles: std::collections::HashMap<String, FootprintInstance>,
}

struct RepairMockState {
    items: Vec<prost_types::Any>,
    snapshot_before_commit: Option<Vec<prost_types::Any>>,
    begin_commits: usize,
    end_commits: Vec<i32>,
    created_batches: Vec<Vec<FootprintInstance>>,
    deleted_kiids: Vec<Vec<String>>,
    update_batches: Vec<Vec<FootprintInstance>>,
    flip_calls: Vec<kiapi::board::commands::FlipItems>,
    enabled_layers_calls: usize,
    next_temp_id: usize,
}

fn corrupt_from_capture(
    source: &str,
    capture: &[u8],
    kiid: &str,
) -> (tempfile::TempDir, std::path::PathBuf, FootprintInstance) {
    let mut fp = FootprintInstance::decode(capture).unwrap();
    let id = fp.definition.as_ref().unwrap().id.as_ref().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (board, _) = issue_318_fixture(dir.path(), &id.library_nickname, &id.entry_name, source);
    fp.id = Some(kiapi::common::types::Kiid {
        value: kiid.to_string(),
    });
    corrupt_footprint_in_place(&mut fp);
    (dir, board, fp)
}

fn corrupt_footprint_in_place(fp: &mut FootprintInstance) {
    let def = fp.definition.as_mut().unwrap();
    let shape_idx = def
        .items
        .iter()
        .position(|item| any_is(item, "kiapi.board.types.BoardGraphicShape"))
        .unwrap();
    def.items.remove(shape_idx);
    let phantom = Pad {
        id: Some(kiapi::common::types::Kiid {
            value: "phantom-1".to_string(),
        }),
        number: String::new(),
        pad_stack: Some(kiapi::board::types::PadStack {
            copper_layers: vec![],
            ..Default::default()
        }),
        ..Default::default()
    };
    def.items.push(pack_any(&phantom, "kiapi.board.types.Pad"));
}

async fn spawn_repair_mock(
    board: &Path,
    initial_items: Vec<prost_types::Any>,
    config: RepairMockConfig,
) -> (
    Arc<Mutex<RepairMockState>>,
    crate::test_support::MockIpcServer,
    crate::mcp::handler::McpHandler,
) {
    use crate::tools::pcb_board::board_mock::item_kiid;
    use kiapi::common::{
        commands, types::KiCadObjectType as Kot, ApiResponse, ApiResponseStatus, ApiStatusCode,
    };

    let board_path = board.display().to_string();
    let state = Arc::new(Mutex::new(RepairMockState {
        items: initial_items,
        snapshot_before_commit: None,
        begin_commits: 0,
        end_commits: Vec::new(),
        created_batches: Vec::new(),
        deleted_kiids: Vec::new(),
        update_batches: Vec::new(),
        flip_calls: Vec::new(),
        enabled_layers_calls: 0,
        next_temp_id: 0,
    }));
    let state_in_mock = state.clone();
    let ok_response = |body: Option<prost_types::Any>| ApiResponse {
        status: Some(ApiResponseStatus {
            status: ApiStatusCode::AsOk as i32,
            error_message: String::new(),
        }),
        header: None,
        message: body,
    };
    let err_response = |code: ApiStatusCode, message: &str| ApiResponse {
        status: Some(ApiResponseStatus {
            status: code as i32,
            error_message: message.to_string(),
        }),
        header: None,
        message: None,
    };
    let ok_item_status = || {
        Some(commands::ItemStatus {
            code: commands::ItemStatusCode::IscOk as i32,
            error_message: String::new(),
        })
    };

    let server = crate::test_support::MockIpcServer::spawn("repair-backside", move |request| {
        let cmd = request.message.expect("request must pack a command");
        let url = cmd.type_url.as_str();
        let mut st = state_in_mock.lock().unwrap();

        if url.ends_with("GetOpenDocuments") {
            return ok_response(Some(pack_any(
                &commands::GetOpenDocumentsResponse {
                    documents: vec![crate::tools::pcb_board::board_mock::board_document(
                        &board_path,
                    )],
                },
                "kiapi.common.commands.GetOpenDocumentsResponse",
            )));
        }
        if url.ends_with("GetVersion") {
            let (major, minor, patch) = config.version;
            return ok_response(Some(pack_any(
                &commands::GetVersionResponse {
                    version: Some(kiapi::common::types::KiCadVersion {
                        major,
                        minor,
                        patch,
                        full_version: format!("{major}.{minor}.{patch}"),
                    }),
                },
                "kiapi.common.commands.GetVersionResponse",
            )));
        }
        if url.ends_with("GetBoardEnabledLayers") {
            st.enabled_layers_calls += 1;
            if config.fail_enabled_layers {
                return err_response(ApiStatusCode::AsUnknown, "failed to read enabled layers");
            }
            let layers = match config.copper_layers {
                4 => vec![
                    kiapi::board::types::BoardLayer::BlFCu as i32,
                    kiapi::board::types::BoardLayer::BlIn1Cu as i32,
                    kiapi::board::types::BoardLayer::BlIn2Cu as i32,
                    kiapi::board::types::BoardLayer::BlBCu as i32,
                ],
                _ => vec![
                    kiapi::board::types::BoardLayer::BlFCu as i32,
                    kiapi::board::types::BoardLayer::BlBCu as i32,
                ],
            };
            return ok_response(Some(pack_any(
                &kiapi::board::commands::BoardEnabledLayersResponse {
                    copper_layer_count: config.copper_layers.max(2),
                    layers,
                },
                "kiapi.board.commands.BoardEnabledLayersResponse",
            )));
        }
        if url.ends_with("SaveDocumentToString") {
            let req = commands::SaveDocumentToString::decode(cmd.value.as_slice()).unwrap();
            return ok_response(Some(pack_any(
                &commands::SavedDocumentResponse {
                    document: req.document,
                    contents: "(kicad_pcb (version 20260206) (generator \"pcbnew\"))\n".to_string(),
                },
                "kiapi.common.commands.SavedDocumentResponse",
            )));
        }
        if url.ends_with("BeginCommit") {
            if config.begin_commit_unhandled {
                return err_response(
                    ApiStatusCode::AsUnhandled,
                    "BeginCommit is not handled by this endpoint",
                );
            }
            st.begin_commits += 1;
            st.snapshot_before_commit = Some(st.items.clone());
            return ok_response(Some(pack_any(
                &commands::BeginCommitResponse {
                    id: Some(kiapi::common::types::Kiid {
                        value: "repair-commit".to_string(),
                    }),
                },
                "kiapi.common.commands.BeginCommitResponse",
            )));
        }
        if url.ends_with("EndCommit") {
            let req = commands::EndCommit::decode(cmd.value.as_slice()).unwrap();
            st.end_commits.push(req.action);
            if req.action == commands::CommitAction::CmaDrop as i32 {
                if config.fail_drop_commit {
                    return err_response(ApiStatusCode::AsUnknown, "drop commit failed");
                }
                if config.untyped_drop_commit {
                    return ok_response(Some(prost_types::Any::default()));
                }
                if let Some(snapshot) = st.snapshot_before_commit.take() {
                    st.items = snapshot;
                }
            } else {
                st.snapshot_before_commit = None;
            }
            return ok_response(Some(pack_any(
                &commands::EndCommitResponse {},
                "kiapi.common.commands.EndCommitResponse",
            )));
        }
        if url.ends_with("GetItems") {
            let req = commands::GetItems::decode(cmd.value.as_slice()).unwrap();
            let wants = |kind: Kot| req.types.contains(&(kind as i32));
            let items = st
                .items
                .iter()
                .filter(|item| {
                    (wants(Kot::KotPcbFootprint)
                        && any_is(item, "kiapi.board.types.FootprintInstance"))
                        || (wants(Kot::KotPcbGroup) && any_is(item, "kiapi.board.types.Group"))
                })
                .cloned()
                .collect();
            return ok_response(Some(pack_any(
                &commands::GetItemsResponse {
                    header: None,
                    status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                    items,
                },
                "kiapi.common.commands.GetItemsResponse",
            )));
        }
        if url.ends_with("CreateItems") {
            let req = commands::CreateItems::decode(cmd.value.as_slice()).unwrap();
            let decoded_batch: Vec<FootprintInstance> = req
                .items
                .iter()
                .map(|any| FootprintInstance::decode(any.value.as_slice()).unwrap())
                .collect();
            st.created_batches.push(decoded_batch);
            let mut created_items = Vec::new();
            for mut item in req.items {
                if item_kiid(&item).is_none() {
                    st.next_temp_id += 1;
                    let mut fp = FootprintInstance::decode(item.value.as_slice()).unwrap();
                    fp.id = Some(kiapi::common::types::Kiid {
                        value: format!("staged-back-{}", st.next_temp_id),
                    });
                    item = pack_any(&fp, "kiapi.board.types.FootprintInstance");
                }
                st.items.push(item.clone());
                created_items.push(commands::ItemCreationResult {
                    status: ok_item_status(),
                    item: Some(item),
                });
            }
            return ok_response(Some(pack_any(
                &commands::CreateItemsResponse {
                    header: None,
                    status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                    created_items,
                },
                "kiapi.common.commands.CreateItemsResponse",
            )));
        }
        if url.ends_with("DeleteItems") {
            let req = commands::DeleteItems::decode(cmd.value.as_slice()).unwrap();
            let ids: Vec<String> = req.item_ids.into_iter().map(|id| id.value).collect();
            st.deleted_kiids.push(ids.clone());
            let deleted_items = if config.leave_staged_temp_on_delete {
                // Simulate KiCad 10.0.6 omitting per-item results without deleting.
                Vec::new()
            } else {
                st.items
                    .retain(|item| !item_kiid(item).is_some_and(|id| ids.contains(&id)));
                ids.into_iter()
                    .map(|value| commands::ItemDeletionResult {
                        id: Some(kiapi::common::types::Kiid { value }),
                        status: commands::ItemDeletionStatus::IdsOk as i32,
                    })
                    .collect()
            };
            return ok_response(Some(pack_any(
                &commands::DeleteItemsResponse {
                    header: None,
                    status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                    deleted_items,
                },
                "kiapi.common.commands.DeleteItemsResponse",
            )));
        }
        if url.ends_with("UpdateItems") {
            let req = commands::UpdateItems::decode(cmd.value.as_slice()).unwrap();
            let decoded_batch: Vec<FootprintInstance> = req
                .items
                .iter()
                .map(|any| FootprintInstance::decode(any.value.as_slice()).unwrap())
                .collect();
            st.update_batches.push(decoded_batch);
            let mut updated_items = Vec::new();
            for mut item in req.items {
                if config.leave_on_front_after_final_update {
                    let mut fp = FootprintInstance::decode(item.value.as_slice()).unwrap();
                    fp.layer = kiapi::board::types::BoardLayer::BlFCu as i32;
                    item = pack_any(&fp, "kiapi.board.types.FootprintInstance");
                }
                let id = item_kiid(&item);
                if let Some(slot) = st
                    .items
                    .iter_mut()
                    .find(|existing| item_kiid(existing) == id)
                {
                    *slot = item.clone();
                }
                updated_items.push(commands::ItemUpdateResult {
                    status: ok_item_status(),
                    item: Some(item),
                });
            }
            return ok_response(Some(pack_any(
                &commands::UpdateItemsResponse {
                    header: None,
                    status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                    updated_items,
                },
                "kiapi.common.commands.UpdateItemsResponse",
            )));
        }
        if url.ends_with("kiapi.board.commands.FlipItems") {
            let req = kiapi::board::commands::FlipItems::decode(cmd.value.as_slice()).unwrap();
            st.flip_calls.push(req.clone());
            if config.flip_unhandled {
                return err_response(
                    ApiStatusCode::AsUnhandled,
                    "FlipItems is not handled by this endpoint",
                );
            }
            let mut flipped_items = Vec::new();
            for kiid in req.items {
                let held_item = st
                    .items
                    .iter()
                    .find(|item| item_kiid(item).as_deref() == Some(kiid.value.as_str()))
                    .unwrap();
                let held_fp = FootprintInstance::decode(held_item.value.as_slice()).unwrap();
                let held_ref = super::footprint_instance_reference(&held_fp);
                let flipped = if config.flip_returns_front_layer {
                    let mut fp = held_fp;
                    fp.layer = kiapi::board::types::BoardLayer::BlFCu as i32;
                    pack_any(&fp, "kiapi.board.types.FootprintInstance")
                } else if let Some(oracle) = config
                    .flipped_oracles
                    .get(&kiid.value)
                    .or_else(|| config.flipped_oracles.get(&held_ref))
                {
                    let mut fp = oracle.clone();
                    fp.id = Some(kiid.clone());
                    pack_any(&fp, "kiapi.board.types.FootprintInstance")
                } else {
                    let mut fp = held_fp;
                    fp.layer = kiapi::board::types::BoardLayer::BlBCu as i32;
                    pack_any(&fp, "kiapi.board.types.FootprintInstance")
                };
                if let Some(slot) = st
                    .items
                    .iter_mut()
                    .find(|item| item_kiid(item).as_deref() == Some(kiid.value.as_str()))
                {
                    *slot = flipped.clone();
                }
                flipped_items.push(kiapi::board::commands::ItemFlipResult {
                    status: ok_item_status(),
                    item: Some(flipped),
                });
            }
            return ok_response(Some(pack_any(
                &kiapi::board::commands::FlipItemsResponse {
                    header: None,
                    status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
                    flipped_items,
                },
                "kiapi.board.commands.FlipItemsResponse",
            )));
        }
        err_response(
            ApiStatusCode::AsUnhandled,
            &format!("unexpected command: {url}"),
        )
    });

    let handler = crate::test_handler(crate::tools::ServerConfig {
        ipc_address: server.address().to_string(),
        eager_toolsets: true,
        ..Default::default()
    })
    .await
    .unwrap();
    (state, server, handler)
}

async fn call_repair(
    handler: &crate::mcp::handler::McpHandler,
    id: u64,
    arguments: Value,
) -> (bool, Value) {
    let result = handler
        .handle_message(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": "repair_corrupted_footprints", "arguments": arguments }
        }))
        .await
        .unwrap()
        .result
        .unwrap();
    let is_error = result["isError"].as_bool().unwrap_or(false);
    let text = result["content"][0]["text"].as_str().unwrap_or("{}");
    let body = serde_json::from_str(text).unwrap_or_else(|_| json!({ "text": text }));
    (is_error, body)
}

fn write_library(dir: &Path, nickname: &str, entry: &str, source: &str) {
    let pretty = dir.join(format!("{nickname}.pretty"));
    std::fs::create_dir_all(&pretty).unwrap();
    std::fs::write(pretty.join(format!("{entry}.kicad_mod")), source).unwrap();
}

fn corrupted_c0603_back_90() -> (FootprintInstance, FootprintInstance) {
    let oracle_bytes =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let mut oracle = FootprintInstance::decode(oracle_bytes.as_slice()).unwrap();
    oracle.id = Some(kiapi::common::types::Kiid {
        value: "back-c0603".to_string(),
    });
    let mut corrupted = oracle.clone();
    corrupted.locked = kiapi::common::types::LockedState::LsLocked as i32;
    let def = corrupted.definition.as_mut().unwrap();
    for item in &mut def.items {
        if !any_is(item, "kiapi.board.types.Pad") {
            continue;
        }
        let mut pad = Pad::decode(item.value.as_slice()).unwrap();
        if pad.number == "1" {
            pad.net = Some(copperpour_ipc::builders::net("SIG", 1));
        } else if pad.number == "2" {
            pad.locked = kiapi::common::types::LockedState::LsLocked as i32;
        }
        *item = pack_any(&pad, "kiapi.board.types.Pad");
    }
    corrupt_footprint_in_place(&mut corrupted);
    (corrupted, oracle)
}

fn pad_layers(pad: &Pad) -> Vec<i32> {
    let mut layers: Vec<i32> = pad
        .pad_stack
        .as_ref()
        .map(|stack| stack.layers.clone())
        .unwrap_or_default();
    layers.sort_unstable();
    layers
}

#[tokio::test]
async fn back_side_repair_stages_front_flips_and_merges_in_one_commit() {
    use kiapi::board::types::{BoardGraphicShape, BoardLayer};

    let c0603_src = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let q1_src =
        include_str!("../../../../copperpour-core/tests/fixtures/issue_85_pad_offset.kicad_mod");
    let q1_capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/issue_85_pad_Q1.ipc.bin");

    let (corrupted_back, oracle_back) = corrupted_c0603_back_90();
    let original_non_shapes: Vec<prost_types::Any> = corrupted_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| {
            !any_is(child, "kiapi.board.types.Pad")
                && !any_is(child, "kiapi.board.types.BoardGraphicShape")
        })
        .cloned()
        .collect();
    assert!(!original_non_shapes.is_empty());
    let orig_pad_1 = corrupted_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| any_is(child, "kiapi.board.types.Pad"))
        .map(|child| Pad::decode(child.value.as_slice()).unwrap())
        .find(|pad| pad.number == "1")
        .unwrap();
    let orig_pad_2 = corrupted_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| any_is(child, "kiapi.board.types.Pad"))
        .map(|child| Pad::decode(child.value.as_slice()).unwrap())
        .find(|pad| pad.number == "2")
        .unwrap();

    let mut corrupted_front = FootprintInstance::decode(q1_capture.as_slice()).unwrap();
    corrupted_front.id = Some(kiapi::common::types::Kiid {
        value: "front-q1".to_string(),
    });
    corrupt_footprint_in_place(&mut corrupted_front);

    let dir = tempfile::tempdir().unwrap();
    let back_id = corrupted_back
        .definition
        .as_ref()
        .unwrap()
        .id
        .as_ref()
        .unwrap();
    let front_id = corrupted_front
        .definition
        .as_ref()
        .unwrap()
        .id
        .as_ref()
        .unwrap();
    write_library(
        dir.path(),
        &back_id.library_nickname,
        &back_id.entry_name,
        c0603_src,
    );
    write_library(
        dir.path(),
        &front_id.library_nickname,
        &front_id.entry_name,
        q1_src,
    );
    std::fs::write(
        dir.path().join("fp-lib-table"),
        format!(
            "(fp_lib_table\n  (version 7)\n  \
             (lib (name \"{}\")(type \"KiCad\")(uri \"${{KIPRJMOD}}/{}.pretty\")(options \"\")(descr \"\"))\n  \
             (lib (name \"{}\")(type \"KiCad\")(uri \"${{KIPRJMOD}}/{}.pretty\")(options \"\")(descr \"\")))\n",
            back_id.library_nickname,
            back_id.library_nickname,
            front_id.library_nickname,
            front_id.library_nickname,
        ),
    )
    .unwrap();
    let board = dir.path().join("board.kicad_pcb");
    std::fs::write(
        &board,
        "(kicad_pcb (version 20260206) (generator \"pcbnew\"))\n",
    )
    .unwrap();

    let mut oracles = std::collections::HashMap::new();
    oracles.insert(
        super::footprint_instance_reference(&oracle_back),
        oracle_back,
    );
    let initial = vec![
        pack_any(&corrupted_back, "kiapi.board.types.FootprintInstance"),
        pack_any(&corrupted_front, "kiapi.board.types.FootprintInstance"),
    ];
    let (state, _server, handler) = spawn_repair_mock(
        &board,
        initial.clone(),
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            flipped_oracles: oracles,
            ..Default::default()
        },
    )
    .await;

    // 1. Dry-run writes nothing.
    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    assert_eq!(dry_out["status"], "ready", "{dry_out}");
    assert_eq!(dry_out["candidate_count"], 2, "{dry_out}");
    assert_eq!(state.lock().unwrap().items, initial);
    assert_eq!(state.lock().unwrap().begin_commits, 0);

    // 2. Stale expected_plan_revision returns conflict without mutating.
    let (stale_err, stale_out) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": "0".repeat(64)
        }),
    )
    .await;
    assert!(!stale_err, "{stale_out}");
    assert_eq!(stale_out["status"], "conflict", "{stale_out}");
    assert_eq!(stale_out["diagnostics"][0]["code"], "stale_plan_revision");
    assert_eq!(state.lock().unwrap().begin_commits, 0);

    // 3. Apply runs all 3 steps inside one commit.
    let rev = dry_out["plan_revision"].as_str().unwrap();
    let (app_err, app_out) = call_repair(
        &handler,
        3,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(!app_err, "{app_out}");
    assert_eq!(app_out["status"], "applied", "{app_out}");
    assert_eq!(app_out["repaired_count"], 2, "{app_out}");

    let mock = state.lock().unwrap();
    assert_eq!(mock.begin_commits, 1);
    assert_eq!(
        mock.end_commits,
        vec![kiapi::common::commands::CommitAction::CmaCommit as i32]
    );
    assert_eq!(mock.created_batches.len(), 1);
    assert_eq!(mock.update_batches.len(), 1);

    // Step 1: only back-side footprint staged as a temporary F.Cu item at 90 deg
    // (negating c_0603_loaded_back_90's captured -90 deg), net-free, unlocked, no KIID.
    assert_eq!(mock.created_batches[0].len(), 1);
    let staged = &mock.created_batches[0][0];
    assert!(staged.id.is_none());
    assert_eq!(staged.layer, BoardLayer::BlFCu as i32);
    assert_eq!(staged.orientation.unwrap().value_degrees, 90.0);
    assert_eq!(
        staged.locked,
        kiapi::common::types::LockedState::LsUnlocked as i32
    );
    for child in &staged.definition.as_ref().unwrap().items {
        assert!(
            any_is(child, "kiapi.board.types.Pad")
                || any_is(child, "kiapi.board.types.BoardGraphicShape"),
            "staged front item must omit non-shapes, got {}",
            child.type_url
        );
        if any_is(child, "kiapi.board.types.Pad") {
            let pad = Pad::decode(child.value.as_slice()).unwrap();
            assert!(pad.net.as_ref().is_none_or(|net| net.name.is_empty()));
            assert_eq!(
                pad_layers(&pad),
                vec![
                    BoardLayer::BlFCu as i32,
                    BoardLayer::BlFPaste as i32,
                    BoardLayer::BlFMask as i32
                ]
            );
        }
    }

    // Step 2: FlipItems(BfdTopBottom) called with the temporary staging KIID only.
    assert_eq!(mock.flip_calls.len(), 1);
    assert_eq!(
        mock.flip_calls[0].direction(),
        kiapi::board::commands::BoardFlipDirection::BfdTopBottom
    );
    assert_eq!(
        mock.flip_calls[0]
            .items
            .iter()
            .map(|id| id.value.as_str())
            .collect::<Vec<_>>(),
        vec!["staged-back-1"]
    );

    // Step 3: temporary staging item deleted inside the same commit.
    assert_eq!(mock.deleted_kiids, vec![vec!["staged-back-1".to_string()]]);

    // Step 4: final update carries both front and back merged items.
    assert_eq!(mock.update_batches[0].len(), 2);
    let final_back = mock.update_batches[0]
        .iter()
        .find(|fp| fp.id.as_ref().unwrap().value == "back-c0603")
        .unwrap();
    assert_eq!(final_back.layer, BoardLayer::BlBCu as i32);
    assert_eq!(final_back.orientation.unwrap().value_degrees, -90.0);
    assert_eq!(
        final_back.locked,
        kiapi::common::types::LockedState::LsLocked as i32
    );
    assert_eq!(final_back.reference_field, corrupted_back.reference_field);
    assert_eq!(final_back.value_field, corrupted_back.value_field);

    let final_non_shapes: Vec<prost_types::Any> = final_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| {
            !any_is(child, "kiapi.board.types.Pad")
                && !any_is(child, "kiapi.board.types.BoardGraphicShape")
        })
        .cloned()
        .collect();
    assert_eq!(final_non_shapes, original_non_shapes);

    let final_pads: Vec<Pad> = final_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| any_is(child, "kiapi.board.types.Pad"))
        .map(|child| Pad::decode(child.value.as_slice()).unwrap())
        .collect();
    assert_eq!(final_pads.len(), 2);
    for pad in &final_pads {
        assert_eq!(
            pad_layers(pad),
            vec![
                BoardLayer::BlBCu as i32,
                BoardLayer::BlBPaste as i32,
                BoardLayer::BlBMask as i32
            ]
        );
    }
    let pad_1 = final_pads.iter().find(|pad| pad.number == "1").unwrap();
    let pad_2 = final_pads.iter().find(|pad| pad.number == "2").unwrap();
    assert_eq!(pad_1.id, orig_pad_1.id);
    assert_eq!(pad_1.net.as_ref().unwrap().name, "SIG");
    assert_eq!(pad_2.id, orig_pad_2.id);
    assert_eq!(
        pad_2.locked,
        kiapi::common::types::LockedState::LsLocked as i32
    );

    let mut shape_layers: Vec<i32> = final_back
        .definition
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter(|child| any_is(child, "kiapi.board.types.BoardGraphicShape"))
        .map(|child| {
            BoardGraphicShape::decode(child.value.as_slice())
                .unwrap()
                .layer
        })
        .collect();
    shape_layers.sort_unstable();
    assert_eq!(
        shape_layers,
        vec![
            BoardLayer::BlBSilkS as i32,
            BoardLayer::BlBSilkS as i32,
            BoardLayer::BlBCrtYd as i32,
            BoardLayer::BlBFab as i32,
        ]
    );
}

#[tokio::test]
async fn back_side_repair_on_kicad_10_0_5_returns_unsupported_and_rolls_back() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let before = pack_any(&corrupted, "kiapi.board.types.FootprintInstance");

    let (state, _server, handler) = spawn_repair_mock(
        &board,
        vec![before.clone()],
        RepairMockConfig {
            version: (10, 0, 5),
            copper_layers: 4,
            flip_unhandled: true,
            ..Default::default()
        },
    )
    .await;
    let reporter = crate::test_support::RecordingCaptureSink::install(&handler);

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    let error = &body["error"];
    assert_eq!(error["kind"], "unsupported_capability", "{body}");
    assert_eq!(
        error["capability"], "repair_corrupted_footprints on B.Cu",
        "{body}"
    );
    assert_eq!(error["kicad_version"], "10.0.5", "{body}");
    let mock = state.lock().unwrap();
    assert_eq!(
        mock.end_commits,
        vec![kiapi::common::commands::CommitAction::CmaDrop as i32]
    );
    assert_eq!(mock.created_batches.len(), 1);
    assert!(mock.update_batches.is_empty());
    assert_eq!(mock.items, vec![before]);
    assert!(reporter.captured().is_empty(), "{:?}", reporter.captured());
}

#[tokio::test]
async fn back_side_repair_rollback_failure_returns_ipc_outcome_unknown() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let (_state, _server, handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 5),
            copper_layers: 4,
            flip_unhandled: true,
            fail_drop_commit: true,
            ..Default::default()
        },
    )
    .await;

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    assert_eq!(body["error"]["kind"], "ipc_outcome_unknown", "{body}");
    let message = body["message"].as_str().unwrap();
    assert!(
        message.contains("rollback also failed") && message.contains("drop commit failed"),
        "{message}"
    );
}

#[tokio::test]
async fn back_side_repair_untyped_rollback_reply_returns_ipc_outcome_unknown() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let (_state, _server, handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 5),
            copper_layers: 4,
            flip_unhandled: true,
            untyped_drop_commit: true,
            ..Default::default()
        },
    )
    .await;

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    assert_eq!(body["error"]["kind"], "ipc_outcome_unknown", "{body}");
    let message = body["message"].as_str().unwrap();
    assert!(
        message.contains("rollback also failed")
            && message.contains("unexpected EndCommit response type"),
        "{message}"
    );
}

#[tokio::test]
async fn back_side_repair_post_commit_layer_mismatch_is_uncertain_and_captured() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let reference = super::footprint_instance_reference(&corrupted);
    let oracle = {
        let mut fp = FootprintInstance::decode(capture.as_slice()).unwrap();
        fp.id = corrupted.id.clone();
        fp
    };
    let mut oracles = std::collections::HashMap::new();
    oracles.insert(super::footprint_instance_reference(&oracle), oracle);

    let (_state, _server, handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            leave_on_front_after_final_update: true,
            flipped_oracles: oracles,
            ..Default::default()
        },
    )
    .await;
    let reporter = crate::test_support::RecordingCaptureSink::install(&handler);

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    assert_eq!(
        body["error"]["kind"], "mutation_outcome_uncertain",
        "{body}"
    );
    let text = body["message"].as_str().unwrap();
    assert!(text.contains(&reference), "{text}");
    assert!(text.contains("Ctrl-Z"), "{text}");
    assert_eq!(reporter.captured().len(), 1, "{:?}", reporter.captured());
}

#[tokio::test]
async fn back_side_custom_padstack_repair_trims_to_board_copper_layers() {
    use kiapi::board::types::BoardLayer;

    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/padstacks_custom_kicad10.kicad_mod"
    );
    let dir = tempfile::tempdir().unwrap();
    let (board, lib_id) = issue_318_fixture(
        dir.path(),
        "custom-padstack",
        "PinHeader_1x03_P2.54mm_Vertical",
        source,
    );
    let prepared = crate::tools::pcb_components::PreparedFootprintPlacement::from_library_for_ipc(
        source,
        &lib_id,
        "J2",
        Some("PinHeader_1x03_P2.54mm_Vertical"),
        20.0,
        30.0,
        90.0,
        "B.Cu",
    )
    .unwrap();
    let built = prepared
        .ipc_item(&lib_id, "J2", 20.0, 30.0, Default::default())
        .unwrap();
    let mut corrupted = FootprintInstance::decode(built.value.as_slice()).unwrap();
    corrupted.id = Some(kiapi::common::types::Kiid {
        value: "fp-j2".to_string(),
    });
    corrupted.layer = BoardLayer::BlBCu as i32;
    corrupted.orientation = Some(kiapi::common::types::Angle {
        value_degrees: 90.0,
    });
    corrupt_footprint_in_place(&mut corrupted);

    // 1. Success path: trims staged F.Cu padstack to the 4 board copper layers.
    let (state, _server, handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            ..Default::default()
        },
    )
    .await;

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    assert_eq!(dry_out["status"], "ready", "{dry_out}");
    assert_eq!(state.lock().unwrap().enabled_layers_calls, 1);
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (app_err, app_out) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(!app_err, "{app_out}");
    assert_eq!(app_out["status"], "applied", "{app_out}");

    {
        let mock = state.lock().unwrap();
        assert_eq!(mock.enabled_layers_calls, 2);
        assert_eq!(mock.created_batches.len(), 1);
        let staged = &mock.created_batches[0][0];
        assert!(staged.id.is_none());
        let pad_1 = staged
            .definition
            .as_ref()
            .unwrap()
            .items
            .iter()
            .filter(|child| any_is(child, "kiapi.board.types.Pad"))
            .map(|child| Pad::decode(child.value.as_slice()).unwrap())
            .find(|pad| pad.number == "1")
            .unwrap();
        let mut custom_layers: Vec<i32> = pad_1
            .pad_stack
            .unwrap()
            .copper_layers
            .into_iter()
            .map(|layer| layer.layer)
            .collect();
        custom_layers.sort_unstable();
        assert_eq!(
            custom_layers,
            vec![
                BoardLayer::BlFCu as i32,
                BoardLayer::BlIn1Cu as i32,
                BoardLayer::BlIn2Cu as i32,
                BoardLayer::BlBCu as i32,
            ]
        );
    }

    // 2. GetBoardEnabledLayers failure stops before any write with handler_error captured.
    let (fail_state, _fail_server, fail_handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            fail_enabled_layers: true,
            ..Default::default()
        },
    )
    .await;
    let reporter = crate::test_support::RecordingCaptureSink::install(&fail_handler);
    let (is_error, body) = call_repair(
        &fail_handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(is_error, "{body}");
    assert_eq!(body["error"]["kind"], "handler_error", "{body}");
    let message = body["message"].as_str().unwrap();
    assert!(
        message.contains("failed to read enabled layers"),
        "{message}"
    );
    let fail_mock = fail_state.lock().unwrap();
    assert_eq!(fail_mock.update_batches.len(), 0);
    assert_eq!(fail_mock.begin_commits, 0);
    assert_eq!(reporter.captured().len(), 1, "{:?}", reporter.captured());
}

#[tokio::test]
async fn back_side_repair_begin_commit_unhandled_is_not_unsupported_capability() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let before = pack_any(&corrupted, "kiapi.board.types.FootprintInstance");

    let (state, _server, handler) = spawn_repair_mock(
        &board,
        vec![before.clone()],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            begin_commit_unhandled: true,
            ..Default::default()
        },
    )
    .await;

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    // write_gate maps rejected BeginCommit (AS_UNHANDLED) to handler_error,
    // never repair_corrupted_footprints's unsupported_capability.
    assert_eq!(body["error"]["kind"], "handler_error", "{body}");
    let message = body["message"].as_str().unwrap();
    assert!(message.contains("BeginCommit is not handled"), "{message}");
    assert_eq!(
        body["recovery"]["evidence"]["status"], "AS_UNHANDLED",
        "{body}"
    );
    let mock = state.lock().unwrap();
    assert!(mock.created_batches.is_empty());
    assert!(mock.deleted_kiids.is_empty());
    assert_eq!(mock.update_batches.len(), 0);
    assert_eq!(mock.flip_calls.len(), 0);
    assert_eq!(mock.items, vec![before]);
}

#[tokio::test]
async fn back_side_repair_flip_leaving_front_layer_rolls_back() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let before = pack_any(&corrupted, "kiapi.board.types.FootprintInstance");

    let (state, _server, handler) = spawn_repair_mock(
        &board,
        vec![before.clone()],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            flip_returns_front_layer: true,
            ..Default::default()
        },
    )
    .await;

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    let message = body["message"].as_str().unwrap_or("");
    assert!(message.contains("instead of B.Cu"), "{body}");
    let mock = state.lock().unwrap();
    assert_eq!(
        mock.end_commits,
        vec![kiapi::common::commands::CommitAction::CmaDrop as i32]
    );
    assert_eq!(mock.created_batches.len(), 1);
    assert!(mock.update_batches.is_empty());
    assert_eq!(mock.items, vec![before]);
}

#[tokio::test]
async fn back_side_repair_lingering_temp_footprint_is_uncertain_and_captured() {
    let source = include_str!(
        "../../../../copperpour-core/tests/fixtures/c_0603_1608metric_kicad10.kicad_mod"
    );
    let capture =
        include_bytes!("../../../../copperpour-core/tests/fixtures/c_0603_loaded_back_90.ipc.bin");
    let (_dir, board, corrupted) = corrupt_from_capture(source, capture, "back-c0603");
    let oracle = FootprintInstance::decode(capture.as_slice()).unwrap();
    let mut oracles = std::collections::HashMap::new();
    oracles.insert(super::footprint_instance_reference(&oracle), oracle);

    let (_state, _server, handler) = spawn_repair_mock(
        &board,
        vec![pack_any(&corrupted, "kiapi.board.types.FootprintInstance")],
        RepairMockConfig {
            version: (10, 0, 8),
            copper_layers: 4,
            leave_staged_temp_on_delete: true,
            flipped_oracles: oracles,
            ..Default::default()
        },
    )
    .await;
    let reporter = crate::test_support::RecordingCaptureSink::install(&handler);

    let (dry_err, dry_out) = call_repair(
        &handler,
        1,
        json!({ "board": board.to_string_lossy(), "dry_run": true }),
    )
    .await;
    assert!(!dry_err, "{dry_out}");
    let rev = dry_out["plan_revision"].as_str().unwrap();

    let (is_error, body) = call_repair(
        &handler,
        2,
        json!({
            "board": board.to_string_lossy(),
            "dry_run": false,
            "expected_plan_revision": rev
        }),
    )
    .await;
    assert!(is_error, "{body}");
    assert_eq!(
        body["error"]["kind"], "mutation_outcome_uncertain",
        "{body}"
    );
    let message = body["message"].as_str().unwrap();
    assert!(message.contains("temporary staging footprint"), "{message}");
    assert_eq!(reporter.captured().len(), 1, "{:?}", reporter.captured());
}
