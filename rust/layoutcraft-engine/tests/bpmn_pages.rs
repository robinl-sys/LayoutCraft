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
    let shop = written.processes().find(|p| p.id == "Process_Shop").expect("the shop's process, with the id of the file");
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

fn visio_id_of(engine: &Engine, bpmn_id: &str) -> String {
    shape_by_bpmn_id(engine, bpmn_id).visio_id.clone().unwrap()
}

#[test]
fn what_a_page_cannot_say_is_kept_from_the_file_it_was_opened_from() {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    let exported = engine.export_bpmn(0).expect("exports");
    let (written, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).expect("reads");
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    // the process keeps its id, its documentation and its extension content
    let shop = written.processes().find(|p| p.id == "Process_Shop").expect("the shop process keeps the id of the file");
    assert!(!shop.common.documentation.is_empty() && !shop.common.extension.is_empty(), "documentation and extension survive");
    // conditions, timer values, message references, default flow
    let flow = shop.content.flows().find(|f| f.condition.is_some()).expect("a flow keeps its condition");
    assert!(flow.condition.as_ref().unwrap().text.contains("stock"));
    let timer = shop.content.nodes().find(|n| n.id == "Timer_Wait").unwrap();
    let NodeKind::Event(event) = &timer.kind else { panic!() };
    assert!(matches!(&event.definitions[0].kind, EventDefinitionKind::Timer { value: Some(v), .. } if v.text == "P2D"), "{:?}", event.definitions);
    let start = shop.content.nodes().find(|n| n.id == "Start_Order").unwrap();
    let NodeKind::Event(event) = &start.kind else { panic!() };
    assert!(matches!(&event.definitions[0].kind, EventDefinitionKind::Message { message_ref: Some(m) } if m == "Message_Order"));
    let gateway = shop.content.nodes().find(|n| n.id == "Gateway_Stock").unwrap();
    assert!(matches!(&gateway.kind, NodeKind::Gateway(g) if g.default_flow.as_deref() == Some("Flow_S4")));
    assert!(written.roots.iter().any(|r| matches!(r, Root::Simple(_, s) if s.id == "Message_Order")), "the message stays");
    // an element the diagram never showed comes along; the participant's own process is the one of the file
    let customer = written.processes().find(|p| p.id == "Process_Customer").expect("customer process");
    assert!(customer.content.nodes().any(|n| n.id == "End_Customer"), "the end event the page never showed is still in the file");
    assert!(customer.content.flows().any(|f| f.id == "Flow_C3"));
    let collaboration = written.collaborations().next().unwrap();
    assert!(collaboration.message_flows.iter().any(|f| f.message_ref.as_deref() == Some("Message_Order")));
}

#[test]
fn a_shape_deleted_from_the_page_stays_deleted_in_the_file() {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    let id = visio_id_of(&engine, "Task_Check");
    engine.edit(0, 4, &id, 0.0, 0.0, 0.0, 0.0, 0).expect("deletes");
    let exported = engine.export_bpmn(0).expect("exports");
    let (written, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).expect("reads");
    let all: Vec<&str> = written.processes().flat_map(|p| p.content.nodes()).map(|n| n.id.as_str()).collect();
    assert!(!all.contains(&"Task_Check"), "{all:?}");
    assert!(all.contains(&"Task_Pack"));
    // the flows that ended at the deleted task do not come back either
    assert!(written.processes().flat_map(|p| p.content.flows()).all(|f| f.source_ref != "Task_Check" && f.target_ref != "Task_Check"));
}

#[test]
fn the_written_file_can_be_dumped_for_the_schema_check() {
    // `tools/bpmn-schema-check.sh` validates files named by this variable against the XSDs of the standard
    let Ok(dir) = std::env::var("LAYOUTCRAFT_BPMN_DUMP") else { return };
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").unwrap();
    std::fs::write(format!("{dir}/page-order-process.bpmn"), engine.export_bpmn(0).unwrap().text).unwrap();
}

#[test]
fn a_drawn_process_is_checked_and_each_finding_points_at_its_shape() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Hand").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
    let a = engine.stencil_drop(0, index, &master("Task"), 1.0, 3.0).unwrap();
    let b = engine.stencil_drop(0, index, &master("Exclusive gateway"), 3.0, 3.0).unwrap();
    let c = engine.stencil_drop(0, index, &master("End event"), 5.0, 3.0).unwrap();
    let d = engine.stencil_drop(0, index, &master("Task"), 5.0, 1.0).unwrap();
    engine.add_connector(0, &a, None, &b, None).unwrap();
    engine.add_connector(0, &b, None, &c, None).unwrap();
    engine.add_connector(0, &b, None, &d, None).unwrap();
    let issues = engine.check_bpmn(0).expect("checks");
    let about = |rule: &str, shape: &str| issues.iter().any(|i| i.rule == rule && i.shape.as_deref() == Some(shape));
    assert!(issues.iter().any(|i| i.rule == "no-start-event"), "{issues:?}");
    let unconditioned: Vec<_> = issues.iter().filter(|i| i.rule == "gateway-condition").collect();
    assert_eq!(unconditioned.len(), 2, "both ways out of the gateway lack a condition: {issues:?}");
    assert!(unconditioned.iter().all(|i| i.shape.is_some()), "each names its connector");
    assert!(about("no-outgoing", &d), "the task the flow stops at is named: {issues:?}");
    assert!(about("no-incoming", &a), "{issues:?}");
}

