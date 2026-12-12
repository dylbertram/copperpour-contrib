//! `import_svg_logo` places an SVG's viewport, not its raw path data (#147).
//!
//! The importer read each path's segments without the transform usvg resolves
//! for it, so a viewport in mm or pt shrank to its size in user units, and
//! group transforms and a viewBox origin were dropped. Each case runs through
//! served `tools/call` on a board KiCad 10 saved, once with no KiCad (the saved
//! `gr_poly`) and once against a KiCad double (the polygon `CreateItems` sends).

use crate::mcp::handler::McpHandler;
use crate::mcp::protocol::CallToolResult;
use crate::tools::pcb_board::board_mock::spawn_kicad_holding_board;
use crate::tools::ServerConfig;
use copperpour_ipc::gen::kiapi;
use copperpour_sexp::parser::parse_sexp;
use prost::Message;
use serde_json::json;
use std::sync::{Arc, Mutex};

/// A 20 mm wide import at (40, 40). The first three are the same full-viewport
/// square in px, mm and pt; the last draws a half-size square 25 and 10 viewport
/// units in, through a group transform and a viewBox origin of (10, 10).
const CASES: [(&str, &str, [f64; 4]); 4] = [
    (
        "px",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><path d="M0 0H100V100H0Z"/></svg>"#,
        [40.0, 40.0, 60.0, 60.0],
    ),
    (
        "mm",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M0 0H20V20H0Z"/></svg>"#,
        [40.0, 40.0, 60.0, 60.0],
    ),
    (
        "pt",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20pt" height="20pt" viewBox="0 0 20 20"><path d="M0 0H20V20H0Z"/></svg>"#,
        [40.0, 40.0, 60.0, 60.0],
    ),
    (
        "group",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="10 10 100 100"><g transform="translate(35 20) scale(.5)"><path d="M0 0H100V100H0Z"/></g></svg>"#,
        [45.0, 42.0, 55.0, 52.0],
    ),
];

type Outlines = Arc<Mutex<Vec<Vec<(f64, f64)>>>>;

fn stage_board_and_svg(
    name: &str,
    svg: &str,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let board = dir.path().join("board.kicad_pcb");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/six_layer_power_planes_kicad10.kicad_pcb"),
        &board,
    )
    .unwrap();
    let svg_path = dir.path().join(format!("{name}.svg"));
    std::fs::write(&svg_path, svg).unwrap();
    (dir, board, svg_path)
}

fn parse_text_json(result: &CallToolResult) -> serde_json::Value {
    match result.content.first() {
        Some(crate::mcp::protocol::ToolContent::Text { text }) => {
            serde_json::from_str(text).unwrap()
        }
        other => panic!("expected text content, got {other:?}"),
    }
}

fn decode_polygon_outline(polygon: &kiapi::common::types::PolygonWithHoles) -> Vec<(f64, f64)> {
    polygon
        .outline
        .as_ref()
        .expect("outline")
        .nodes
        .iter()
        .map(|node| match node.geometry {
            Some(kiapi::common::types::poly_line_node::Geometry::Point(p)) => (
                copperpour_ipc::builders::nm_to_mm(p.x_nm),
                copperpour_ipc::builders::nm_to_mm(p.y_nm),
            ),
            ref other => panic!("expected a point, got {other:?}"),
        })
        .collect()
}

fn ok_creation_result(item: prost_types::Any) -> kiapi::common::commands::ItemCreationResult {
    kiapi::common::commands::ItemCreationResult {
        status: Some(kiapi::common::commands::ItemStatus {
            code: kiapi::common::commands::ItemStatusCode::IscOk as i32,
            error_message: String::new(),
        }),
        item: Some(item),
    }
}

fn create_items_response(
    created_items: Vec<kiapi::common::commands::ItemCreationResult>,
) -> prost_types::Any {
    copperpour_ipc::builders::pack_any(
        &kiapi::common::commands::CreateItemsResponse {
            header: None,
            status: kiapi::common::types::ItemRequestStatus::IrsOk as i32,
            created_items,
        },
        "kiapi.common.commands.CreateItemsResponse",
    )
}

