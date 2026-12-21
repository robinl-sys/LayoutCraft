//! The built-in templates (File > New from template): each one starts a drawing with shapes and, where it makes sense, glued connectors, on US
//! Letter or A4, without an undo history.
use layoutcraft_engine::{Engine, BUILTIN_TEMPLATES};

fn counts(engine: &Engine) -> (usize, usize) {
    let page = &engine.document().unwrap().pages[0];
    (page.shapes.len(), page.connectors.len())
}

#[test]
fn every_built_in_template_makes_a_drawing_with_its_own_shapes() {
    assert!(BUILTIN_TEMPLATES.len() >= 3);
    for (id, name, _) in BUILTIN_TEMPLATES {
        let mut engine = Engine::new();
        engine.new_from_builtin(id, false).unwrap_or_else(|e| panic!("{id}: {e}"));
        let (shapes, connectors) = counts(&engine);
        assert!(shapes >= 5, "{id} has shapes ({shapes})");
        assert_eq!(engine.undo_depth(), 0, "{id}: a new drawing has nothing to undo");
        let model = serde_json::to_value(engine.document().unwrap()).unwrap();
        let labels: Vec<&str> = model["pages"][0]["shapes"].as_array().unwrap().iter().filter_map(|s| s["label"].as_str()).collect();
        assert!(labels.iter().any(|l| !l.is_empty()), "{id} ({name}) has text: {labels:?}");
        if matches!(*id, "flowchart" | "org-chart" | "network" | "cross-functional" | "basic-electrical" | "bpmn") {
            assert!(connectors >= 4, "{id} has connectors ({connectors})");
        }
        // the template survives a save and a reopen
        let bytes = engine.export().unwrap().to_vec();
        let mut again = Engine::new();
        again.open(bytes).unwrap();
        assert_eq!(counts(&again), (shapes, connectors), "{id}: saved and read again");
    }
    let mut engine = Engine::new();
    assert!(engine.new_from_builtin("no-such-template", false).is_err());
}

#[test]
fn the_page_is_a4_when_metric_and_us_letter_when_not_and_the_shapes_stay_on_it() {
    for (id, _, _) in BUILTIN_TEMPLATES {
        for (metric, width, height) in [(false, 11.0, 8.5), (true, 11.693, 8.268)] {
            let mut engine = Engine::new();
            engine.new_from_builtin(id, metric).unwrap_or_else(|e| panic!("{id}: {e}"));
            let model = serde_json::to_value(engine.document().unwrap()).unwrap();
            let shapes = model["pages"][0]["shapes"].as_array().unwrap();
            for s in shapes {
                let f = |k: &str| s[k].as_f64().unwrap_or(0.0);
                // a shape turned a quarter turn (the pool's and lanes' titles) sits on the page by its turned bounds
                let quarter = (f("rot").abs() % 180.0 - 90.0).abs() < 1.0;
                let (w, h) = if quarter { (f("h"), f("w")) } else { (f("w"), f("h")) };
                let (x, y) = (f("x") + f("w") / 2.0 - w / 2.0, f("y") + f("h") / 2.0 - h / 2.0);
                assert!(x >= -1.0 && y >= -1.0 && x + w <= width * 96.0 + 1.0 && y + h <= height * 96.0 + 1.0, "{id}: a shape inside the {width} x {height} page: {s}");
            }
        }
    }
}

#[test]
fn the_bpmn_template_is_a_pool_with_two_lanes_that_exports_as_bpmn() {
    for (metric, width, height) in [(false, 11.0, 8.5), (true, 11.693, 8.268)] {
        let mut engine = Engine::new();
        engine.new_from_builtin("bpmn", metric).unwrap_or_else(|e| panic!("{e}"));
        let page = &engine.document().unwrap().pages[0];
        assert_eq!(page.connectors.len(), 6, "an order is checked, approved or rejected, packed and shipped");
        let ids: Vec<&str> = page.shapes.iter().flat_map(|s| s.data.iter().filter(|r| r.name == "BPMN_Id").map(|r| r.value.as_str())).collect();
        for wanted in ["Participant_Starter", "Lane_Sales", "Lane_Warehouse", "Start_Received", "Task_Check", "Gateway_Approved", "End_Rejected", "Task_Pack", "Task_Ship", "End_Shipped"] {
            assert!(ids.contains(&wanted), "{wanted} is on the page: {ids:?}");
        }
        let issues = engine.check_bpmn(0).unwrap_or_else(|e| panic!("{e}"));
        assert!(issues.is_empty(), "the starter passes the process checks: {issues:?}");
        // it stays the size the template chose
        let size: serde_json::Value = serde_json::from_str(&engine.page_size_json(0).unwrap()).unwrap();
        assert!((size["w"].as_f64().unwrap() - width).abs() < 0.01 && (size["h"].as_f64().unwrap() - height).abs() < 0.01, "{size}");
        // it is a BPMN drawing: the pool, its lanes and the flows come back from an export
        let exported = engine.export_bpmn(0).unwrap_or_else(|e| panic!("{e}"));
        let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
        let collaboration = defs.collaborations().next().expect("a collaboration");
        assert_eq!(collaboration.participants.len(), 1);
        assert_eq!(collaboration.participants[0].name.as_deref(), Some("Order handling"));
        let process = defs.processes().next().expect("a process");
        let lanes: Vec<&str> = process.content.lane_sets[0].lanes.iter().filter_map(|l| l.name.as_deref()).collect();
        assert_eq!(lanes, vec!["Sales", "Warehouse"]);
        assert_eq!(process.content.nodes().count(), 7);
        assert!(process.content.nodes().any(|n| n.id == "Task_Pack" && n.name.as_deref() == Some("Pack goods")));
        assert!(process.content.nodes().any(|n| n.id == "Gateway_Approved" && n.name.as_deref() == Some("Approved?")));
    }
}
