//! Connection points named in an SVG source (`svg_points`) become the master's connection points; without them a master keeps the four points in
//! the middles of its sides.
use layoutcraft_engine::Engine;

const TRIANGLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80"><polygon points="50,0 100,80 0,80" fill="#ffffff" stroke="#000000"/><g id="connection-points"><circle cx="50" cy="0" r="1"/><circle cx="25" cy="40" r="1"/><circle cx="75" cy="40" r="1"/><circle cx="50" cy="80" r="1"/></g></svg>"##;
const PLAIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80"><polygon points="50,0 100,80 0,80" fill="#ffffff" stroke="#000000"/></svg>"##;

/// Drop the SVG as a master and answer the connection points of the shape as (x, y) in page inches, y up.
fn points_of_a_drop(svg: &str) -> (Vec<(f64, f64)>, String) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let index = serde_json::from_str::<serde_json::Value>(&engine.stencil_new().unwrap()).unwrap()["index"].as_u64().unwrap() as usize;
    let added: serde_json::Value = serde_json::from_str(&engine.stencil_add_svg(index, svg.as_bytes(), "Shape").unwrap()).unwrap();
    let id = added["id"].as_str().unwrap().to_string();
    let shape = engine.stencil_drop(0, index, &id, 4.0, 4.0).unwrap();
    let points: Vec<serde_json::Value> = serde_json::from_str(&engine.connection_points_json(0, &shape).unwrap()).unwrap();
    (points.iter().map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap())).collect(), added["notes"].to_string())
}

#[test]
fn the_points_an_svg_names_replace_the_four_side_points() {
    let (points, notes) = points_of_a_drop(TRIANGLE);
    assert_eq!(points.len(), 4, "{points:?} {notes}");
    let top = points.iter().copied().fold((0.0, f64::MIN), |a, p| if p.1 > a.1 { p } else { a });
    let bottom = points.iter().copied().fold((0.0, f64::MAX), |a, p| if p.1 < a.1 { p } else { a });
    // the apex is the highest point and the bottom the lowest, both in the middle; the other two sit halfway down, one each side, on the slanted
    // edges (a side point of the box would be at the middle of the box's side, which is not on a triangle)
    assert!((top.0 - bottom.0).abs() < 1e-6, "apex and base middle line up: {points:?}");
    let sides: Vec<&(f64, f64)> = points.iter().filter(|p| (p.1 - top.1).abs() > 1e-6 && (p.1 - bottom.1).abs() > 1e-6).collect();
    assert_eq!(sides.len(), 2, "{points:?}");
    assert!(sides.iter().all(|p| (p.1 - (top.1 + bottom.1) / 2.0).abs() < 1e-6), "halfway down: {points:?}");
    assert!(sides[0].0 < top.0 && sides[1].0 > top.0 || sides[1].0 < top.0 && sides[0].0 > top.0, "one each side of the middle: {points:?}");
}

#[test]
fn an_svg_without_the_group_keeps_the_four_side_points() {
    let (named, _) = points_of_a_drop(TRIANGLE);
    let (plain, _) = points_of_a_drop(PLAIN);
    assert_eq!(plain.len(), 4);
    assert_ne!(named, plain, "the named points are not the middles of the box's sides");
}

#[test]
fn a_point_far_outside_the_shape_is_left_out_with_a_note() {
    let svg = TRIANGLE.replace(r#"<circle cx="50" cy="0" r="1"/>"#, r#"<circle cx="500" cy="0" r="1"/>"#);
    let (points, notes) = points_of_a_drop(&svg);
    assert_eq!(points.len(), 3, "{points:?}");
    assert!(notes.contains("outside"), "{notes}");
}
