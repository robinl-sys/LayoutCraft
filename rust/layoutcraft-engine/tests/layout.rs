//! Automatic layout (docs/52, "Automatic layout"): layers along the connectors, deterministic, locked shapes stay, one undo step.
use layoutcraft_engine::Engine;

fn centre(engine: &Engine, id: &str) -> (f64, f64) {
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let s = model["pages"][0]["shapes"].as_array().unwrap().iter().find(|s| s["visioId"].as_str() == Some(id)).unwrap().clone();
    let f = |k: &str| s[k].as_f64().unwrap();
    ((f("x") + f("w") / 2.0) / 96.0, (f("y") + f("h") / 2.0) / 96.0) // inches, y DOWN
}

/// A diamond of arrows scattered over the page: a -> b, a -> c, b -> d, c -> d, plus d -> a (a loop).
fn scattered() -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // corners in page inches, y up: a is near the top of the page, d near the bottom
    let a = engine.draw(0, 0, 6.0, 7.0, 7.0, 7.6).unwrap();
    let b = engine.draw(0, 0, 1.0, 2.9, 2.0, 3.5).unwrap();
    let c = engine.draw(0, 0, 8.0, 5.9, 9.0, 6.5).unwrap();
    let d = engine.draw(0, 0, 3.0, 0.9, 4.0, 1.5).unwrap();
    for (from, to) in [(&a, &b), (&a, &c), (&b, &d), (&c, &d), (&d, &a)] {
        engine.add_connector(0, from, None, to, None).unwrap();
    }
    (engine, vec![a, b, c, d])
}

#[test]
fn a_downward_layout_puts_each_shape_below_the_shapes_that_point_to_it() {
    let (mut engine, ids) = scattered();
    let depth = engine.undo_depth();
    let moved = engine.layout_apply(0, &[], true, 1).unwrap();
    assert!(moved >= 3, "shapes were moved: {moved}");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let at: Vec<(f64, f64)> = ids.iter().map(|id| centre(&engine, id)).collect();
    let (a, b, c, d) = (at[0], at[1], at[2], at[3]);
    assert!(b.1 > a.1 && c.1 > a.1, "b and c are below a (y grows downward): {at:?}");
    assert!((b.1 - c.1).abs() < 1e-6, "b and c are in one layer");
    assert!(d.1 > b.1 && d.1 > c.1, "d is below both: {at:?}");
    assert!((b.0 - c.0).abs() > 0.5, "b and c are side by side");
    // the arrow d -> a closes a loop and does not pull a below d
    assert!(a.1 < d.1);
    // they do not overlap
    for (i, p) in at.iter().enumerate() {
        for q in &at[i + 1..] {
            assert!((p.0 - q.0).abs() > 0.9 || (p.1 - q.1).abs() > 0.5, "no two shapes on top of each other: {at:?}");
        }
    }
    engine.undo().unwrap();
    assert_eq!(centre(&engine, &ids[0]), (6.5, 1.2), "undo puts the shapes back");
}

#[test]
fn the_same_drawing_gives_the_same_layout_and_a_laid_out_drawing_is_left_alone() {
    let (a, ids_a) = scattered();
    let (b, ids_b) = scattered();
    let plan_a = a.layout_plan(0, &[], false, 2).unwrap();
    let plan_b = b.layout_plan(0, &[], false, 2).unwrap();
    assert_eq!(plan_a.len(), plan_b.len());
    for (x, y) in plan_a.iter().zip(&plan_b) {
        assert_eq!((x.dx, x.dy), (y.dx, y.dy));
    }
    let _ = (ids_a, ids_b);
    let (mut engine, _) = scattered();
    engine.layout_apply(0, &[], false, 0).unwrap();
    let depth = engine.undo_depth();
    assert_eq!(engine.layout_apply(0, &[], false, 0).unwrap(), 0, "already laid out");
    assert_eq!(engine.undo_depth(), depth, "no undo step for nothing");
    assert!(engine.layout_plan(0, &[], true, 9).is_err());
}

#[test]
fn a_left_to_right_layout_runs_along_x_and_a_selection_leaves_the_rest() {
    let (mut engine, ids) = scattered();
    let outside = centre(&engine, &ids[3]);
    engine.layout_apply(0, &ids[..3], false, 1).unwrap();
    let (a, b, c) = (centre(&engine, &ids[0]), centre(&engine, &ids[1]), centre(&engine, &ids[2]));
    assert!(b.0 > a.0 && c.0 > a.0, "b and c are to the right of a: {a:?} {b:?} {c:?}");
    assert_eq!(centre(&engine, &ids[3]), outside, "a shape outside the selection stays");
}
