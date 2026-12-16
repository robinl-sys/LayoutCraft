//! Moving shapes to another page and changing the page size: one undo step each (todo T2-10 a and b).
use layoutcraft_engine::Engine;

fn two_pages() -> (Engine, String, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine.page_op(1, 0, 0, "Second").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    (engine, a, b)
}

fn count(engine: &Engine, page: usize) -> usize {
    engine.document().unwrap().pages[page].shapes.len()
}

fn place(engine: &Engine, page: usize, id: &str) -> (f64, f64) {
    let shape = engine.document().unwrap().pages[page].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).expect("the shape is there");
    (shape.x, shape.y)
}

#[test]
fn shapes_moved_to_another_page_keep_their_place_and_one_undo_brings_them_back() {
    let (mut engine, a, b) = two_pages();
    engine.add_connector(0, &a, None, &b, None).unwrap();
    let before = place(&engine, 0, &a);
    let depth = engine.undo_depth();
    engine.copy(0, &[b.clone()]).unwrap();
    let clipboard = engine.clipboard_count();
    let moved = engine.move_shapes_to_page(0, &[a.clone(), b.clone()], 1, false).unwrap();
    assert_eq!(moved.len(), 3, "two shapes and the connector between them");
    assert_eq!((count(&engine, 0), count(&engine, 1)), (0, 2));
    assert_eq!(place(&engine, 1, &moved[0]), before, "the same place on the new page");
    assert_eq!(engine.undo_depth(), depth + 1 + 0, "one undo step for the whole move (the copy above added none)");
    assert_eq!(engine.clipboard_count(), clipboard, "the user's clipboard is left alone");
    let connectors = |page: usize| engine.document().unwrap().pages[page].connectors.len();
    assert_eq!((connectors(0), connectors(1)), (0, 1), "the connector between them went along");

    assert!(engine.undo().unwrap());
    assert_eq!((count(&engine, 0), count(&engine, 1)), (2, 0), "one undo puts both back");
    assert!(engine.redo().unwrap());
    assert_eq!((count(&engine, 0), count(&engine, 1)), (0, 2));
}

#[test]
fn copying_to_another_page_leaves_the_originals_and_bad_requests_change_nothing() {
    let (mut engine, a, _b) = two_pages();
    engine.move_shapes_to_page(0, &[a.clone()], 1, true).unwrap();
    assert_eq!((count(&engine, 0), count(&engine, 1)), (2, 1), "Ctrl: a copy");
    let depth = engine.undo_depth();
    assert!(engine.move_shapes_to_page(0, &[a.clone()], 0, false).is_err(), "the same page");
    assert!(engine.move_shapes_to_page(0, &[a.clone()], 9, false).is_err(), "a page that is not there");
    assert!(engine.move_shapes_to_page(0, &[], 1, false).is_err(), "nothing selected");
    assert_eq!((engine.undo_depth(), count(&engine, 0), count(&engine, 1)), (depth, 2, 1), "a refused request leaves no trace");
}

#[test]
fn a_page_resized_changes_in_one_undo_step() {
    let (mut engine, ..) = two_pages();
    let width = |engine: &Engine| -> f64 { serde_json::from_str::<serde_json::Value>(&engine.page_size_json(0).unwrap()).unwrap()["w"].as_f64().unwrap() };
    let depth = engine.undo_depth();
    engine.page_op(6, 0, 0, "12,9").unwrap();
    assert!((width(&engine) - 12.0).abs() < 1e-6);
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!(engine.undo().unwrap());
    assert!((width(&engine) - 8.0).abs() < 1e-6, "one undo gives the old size back");
}
