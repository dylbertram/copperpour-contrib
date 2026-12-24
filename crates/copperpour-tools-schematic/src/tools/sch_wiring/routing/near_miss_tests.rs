//! Routes that pass within 0.01 mm of another net's wires. KiCad 11 joins a wire
//! end that lies on a wire with no dot; KiCad 10 and the net graph do not.

use crate::tools::sch_connectivity::{net_graph_for, saved_net_labels};
use crate::tools::sch_wiring::test_support::{handler, serve};
use copperpour_sexp::schematic::{extract_junctions, extract_wires, format_wire};
use copperpour_tool_api::test_support::{read_fixture, temp_file};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

type Point = (f64, f64);
type Pin = (&'static str, &'static str, Point);
/// The clear pair of the fixture, and a pair on one row.
const ELBOW: [Pin; 2] = [("R21", "2", (101.6, 156.21)), ("R22", "1", (127.0, 158.75))];
const ROW: [Pin; 2] = [
    ("R54", "2", (184.15, 143.51)),
    ("R53", "2", (190.5, 143.51)),
];
const HORIZONTAL_FIRST: [Point; 3] = [(101.6, 156.21), (127.0, 156.21), (127.0, 158.75)];
const VERTICAL_FIRST: [Point; 3] = [(101.6, 156.21), (101.6, 158.75), (127.0, 158.75)];
const TOOLS: [&str; 3] = [
    "connect_pins",
    "batch_connect_pins",
    "add_schematic_connection",
];

fn sheet(items: &[String]) -> (tempfile::TempDir, PathBuf) {
    let source = read_fixture("route_obstacles_kicad10.kicad_sch");
    let (before, after) = source.split_at(source.find("(symbol\n\t\t(lib_id").unwrap());
    let items = items.join("\n");
    temp_file("sheet.kicad_sch", format!("{before}{items}\n{after}"))
}

fn label(net: &str, (x, y): Point) -> String {
    format!("(label \"{net}\" (at {x} {y} 0) (uuid \"{net}-{x}-{y}\"))")
}

/// Wires through `points`, with a label on the first.
fn net(name: &str, points: &[Point]) -> Vec<String> {
    let wire = |leg: &[Point]| format_wire(leg[0].0, leg[0].1, leg[1].0, leg[1].1);
    let mut items: Vec<_> = points.windows(2).map(wire).collect();
    items.push(label(name, points[0]));
    items
}

/// The path `tool` drew between the pins, or the reasons it refused.
async fn draw(tool: &str, path: &Path, [a, b]: [Pin; 2]) -> Result<Value, String> {
    let pair = json!({ "ref1": a.0, "pin1": a.1, "ref2": b.0, "pin2": b.1 });
    let args = match tool {
        "connect_pins" => pair,
        "batch_connect_pins" => json!({ "connections": [pair] }),
        _ => json!({ "x1": a.2.0, "y1": a.2.1, "x2": b.2.0, "y2": b.2.1 }),
    };
    let body = serve(&handler().await, tool, path, args).await;
    if body["is_error"] == true {
        assert_eq!(body["error"]["kind"], "plan_blocked", "{tool}: {body}");
        return Err(body["error"]["reasons"].to_string());
    }
    let route = body["routes"].get(0).unwrap_or(&body);
    Ok(route["path"].clone())
}

#[tokio::test]
async fn an_elbow_keeps_off_a_wire_end_just_inside_its_corner() {
    let foreign = net("OTHER", &[(126.995, 149.86), (126.995, 156.21)]);
    for tool in TOOLS {
        let (_dir, path) = sheet(&foreign);
        let drawn = draw(tool, &path, ELBOW).await;
        assert_eq!(drawn, Ok(json!(VERTICAL_FIRST)), "{tool}");
    }
}

#[tokio::test]
async fn a_route_along_another_nets_wire_just_inside_its_ends_is_refused() {
    let (left, right, y) = (184.155, 190.495, 143.51);
    let foreign = net(
        "OTHER",
        &[(left, 147.32), (left, y), (right, y), (right, 147.32)],
    );
    for tool in TOOLS {
        let (_dir, path) = sheet(&foreign);
        let source = std::fs::read(&path).unwrap();
        let reasons = draw(tool, &path, ROW).await.unwrap_err();
        assert!(
            reasons.contains("a wire end at (184.155, 143.51) on net OTHER"),
            "{tool}: {reasons}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), source, "{tool}");
    }
}

#[tokio::test]
async fn a_route_does_not_dot_a_t_of_other_wires_beside_it() {
    let (rail, stub) = ((104.14, 149.86), (111.76, 149.86));
    let mut foreign = net("RAIL", &[rail, (104.14, 156.215), (119.38, 156.215)]);
    foreign.extend(net("STUB", &[stub, (111.76, 156.215)]));
    for tool in TOOLS {
        let (_dir, path) = sheet(&foreign);
        let drawn = draw(tool, &path, ELBOW).await;
        assert_eq!(drawn, Ok(json!(HORIZONTAL_FIRST)), "{tool}");
        let saved = std::fs::read_to_string(&path).unwrap();
        let tree = copperpour_sexp::parse_sexp(&saved).unwrap();
        let near = |&(x, _): &Point| (104.0..120.0).contains(&x);
        assert!(!extract_junctions(&tree).iter().any(near), "{tool}");
        let mut graph = net_graph_for(&tree, &extract_wires(&tree), &saved_net_labels(&tree));
        assert_eq!(graph.net_at(rail.0, rail.1).as_deref(), Some("RAIL"));
        assert_eq!(graph.net_at(stub.0, stub.1).as_deref(), Some("STUB"));
    }
}

#[tokio::test]
async fn a_near_wire_end_of_the_routes_own_net_changes_nothing() {
    let mut own = net("SIG", &[(126.995, 149.86), (126.995, 156.21)]);
    own.push(label("SIG", ELBOW[0].2));
    for tool in TOOLS {
        let (_dir, path) = sheet(&own);
        let drawn = draw(tool, &path, ELBOW).await;
        assert_eq!(drawn, Ok(json!(HORIZONTAL_FIRST)), "{tool}");
    }
}

#[tokio::test]
async fn a_loose_wire_end_on_the_route_still_gets_its_dot() {
    // One end inside the first leg, one on the corner. Neither wire is on a net.
    for x in [111.76, 127.0] {
        for tool in TOOLS {
            let (_dir, path) = sheet(&[format_wire(x, 149.86, x, 156.21)]);
            let drawn = draw(tool, &path, ELBOW).await;
            assert_eq!(drawn, Ok(json!(HORIZONTAL_FIRST)), "{tool}");
            let saved = std::fs::read_to_string(&path).unwrap();
            let dots = extract_junctions(&copperpour_sexp::parse_sexp(&saved).unwrap());
            assert!(dots.contains(&(x, 156.21)), "{tool}: {dots:?}");
        }
    }
}

#[tokio::test]
async fn a_route_may_still_run_along_a_loose_wire() {
    let loose = format_wire(109.22, 156.21, 114.3, 156.21);
    for tool in TOOLS {
        let (_dir, path) = sheet(std::slice::from_ref(&loose));
        let drawn = draw(tool, &path, ELBOW).await;
        assert_eq!(drawn, Ok(json!(HORIZONTAL_FIRST)), "{tool}");
    }
}
