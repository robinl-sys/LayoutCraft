//! Todo T2-03: Mermaid flowchart text on a new page, one undo step, with a loss report.
use layoutcraft_engine::Engine;

fn blank() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine
}

const TEXT: &str = "flowchart TD\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Go]\n  B -->|no| D[Stop]\n  C --> E((End))\n  D --> E\n  classDef x fill:#f00";

#[test]
fn a_flowchart_becomes_a_new_page_in_one_undo_step() {
    let mut engine = blank();
    let before = engine.export().unwrap().to_vec();
    let depth = engine.undo_depth();
    let made = engine.import_mermaid(TEXT, "Flow").unwrap();
    assert_eq!((made.page, made.nodes, made.connectors), (1, 5, 5));
    assert!(made.losses.iter().any(|l| l.contains("classDef")), "{:?}", made.losses);
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let page = &engine.document().unwrap().pages[1];
    assert_eq!((page.name.as_str(), page.shapes.iter().filter(|s| !s.label.is_empty()).count()), ("Flow", 5), "five labelled nodes");
    assert_eq!(page.connectors.len(), 5);
    let mut said: Vec<&str> = page.connectors.iter().map(|c| c.label.as_str()).filter(|l| !l.is_empty()).collect();
    said.sort();
    assert_eq!(said, ["no", "yes"], "the two labelled links keep their text");
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 0, "the first page is left alone");
    assert!(engine.undo().unwrap());
    assert_eq!(engine.export().unwrap().to_vec(), before, "undo takes the page and all of it back");
}

#[test]
fn a_node_sits_in_a_later_layer_than_the_nodes_that_point_at_it() {
    let mut engine = blank();
    let made = engine.import_mermaid(TEXT, "Flow").unwrap();
    let page = &engine.document().unwrap().pages[made.page];
    let y = |label: &str| page.shapes.iter().find(|s| s.label == label).unwrap().y;
    // the model's y runs down
    assert!(y("Start") < y("Ok?") && y("Ok?") < y("Go") && y("Go") < y("End"), "top to bottom");
    assert!((y("Go") - y("Stop")).abs() < 1e-6, "Go and Stop share a layer");
}

#[test]
fn left_to_right_runs_along_x() {
    let mut engine = blank();
    let made = engine.import_mermaid("graph LR\nA --> B --> C", "LR").unwrap();
    let page = &engine.document().unwrap().pages[made.page];
    let x = |label: &str| page.shapes.iter().find(|s| s.label == label).unwrap().x;
    assert!(x("A") < x("B") && x("B") < x("C"));
}

#[test]
fn subgraphs_are_drawn_as_titled_frames_behind_their_nodes() {
    let mut engine = blank();
    let made = engine.import_mermaid("flowchart TD\nsubgraph outer[Outer]\nA --> B\nsubgraph inner[Inner]\nC\nend\nend\nD", "Groups").unwrap();
    assert!(!made.losses.iter().any(|l| l.contains("subgraph")), "subgraphs are drawn: {:?}", made.losses);
    let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
    let shapes = model["pages"][made.page]["shapes"].as_array().unwrap();
    let at = |label: &str| shapes.iter().position(|shape| shape["label"].as_str() == Some(label)).unwrap_or_else(|| panic!("no {label} in {shapes:?}"));
    let (outer, inner, a, b, c, d) = (at("Outer"), at("Inner"), at("A"), at("B"), at("C"), at("D"));
    assert!(outer < inner && inner < a && outer < b && inner < c && outer < d, "frames come before the nodes they hold");
    let holds = |frame: usize, node: usize| {
        let (f, n) = (&shapes[frame], &shapes[node]);
        for key in ["x", "y"] {
            assert!(f[key].as_f64().unwrap() <= n[key].as_f64().unwrap() + 1e-6, "{f} does not hold {n}");
        }
        let (fw, fh, nw, nh) = (f["w"].as_f64().unwrap(), f["h"].as_f64().unwrap(), n["w"].as_f64().unwrap(), n["h"].as_f64().unwrap());
        assert!(f["x"].as_f64().unwrap() + fw >= n["x"].as_f64().unwrap() + nw - 1e-6, "{f} does not hold {n} on the right");
        assert!(f["y"].as_f64().unwrap() + fh >= n["y"].as_f64().unwrap() + nh - 1e-6, "{f} does not hold {n} at the bottom");
    };
    for node in [a, b, c] {
        holds(outer, node);
    }
    holds(inner, c);
    holds(outer, inner);
    assert!(shapes[outer]["w"].as_f64().unwrap() > shapes[inner]["w"].as_f64().unwrap(), "the outer frame surrounds the inner one");
}

#[test]
fn bad_text_adds_nothing_and_says_why() {
    let mut engine = blank();
    let before = engine.export().unwrap().to_vec();
    assert!(engine.import_mermaid("sequenceDiagram\nA->>B: x", "x").is_err());
    assert_eq!(engine.export().unwrap().to_vec(), before);
    assert_eq!(engine.page_count(), Some(1));
}
