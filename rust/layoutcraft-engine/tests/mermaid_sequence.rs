//! Mermaid sequence diagram export from the UML stencil's lifelines.
use layoutcraft_engine::Engine;

#[test]
fn lifelines_and_the_connectors_between_them_become_a_sequence_diagram() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    assert!(engine.export_mermaid_sequence(0).unwrap_err().contains("no lifelines"));
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("UML").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| {
        let m = opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("{name}: {opened}"));
        m["id"].as_str().map_or_else(|| m["id"].to_string(), str::to_string)
    };
    // dropped right to left, so the order of the participants comes from where they stand
    let shop = engine.stencil_drop(0, index, &master("Lifeline"), 6.0, 6.0).unwrap();
    let buyer = engine.stencil_drop(0, index, &master("Actor"), 2.0, 6.0).unwrap();
    engine.edit(0, 8, &format!("{shop}\nShop"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{buyer}\nBuyer"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let order = engine.add_connector(0, &buyer, None, &shop, None).unwrap();
    engine.edit(0, 8, &format!("{order}\norder; now"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let made = engine.export_mermaid_sequence(0).unwrap();
    assert!(made.text.starts_with("sequenceDiagram\n"), "{}", made.text);
    assert!(made.text.contains("actor P1 as Buyer") && made.text.contains("participant P2 as Shop"), "{}", made.text);
    assert!(made.text.contains("P1->>P2: order#59; now"), "{}", made.text);
    assert_eq!((made.nodes, made.links), (2, 1));
    // loose messages drawn between the dashed lines: read by where their ends stand, top one first
    engine.undo().unwrap();
    engine.undo().unwrap();
    use layoutcraft_engine::EndTarget;
    let (a, b) = (2.0, 6.0);
    let lower = engine.add_connector_between(0, &EndTarget::Free(b, 4.5), &EndTarget::Free(a, 4.5)).unwrap();
    let upper = engine.add_connector_between(0, &EndTarget::Free(a, 5.4), &EndTarget::Free(b, 5.4)).unwrap();
    engine.edit(0, 8, &format!("{lower}\nreceipt"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{upper}\norder"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let made = engine.export_mermaid_sequence(0).unwrap();
    let (first, second) = (made.text.find("P1->>P2: order"), made.text.find("P2->>P1: receipt"));
    assert!(first.is_some() && second.is_some() && first < second, "{}", made.text);
}
