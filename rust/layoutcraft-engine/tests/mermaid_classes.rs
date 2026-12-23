//! Mermaid class diagram export from the UML stencil's classes.
use layoutcraft_engine::Engine;

#[test]
fn classes_their_members_and_relations_become_a_class_diagram() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    assert!(engine.export_mermaid_classes(0).unwrap_err().contains("no classes"));
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("UML").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| {
        let m = opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("{name}: {opened}"));
        m["id"].as_str().map_or_else(|| m["id"].to_string(), str::to_string)
    };
    let base = engine.stencil_drop(0, index, &master("Interface"), 3.0, 7.0).unwrap();
    let car = engine.stencil_drop(0, index, &master("Class"), 3.0, 4.0).unwrap();
    engine.edit(0, 8, &format!("{base}\nVehicle\ndrive()"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{car}\nCar\n---\n+wheels: int"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    // a hollow triangle at the end: the car is a kind of vehicle
    engine.set_connector_ends(layoutcraft_engine::ConnectorEnds { begin: 0, end: 14, begin_size: 2, end_size: 2 });
    engine.add_connector(0, &car, None, &base, None).unwrap();
    let made = engine.export_mermaid_classes(0).unwrap();
    for wanted in ["classDiagram\n", "class C1[\"Vehicle\"]", "<<interface>> C1", "C1 : drive()", "class C2[\"Car\"]", "C2 : +wheels: int"] {
        assert!(made.text.contains(wanted), "{wanted}: {}", made.text);
    }
    assert!(made.text.contains("  C2 --|> C1"), "the car inherits from the vehicle: {}", made.text);
    assert_eq!((made.nodes, made.links), (2, 1));
    assert!(!made.text.contains("---"), "the divider line of the text is not a member: {}", made.text);
}
