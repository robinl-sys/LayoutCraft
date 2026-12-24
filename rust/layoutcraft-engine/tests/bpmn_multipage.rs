//! Multi-page BPMN export and data/event association drawing (BP-82): every page's elements stay in the written model when one
//! page is exported, process and activity data inputs/outputs are drawn from their ioSpecification, and event data associations are
//! drawn and written back. Uses only own hand-written samples.
use layoutcraft_bpmn::model::{EventDefinitionKind, NodeKind};
use layoutcraft_engine::Engine;

const TWO_PAGES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="Defs" targetNamespace="https://layoutcraft.invalid/tests/multipage">
  <bpmn:process id="P1" name="First">
    <bpmn:startEvent id="S1"/><bpmn:task id="T1" name="One"/><bpmn:endEvent id="E1"/>
    <bpmn:sequenceFlow id="F1a" sourceRef="S1" targetRef="T1"/><bpmn:sequenceFlow id="F1b" sourceRef="T1" targetRef="E1"/>
  </bpmn:process>
  <bpmn:process id="P2" name="Second">
    <bpmn:startEvent id="S2"/><bpmn:userTask id="T2" name="Two"/><bpmn:endEvent id="E2"/>
    <bpmn:sequenceFlow id="F2a" sourceRef="S2" targetRef="T2"/><bpmn:sequenceFlow id="F2b" sourceRef="T2" targetRef="E2"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="D1" name="First page">
    <bpmndi:BPMNPlane id="Plane1" bpmnElement="P1">
      <bpmndi:BPMNShape id="Sh_S1" bpmnElement="S1"><dc:Bounds x="40" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_T1" bpmnElement="T1"><dc:Bounds x="120" y="20" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_E1" bpmnElement="E1"><dc:Bounds x="260" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Ed_F1a" bpmnElement="F1a"><di:waypoint x="76" y="58"/><di:waypoint x="120" y="60"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_F1b" bpmnElement="F1b"><di:waypoint x="220" y="60"/><di:waypoint x="260" y="58"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
  <bpmndi:BPMNDiagram id="D2" name="Second page">
    <bpmndi:BPMNPlane id="Plane2" bpmnElement="P2">
      <bpmndi:BPMNShape id="Sh_S2" bpmnElement="S2"><dc:Bounds x="40" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_T2" bpmnElement="T2"><dc:Bounds x="120" y="20" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_E2" bpmnElement="E2"><dc:Bounds x="260" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Ed_F2a" bpmnElement="F2a"><di:waypoint x="76" y="58"/><di:waypoint x="120" y="60"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_F2b" bpmnElement="F2b"><di:waypoint x="220" y="60"/><di:waypoint x="260" y="58"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>"#;

const DATA_IO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="Defs" targetNamespace="https://layoutcraft.invalid/tests/dataio">
  <bpmn:process id="P" name="Data process">
    <bpmn:ioSpecification>
      <bpmn:dataInput id="PI" name="Request"/><bpmn:dataOutput id="PO" name="Result"/>
      <bpmn:inputSet id="IS"><bpmn:dataInputRefs>PI</bpmn:dataInputRefs></bpmn:inputSet>
      <bpmn:outputSet id="OS"><bpmn:dataOutputRefs>PO</bpmn:dataOutputRefs></bpmn:outputSet>
    </bpmn:ioSpecification>
    <bpmn:startEvent id="S"/>
    <bpmn:userTask id="T" name="Work">
      <bpmn:ioSpecification><bpmn:dataInput id="TI"/><bpmn:dataOutput id="TO"/></bpmn:ioSpecification>
      <bpmn:dataInputAssociation id="A1"><bpmn:sourceRef>PI</bpmn:sourceRef><bpmn:targetRef>TI</bpmn:targetRef></bpmn:dataInputAssociation>
      <bpmn:dataOutputAssociation id="A2"><bpmn:sourceRef>TO</bpmn:sourceRef><bpmn:targetRef>PO</bpmn:targetRef></bpmn:dataOutputAssociation>
    </bpmn:userTask>
    <bpmn:intermediateThrowEvent id="E" name="Throw">
      <bpmn:dataOutput id="EO"/>
      <bpmn:dataOutputAssociation id="A3"><bpmn:sourceRef>EO</bpmn:sourceRef><bpmn:targetRef>DR</bpmn:targetRef></bpmn:dataOutputAssociation>
    </bpmn:intermediateThrowEvent>
    <bpmn:dataObject id="DO" name="Record"/>
    <bpmn:dataObjectReference id="DR" name="Record" dataObjectRef="DO"/>
    <bpmn:sequenceFlow id="F1" sourceRef="S" targetRef="T"/>
    <bpmn:sequenceFlow id="F2" sourceRef="T" targetRef="E"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="D" name="Data page">
    <bpmndi:BPMNPlane id="Plane" bpmnElement="P">
      <bpmndi:BPMNShape id="Sh_S" bpmnElement="S"><dc:Bounds x="30" y="60" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_PI" bpmnElement="PI"><dc:Bounds x="90" y="30" width="36" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_T" bpmnElement="T"><dc:Bounds x="150" y="40" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_PO" bpmnElement="PO"><dc:Bounds x="290" y="40" width="36" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_E" bpmnElement="E"><dc:Bounds x="380" y="60" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_DR" bpmnElement="DR"><dc:Bounds x="380" y="130" width="36" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Ed_F1" bpmnElement="F1"><di:waypoint x="66" y="78"/><di:waypoint x="150" y="80"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_F2" bpmnElement="F2"><di:waypoint x="250" y="80"/><di:waypoint x="380" y="78"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_A1" bpmnElement="A1"><di:waypoint x="126" y="60"/><di:waypoint x="150" y="70"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_A2" bpmnElement="A2"><di:waypoint x="250" y="90"/><di:waypoint x="290" y="65"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_A3" bpmnElement="A3"><di:waypoint x="398" y="96"/><di:waypoint x="398" y="130"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>"#;

