//! Reading and writing BPMN 2.0 files: the self-authored fixtures (`fixtures/public/bpmn`) and, when they are present, the reference files of
//! the BPMN Model Interchange Working Group fetched into `.cache/miwg-bpmn` (docs/72-bpmn.md; they are third-party data and never committed).
use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::{read, write, FindingKind};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../fixtures/public/bpmn/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Reads, writes, reads the written text again: the model is the same, and writing it again gives the same bytes.
fn assert_stable(bytes: &[u8], what: &str) -> Definitions {
    let (first, _) = read(bytes).unwrap_or_else(|error| panic!("{what}: {error}"));
    let text = write(&first);
    if let Some(dir) = std::env::var_os("LAYOUTCRAFT_BPMN_DUMP") {
        // for tools/bpmn-schema-check.sh: the written file is checked against the schemas of the standard
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(std::path::Path::new(&dir).join(what.replace(['/', '\\'], "_")), &text).expect("dump folder is writable");
    }
    let (second, report) = read(text.as_bytes()).unwrap_or_else(|error| panic!("{what}: the written file does not read: {error}"));
    assert_eq!(first, second, "{what}: the model changed through write and read");
    assert_eq!(text, write(&second), "{what}: writing twice gave different text");
    assert_eq!(report.count(FindingKind::Repaired), 0, "{what}: our own output needed repairs: {:?}", report.findings);
    first
}

