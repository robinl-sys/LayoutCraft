//! Select > By layer and By master: which shapes on the page itself the engine names. Runs without the private corpus.
use layoutcraft_engine::Engine;

#[test]
fn shapes_are_found_by_their_layer_and_by_their_master() {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let alone = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let other = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    let inner = engine.draw(0, 0, 5.0, 1.0, 6.0, 2.0).unwrap();
    let beside = engine.draw(0, 0, 7.0, 1.0, 8.0, 2.0).unwrap();
    let group = engine.group_op(0, 0, &format!("{inner}\n{beside}")).unwrap();
    engine.page_op(7, 0, 0, "Walls").unwrap();
    // the shape on its own and a shape inside the group go on the layer
    engine.edit(0, 16, &format!("{alone}\n{inner}"), 0.0, 0.0, 0.0, 0.0, 1).unwrap();
    assert_eq!(engine.shapes_by(0, None, Some(0)).unwrap(), [alone.clone(), group.clone()], "the group is on the layer through its part");
    assert!(engine.shapes_by(0, None, Some(1)).unwrap().is_empty(), "no shape is on a layer the page does not have");

    // two shapes made from one master, one shape drawn without
    let made: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let stencil = made["index"].as_u64().unwrap() as usize;
    let master: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(stencil, 0, &[other.clone()], "Box").unwrap()).unwrap();
    let master = master["id"].as_str().unwrap().to_string();
    let first = engine.stencil_drop(0, stencil, &master, 2.0, 5.0).unwrap();
    let second = engine.stencil_drop(0, stencil, &master, 5.0, 5.0).unwrap();
    let used: serde_json::Value = serde_json::from_str(&engine.page_masters_json(0).unwrap()).unwrap();
    let used = used.as_array().unwrap();
    assert_eq!(used.len(), 1, "{used:?}");
    assert_eq!((used[0]["name"].as_str(), used[0]["count"].as_u64()), (Some("Box"), Some(2)), "{used:?}");
    let in_drawing = used[0]["id"].as_str().unwrap();
    assert_eq!(engine.shapes_by(0, Some(in_drawing), None).unwrap(), [first, second]);
    assert!(engine.shapes_by(0, Some("no such master"), None).unwrap().is_empty());
}
