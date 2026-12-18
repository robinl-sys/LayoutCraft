//! Keyboard shape making in the engine: place a default shape, connect two shapes, and place-and-connect a neighbour.
use layoutcraft_engine::{Direction, Engine};

fn center_in_page(engine: &Engine, id: &str) -> (f64, f64) {
    let page = engine.document().unwrap().pages[0].clone();
    let shape = page.shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).expect("the shape is on the page");
    let size: serde_json::Value = serde_json::from_str(&engine.page_size_json(0).unwrap()).unwrap();
    let page_height_in = size["h"].as_f64().unwrap();
    ((shape.x + shape.w / 2.0) / 96.0, page_height_in - (shape.y + shape.h / 2.0) / 96.0)
}

#[test]
fn place_shape_puts_a_default_shape_at_the_point_and_centres_it() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    for kind in [0, 2, 5] {
        let depth = engine.undo_depth();
        let id = engine.place_shape(0, kind, 4.0, 3.0).unwrap();
        assert_eq!(engine.undo_depth(), depth + 1, "kind {kind} is one undo step");
        let (cx, cy) = center_in_page(&engine, &id);
        assert!((cx - 4.0).abs() < 0.02 && (cy - 3.0).abs() < 0.02, "kind {kind} is centred at (4, 3), got ({cx}, {cy})");
        let shape = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id.as_str())).unwrap();
        assert!(shape.w > 0.0 && shape.h >= 0.0, "the size is usable: {} x {}", shape.w, shape.h);
        engine.undo().unwrap();
    }
    // a line is a 1-D shape (listed with the connectors) and takes its default length
    let depth = engine.undo_depth();
    let line = engine.place_shape(0, 6, 4.0, 3.0).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!(engine.connectors_json(0).unwrap().contains(&line));
    engine.undo().unwrap();
    let depth = engine.undo_depth();
    assert!(engine.place_shape(0, 99, 1.0, 1.0).is_err());
    assert_eq!(engine.undo_depth(), depth, "a refused shape makes no undo step");
}

#[test]
fn connect_shapes_joins_two_shapes_in_one_step_and_refuses_bad_ends() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.place_shape(0, 0, 2.0, 4.0).unwrap();
    let b = engine.place_shape(0, 2, 6.0, 4.0).unwrap();
    let depth = engine.undo_depth();
    let connector = engine.connect_shapes(0, &a, &b).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "the connector is one undo step");
    let connectors: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let made = connectors.as_array().unwrap().iter().find(|c| c["id"] == connector.as_str()).expect("the connector is on the page");
    assert_eq!(made["begin"]["glue"]["sheet"].as_str(), Some(a.as_str()));
    assert_eq!(made["end"]["glue"]["sheet"].as_str(), Some(b.as_str()));
    let depth = engine.undo_depth();
    assert!(engine.connect_shapes(0, &a, &a).is_err(), "the same shape twice is refused");
    assert!(engine.connect_shapes(0, &a, "999").is_err(), "a missing shape is refused");
    assert!(engine.connect_shapes(0, &a, &connector).is_err(), "a connector cannot be an end");
    assert_eq!(engine.undo_depth(), depth, "refused connections make no undo step");
}

#[test]
fn connect_new_shape_places_the_chosen_kind_beside_and_connects_in_one_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.place_shape(0, 0, 2.0, 4.0).unwrap();
    let depth = engine.undo_depth();
    let made = engine.connect_new_shape(0, &a, Direction::Right, 2).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "the shape and connector are one undo step");
    let (from, new) = (center_in_page(&engine, &a), center_in_page(&engine, &made));
    assert!(new.0 > from.0 && (new.1 - from.1).abs() < 0.02, "the ellipse is to the right and centred on the axis: {from:?} -> {new:?}");
    let connectors: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    assert!(connectors.as_array().unwrap().iter().any(|c| c["begin"]["glue"]["sheet"] == a.as_str() && c["end"]["glue"]["sheet"] == made.as_str()));
    assert!(engine.connect_new_shape(0, &a, Direction::Right, 99).is_err());
    engine.undo().unwrap();
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 1, "one undo removes both the new shape and the connector");
}
