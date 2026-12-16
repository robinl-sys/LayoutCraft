//! A list (docs/45-containers.md, "Lists"): the shapes put into it follow each other with a small gap in the list's direction, the first one stays
//! where it is, and the list is the box round them.
use layoutcraft_engine::Engine;

fn page_shape_box(engine: &Engine, id: &str) -> (f64, f64, f64, f64) {
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let s = model["pages"][0]["shapes"].as_array().unwrap().iter().find(|s| s["visioId"].as_str() == Some(id)).unwrap().clone();
    let f = |k: &str| s[k].as_f64().unwrap();
    // pixels, y down
    (f("x"), f("y"), f("x") + f("w"), f("y") + f("h"))
}

fn three() -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // scattered, of unequal sizes
    let a = engine.draw(0, 0, 1.0, 6.0, 2.0, 7.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 2.0, 7.0, 2.5).unwrap();
    let c = engine.draw(0, 0, 3.0, 4.0, 3.5, 5.5).unwrap();
    (engine, vec![a, b, c])
}

#[test]
fn a_vertical_list_stacks_its_items_under_the_first_with_a_gap() {
    let (mut engine, ids) = three();
    let first_before = page_shape_box(&engine, &ids[0]);
    let depth = engine.undo_depth();
    let list = engine.list_create(0, &ids, 2).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let boxes: Vec<_> = ids.iter().map(|id| page_shape_box(&engine, id)).collect();
    assert_eq!((boxes[0].0, boxes[0].1), (first_before.0, first_before.1), "the first item stays");
    for pair in boxes.windows(2) {
        let gap = pair[1].1 - pair[0].3; // next top minus previous bottom, pixels down
        assert!(gap > 0.0 && gap < 0.1 * 96.0, "a small gap between items: {gap}");
        assert!((pair[1].0 - boxes[0].0).abs() < 1e-6, "lined up on the first item's left edge");
    }
    // the list is the box round the items
    let round = page_shape_box(&engine, &list);
    for b in &boxes {
        assert!(round.0 <= b.0 + 1e-6 && round.1 <= b.1 + 1e-6 && round.2 >= b.2 - 1e-6 && round.3 >= b.3 - 1e-6, "{round:?} holds {b:?}");
    }
    // undo takes the list away and puts the items back
    engine.undo().unwrap();
    assert_eq!(page_shape_box(&engine, &ids[1]), (5.0 * 96.0, (8.5 - 2.5) * 96.0, 7.0 * 96.0, (8.5 - 2.0) * 96.0));
}

#[test]
fn the_four_directions_put_the_next_item_on_their_side() {
    for (direction, check) in [(0u32, "right"), (1, "left"), (2, "below"), (3, "above")] {
        let (mut engine, ids) = three();
        engine.list_create(0, &ids, direction).unwrap();
        let (a, b) = (page_shape_box(&engine, &ids[0]), page_shape_box(&engine, &ids[1]));
        let ok = match check {
            "right" => b.0 > a.2,
            "left" => b.2 < a.0,
            "below" => b.1 > a.3,
            _ => b.3 < a.1,
        };
        assert!(ok, "direction {direction}: the second item is {check} of the first: {a:?} {b:?}");
    }
    let (mut engine, ids) = three();
    assert!(engine.list_create(0, &ids, 9).is_err(), "a direction that does not exist");
    assert!(engine.list_create(0, &[], 2).is_err(), "nothing to hold");
}