async fn call_import_svg_logo(
    ipc_address: String,
    id: u64,
    arguments: serde_json::Value,
) -> (CallToolResult, Option<(usize, usize)>) {
    let handler = McpHandler::new(ServerConfig {
        kicad_cli: String::new(),
        kicad_binary: String::new(),
        ipc_address,
        project_dir: None,
        jlcpcb_db_path: None,
        auto_load_toolsets: true,
        eager_toolsets: false,
    })
    .await
    .expect("handler builds");
    #[cfg(feature = "issue-reporting")]
    let (_store, reporter, sent) = crate::test_support::isolated_issue_reporter(&handler);
    let call = handler.handle_message(json!({
        "jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": { "name": "import_svg_logo", "arguments": arguments }
    }));
    let response = tokio::time::timeout(std::time::Duration::from_secs(60), call)
        .await
        .expect("tools/call answers within 60 s")
        .expect("tools/call receives a response");
    let result = serde_json::from_value(response.result.expect("a result")).expect("an MCP result");
    #[cfg(feature = "issue-reporting")]
    let report_counts = Some((
        reporter.list_pending().len(),
        sent.load(std::sync::atomic::Ordering::SeqCst),
    ));
    #[cfg(not(feature = "issue-reporting"))]
    let report_counts = None;
    (result, report_counts)
}

async fn import(case: &str, svg: &str, kicad: Option<Outlines>) -> (Vec<Vec<(f64, f64)>>, String) {
    let (dir, board, svg_path) = stage_board_and_svg(case, svg);
    let double = kicad
        .clone()
        .map(|outlines| kicad_recording(&board, outlines));
    // An endpoint nothing listens on: an empty address would read
    // `KICAD_API_SOCKET` and could reach a real KiCad.
    let ipc_address = double.as_ref().map_or_else(
        || format!("ipc://{}", dir.path().join("no-kicad-here.sock").display()),
        |k| k.address().to_string(),
    );
    let (result, _) = call_import_svg_logo(
        ipc_address,
        147,
        json!({
            "board": board, "svg": svg_path, "width_mm": 20.0, "x": 40.0, "y": 40.0
        }),
    )
    .await;
    assert!(!result.is_error, "{case}: {:?}", result.content);
    let source = parse_text_json(&result)["source"]
        .as_str()
        .unwrap()
        .to_string();
    let outlines = match kicad {
        Some(outlines) => std::mem::take(&mut *outlines.lock().unwrap()),
        None => saved_outlines(&std::fs::read_to_string(&board).unwrap()),
    };
    (outlines, source)
}

/// Every `gr_poly` outline in a saved board, in mm.
fn saved_outlines(board: &str) -> Vec<Vec<(f64, f64)>> {
    parse_sexp(board)
        .unwrap()
        .find_all("gr_poly")
        .iter()
        .map(|poly| {
            poly.find("pts")
                .unwrap()
                .find_all("xy")
                .iter()
                .map(|xy| (xy.get_f64(1).unwrap(), xy.get_f64(2).unwrap()))
                .collect()
        })
        .collect()
}

/// A KiCad holding `board` that records the outlines of each polygon it is
/// asked to create, in mm, and acknowledges the request.
fn kicad_recording(
    board: &std::path::Path,
    outlines: Outlines,
) -> crate::test_support::MockIpcServer {
    spawn_kicad_holding_board(board, move |command| {
        if !command.type_url.ends_with("CreateItems") {
            return None;
        }
        let request =
            kiapi::common::commands::CreateItems::decode(command.value.as_slice()).unwrap();
        for item in &request.items {
            let shape = kiapi::board::types::BoardGraphicShape::decode(item.value.as_slice())
                .unwrap()
                .shape
                .unwrap();
            let Some(kiapi::common::types::graphic_shape::Geometry::Polygon(set)) = shape.geometry
            else {
                panic!("expected a polygon, got {:?}", shape.geometry)
            };
            outlines
                .lock()
                .unwrap()
                .extend(set.polygons.iter().map(decode_polygon_outline));
        }
        Some(create_items_response(
            request.items.into_iter().map(ok_creation_result).collect(),
        ))
    })
}

/// The square `[xmin, ymin, xmax, ymax]`, in the order the path draws it.
fn assert_square(case: &str, outlines: &[Vec<(f64, f64)>], [x0, y0, x1, y1]: [f64; 4]) {
    assert_eq!(outlines.len(), 1, "{case}: {outlines:?}");
    let expected = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    assert_eq!(outlines[0].len(), expected.len(), "{case}: {outlines:?}");
    for (got, want) in outlines[0].iter().zip(expected) {
        assert!(
            (got.0 - want.0).abs() < 1e-4 && (got.1 - want.1).abs() < 1e-4,
            "{case}: got {outlines:?}, expected {expected:?}"
        );
    }
}

