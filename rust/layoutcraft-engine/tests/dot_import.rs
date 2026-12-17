//! A Graphviz DOT graph drawn on a new page (docs/48-features.md): nodes, glued connectors, one undo step.
use layoutcraft_engine::Engine;

#[test]
fn a_dot_graph_becomes_a_page_of_shapes_and_connectors_in_one_undo_step() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let depth = engine.undo_depth();
    let done = engine.import_dot("digraph { rankdir=TB; Start -> Check; Check -> Done [label=yes]; Check -> Start [label=no]; Check [shape=diamond] }", "Flow").unwrap();
    assert_eq!((done.nodes, done.connectors), (3, 3));
    assert_eq!(engine.undo_depth(), depth + 1);
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let page = &model["pages"][done.page];
    assert_eq!(page["name"], "Flow");
    let texts: Vec<String> = page["shapes"].as_array().unwrap().iter().map(|s| s["label"].as_str().unwrap_or("").to_string()).collect();
    for wanted in ["Start", "Check", "Done"] {
        assert!(texts.iter().any(|t| t == wanted), "{texts:?}");
    }
    assert!(page["connectors"].as_array().unwrap().iter().all(|c| c["from"]["shapeId"].is_string() && c["to"]["shapeId"].is_string()), "every connector is glued");
    assert!(engine.import_dot("not dot", "Bad").is_err());
    assert_eq!(engine.undo_depth(), depth + 1, "a refused text changes nothing");
    engine.undo().unwrap();
    assert_eq!(engine.page_count(), Some(1));
}