#[test]
fn the_order_process_reads_without_repairs_and_keeps_its_extension() {
    let (defs, report) = read(&fixture("order-process.bpmn")).expect("reads");
    assert_eq!(report.count(FindingKind::Repaired), 0, "{:?}", report.findings);
    assert_eq!(report.count(FindingKind::Dangling), 0, "{:?}", report.findings);
    assert_eq!(report.count(FindingKind::NotUnderstood), 0, "{:?}", report.findings);
    assert_eq!(report.count(FindingKind::Extension), 1, "the one invented vocabulary is reported: {:?}", report.findings);
    assert_eq!(defs.name.as_deref(), Some("Order process"));
    let collaboration = defs.collaborations().next().expect("a collaboration");
    assert_eq!(collaboration.participants.len(), 2);
    assert_eq!(collaboration.message_flows.len(), 2);
    assert_eq!(collaboration.message_flows[0].message_ref.as_deref(), Some("Message_Order"));
    assert_eq!(defs.processes().count(), 2);
    let shop = defs.processes().find(|process| process.id == "Process_Shop").expect("the shop process");
    assert_eq!(shop.content.lane_sets[0].lanes.len(), 2);
    assert_eq!(shop.content.lane_sets[0].lanes[0].flow_node_refs, ["Start_Order", "Task_Check", "Gateway_Stock"]);
    let node = |id: &str| shop.content.nodes().find(|node| node.id == id).unwrap_or_else(|| panic!("{id}"));
    assert!(matches!(node("Task_Check").kind, NodeKind::Task(TaskKind::User, _)));
    match &node("Gateway_Stock").kind {
        NodeKind::Gateway(gateway) => {
            assert_eq!(gateway.kind, GatewayKind::Exclusive);
            assert_eq!(gateway.default_flow.as_deref(), Some("Flow_S4"));
        }
        other => panic!("{other:?}"),
    }
    match &node("Timer_Wait").kind {
        NodeKind::Event(event) => {
            assert_eq!(event.position, EventPosition::Boundary);
            assert_eq!(event.attached_to.as_deref(), Some("Task_Pack"));
            assert_eq!(event.cancel_activity, Some(false));
            assert!(matches!(&event.definitions[0].kind, EventDefinitionKind::Timer { kind: Some(TimerKind::Duration), value: Some(value) } if value.text == "P2D" && value.formal));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(node("Task_Pack").kind.activity().and_then(|activity| activity.loop_characteristics.as_ref()).map(|marker| marker.kind), Some(LoopKind::Standard));
    let condition = shop.content.flows().find(|flow| flow.id == "Flow_S3").and_then(|flow| flow.condition.as_ref()).expect("a condition");
    assert_eq!(condition.text, "stock > 0");
    assert_eq!(condition.language.as_deref(), Some("text/plain"));
    assert_eq!(shop.common.documentation[0].text, "Handles one order from the message to the shipment.");
    assert_eq!(shop.common.extension.len(), 1);
}

#[test]
fn the_diagram_keeps_the_order_of_its_shapes_and_the_waypoints_of_its_edges() {
    let (defs, _) = read(&fixture("order-process.bpmn")).expect("reads");
    let diagram = &defs.diagrams[0];
    assert_eq!(diagram.plane.bpmn_element.as_deref(), Some("Collaboration_1"));
    let shapes: Vec<&str> = diagram.plane.items.iter().filter_map(|item| if let DiItem::Shape(shape) = item { Some(shape.id.as_str()) } else { None }).collect();
    assert_eq!(shapes[0], "Shape_Customer");
    assert_eq!(shapes[4], "Shape_Shop");
    // a lane is drawn after its pool, so it is on top of it
    let at = |id: &str| shapes.iter().position(|shape| *shape == id).expect(id);
    assert!(at("Shape_Shop") < at("Shape_Lane_Sales"));
    let shape = diagram.plane.items.iter().find_map(|item| match item {
        DiItem::Shape(shape) if shape.id == "Shape_Gateway_Stock" => Some(shape),
        _ => None,
    });
    let shape = shape.expect("the gateway shape");
    assert_eq!(shape.bounds, Bounds { x: 320.0, y: 265.0, width: 50.0, height: 50.0 });
    assert_eq!(shape.is_marker_visible, Some(true));
    assert!(shape.label.as_ref().and_then(|label| label.bounds).is_some());
    let edge = diagram.plane.items.iter().find_map(|item| match item {
        DiItem::Edge(edge) if edge.id == "Edge_MessageFlow_Order" => Some(edge),
        _ => None,
    });
    assert_eq!(edge.expect("the message flow edge").waypoints.len(), 4);
    assert_eq!(diagram.label_styles[0].font.as_ref().and_then(|font| font.is_bold), Some(true));
}

#[test]
fn the_fixtures_survive_write_and_read_and_the_extension_is_written_back_as_it_was() {
    let defs = assert_stable(&fixture("order-process.bpmn"), "own-order-process.bpmn");
    let text = write(&defs);
    assert!(text.contains("<lc:note author=\"fixture\">kept as written</lc:note>"), "{text}");
    assert!(text.contains("xmlns:lc=\"https://layoutcraft.invalid/fixture-extension\""));
    assert!(text.contains("xsi:type=\"bpmn:tFormalExpression\""));
    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bpmn:definitions "));
    assert_stable(&fixture("minimal-no-diagram.bpmn"), "own-minimal-no-diagram.bpmn");
}

#[test]
fn a_file_in_the_default_namespace_is_written_in_the_default_namespace() {
    let defs = assert_stable(&fixture("minimal-no-diagram.bpmn"), "minimal");
    assert!(defs.diagrams.is_empty());
    let text = write(&defs);
    assert!(text.contains("<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\""), "{text}");
    assert!(text.contains("<task id=\"t\" name=\"Do it\"/>"), "{text}");
    assert!(!text.contains("bpmn:"), "{text}");
}

#[test]
fn a_prefix_inside_xsi_type_follows_when_the_prefixes_of_the_file_are_kept() {
    let source = r#"<?xml version="1.0"?>
<semantic:definitions xmlns:semantic="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:i="http://www.w3.org/2001/XMLSchema-instance" targetNamespace="urn:t">
  <semantic:process id="p">
    <semantic:sequenceFlow id="f" sourceRef="a" targetRef="b">
      <semantic:conditionExpression i:type="semantic:tFormalExpression">x</semantic:conditionExpression>
    </semantic:sequenceFlow>
  </semantic:process>
</semantic:definitions>"#;
    let (defs, _) = read(source.as_bytes()).expect("reads");
    let text = write(&defs);
    assert!(text.contains("<semantic:definitions "), "{text}");
    assert!(text.contains("i:type=\"semantic:tFormalExpression\""), "{text}");
    let (again, _) = read(text.as_bytes()).expect("reads again");
    assert_eq!(defs, again);
}

#[test]
fn a_model_made_from_nothing_is_written_with_the_standard_prefixes() {
    let mut defs = Definitions { target_namespace: "urn:made".into(), ..Definitions::default() };
    let mut content = FlowContent::default();
    content.items.push(FlowItem::Node(Box::new(FlowNode {
        id: "a".into(),
        name: Some("A & B <task>".into()),
        kind: NodeKind::Task(TaskKind::Manual, Activity::default()),
        incoming: vec![],
        outgoing: vec![],
        common: Common::default(),
    })));
    defs.roots.push(Root::Process(Process { id: "p".into(), name: None, is_executable: Some(false), content, common: Common::default() }));
    let text = write(&defs);
    assert!(text.contains("<bpmn:manualTask id=\"a\" name=\"A &amp; B &lt;task&gt;\"/>"), "{text}");
    assert!(text.contains("isExecutable=\"false\""), "{text}");
    let (back, report) = read(text.as_bytes()).expect("reads");
    assert!(report.is_empty(), "{:?}", report.findings);
    assert_eq!(back.processes().next().and_then(|process| process.content.nodes().next()).and_then(|node| node.name.clone()).as_deref(), Some("A & B <task>"));
}

#[test]
fn the_elements_of_a_container_are_written_in_the_order_of_the_schema() {
    // an artifact listed before a flow element in the file is written after the flow elements, and the lane set comes first
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t">
  <process id="p">
    <textAnnotation id="n"><text>x</text></textAnnotation>
    <task id="t"/>
    <laneSet id="ls"><lane id="l"><flowNodeRef>t</flowNodeRef></lane></laneSet>
  </process>
</definitions>"#;
    let (defs, _) = read(source.as_bytes()).expect("reads");
    let text = write(&defs);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{needle} in {text}"));
    assert!(at("<laneSet") < at("<task") && at("<task") < at("<textAnnotation"), "{text}");
}

#[test]
fn what_is_missing_is_repaired_and_reported_and_what_points_nowhere_is_kept() {
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL">
  <process id="p">
    <task name="No id"/>
    <sequenceFlow id="f" sourceRef="gone" targetRef="p"/>
    <futureThing id="x"/>
  </process>
</definitions>"#;
    let (defs, report) = read(source.as_bytes()).expect("reads");
    assert!(report.count(FindingKind::Repaired) >= 2, "{:?}", report.findings);
    assert_eq!(report.count(FindingKind::Dangling), 1, "{:?}", report.findings);
    assert_eq!(report.count(FindingKind::NotUnderstood), 1, "{:?}", report.findings);
    assert!(report.findings.iter().any(|finding| finding.message.contains("gone")));
    let process = defs.processes().next().expect("a process");
    let node = process.content.nodes().next().expect("the task");
    assert!(!node.id.is_empty(), "an id was made up");
    assert!(process.content.items.iter().any(|item| matches!(item, FlowItem::Other(element) if element.name.local == "futureThing")));
    // the unknown element is written back
    assert!(write(&defs).contains("<futureThing id=\"x\"/>"));
}

#[test]
fn unknown_attributes_and_children_travel_with_their_element() {
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:x="urn:x" targetNamespace="urn:t">
  <process id="p" x:color="red">
    <task id="t" isForCompensation="true" x:weight="3"><x:inner a="1"><x:deep/></x:inner></task>
  </process>
</definitions>"#;
    let (defs, _) = read(source.as_bytes()).expect("reads");
    let text = write(&defs);
    assert!(text.contains("x:color=\"red\""), "{text}");
    assert!(text.contains("isForCompensation=\"true\""), "{text}");
    assert!(text.contains("x:weight=\"3\""), "{text}");
    assert!(text.contains("<x:inner a=\"1\">") && text.contains("<x:deep/>"), "{text}");
    assert_stable(source.as_bytes(), "unknown content");
}

#[test]
fn an_event_definition_the_model_does_not_know_is_kept() {
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t">
  <process id="p"><startEvent id="s"><madeUpEventDefinition id="m" flavour="sweet"/></startEvent></process>
</definitions>"#;
    let (defs, report) = read(source.as_bytes()).expect("reads");
    assert_eq!(report.count(FindingKind::NotUnderstood), 1);
    assert!(write(&defs).contains("<madeUpEventDefinition id=\"m\" flavour=\"sweet\"/>"));
}

#[test]
fn the_reference_files_of_the_interchange_working_group_read_and_write_stably() {
    let dir = format!("{}/../../.cache/miwg-bpmn", env!("CARGO_MANIFEST_DIR"));
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("{dir} is not there: the reference files are not fetched, nothing to check (docs/72-bpmn.md)");
        return;
    };
    let mut files: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|ext| ext == "bpmn")).collect();
    files.sort();
    assert!(!files.is_empty());
    for path in files {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = std::fs::read(&path).expect("readable");
        let defs = assert_stable(&bytes, &name);
        let (_, report) = read(&bytes).expect("reads");
        eprintln!(
            "{name}: {} processes, {} diagrams; findings: {} repaired, {} dangling, {} not understood, {} extension vocabularies",
            defs.processes().count(),
            defs.diagrams.len(),
            report.count(FindingKind::Repaired),
            report.count(FindingKind::Dangling),
            report.count(FindingKind::NotUnderstood),
            report.count(FindingKind::Extension)
        );
    }
}

