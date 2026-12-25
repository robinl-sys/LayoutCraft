//! Visio BPMN-stencil mapping (docs/91-visio-bpmn-mapping.md, BP-61 slice): shapes carrying Visio BPMN Shape Data are replaced
//! by LayoutCraft BPMN stencil masters and BPMN_* rows, one undo step, with unmapped combinations reported and nothing else touched.
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;
use serde_json::json;

fn set(engine: &mut Engine, page: usize, shape: &str, name: &str, value: &str) {
    engine.edit(page, 17, &format!("{shape}\n{}", json!({"name": name, "label": name, "value": value, "type": 0})), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
}

fn label(engine: &mut Engine, page: usize, shape: &str, text: &str) {
    engine.edit(page, 8, &format!("{shape}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
}

fn visio_bpmn_page() -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Visio BPMN").unwrap();
    // task at 1..2, 4..5; the boundary event's centre sits on the task's right border
    let boundary = engine.draw(0, 0, 2.0 - 0.25, 4.5 - 0.25, 2.0 + 0.25, 4.5 + 0.25).unwrap();
    let ids: Vec<String> = (0..4).map(|index| engine.draw(0, 1, 1.0 + index as f64 * 1.6, 4.0, 2.0 + index as f64 * 1.6, 5.0).unwrap()).collect();
    // user task with a standard loop and documentation
    set(&mut engine, 0, &ids[0], "BpmnElementType", "Sub-Process");
    set(&mut engine, 0, &ids[0], "BpmnActivityType", "Task");
    set(&mut engine, 0, &ids[0], "BpmnTaskType", "User");
    set(&mut engine, 0, &ids[0], "BpmnLoopType", "Standard");
    set(&mut engine, 0, &ids[0], "BpmnId", "Task_Check");
    set(&mut engine, 0, &ids[0], "BpmnDocumentation", "Check the order before packing.");
    label(&mut engine, 0, &ids[0], "Check order");
    // collapsed embedded sub-process with a parallel multi-instance loop
    set(&mut engine, 0, &ids[1], "BpmnElementType", "Sub-Process");
    set(&mut engine, 0, &ids[1], "BpmnActivityType", "Sub-Process");
    set(&mut engine, 0, &ids[1], "BpmnSubProcessType", "Embedded");
    set(&mut engine, 0, &ids[1], "BpmnIsCollapsed", "1");
    set(&mut engine, 0, &ids[1], "BpmnLoopType", "Parallel MultiInstance");
    set(&mut engine, 0, &ids[1], "BpmnId", "Sub_Pack");
    label(&mut engine, 0, &ids[1], "Pack");
    // message start event
    set(&mut engine, 0, &ids[2], "BpmnElementType", "Event");
    set(&mut engine, 0, &ids[2], "BpmnEventType", "Start");
    set(&mut engine, 0, &ids[2], "BpmnTriggerOrResult_Start", "Message");
    set(&mut engine, 0, &ids[2], "BpmnId", "Start_Order");
    label(&mut engine, 0, &ids[2], "Order arrives");
    // non-interrupting boundary timer event
    set(&mut engine, 0, &boundary, "BpmnElementType", "Event");
    set(&mut engine, 0, &boundary, "BpmnEventType", "Intermediate (Non-Interrupting)");
    set(&mut engine, 0, &boundary, "BpmnTriggerOrResult_Intermediate_NonInterrupting", "Timer");
    set(&mut engine, 0, &boundary, "BpmnId", "Boundary_Reminder");
    label(&mut engine, 0, &boundary, "Reminder");
    // terminate end event
    set(&mut engine, 0, &ids[3], "BpmnElementType", "Event");
    set(&mut engine, 0, &ids[3], "BpmnEventType", "End");
    set(&mut engine, 0, &ids[3], "BpmnTriggerOrResult_End", "Terminate");
    set(&mut engine, 0, &ids[3], "BpmnId", "End_Done");
    label(&mut engine, 0, &ids[3], "Done");
    // a compensation service task
    let compensation = engine.draw(0, 1, 3.0, 1.5, 4.0, 2.5).unwrap();
    set(&mut engine, 0, &compensation, "BpmnElementType", "Sub-Process");
    set(&mut engine, 0, &compensation, "BpmnActivityType", "Task");
    set(&mut engine, 0, &compensation, "BpmnTaskType", "Service");
    set(&mut engine, 0, &compensation, "BpmnIsForCompensation", "1");
    set(&mut engine, 0, &compensation, "BpmnId", "Comp_Undo");
    label(&mut engine, 0, &compensation, "Undo");
    // an event-based gateway (a gateway kind row the fixture does not measure, exercised from the same Shape Data rules)
    let gateway = engine.draw(0, 1, 5.0, 1.5, 6.0, 2.5).unwrap();
    set(&mut engine, 0, &gateway, "BpmnElementType", "Gateway");
    set(&mut engine, 0, &gateway, "BpmnGatewayType", "Parallel event");
    set(&mut engine, 0, &gateway, "BpmnId", "Gateway_Events");
    label(&mut engine, 0, &gateway, "Events");
    // a data object collection artifact on another shape
    let data = engine.draw(0, 0, 1.0, 1.5, 2.0, 2.5).unwrap();
    set(&mut engine, 0, &data, "BpmnElementType", "Artifact");
    set(&mut engine, 0, &data, "BpmnArtifactType", "Data Object");
    set(&mut engine, 0, &data, "BpmnCollection", "1");
    set(&mut engine, 0, &data, "BpmnId", "Data_Order");
    label(&mut engine, 0, &data, "Order");
    // a default sequence flow connector between the task and the sub-process
    let flow = engine.add_connector(0, &ids[0], None, &ids[1], None).unwrap();
    set(&mut engine, 0, &flow, "BpmnConnectingObjectType", "Sequence Flow");
    set(&mut engine, 0, &flow, "BpmnConditionType", "Default");
    set(&mut engine, 0, &flow, "BpmnId", "Flow_Default");
    let mut all = ids;
    all.push(boundary);
    all.push(compensation);
    all.push(gateway);
    all.push(data);
    all.push(flow);
    (engine, all)
}

#[test]
fn visio_bpmn_shape_data_is_mapped_to_bpmn_shapes_and_connectors_in_one_undo_step() {
    let (mut engine, _original) = visio_bpmn_page();
    let depth = engine.undo_depth();
    let mapped = engine.map_visio_bpmn(0).expect("the Visio BPMN shapes map");
    assert_eq!(mapped["shapes"], 8, "{mapped}");
    assert_eq!(mapped["connectors"], 1, "{mapped}");
    assert_eq!(mapped["changed"], true);
    assert!(mapped["unmapped"].as_array().is_some_and(Vec::is_empty), "{mapped}");
    assert_eq!(engine.undo_depth(), depth + 1, "mapping is one undo step");

    let exported = engine.export_bpmn(0).expect("the mapped page exports as BPMN");
    let (defs, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    let process = defs.processes().next().expect("a process");
    let nodes: Vec<&FlowNode> = process.content.nodes().collect();
    let task = nodes.iter().find(|node| node.name.as_deref() == Some("Check order")).expect("the task");
    assert!(matches!(task.kind, NodeKind::Task(TaskKind::User, ref activity) if activity.loop_characteristics.is_some()), "{:?}", task.kind);
    assert!(task.common.documentation.iter().any(|doc| doc.text == "Check the order before packing."), "{:?}", task.common.documentation);
    let sub = nodes.iter().find(|node| node.name.as_deref() == Some("Pack")).expect("the sub-process");
    assert!(matches!(sub.kind, NodeKind::SubProcess(ref sub) if sub.kind == SubProcessKind::Embedded && sub.activity.loop_characteristics.is_some()), "{:?}", sub.kind);
    let start = nodes.iter().find(|node| node.name.as_deref() == Some("Order arrives")).expect("the start event");
    assert!(matches!(start.kind, NodeKind::Event(ref event) if event.position == EventPosition::Start && event.definitions.iter().any(|d| matches!(d.kind, EventDefinitionKind::Message { .. }))), "{:?}", start.kind);
    let boundary = nodes.iter().find(|node| node.name.as_deref() == Some("Reminder")).expect("the boundary event");
    assert!(matches!(boundary.kind, NodeKind::Event(ref event) if event.position == EventPosition::Boundary && event.definitions.iter().any(|d| matches!(d.kind, EventDefinitionKind::Timer { .. }))), "{:?}", boundary.kind);
    let end = nodes.iter().find(|node| node.name.as_deref() == Some("Done")).expect("the end event");
    assert!(matches!(end.kind, NodeKind::Event(ref event) if event.position == EventPosition::End && event.definitions.iter().any(|d| matches!(d.kind, EventDefinitionKind::Terminate))), "{:?}", end.kind);
    let gateway = nodes.iter().find(|node| node.name.as_deref() == Some("Events")).expect("the gateway");
    assert!(matches!(gateway.kind, NodeKind::Gateway(ref gateway) if gateway.kind == GatewayKind::EventBased && gateway.event_gateway_type.as_deref() == Some("Parallel")), "{:?}", gateway.kind);
    let compensation = nodes.iter().find(|node| node.name.as_deref() == Some("Undo")).expect("the compensation task");
    assert!(matches!(compensation.kind, NodeKind::Task(TaskKind::Service, _)) && compensation.common.attr("isForCompensation") == Some("true"), "{:?}", compensation.kind);
    let data = process.content.items.iter().find_map(|item| if let FlowItem::DataObject(object) = item { Some(object) } else { None }).expect("the data object");
    assert_eq!(data.name.as_deref(), Some("Order"));
    assert!(data.common.attr("isCollection") == Some("true"), "the collection flag survives");
    let flow = process.content.flows().next().expect("the sequence flow");
    assert!(flow.name.is_none() && matches!(flow.condition, None));
    assert!(nodes.iter().any(|node| match &node.kind { NodeKind::Gateway(gateway) => gateway.default_flow.as_deref() == Some(flow.id.as_str()), _ => false }) || nodes.iter().any(|node| node.kind.activity().and_then(|a| a.default_flow.as_deref()) == Some(flow.id.as_str())), "the default flow is set");

    // a second run changes nothing and adds no undo step
    let again = engine.map_visio_bpmn(0).unwrap();
    assert_eq!(again["changed"], false);
    assert_eq!(engine.undo_depth(), depth + 1);
    engine.undo().unwrap();
    assert_eq!(engine.undo_depth(), depth);
    assert!(engine.export_bpmn(0).is_err(), "undo brings back the original plain shapes");
}

#[test]
fn unmeasured_or_invalid_visio_bpmn_shapes_are_left_as_they_are_and_reported() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Unknown").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    set(&mut engine, 0, &shape, "BpmnElementType", "Event");
    set(&mut engine, 0, &shape, "BpmnEventType", "Bogus");
    let gateway = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    set(&mut engine, 0, &gateway, "BpmnElementType", "Gateway");
    let depth = engine.undo_depth();
    let mapped = engine.map_visio_bpmn(0).unwrap();
    assert_eq!(mapped["shapes"], 0);
    assert_eq!(mapped["changed"], false);
    assert_eq!(mapped["unmapped"].as_array().unwrap().len(), 2, "{mapped}");
    assert!(mapped["unmapped"].as_array().unwrap().iter().all(|item| item["reason"].as_str().is_some_and(|reason| !reason.is_empty())));
    assert_eq!(engine.undo_depth(), depth, "nothing was changed or added to undo");
    // a page with no Visio BPMN rows does nothing
    let blank = Engine::new();
    let mut blank = blank;
    blank.new_blank(8.5, 11.0, false, "Blank").unwrap();
    let none = blank.map_visio_bpmn(0).unwrap();
    assert_eq!((none["shapes"].as_u64(), none["connectors"].as_u64(), none["changed"].as_bool()), (Some(0), Some(0), Some(false)));
    assert!(blank.map_visio_bpmn(9).is_err());
}

#[cfg(private_fixtures)]
#[test]
fn the_private_bpmn_masters_fixture_maps_on_every_page() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/corpus/bpmn-masters.vsdx");
    let bytes = std::fs::read(&path).expect("the private BPMN masters fixture is present");
    let mut engine = Engine::new();
    engine.open(bytes).unwrap();
    let depth = engine.undo_depth();
    let mapped = engine.map_visio_bpmn_all().unwrap();
    assert_eq!(mapped["shapes"], 6, "{mapped}");
    assert_eq!(mapped["connectors"], 2, "{mapped}");
    assert_eq!(mapped["changed"], true);
    assert!(mapped["unmapped"].as_array().is_some_and(Vec::is_empty), "{mapped}");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step for the whole drawing");
    // each shape page (Task, Intermediate Event, Start Event, Expanded Sub-Process, Data Object, Group) exports as BPMN
    for (page, element) in [(0, "task"), (1, "intermediateCatchEvent"), (2, "startEvent"), (3, "subProcess"), (6, "dataObject"), (7, "group")] {
        let exported = engine.export_bpmn(page).unwrap_or_else(|error| panic!("page {} did not export: {error}", page + 1));
        assert!(exported.text.contains(&format!(":<{element}")) || exported.text.contains(&format!("<bpmn:{element}")) || exported.text.contains(element), "page {}: {}", page + 1, exported.text);
    }
}