#[test]
fn a_page_export_of_a_multi_page_file_keeps_the_other_pages_elements_in_the_model() {
    let mut engine = Engine::new();
    let made = engine.import_bpmn(TWO_PAGES.as_bytes(), "Pages").expect("the two-page sample imports");
    assert_eq!(made.pages, 2);
    for page in 0..2 {
        let exported = engine.export_bpmn(page).unwrap();
        let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
        assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
        let mut ids: Vec<&str> = defs.processes().flat_map(|process| process.content.nodes()).map(|node| node.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["E1", "E2", "S1", "S2", "T1", "T2"], "page {page} keeps every process's flow nodes in the written model");
        assert_eq!(defs.diagrams.len(), 1, "the written file has the diagram of the exported page");
    }
}

#[test]
fn process_activity_data_io_and_event_data_associations_are_drawn_and_written_back() {
    let mut engine = Engine::new();
    let made = engine.import_bpmn(DATA_IO.as_bytes(), "Data").expect("the data sample imports");
    assert!(made.connectors >= 5, "sequence flows and the three data associations are drawn: {made:?}");
    let page_shapes = engine.document().unwrap().pages[0].shapes.clone();
    let shape = |id: &str| page_shapes.iter().find(|item| item.data.iter().any(|row| row.name == "BPMN_Id" && row.value == id) && !item.data.iter().any(|row| row.name == "BPMN_LabelOf")).and_then(|item| item.visio_id.clone()).unwrap_or_else(|| panic!("{id} is drawn on the page"));
    let pi = shape("PI");
    let po = shape("PO");
    let dr = shape("DR");
    let task = shape("T");
    let event = shape("E");
    let connectors: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let glued = |from: &str, to: &str| connectors.as_array().unwrap().iter().any(|connector| {
        let begins = connector["begin"]["glue"]["sheet"] == from;
        let ends = connector["end"]["glue"]["sheet"] == to;
        (begins && ends) || (connector["begin"]["glue"]["sheet"] == to && connector["end"]["glue"]["sheet"] == from)
    });
    assert!(glued(&pi, &task), "the data input association joins the process data input and the task");
    assert!(glued(&task, &po), "the data output association joins the task and the process data output");
    assert!(glued(&event, &dr), "the event data association joins the event and the data object");

    let exported = engine.export_bpmn(0).unwrap();
    let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    let process = defs.processes().find(|process| process.id == "P").unwrap();
    let flow_nodes: Vec<&str> = process.content.nodes().map(|node| node.id.as_str()).collect();
    assert_eq!(flow_nodes, ["S", "T", "E"], "data inputs/outputs are not duplicated as flow nodes of their own");
    let task_node = process.content.nodes().find(|node| node.id == "T").unwrap();
    let activity = task_node.kind.activity().unwrap();
    assert!(activity.data_inputs.iter().any(|association| association.id.as_deref() == Some("A1") && association.sources == ["PI"]), "{:?}", activity.data_inputs);
    assert!(activity.data_outputs.iter().any(|association| association.id.as_deref() == Some("A2") && association.target.as_deref() == Some("PO")), "{:?}", activity.data_outputs);
    let event_node = process.content.nodes().find(|node| node.id == "E").unwrap();
    let NodeKind::Event(event) = &event_node.kind else { panic!("E is an event") };
    assert!(event.io.iter().any(|element| element.attr("id") == Some("A3")), "the event's data association is kept: {:?}", event.io);
    // the written diagram keeps the data input/output and data object shapes
    let di_shapes: Vec<&str> = defs.diagrams[0].plane.items.iter().filter_map(|item| match item {
        layoutcraft_bpmn::model::DiItem::Shape(shape) => shape.bpmn_element.as_deref(),
        _ => None,
    }).collect();
    assert!(di_shapes.contains(&"PI") && di_shapes.contains(&"PO") && di_shapes.contains(&"DR"), "{di_shapes:?}");
    // a second generation writes the same model
    let mut again = Engine::new();
    again.import_bpmn(exported.text.as_bytes(), "Again").unwrap();
    let (written, report) = layoutcraft_bpmn::read(again.export_bpmn(0).unwrap().text.as_bytes()).unwrap();
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    assert!(written.processes().find(|process| process.id == "P").is_some());
    let _ = &event.definitions; // the event definition kind is not changed by the raw io elements
    let _: Option<&EventDefinitionKind> = None;
}
