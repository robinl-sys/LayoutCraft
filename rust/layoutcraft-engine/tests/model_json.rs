//! LayoutCraft's own model JSON (issue #296): a drawing's model opens again as a drawing, and the report says what the
//! file cannot carry. The model is not the package, so pictures, master definitions and package-only parts are not in it.
use layoutcraft_engine::Engine;

#[test]
fn a_model_json_opens_again_as_a_drawing() {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{shape}\nHello from the model"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let json = engine.json().unwrap();

    let mut reopened = Engine::default();
    let notice = reopened.open_model_json(json.as_bytes()).unwrap();
    assert!(notice.contains("1 page"), "{notice}");
    let model: serde_json::Value = serde_json::from_str(&reopened.json().unwrap()).unwrap();
    assert_eq!(model["pages"].as_array().unwrap().len(), 1);
    let shapes = model["pages"][0]["shapes"].as_array().unwrap();
    assert_eq!(shapes.len(), 1, "the shape is in the reopened drawing");
    assert_eq!(shapes[0]["label"], "Hello from the model");
}

#[test]
fn the_model_report_names_the_masters_it_cannot_carry() {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let built: serde_json::Value = serde_json::from_str(&engine.stencil_builtin().unwrap()).unwrap();
    let index = built["index"].as_u64().unwrap() as usize;
    let master = built["masters"][0]["id"].as_str().unwrap().to_string();
    engine.stencil_drop(0, index, &master, 4.0, 4.0).unwrap();
    let (pictures, masters) = engine.model_json_losses().expect("a drawing is open");
    assert_eq!(pictures, 0);
    assert!(masters >= 1, "the dropped master is a definition the model does not carry");
}

#[test]
fn a_file_that_is_not_a_model_is_refused() {
    let mut engine = Engine::default();
    assert!(engine.open_model_json(b"not json").is_err());
    assert!(engine.open_model_json(br#"{"pages": []}"#).is_err(), "a model needs at least one page");
}
