//! Reset to the master's size (issue #300): a shape placed from a stencil master goes back to the size a fresh drop would
//! have and upright, about its pin, in one undo step. Shapes drawn without a master are refused.
use layoutcraft_engine::Engine;

fn cell(sheet: &serde_json::Value, name: &str) -> f64 {
    sheet["cells"]
        .as_array()
        .and_then(|cells| cells.iter().find(|cell| cell["name"] == name))
        .and_then(|cell| cell["value"].as_str())
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or_else(|| panic!("the sheet has no value for {name}: {sheet}"))
}

fn sheet(engine: &Engine, id: &str) -> serde_json::Value {
    serde_json::from_str(&engine.shape_sheet_json(0, id).unwrap()).expect("a shape sheet")
}

#[test]
fn a_master_instance_goes_back_to_its_master_size_and_upright() {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let built: serde_json::Value = serde_json::from_str(&engine.stencil_builtin().unwrap()).unwrap();
    let index = built["index"].as_u64().unwrap() as usize;
    let master = built["masters"][0]["id"].as_str().unwrap().to_string();
    let shape = engine.stencil_drop(0, index, &master, 4.0, 4.0).unwrap();
    let before = sheet(&engine, &shape);
    let (width, height) = (cell(&before, "Width"), cell(&before, "Height"));

    // make it a different size and turn it
    engine.edit(0, 3, &shape, 3.0, 2.0, 0.5, 0.5, 0).unwrap();
    engine.edit(0, 7, &shape, 0.6, 0.0, 0.0, 0.0, 0).unwrap();
    let changed = sheet(&engine, &shape);
    assert!((cell(&changed, "Width") - width).abs() > 1e-6 && cell(&changed, "Angle").abs() > 1e-6, "the shape was changed: {changed}");
    let pin = (cell(&changed, "PinX"), cell(&changed, "PinY"));

    let depth = engine.undo_depth();
    engine.edit(0, 45, &shape, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "the reset is one undo step");
    let reset = sheet(&engine, &shape);
    assert!((cell(&reset, "Width") - width).abs() < 1e-6, "the master's width: {reset}");
    assert!((cell(&reset, "Height") - height).abs() < 1e-6, "the master's height: {reset}");
    assert!(cell(&reset, "Angle").abs() < 1e-6, "upright: {reset}");
    assert!((cell(&reset, "PinX") - pin.0).abs() < 1e-6 && (cell(&reset, "PinY") - pin.1).abs() < 1e-6, "the pin stays where it was: {reset}");
}

#[test]
fn a_shape_drawn_without_a_master_has_nothing_to_reset() {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let plain = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let depth = engine.undo_depth();
    assert!(engine.edit(0, 45, &plain, 0.0, 0.0, 0.0, 0.0, 0).is_err());
    assert_eq!(engine.undo_depth(), depth, "a refused reset writes nothing");
}
