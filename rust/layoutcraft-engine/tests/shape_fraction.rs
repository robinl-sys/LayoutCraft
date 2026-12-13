//! A connection point placed at the fractions `shape_fraction` gives for a page point is drawn at that point, also on a
//! turned or flipped shape. Runs without the private corpus.
use layoutcraft_engine::Engine;

fn points(engine: &Engine, id: &str) -> Vec<(f64, f64)> {
    let json: serde_json::Value = serde_json::from_str(&engine.connection_points_json(0, id).unwrap()).unwrap();
    json.as_array().unwrap().iter().map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap())).collect()
}

#[test]
fn a_point_lands_where_it_was_asked_for_on_turned_and_flipped_shapes() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 3.0, 3.0, 6.0, 4.0).unwrap();
    // turn it 30 degrees (op 11, radians) and flip it across (op 12)
    engine.edit(0, 11, &id, 30f64.to_radians(), 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 12, &id, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    // a point on the page inside the turned box: near its centre, off to one side
    let wanted = (4.9, 3.7);
    let (fx, fy) = engine.shape_fraction(0, &id, wanted.0, wanted.1).unwrap();
    assert!((0.0..=1.0).contains(&fx) && (0.0..=1.0).contains(&fy), "inside the box: {fx}, {fy}");
    let before = points(&engine, &id);
    engine.page_op(24, 0, 0, &format!("{id}|{fx}|{fy}")).unwrap();
    let after = points(&engine, &id);
    let new: Vec<_> = after.iter().filter(|p| !before.contains(p)).collect();
    assert_eq!(new.len(), 1, "{before:?} -> {after:?}");
    let (x, y) = *new[0];
    assert!((x - wanted.0).abs() < 1e-6 && (y - wanted.1).abs() < 1e-6, "drawn at {x}, {y}, asked for {wanted:?}");
    let back = engine.fraction_point(0, &id, fx, fy).unwrap();
    assert!((back.0 - wanted.0).abs() < 1e-9 && (back.1 - wanted.1).abs() < 1e-9, "the way back: {back:?}");
    assert!(engine.shape_fraction(0, "no such shape", 1.0, 1.0).is_err());
}
