//! The stencils that ship with the product open from the engine by name, once, and cannot be changed in place.
use layoutcraft_engine::Engine;

#[test]
fn every_shipped_stencil_opens_once_with_its_masters_and_is_read_only() {
    let mut engine = Engine::new();
    let names = engine.bundled_stencil_names();
    assert!(names.len() >= 5 && names.iter().any(|name| name == "Basic shapes") && names.iter().any(|name| name == "Network"), "{names:?}");
    for name in &names {
        let first: serde_json::Value = serde_json::from_str(&engine.stencil_bundled(name).unwrap()).unwrap();
        let again: serde_json::Value = serde_json::from_str(&engine.stencil_bundled(name).unwrap()).unwrap();
        assert_eq!(first["index"], again["index"], "{name}: opened once");
        assert!(first["masters"].as_array().is_some_and(|masters| masters.len() >= 10), "{name}: {first}");
        assert!(!engine.stencil_writable(first["index"].as_u64().unwrap() as usize), "{name}: a shipped stencil is read only");
    }
    assert!(engine.stencil_bundled("Nothing").is_err());
}

#[test]
fn a_shape_of_a_shipped_stencil_drops_into_a_drawing() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("Network").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let server = opened["masters"].as_array().unwrap().iter().find(|master| master["name"] == "Server").expect("a Server master");
    let shape = engine.stencil_drop(0, index, server["id"].as_str().unwrap(), 4.0, 4.0).unwrap();
    assert!(engine.document().unwrap().pages[0].shapes.iter().any(|s| s.visio_id.as_deref() == Some(shape.as_str())));
}