#[tokio::test]
async fn the_saved_polygon_places_the_svg_viewport() {
    for (case, svg, square) in CASES {
        let (outlines, source) = import(case, svg, None).await;
        assert_eq!(source, "file", "{case}");
        assert_square(case, &outlines, square);
    }
}

#[tokio::test]
async fn kicad_is_sent_the_same_polygon_as_the_file() {
    for (case, svg, square) in CASES {
        let (outlines, source) = import(case, svg, Some(Outlines::default())).await;
        assert_eq!(source, "ipc", "{case}");
        assert_square(case, &outlines, square);
    }
}

/// Three `<polygon>` elements from #988: each must become its own
/// `BoardGraphicShape` with one outline in `CreateItems`, matching the file
/// path's three `gr_poly` items.
const MULTI_POLYGON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 88">
  <polygon points="50,3 97,85 87,85 50,20 13,85 3,85" fill="#000"/>
  <polygon points="3,85 97,85 92,76 8,76" fill="#000"/>
  <polygon points="52,29 38,56 49,56 45,73 63,48 51,48 58,29" fill="#000"/>
</svg>"##;

fn expected_multi_polygon_outlines() -> [Vec<(f64, f64)>; 3] {
    // Viewport width is 100, target width_mm is 6.0 -> scale 0.06 mm/unit,
    // offset (98.0, 122.4).
    let scale = 6.0 / 100.0;
    let place = |pts: &[(f64, f64)]| -> Vec<(f64, f64)> {
        pts.iter()
            .map(|&(x, y)| (x * scale + 98.0, y * scale + 122.4))
            .collect()
    };
    [
        place(&[
            (50.0, 3.0),
            (97.0, 85.0),
            (87.0, 85.0),
            (50.0, 20.0),
            (13.0, 85.0),
            (3.0, 85.0),
        ]),
        place(&[(3.0, 85.0), (97.0, 85.0), (92.0, 76.0), (8.0, 76.0)]),
        place(&[
            (52.0, 29.0),
            (38.0, 56.0),
            (49.0, 56.0),
            (45.0, 73.0),
            (63.0, 48.0),
            (51.0, 48.0),
            (58.0, 29.0),
        ]),
    ]
}

fn assert_outline_close(label: &str, got: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert_eq!(
        got.len(),
        expected.len(),
        "{label}: point count mismatch: got {got:?}, expected {expected:?}"
    );
    for (g, w) in got.iter().zip(expected) {
        assert!(
            (g.0 - w.0).abs() < 1e-4 && (g.1 - w.1).abs() < 1e-4,
            "{label}: got {got:?}, expected {expected:?}"
        );
    }
}

async fn call_multi_polygon_ipc(
    board: &std::path::Path,
    svg_path: &std::path::Path,
    ipc_address: String,
) -> (CallToolResult, Option<(usize, usize)>) {
    call_import_svg_logo(
        ipc_address,
        988,
        json!({
            "board": board,
            "svg": svg_path,
            "layer": "F.SilkS",
            "x": 98.0,
            "y": 122.4,
            "width_mm": 6.0
        }),
    )
    .await
}