#[test]
fn the_order_of_children_follows_the_schema_even_when_the_file_has_another() {
    // each pair is written in the other order than the schema asks for
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t">
  <process id="p">
    <laneSet id="ls"><lane id="l"><flowNodeRef>t</flowNodeRef><partitionElement id="pe"/></lane></laneSet>
    <task id="t"><incoming>f</incoming><monitoring id="m"/><auditing id="a"/><ioSpecification id="io"><inputSet id="is"/><outputSet id="os"/></ioSpecification></task>
    <startEvent id="s"><messageEventDefinition id="d"/><property id="pr" name="x"/></startEvent>
    <ioSpecification id="pio"><inputSet id="pis"/><outputSet id="pos"/></ioSpecification>
    <auditing id="pa"/>
  </process>
</definitions>"#;
    let (defs, _) = read(source.as_bytes()).expect("reads");
    let text = write(&defs);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{needle} in {text}"));
    assert!(at("<ioSpecification id=\"pio\"") < at("<auditing id=\"pa\""), "a process puts its io specification before its own content: {text}");
    assert!(at("<partitionElement") < at("<flowNodeRef"), "{text}");
    assert!(at("<monitoring") < at("<incoming>") && at("<auditing id=\"a\"") < at("<incoming>"), "flow element extras come before incoming: {text}");
    assert!(at("<incoming>") < at("<ioSpecification id=\"io\""), "{text}");
    assert!(at("<property") < at("<messageEventDefinition"), "an event lists its properties before its definitions: {text}");
}