fn data_rows(engine: &Engine, bpmn_id: &str) -> Vec<(String, String)> {
    shape_by_bpmn_id(engine, bpmn_id).data.iter().map(|r| (r.name.clone(), r.value.clone())).collect()
}

#[test]
fn conditions_triggers_and_default_flows_are_shape_data_and_what_is_typed_there_is_written() {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    let rows = data_rows(&engine, "Timer_Wait");
    assert!(rows.contains(&("BPMN_Timer".into(), "P2D".into())) && rows.contains(&("BPMN_TimerKind".into(), "timeDuration".into())), "{rows:?}");
    assert!(data_rows(&engine, "Start_Order").contains(&("BPMN_Ref".into(), "Message_Order".into())));
    // a person changes the timer on the page, and the file says so
    let timer = shape_by_bpmn_id(&engine, "Timer_Wait").visio_id.clone().unwrap();
    engine.edit(0, 17, &format!("{timer}\n{}", serde_json::json!({"name":"BPMN_Timer","label":"BPMN_Timer","value":"P5D","type":0,"invisible":true})), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let exported = engine.export_bpmn(0).unwrap();
    let (written, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    let timer = written.processes().flat_map(|p| p.content.nodes()).find(|n| n.id == "Timer_Wait").unwrap();
    let NodeKind::Event(event) = &timer.kind else { panic!() };
    assert!(matches!(&event.definitions[0].kind, EventDefinitionKind::Timer { value: Some(v), .. } if v.text == "P5D"), "{:?}", event.definitions);
    // the default flow of the gateway is still the one of the file
    let gateway = written.processes().flat_map(|p| p.content.nodes()).find(|n| n.id == "Gateway_Stock").unwrap();
    assert!(matches!(&gateway.kind, NodeKind::Gateway(g) if g.default_flow.as_deref() == Some("Flow_S4")));
}

#[test]
fn a_condition_typed_on_a_connector_of_a_page_without_a_file_is_written() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Hand").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
    let g = engine.stencil_drop(0, index, &master("Exclusive gateway"), 2.0, 3.0).unwrap();
    let a = engine.stencil_drop(0, index, &master("Task"), 4.0, 4.0).unwrap();
    let b = engine.stencil_drop(0, index, &master("Task"), 4.0, 2.0).unwrap();
    let to_a = engine.add_connector(0, &g, None, &a, None).unwrap();
    let to_b = engine.add_connector(0, &g, None, &b, None).unwrap();
    let row = |name: &str, value: &str| serde_json::json!({"name":name,"label":name,"value":value,"type":0,"invisible":true});
    engine.edit(0, 17, &format!("{to_a}\n{}", row("BPMN_Condition", "paid")), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 17, &format!("{to_b}\n{}", row("BPMN_Default", "true")), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let (written, _) = layoutcraft_bpmn::read(engine.export_bpmn(0).unwrap().text.as_bytes()).unwrap();
    let process = written.processes().next().unwrap();
    assert!(process.content.flows().any(|f| f.condition.as_ref().is_some_and(|c| c.text == "paid")), "the condition is written");
    let gateway = process.content.nodes().find(|n| matches!(n.kind, NodeKind::Gateway(_))).unwrap();
    let NodeKind::Gateway(gateway_kind) = &gateway.kind else { unreachable!() };
    assert!(gateway_kind.default_flow.is_some(), "the flow marked as the default is the gateway's default");
    // and the check no longer asks for a condition on either way out
    assert!(engine.check_bpmn(0).unwrap().iter().all(|i| i.rule != "gateway-condition"));
}

#[test]
fn a_sub_process_without_a_diagram_is_drawn_open_around_what_it_holds_and_written_back_with_it() {
    let mut engine = Engine::new();
    let made = engine.import_bpmn(&fixture("subprocess-no-diagram.bpmn"), "Sub").expect("imports");
    assert!(made.losses.iter().all(|line| !line.contains("is not drawn")), "{:?}", made.losses);
    assert_eq!((made.shapes, made.connectors), (7, 5));
    let sub = shape_by_bpmn_id(&engine, "Sub");
    let inside = |id: &str| {
        let shape = shape_by_bpmn_id(&engine, id);
        shape.x >= sub.x && shape.y >= sub.y && shape.x + shape.w <= sub.x + sub.w && shape.y + shape.h <= sub.y + sub.h
    };
    assert!(["SubStart", "SubA", "SubB", "SubEnd"].iter().all(|id| inside(id)), "what the sub-process holds lies inside it");
    assert!(!inside("S") && !inside("E"), "the outer events are outside");
    assert!(sub.w > shape_by_bpmn_id(&engine, "SubA").w * 3.0, "it is as wide as its content");
    // no two shapes of the page overlap, except what the sub-process holds
    let shapes = &engine.document().unwrap().pages[0].shapes;
    let plain: Vec<_> = shapes.iter().filter(|s| s.data.iter().any(|r| r.name == "BPMN_Id") && !s.data.iter().any(|r| r.name == "BPMN_LabelOf") && s.visio_id != sub.visio_id).collect();
    for (k, a) in plain.iter().enumerate() {
        for b in &plain[k + 1..] {
            let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "{:?} and {:?} overlap", a.label, b.label);
        }
    }
    let (written, _) = layoutcraft_bpmn::read(engine.export_bpmn(0).unwrap().text.as_bytes()).unwrap();
    let process = written.processes().next().unwrap();
    let outer: Vec<&str> = process.content.nodes().map(|n| n.id.as_str()).collect();
    assert_eq!(outer, ["S", "Sub", "E"], "{outer:?}");
    let NodeKind::SubProcess(sub) = &process.content.nodes().find(|n| n.id == "Sub").unwrap().kind else { panic!() };
    assert_eq!(sub.content.nodes().count(), 4);
    assert_eq!(sub.content.flows().count(), 3);
}

#[test]
fn process_documentation_lists_processes_elements_lanes_and_the_diagram() {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("imports");
    let doc = engine.bpmn_documentation(0).expect("documentation");
    let html = &doc.html;
    assert!(html.starts_with("<!doctype html>"), "a standalone HTML document");
    assert!(html.contains("<svg"), "the diagram is drawn inline");
    for wanted in [
        "Order handling",
        "Customer",
        "Shop",
        "Place order",
        "Check order",
        "User task",
        "Exclusive gateway",
        "Start event",
        "End event",
        "Sequence flow",
        "Warehouse",
        "Shop / Warehouse",
        "Handles one order from the message to the shipment.",
        "Glossary",
    ] {
        assert!(html.contains(wanted), "{wanted} is in the documentation");
    }
    // the same rows as CSV, plain text
    assert!(doc.csv.starts_with("Name,Type,Pool / lane,Documentation\r\n"), "{}", doc.csv);
    assert!(doc.csv.lines().any(|line| line.starts_with("Check order,User task,") && line.contains("Shop")), "{}", doc.csv);
    // and as a workbook, which the workbook reader reads back to the same rows
    let back = layoutcraft_engine::workbook::workbook_csv(&doc.xlsx, Some("Elements")).expect("a workbook");
    assert_eq!(back.lines().count(), doc.csv.lines().count(), "{back}");
    assert!(back.starts_with("Name,Type,Pool / lane,Documentation") && back.contains("Check order,User task,"), "{back}");
    // and as a Word document: the picture, the table and no markup from the model
    let docx = engine.bpmn_documentation_docx(0).expect("a document");
    let mut package = zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("a package");
    let mut body = String::new();
    std::io::Read::read_to_string(&mut package.by_name("word/document.xml").expect("the body"), &mut body).unwrap();
    assert!(body.contains("Check order") && body.contains("Shop / Warehouse") && body.contains("r:embed") && body.contains("tblHeader"), "{body:.300}");
    assert!(body.contains("(collaboration)") && body.contains("Glossary") && body.contains("Handles one order from the message to the shipment."), "processes and glossary");
    assert!(package.by_name("word/media/diagram.png").is_ok(), "the diagram picture");
    // every XML part is well formed
    for i in 0..package.len() {
        let mut part = package.by_index(i).unwrap();
        let name = part.name().unwrap().to_string();
        if name.ends_with(".png") {
            continue;
        }
        let mut text = String::new();
        std::io::Read::read_to_string(&mut part, &mut text).unwrap();
        roxmltree::Document::parse(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    // text from the model is escaped, and the documentation of a task is in its row
    let xml = br#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t">
  <process id="P" name="Escaped &amp; process">
    <documentation>a &lt; b &amp; c</documentation>
    <task id="T" name="Do &lt;work&gt;"><documentation>node &lt;doc&gt;</documentation></task>
  </process>
</definitions>"#;
    let mut other = Engine::new();
    other.import_bpmn(xml, "Escaped").expect("imports without a diagram");
    let doc = other.bpmn_documentation(0).expect("documentation");
    assert!(doc.html.contains("Escaped &amp; process"), "the process name is escaped");
    assert!(doc.html.contains("a &lt; b &amp; c"), "process documentation is escaped");
    assert!(doc.html.contains("Do &lt;work&gt;"), "the task name is escaped");
    assert!(doc.html.contains("node &lt;doc&gt;"), "task documentation is escaped");
    assert!(!doc.html.contains("<work>"), "no raw markup from a name");
    // a name a spreadsheet would run as a formula is kept as text
    let formula = br#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t"><process id="P"><task id="T" name="=1+2, then"/></process></definitions>"#;
    let mut engine = Engine::new();
    engine.import_bpmn(formula, "Formula").expect("imports");
    let csv = engine.bpmn_documentation(0).expect("documentation").csv;
    assert!(csv.contains("\r\n\"'=1+2, then\",Task,"), "{csv}");
}
