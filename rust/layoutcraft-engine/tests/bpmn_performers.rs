//! BPMN performers and resources (BP-79): definitions, process and activity assignments, `.bpmn` resource roles, save/reopen,
//! documentation outputs, undo and refusals.
use layoutcraft_engine::bpmn_performers::{PerformerKind, PerformersPage};
use layoutcraft_engine::Engine;
use serde_json::{json, Value};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpmn").join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn order_page() -> Engine {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("the fixture imports");
    engine
}

fn shape_of(page: &PerformersPage, id: &str) -> String {
    page.elements.iter().find(|element| element.id == id).and_then(|element| element.shape.clone()).unwrap_or_else(|| panic!("no drawn shape for {id}"))
}

fn performers(engine: &Engine) -> PerformersPage {
    engine.bpmn_performers_page(0).unwrap()
}

#[test]
fn performers_are_defined_assigned_exported_reopened_documented_and_removed() {
    let mut engine = order_page();
    let page = performers(&engine);
    assert!(page.definitions.is_empty() && page.default_resources.is_empty());
    assert!(page.processes.iter().any(|process| process.id == "Process_Shop" && process.performers.is_empty()), "{:?}", page.processes);
    let task = shape_of(&page, "Task_Check");
    assert!(page.elements.iter().any(|element| element.id == "Task_Check" && element.activity && element.performers.is_empty()));
    assert!(page.elements.iter().any(|element| element.id == "Gateway_Stock" && !element.activity));
    let task_pack = shape_of(&page, "Task_Pack");

    // definitions: role and entity, unique names, kind validated, update by id
    let depth = engine.undo_depth();
    let role: Value = serde_json::from_str(&engine.define_bpmn_performer(&json!({"name":"Buyer","kind":"role","description":"Places orders"})).unwrap()).unwrap();
    assert_eq!(role["id"], "perf_1");
    assert_eq!(role["kind"], "role");
    assert_eq!(engine.undo_depth(), depth + 1);
    let entity: Value = serde_json::from_str(&engine.define_bpmn_performer(&json!({"name":"Warehouse","kind":"entity","description":"Stores goods"})).unwrap()).unwrap();
    assert_eq!(entity["id"], "perf_2");
    let before_refusal = engine.undo_depth();
    assert!(engine.define_bpmn_performer(&json!({"name":"buyer","kind":"role"})).is_err(), "names are unique without case");
    assert!(engine.define_bpmn_performer(&json!({"name":"Team","kind":"group"})).is_err(), "kind must be role or entity");
    assert_eq!(engine.undo_depth(), before_refusal, "a refused definition changes nothing");
    let renamed: Value = serde_json::from_str(&engine.define_bpmn_performer(&json!({"id":"perf_1","name":"Senior Buyer","kind":"role","description":"Places and approves orders"})).unwrap()).unwrap();
    assert_eq!(renamed["id"], "perf_1");
    assert_eq!(renamed["name"], "Senior Buyer");
    let page = performers(&engine);
    assert_eq!(page.definitions.len(), 2);
    assert_eq!(page.default_resources, page.definitions, "the definitions are also the default simulation resources");

    // process and activity assignments; refusals change nothing
    let depth = engine.undo_depth();
    engine.set_bpmn_process_performers(0, Some("Process_Shop"), &["perf_1".into(), "perf_2".into()]).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    engine.set_bpmn_element_performers(0, &task, &["perf_1".into()]).unwrap();
    assert_eq!(engine.undo_depth(), depth + 2);
    let page = performers(&engine);
    assert_eq!(page.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_1", "perf_2"]);
    assert_eq!(page.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1"]);
    let before_refusal = engine.undo_depth();
    assert!(engine.set_bpmn_element_performers(0, &shape_of(&page, "Gateway_Stock"), &["perf_1".into()]).is_err(), "a gateway is not an activity");
    assert!(engine.set_bpmn_element_performers(0, &task, &["perf_9".into()]).is_err(), "unknown performer");
    assert!(engine.set_bpmn_process_performers(0, Some("No_Process"), &["perf_1".into()]).is_err());
    assert_eq!(engine.undo_depth(), before_refusal, "a refused assignment changes nothing");

    // one batch edits process and element in one undo step; a refused batch changes nothing
    let depth = engine.undo_depth();
    engine.apply_bpmn_performer_edits(0, &json!({"processId":"Process_Shop","processPerformers":["perf_2"],"shape":task,"elementPerformers":["perf_1","perf2?"]})).unwrap_err();
    assert_eq!(engine.undo_depth(), depth, "an unknown id refuses the whole batch");
    engine.apply_bpmn_performer_edits(0, &json!({"processId":"Process_Shop","processPerformers":["perf_2"],"shape":task,"elementPerformers":["perf_1","perf_2"]})).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "process and activity assignments are one undo step");
    let page = performers(&engine);
    assert_eq!(page.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_2"]);
    assert_eq!(page.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1", "perf_2"]);
    engine.undo().unwrap();
    let page = performers(&engine);
    assert_eq!(page.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_1", "perf_2"]);
    assert_eq!(page.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1"]);
    engine.apply_bpmn_performer_edits(0, &json!({"processId":"Process_Shop","processPerformers":["perf_2"],"shape":task,"elementPerformers":["perf_1","perf_2"]})).unwrap();

    // the documentation outputs show performers on processes and in the elements table
    let doc = engine.bpmn_documentation(0).unwrap();
    assert!(doc.html.contains("<th>Performers</th>") && doc.html.contains("Senior Buyer (Role)") && doc.html.contains("Warehouse (Entity)"), "{:.600}", doc.html);
    assert!(doc.html.contains("Performers: Warehouse (Entity)"), "the process line lists its performer: {:.600}", doc.html);
    assert!(doc.csv.starts_with("Name,Type,Pool / lane,Documentation,Performers\r\n"), "{}", doc.csv.lines().next().unwrap());
    let line = doc.csv.lines().find(|line| line.contains("Check order")).unwrap();
    assert!(line.contains("Senior Buyer (Role), Warehouse (Entity)"), "{line}");
    assert!(doc.xlsx.starts_with(b"PK"));
    assert!(engine.bpmn_documentation_docx(0).unwrap().starts_with(b"PK"));

    // saved .vsdx and reopened: metadata definitions and assignments, and the activity row
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let saved = performers(&reopened);
    assert_eq!(saved.definitions.len(), 2);
    assert_eq!(saved.definitions[0].kind, PerformerKind::Role);
    assert_eq!(saved.definitions[1].kind, PerformerKind::Entity);
    assert_eq!(saved.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_2"]);
    assert_eq!(saved.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1", "perf_2"]);

    // exported .bpmn: standard resource roots and performer references, kind in lcd:kind, description as documentation
    let exported = engine.export_bpmn(0).unwrap();
    assert!(exported.text.contains("resource id=\"perf_1\"") && exported.text.contains("resourceRef") && exported.text.contains("lcd:kind=\"role\""), "{:.900}", exported.text);
    let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    let resources: Vec<&layoutcraft_bpmn::xml::Element> = defs
        .roots
        .iter()
        .filter_map(|root| match root {
            layoutcraft_bpmn::model::Root::Other(element) if element.name.local == "resource" => Some(element),
            _ => None,
        })
        .collect();
    assert_eq!(resources.len(), 2, "{resources:?}");
    assert_eq!(resources[0].attr("id"), Some("perf_1"));
    assert_eq!(resources[0].attr("name"), Some("Senior Buyer"));
    assert!(resources[0].elements().any(|child| child.name.local == "documentation" && child.text() == "Places and approves orders"));
    let process = defs.processes().find(|process| process.id == "Process_Shop").unwrap();
    let process_refs: Vec<String> = process.content.tail.iter().filter_map(|element| element.elements().find(|child| child.name.local == "resourceRef").map(|child| child.text().trim().to_string())).collect();
    assert_eq!(process_refs, ["perf_2"], "process performers become performer elements in the process tail");
    let node = process.content.nodes().find(|node| node.id == "Task_Check").unwrap();
    let activity_refs: Vec<String> = node.kind.activity().unwrap().resources.iter().filter_map(|element| element.elements().find(|child| child.name.local == "resourceRef").map(|child| child.text().trim().to_string())).collect();
    assert_eq!(activity_refs, ["perf_1", "perf_2"], "activity performers become performer elements on the activity");

    // import the exported .bpmn into a fresh drawing: resources and assignments come back
    let mut imported = Engine::new();
    imported.import_bpmn(exported.text.as_bytes(), "Roundtrip").unwrap();
    let back = imported.bpmn_performers_page(0).unwrap();
    assert_eq!(back.definitions.len(), 2, "{:?}", back.definitions);
    assert_eq!(back.definitions[0].name, "Senior Buyer");
    assert_eq!(back.definitions[0].description, "Places and approves orders");
    assert_eq!(back.definitions[1].kind, PerformerKind::Entity);
    assert_eq!(back.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_2"]);
    assert_eq!(back.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1", "perf_2"]);

    // clearing an assignment and removing a definition are one undo step each; undo brings everything back
    let task_shape = shape_of(&back, "Task_Check");
    let depth = engine.undo_depth();
    engine.set_bpmn_element_performers(0, &task, &[]).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!(performers(&engine).elements.iter().find(|element| element.id == "Task_Check").unwrap().performers.is_empty());
    let exported = engine.export_bpmn(0).unwrap();
    let (defs, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    assert!(defs.processes().find(|process| process.id == "Process_Shop").unwrap().content.nodes().find(|node| node.id == "Task_Check").unwrap().kind.activity().unwrap().resources.iter().all(|element| element.elements().all(|child| child.name.local != "resourceRef")), "cleared performers are not exported");
    engine.undo().unwrap();
    assert_eq!(performers(&engine).elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1", "perf_2"]);

    let depth = engine.undo_depth();
    let removed = engine.remove_bpmn_performer("Senior Buyer").unwrap();
    assert_eq!(removed, "Senior Buyer");
    assert_eq!(engine.undo_depth(), depth + 1, "definition, process assignment and element rows are one undo step");
    let after = performers(&engine);
    assert_eq!(after.definitions.len(), 1);
    assert!(after.definitions.iter().all(|def| def.id != "perf_1"));
    assert!(after.processes.iter().all(|process| process.performers.iter().all(|id| id != "perf_1")));
    assert_eq!(after.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_2"]);
    engine.undo().unwrap();
    let restored = performers(&engine);
    assert_eq!(restored.definitions.len(), 2);
    assert_eq!(restored.processes.iter().find(|process| process.id == "Process_Shop").unwrap().performers, ["perf_2"]);
    assert_eq!(restored.elements.iter().find(|element| element.id == "Task_Check").unwrap().performers, ["perf_1", "perf_2"]);

    // order can be moved; a move past an end changes nothing
    let depth = engine.undo_depth();
    engine.move_bpmn_performer("perf_1", 1).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(performers(&engine).definitions.iter().map(|def| def.id.as_str()).collect::<Vec<_>>(), ["perf_2", "perf_1"]);
    engine.move_bpmn_performer("perf_1", 5).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "a move past the end changes nothing");
    let _ = (task_pack, task_shape);
}

#[test]
fn imported_resource_roots_and_performer_references_are_mapped_and_written_back() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:lcd="https://layoutcraft.invalid/bpmn/metadata" id="D" targetNamespace="https://layoutcraft.invalid/tests/performers">
  <bpmn:resource id="Res-1" name="Clerk" lcd:kind="entity"><bpmn:documentation>Handles the order</bpmn:documentation></bpmn:resource>
  <bpmn:resource id="Res-2" name="Buyer"/>
  <bpmn:process id="P">
    <bpmn:performer id="P_Perf"><bpmn:resourceRef>Res-1</bpmn:resourceRef></bpmn:performer>
    <bpmn:task id="T1" name="Check">
      <bpmn:performer id="T_Perf"><bpmn:resourceRef>Res-2</bpmn:resourceRef></bpmn:performer>
      <bpmn:performer id="T_Missing"><bpmn:resourceRef>Ghost</bpmn:resourceRef></bpmn:performer>
    </bpmn:task>
  </bpmn:process>
</bpmn:definitions>"#;
    let mut engine = Engine::new();
    let imported = engine.import_bpmn(xml.as_bytes(), "Performers").expect("the sample imports");
    assert!(imported.losses.iter().any(|line| line.contains("Ghost") && line.contains("ignored")), "{:?}", imported.losses);
    let page = engine.bpmn_performers_page(0).unwrap();
    assert_eq!(page.definitions.len(), 2);
    let clerk = page.definitions.iter().find(|def| def.id == "Res-1").unwrap();
    assert_eq!(clerk.name, "Clerk");
    assert_eq!(clerk.kind, PerformerKind::Entity);
    assert_eq!(clerk.description, "Handles the order");
    let buyer = page.definitions.iter().find(|def| def.id == "Res-2").unwrap();
    assert_eq!(buyer.kind, PerformerKind::Role, "a resource without lcd:kind is a role");
    assert_eq!(page.processes.iter().find(|process| process.id == "P").unwrap().performers, ["Res-1"]);
    assert_eq!(page.elements.iter().find(|element| element.id == "T1").unwrap().performers, ["Res-2"]);

    // write it back: the known resources and references stay, the unknown reference is gone
    let exported = engine.export_bpmn(0).unwrap();
    let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    let resources: Vec<&layoutcraft_bpmn::xml::Element> = defs.roots.iter().filter_map(|root| match root { layoutcraft_bpmn::model::Root::Other(element) if element.name.local == "resource" => Some(element), _ => None }).collect();
    assert_eq!(resources.len(), 2);
    let process = defs.processes().find(|process| process.id == "P").unwrap();
    assert!(process.content.tail.iter().any(|element| element.elements().any(|child| child.name.local == "resourceRef" && child.text() == "Res-1")));
    let task = process.content.nodes().find(|node| node.id == "T1").unwrap();
    let refs: Vec<String> = task.kind.activity().unwrap().resources.iter().filter_map(|element| element.elements().find(|child| child.name.local == "resourceRef").map(|child| child.text().to_string())).collect();
    assert_eq!(refs, ["Res-2"]);
    // a second import of the written file shows the same picture
    let mut again = Engine::new();
    again.import_bpmn(exported.text.as_bytes(), "Again").unwrap();
    let back = again.bpmn_performers_page(0).unwrap();
    assert_eq!(back.definitions.len(), 2);
    assert_eq!(back.definitions.iter().find(|def| def.id == "Res-1").unwrap().kind, PerformerKind::Entity);
    assert_eq!(back.elements.iter().find(|element| element.id == "T1").unwrap().performers, ["Res-2"]);
}

#[test]
fn calendar_definitions_and_performer_assignments_are_one_undo_step_each() {
    let mut engine = order_page();
    let depth = engine.undo_depth();
    let day: Value = serde_json::from_str(
        &engine.define_bpmn_calendar(&json!({"name": "Day shift", "availability": "Mo-Fr 08:00-17:00"})).expect("the day calendar is defined"),
    )
    .unwrap();
    let day_id = day["id"].as_str().unwrap().to_string();
    assert_eq!(engine.undo_depth(), depth + 1);
    let night: Value = serde_json::from_str(
        &engine.define_bpmn_calendar(&json!({"name": "Night shift", "availability": "Daily 18:00-23:00"})).expect("the night calendar is defined"),
    )
    .unwrap();
    let night_id = night["id"].as_str().unwrap().to_string();
    let depth = engine.undo_depth();
    engine.set_bpmn_default_calendar("Night shift").expect("the default is set");
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(engine.bpmn_calendars_page().default_calendar.as_deref(), Some(night_id.as_str()));
    let buyer: Value = serde_json::from_str(&engine.define_bpmn_performer(&json!({"name": "Buyer", "kind": "role"})).unwrap()).unwrap();
    let buyer_id = buyer["id"].as_str().unwrap().to_string();
    let clerk: Value = serde_json::from_str(
        &engine.define_bpmn_performer(&json!({"name": "Clerk", "kind": "role", "calendar": "Day shift"})).unwrap(),
    )
    .unwrap();
    let clerk_id = clerk["id"].as_str().unwrap().to_string();
    let depth = engine.undo_depth();
    engine
        .set_bpmn_performer_calendars(&[(buyer_id.clone(), Some("Day shift".into())), (clerk_id.clone(), Some(night_id.clone()))])
        .expect("the assignments are saved in one undo step");
    assert_eq!(engine.undo_depth(), depth + 1);
    let page = engine.bpmn_performers_page(0).unwrap();
    assert_eq!(page.definitions.iter().find(|def| def.id == buyer_id).unwrap().calendar.as_deref(), Some(day_id.as_str()));
    assert_eq!(page.definitions.iter().find(|def| def.id == clerk_id).unwrap().calendar.as_deref(), Some(night_id.as_str()));
    let before = engine.revision();
    assert!(engine.set_bpmn_performer_calendars(&[(buyer_id.clone(), Some("No such".into()))]).is_err());
    assert!(engine.set_bpmn_performer_calendar("Nobody", None).is_err());
    assert!(engine.set_bpmn_performer_calendars(&[(buyer_id.clone(), None), (buyer_id.clone(), None)]).is_err(), "duplicate performer");
    assert_eq!(engine.revision(), before, "refused assignment calls change nothing");
    let depth = engine.undo_depth();
    engine.set_bpmn_performer_calendar(&buyer_id, Some("day shift")).unwrap();
    assert_eq!(engine.undo_depth(), depth, "setting the same calendar through its name changes nothing");
    engine.set_bpmn_performer_calendar(&clerk_id, None).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!(engine.bpmn_performers_page(0).unwrap().definitions.iter().find(|def| def.id == clerk_id).unwrap().calendar.is_none());

    // Renaming a calendar updates references that used its old name; references by id keep working.
    let clerk2: Value = serde_json::from_str(
        &engine.define_bpmn_performer(&json!({"name": "Clerk 2", "kind": "role", "calendar": "Day shift"})).unwrap(),
    )
    .unwrap();
    let clerk2_id = clerk2["id"].as_str().unwrap().to_string();
    engine
        .define_bpmn_calendar(&json!({"id": day_id, "name": "Office hours", "availability": "Mo-Fr 09:00-17:00"}))
        .expect("the calendar is renamed");
    let page = engine.bpmn_performers_page(0).unwrap();
    assert_eq!(page.definitions.iter().find(|def| def.id == buyer_id).unwrap().calendar.as_deref(), Some(day_id.as_str()));
    assert_eq!(page.definitions.iter().find(|def| def.id == clerk2_id).unwrap().calendar.as_deref(), Some("Office hours"));

    // Deleting the default calendar clears the default and references that name it.
    engine.set_bpmn_performer_calendar(&clerk2_id, Some("Night shift")).unwrap();
    assert!(engine.remove_bpmn_calendar("Night shift").is_ok());
    let calendars = engine.bpmn_calendars_page();
    assert_eq!(calendars.definitions.len(), 1);
    assert_eq!(calendars.default_calendar, None);
    let page = engine.bpmn_performers_page(0).unwrap();
    assert_eq!(page.definitions.iter().find(|def| def.id == buyer_id).unwrap().calendar.as_deref(), Some(day_id.as_str()));
    assert!(page.definitions.iter().find(|def| def.id == clerk2_id).unwrap().calendar.is_none());
    assert!(engine.remove_bpmn_calendar("No such").is_err());
}