#[test]
fn the_checks_find_the_faults_of_a_small_process_and_leave_a_clean_one_alone() {
    use layoutcraft_bpmn::check::{check, Severity};
    let read = |name: &str| layoutcraft_bpmn::read(&std::fs::read(format!("{}/../../fixtures/public/bpmn/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap().0;
    let issues = check(&read("check-problems.bpmn"));
    let has = |rule: &str, element: &str| issues.iter().any(|i| i.rule == rule && i.element == element);
    assert!(has("end-event-outgoing", "EndA"), "{issues:#?}");
    assert!(has("boundary-event-trigger", "BoundA"));
    assert!(has("gateway-condition", "F3") && has("gateway-condition", "F4"));
    assert!(has("event-gateway-target", "F5"));
    assert!(has("flow-crosses-container", "F8"));
    assert!(has("message-flow-same-pool", "MsgSame") && !has("message-flow-same-pool", "MsgOk"));
    assert!(has("no-outgoing", "Lonely"), "a task the flow stops at is reported");
    // errors come first
    let firsts: Vec<Severity> = issues.iter().map(|i| i.severity).collect();
    assert!(firsts.windows(2).all(|w| w[0] <= w[1]));
    // nothing is said of the second pool, nor of the process of the order example
    assert!(issues.iter().all(|i| !["StartB", "TaskB1", "EndB", "G1", "G2", "ProcB"].contains(&i.element.as_str())), "{issues:#?}");
    let order = check(&read("order-process.bpmn"));
    assert!(order.iter().all(|i| i.severity != Severity::Error), "{order:#?}");
}
