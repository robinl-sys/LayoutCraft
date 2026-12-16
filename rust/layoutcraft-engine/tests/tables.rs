//! A table is a group of rectangles (Visio has no table object of its own): the cells sit in a grid, hold their texts, the header row is marked,
//! and the whole thing is one undo step.
use layoutcraft_engine::Engine;

#[test]
fn a_table_is_a_grid_of_cells_in_one_group_and_one_undo_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let shapes_before = engine.document().unwrap().pages[0].shapes.len();
    let depth = engine.undo_depth();
    let texts = vec![vec!["Name".to_string(), "Role".to_string()], vec!["Ada".to_string(), "CEO".to_string()], vec!["Bo".to_string()]];
    let group = engine.table_create(0, 1.0, 7.0, 3, 2, 1.5, 0.4, true, &texts).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let shapes = model["pages"][0]["shapes"].as_array().unwrap();
    assert_eq!(shapes.len(), shapes_before + 6, "six cells");
    let cell = |text: &str| shapes.iter().find(|s| s["label"].as_str() == Some(text)).unwrap_or_else(|| panic!("a cell says {text}")).clone();
    let (name, role, ada, ceo) = (cell("Name"), cell("Role"), cell("Ada"), cell("CEO"));
    let f = |s: &serde_json::Value, k: &str| s[k].as_f64().unwrap();
    assert!(f(&role, "x") > f(&name, "x") && (f(&role, "y") - f(&name, "y")).abs() < 1e-6, "columns run to the right, in one row");
    assert!(f(&ada, "y") > f(&name, "y") && (f(&ada, "x") - f(&name, "x")).abs() < 1e-6, "rows run downward (pixels y down), in one column");
    assert!((f(&ceo, "x") - f(&role, "x")).abs() < 1e-6);
    assert!((f(&name, "w") - 1.5 * 96.0).abs() < 1e-6 && (f(&name, "h") - 0.4 * 96.0).abs() < 1e-6, "the cell size is the one given");
    assert_ne!(name["fill"], ada["fill"], "the header row looks different");
    assert!(shapes.iter().filter(|s| s["group"].is_object()).count() >= 6, "the cells are members of a group");
    assert!(!group.is_empty());
    engine.undo().unwrap();
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), shapes_before, "one undo takes the table away");
    assert!(engine.table_create(0, 1.0, 7.0, 0, 2, 1.0, 0.4, false, &[]).is_err());
    assert!(engine.table_create(0, 1.0, 7.0, 30, 30, 1.0, 0.4, false, &[]).is_err(), "more than 400 cells");
}
