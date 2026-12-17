//! BPMN 2.0 files drawn as pages and written back (docs/72-bpmn.md): the self-authored fixtures of `fixtures/public/bpmn`.
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../fixtures/public/bpmn/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn shape_by_bpmn_id<'a>(engine: &'a Engine, id: &str) -> &'a layoutcraft_model::Shape {
    engine.document().unwrap().pages[0].shapes.iter().find(|s| s.data.iter().any(|row| row.name == "BPMN_Id" && row.value == id) && !s.data.iter().any(|row| row.name == "BPMN_LabelOf")).unwrap_or_else(|| panic!("no shape for {id}"))
}

#[test]
fn a_file_with_a_diagram_is_drawn_where_the_diagram_puts_it() {
    let mut engine = Engine::new();
    let made = engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    assert!(made.shapes >= 17 && made.connectors == 5, "{made:?}");
    let pool = shape_by_bpmn_id(&engine, "Participant_Shop");
    let lane = shape_by_bpmn_id(&engine, "Lane_Warehouse");
    let task = shape_by_bpmn_id(&engine, "Task_Pack");
    let start = shape_by_bpmn_id(&engine, "Start_Order");
    let inside = |inner: &layoutcraft_model::Shape, outer: &layoutcraft_model::Shape| inner.x >= outer.x - 0.5 && inner.y >= outer.y - 0.5 && inner.x + inner.w <= outer.x + outer.w + 0.5 && inner.y + inner.h <= outer.y + outer.h + 0.5;
    assert!(inside(lane, pool), "a lane is inside its pool");
    assert!(inside(task, lane), "the task is in the lane the file puts it in");
    assert!(!inside(start, lane), "the start event is in the other lane");
    assert!(task.w > start.w * 2.0, "a task is wider than an event");
    // the size comes from the diagram, whatever the master's own size is
    assert!((task.w - 100.0).abs() < 0.6 && (task.h - 80.0).abs() < 0.6, "{} x {}", task.w, task.h);
    let names: Vec<&str> = engine.document().unwrap().pages[0].shapes.iter().map(|s| s.label.as_str()).collect();
    for wanted in ["Check order", "Order arrives", "Shop", "Warehouse", "In stock?"] {
        assert!(names.contains(&wanted), "{wanted} is on the page: {names:?}");
    }
    let said = made.losses.join(" | ");
    assert!(said.contains("fixture-extension"), "the extension content is reported: {said}");
    assert!(said.contains("routed again"), "{said}");
}

#[test]
fn a_file_without_a_diagram_is_laid_out_in_columns() {
    let mut engine = Engine::new();
    let made = engine.import_bpmn(&fixture("minimal-no-diagram.bpmn"), "Minimal").expect("imports");
    assert_eq!((made.shapes, made.connectors), (3, 2));
    assert!(made.losses.iter().any(|line| line.contains("laid out automatically")), "{:?}", made.losses);
    let (s, t, e) = (shape_by_bpmn_id(&engine, "s"), shape_by_bpmn_id(&engine, "t"), shape_by_bpmn_id(&engine, "e"));
    assert!(s.x + s.w < t.x && t.x + t.w < e.x, "left to right in the order of the flow");
}