#[tokio::test]
async fn import_svg_logo_ipc_sends_one_board_graphic_shape_per_polygon() {
    let (_dir, board, svg_path) = stage_board_and_svg("multi_poly", MULTI_POLYGON_SVG);

    let recorded_batches: Arc<Mutex<Vec<Vec<prost_types::Any>>>> = Arc::default();
    let batches_for_mock = recorded_batches.clone();
    let double = spawn_kicad_holding_board(&board, move |command| {
        if !command.type_url.ends_with("CreateItems") {
            return None;
        }
        let request =
            kiapi::common::commands::CreateItems::decode(command.value.as_slice()).unwrap();
        batches_for_mock.lock().unwrap().push(request.items.clone());
        Some(create_items_response(
            request.items.into_iter().map(ok_creation_result).collect(),
        ))
    });

    let (result, report_counts) =
        call_multi_polygon_ipc(&board, &svg_path, double.address().to_string()).await;
    assert!(!result.is_error, "{:?}", result.content);
    if let Some((pending, sent)) = report_counts {
        assert_eq!(
            pending, 0,
            "successful IPC import must not capture a report"
        );
        assert_eq!(sent, 0, "automatic report sending must stay off");
    }
    let body = parse_text_json(&result);
    assert_eq!(body["source"], "ipc");
    assert_eq!(body["polygon_count"], 3);
    assert_eq!(body["layer"], "F.SilkS");
    assert_eq!(body["width_mm"], 6.0);

    let batches = recorded_batches.lock().unwrap();
    assert_eq!(batches.len(), 1, "expected one CreateItems call");
    let items = &batches[0];
    assert_eq!(
        items.len(),
        3,
        "expected one BoardGraphicShape per SVG polygon, got {} items",
        items.len()
    );

    let expected = expected_multi_polygon_outlines();
    for (idx, (item, want)) in items.iter().zip(expected.iter()).enumerate() {
        assert!(
            copperpour_ipc::builders::any_is(item, "kiapi.board.types.BoardGraphicShape"),
            "item {idx} had unexpected type_url {}",
            item.type_url
        );
        let board_shape =
            kiapi::board::types::BoardGraphicShape::decode(item.value.as_slice()).unwrap();
        assert_eq!(
            board_shape.layer,
            kiapi::board::types::BoardLayer::BlFSilkS as i32,
            "item {idx} layer"
        );
        let graphic = board_shape.shape.expect("item shape");
        let attrs = graphic.attributes.expect("shape attributes");
        assert_eq!(
            attrs.fill.expect("fill").fill_type,
            kiapi::common::types::GraphicFillType::GftFilled as i32,
            "item {idx} fill_type"
        );
        assert_eq!(
            attrs.stroke.expect("stroke").width.expect("width").value_nm,
            0,
            "item {idx} stroke width"
        );
        let Some(kiapi::common::types::graphic_shape::Geometry::Polygon(set)) = graphic.geometry
        else {
            panic!("item {idx}: expected polygon geometry");
        };
        assert_eq!(
            set.polygons.len(),
            1,
            "item {idx}: each BoardGraphicShape must carry exactly one outline"
        );
        let pts = decode_polygon_outline(&set.polygons[0]);
        assert_outline_close(&format!("polygon {idx}"), &pts, want);
    }
}

#[tokio::test]
async fn import_svg_logo_ipc_partial_rejection_reports_error_without_file_fallback() {
    let (_dir, board, svg_path) = stage_board_and_svg("multi_poly", MULTI_POLYGON_SVG);
    let board_before = std::fs::read_to_string(&board).unwrap();

    // Accept the first item and reject subsequent items, proving a partial
    // multi-polygon rejection surfaces as a reportable error with partial-creation
    // recovery evidence rather than reporting `polygon_count: 3`.
    let double = spawn_kicad_holding_board(&board, move |command| {
        if !command.type_url.ends_with("CreateItems") {
            return None;
        }
        let request =
            kiapi::common::commands::CreateItems::decode(command.value.as_slice()).unwrap();
        let created_items = request
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                if index == 0 {
                    ok_creation_result(item)
                } else {
                    kiapi::common::commands::ItemCreationResult {
                        status: Some(kiapi::common::commands::ItemStatus {
                            code: kiapi::common::commands::ItemStatusCode::IscInvalidData as i32,
                            error_message: "rejected polygon".to_string(),
                        }),
                        item: None,
                    }
                }
            })
            .collect();
        Some(create_items_response(created_items))
    });

    let (result, report_counts) =
        call_multi_polygon_ipc(&board, &svg_path, double.address().to_string()).await;
    assert!(
        result.is_error,
        "expected partial rejection to fail: {:?}",
        result.content
    );
    let body = parse_text_json(&result);
    assert_eq!(body["error"]["kind"], "handler_error");
    let message = body["message"].as_str().expect("error message");
    assert!(
        message.contains("1 of 3") && message.contains("rejected polygon"),
        "unexpected partial-rejection diagnostic: {message}"
    );
    assert_eq!(body["recovery"]["cause"], "kicad_api_rejection");
    assert_eq!(body["recovery"]["mutation_outcome"], "unknown");
    assert_eq!(body["recovery"]["retry_safe"], false);
    assert_eq!(body["recovery"]["evidence"]["requested_count"], 3);
    assert_eq!(body["recovery"]["evidence"]["reported_created_count"], 1);
    if let Some((pending, sent)) = report_counts {
        assert_eq!(
            pending, 1,
            "partial CreateItems rejection must stay reportable"
        );
        assert_eq!(sent, 0, "automatic report sending must stay off");
    }
    assert_eq!(
        std::fs::read_to_string(&board).unwrap(),
        board_before,
        "IPC rejection must not fall back to editing the board file"
    );
}
