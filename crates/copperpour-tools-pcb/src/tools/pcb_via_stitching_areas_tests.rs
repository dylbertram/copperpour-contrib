//! `list_via_stitching_areas` on the board KiCad 11.0.0-rc1 saved
//! (`via_stitching_kicad11.README.md`); the values are those its API gave.

use super::*;
use crate::mcp::protocol::ToolContent;
use crate::tools::pcb_board::board_mock::ctx_talking_to;

fn point(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y })
}

async fn list(args: Value) -> Value {
    let ctx = ctx_talking_to("ipc:///nonexistent/kicad.sock".to_string());
    let result = handle_list_via_stitching_areas(&args, &ctx).await.unwrap();
    assert!(!result.is_error, "{:?}", result.content);
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text")
    };
    serde_json::from_str(text).unwrap()
}

fn fixture(name: &str) -> String {
    format!(
        "{}/../copperpour-core/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[tokio::test]
async fn each_kind_of_area_is_listed_with_its_settings() {
    let board = fixture("via_stitching_kicad11.kicad_pcb");
    let body = list(json!({ "board": board, "board_source": "saved" })).await;
    assert_eq!(body["count"], 3, "{body}");
    let area = |mode: &str, layout: Value| {
        let areas = body["areas"].as_array().unwrap();
        let mut found = areas
            .iter()
            .filter(|area| area["mode"] == mode && area["layout"] == layout);
        found.next().unwrap().clone()
    };
    let via = |size: f64, drill: f64| json!({ "size": size, "drill": drill, "start_layer": "F.Cu", "end_layer": "B.Cu" });
    assert_eq!(
        area("stitch", json!("staggered")),
        json!({
            "uuid": "27c36c42-3b37-4ad0-b0d6-6fe23f322d0e", "name": "Via Stitching",
            "locked": false, "net": "GND", "mode": "stitch", "layout": "staggered",
            "pitch": 2.5, "origin": point(0.5, 0.0), "via": via(0.6, 0.3),
            "excluded_cells": [{ "column": 42, "row": 28 }], "excluded_positions": [],
            "points": [point(102.0, 66.0), point(112.0, 66.0), point(112.0, 77.0), point(102.0, 77.0)],
            "polygons": null, "via_count": 13,
        })
    );
    let poisson = area("stitch", json!("poisson"));
    assert_eq!(
        poisson["excluded_positions"],
        json!([point(123.75515, 70.385622)])
    );
    assert_eq!(poisson["via"], via(0.8, 0.4));
    let guard = area("guard", Value::Null);
    assert_eq!(guard["guarded_net"], "SIG");
    assert_eq!(
        (&guard["locked"], &guard["via_count"]),
        (&json!(true), &json!(20))
    );
}

#[tokio::test]
async fn the_vias_are_given_on_request() {
    let board = fixture("via_stitching_kicad11.kicad_pcb");
    let args = json!({ "board": board, "board_source": "saved", "include_vias": true });
    for area in list(args).await["areas"].as_array().unwrap() {
        let vias = area["via_uuids"].as_array().unwrap();
        assert_eq!(area["via_count"], vias.len(), "{area}");
    }
}