#[test]
fn a_file_that_is_not_bpmn_or_has_nothing_to_draw_is_refused_in_words() {
    let mut engine = Engine::new();
    assert!(engine.import_bpmn(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>", "x").unwrap_err().contains("not a BPMN 2.0 file"));
    let empty = br#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t"><process id="p"/></definitions>"#;
    assert!(engine.import_bpmn(empty, "x").unwrap_err().contains("nothing to draw"));
}

#[test]
fn the_page_is_written_back_as_the_same_process() {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    let exported = engine.export_bpmn(0).expect("exports");
    let (written, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).expect("the written file reads");
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Repaired), 0, "{:?}", report.findings);
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    let (original, _) = layoutcraft_bpmn::read(&fixture("order-process.bpmn")).unwrap();
    // the fixture's diagram has no shape for the customer's end event, so the page does not have it either (and the import said so)
    let mut again = Engine::new();
    let made = again.import_bpmn(&fixture("order-process.bpmn"), "Orders").unwrap();
    assert!(made.losses.iter().any(|line| line.contains("does not show") && line.contains("End_Customer")), "{:?}", made.losses);
    // the same elements, with the same names, in the same pools and lanes
    let nodes = |defs: &Definitions| -> Vec<(String, Option<String>, String)> {
        let mut all: Vec<_> = defs.processes().flat_map(|p| p.content.nodes()).filter(|n| n.id != "End_Customer").map(|n| (n.id.clone(), n.name.clone(), layoutcraft_bpmn::notation::master_name(&layoutcraft_bpmn::notation::spec_of(n, None, None).0))).collect();
        all.sort();
        all
    };
    assert_eq!(nodes(&original), nodes(&written), "every flow node comes back with its name and its notation");
    let collaboration = written.collaborations().next().expect("a collaboration");
    assert_eq!(collaboration.participants.len(), 2);
    assert_eq!(collaboration.participants[0].name.as_deref(), Some("Customer"));
    assert!(collaboration.message_flows.iter().any(|f| f.id == "MessageFlow_Order" && f.source_ref == "Task_Place" && f.target_ref == "Start_Order"), "{:?}", collaboration.message_flows);
    let shop = written.processes().find(|p| p.id == "Process_Participant_Shop").expect("the shop's process");
    let lanes: Vec<(&str, Vec<&str>)> = shop.content.lane_sets[0].lanes.iter().map(|l| (l.name.as_deref().unwrap_or(""), l.flow_node_refs.iter().map(String::as_str).collect())).collect();
    assert_eq!(lanes[0].0, "Sales");
    assert!(lanes[0].1.contains(&"Task_Check") && lanes[0].1.contains(&"Gateway_Stock"), "{lanes:?}");
    assert!(lanes[1].1.contains(&"Task_Pack"), "{lanes:?}");
    // the boundary event is attached to its task again, and is not interrupting
    let timer = shop.content.nodes().find(|n| n.id == "Timer_Wait").unwrap();
    match &timer.kind {
        NodeKind::Event(event) => {
            assert_eq!(event.attached_to.as_deref(), Some("Task_Pack"));
            assert_eq!(event.cancel_activity, Some(false));
        }
        other => panic!("{other:?}"),
    }
    // the flows the page shows are the flows of the file that the diagram had edges for
    let flows: Vec<&str> = written.processes().flat_map(|p| p.content.flows()).map(|f| f.id.as_str()).collect();
    for wanted in ["Flow_C1", "Flow_C2", "Flow_S1", "Flow_S3"] {
        assert!(flows.contains(&wanted), "{wanted}: {flows:?}");
    }
    // the diagram keeps the pool before its lanes (the drawing order) and has bounds for every shape
    let diagram = &written.diagrams[0];
    let shape_ids: Vec<&str> = diagram.plane.items.iter().filter_map(|i| if let DiItem::Shape(s) = i { s.bpmn_element.as_deref() } else { None }).collect();
    let at = |id: &str| shape_ids.iter().position(|s| *s == id).unwrap_or_else(|| panic!("{id}"));
    assert!(at("Participant_Shop") < at("Lane_Sales"));
    assert!(diagram.plane.items.iter().any(|i| matches!(i, DiItem::Edge(e) if e.bpmn_element.as_deref() == Some("Flow_S3") && e.waypoints.len() >= 2)));
    assert!(exported.notes.iter().all(|note| !note.is_empty()));
}

#[test]
fn a_page_of_the_stencil_without_any_import_can_be_written() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Hand").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
    let a = engine.stencil_drop(0, index, &master("Start event message"), 1.0, 3.0).unwrap();
    let b = engine.stencil_drop(0, index, &master("User task, parallel multi-instance"), 3.0, 3.0).unwrap();
    let c = engine.stencil_drop(0, index, &master("End event terminate"), 5.0, 3.0).unwrap();
    engine.add_connector(0, &a, None, &b, None).unwrap();
    engine.add_connector(0, &b, None, &c, None).unwrap();
    let exported = engine.export_bpmn(0).expect("exports");
    let (defs, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    let process = defs.processes().next().expect("a process");
    let kinds: Vec<String> = process.content.nodes().map(|n| layoutcraft_bpmn::notation::master_name(&layoutcraft_bpmn::notation::spec_of(n, None, None).0)).collect();
    assert_eq!(kinds, ["Start event message", "User task, parallel multi-instance", "End event terminate"]);
    assert_eq!(process.content.flows().count(), 2);
    let flow = process.content.flows().next().unwrap();
    assert_eq!(process.content.nodes().next().unwrap().outgoing, std::slice::from_ref(&flow.id), "the node lists its outgoing flow");
}
