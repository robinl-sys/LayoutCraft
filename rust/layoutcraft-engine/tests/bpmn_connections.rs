//! BPMN connection rules (BP-78): Check Process findings for message-flow endpoints, pool boundaries, event-based gateways
//! and boundary hosts, and the per-shape connection advice the drawing uses while a connector is pulled.
use layoutcraft_engine::bpmn_docs::DocsPage;
use layoutcraft_engine::Engine;
use serde_json::Value;

const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="Definitions_1" targetNamespace="https://layoutcraft.invalid/tests/connections">
  <bpmn:collaboration id="Collab_1">
    <bpmn:participant id="Pool_A" name="Customer" processRef="Proc_A"/>
    <bpmn:participant id="Pool_B" name="Shop" processRef="Proc_B"/>
    <bpmn:messageFlow id="MF_Msg_Valid" name="Order" sourceRef="Task_A" targetRef="Task_B"/>
    <bpmn:messageFlow id="MF_Msg_Gateway" sourceRef="Task_A" targetRef="Gateway_B"/>
    <bpmn:messageFlow id="MF_Msg_Same" sourceRef="Task_A" targetRef="Task_A2"/>
    <bpmn:messageFlow id="MF_Msg_Data" sourceRef="Task_A" targetRef="Data_B"/>
  </bpmn:collaboration>
  <bpmn:process id="Proc_A" name="Customer process" isExecutable="false">
    <bpmn:laneSet id="LaneSet_A">
      <bpmn:lane id="Lane_A" name="Customer lane">
        <bpmn:flowNodeRef>Task_A</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>Task_A2</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>Gateway_A</bpmn:flowNodeRef>
      </bpmn:lane>
    </bpmn:laneSet>
    <bpmn:task id="Task_A" name="Order"/>
    <bpmn:task id="Task_A2" name="Check"/>
    <bpmn:exclusiveGateway id="Gateway_A" name="OK?"/>
    <bpmn:dataObject id="Data_A" name="Order data"/>
    <bpmn:boundaryEvent id="Boundary_Cancel_Task" attachedToRef="Task_A">
      <bpmn:cancelEventDefinition id="Cancel_1"/>
    </bpmn:boundaryEvent>
    <bpmn:sequenceFlow id="Seq_A1" sourceRef="Task_A" targetRef="Gateway_A"/>
  </bpmn:process>
  <bpmn:process id="Proc_B" name="Shop process" isExecutable="false">
    <bpmn:task id="Task_B" name="Pack"/>
    <bpmn:exclusiveGateway id="Gateway_B" name="Done?"/>
    <bpmn:dataObject id="Data_B" name="Stock"/>
    <bpmn:textAnnotation id="Note_B"><bpmn:text>A note</bpmn:text></bpmn:textAnnotation>
    <bpmn:eventBasedGateway id="EB_Parallel" instantiate="true" eventGatewayType="Parallel"/>
    <bpmn:intermediateCatchEvent id="Catch_B"><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:sequenceFlow id="Flow_Into_EB" sourceRef="Task_B" targetRef="EB_Parallel"/>
    <bpmn:sequenceFlow id="Flow_Out_EB" sourceRef="EB_Parallel" targetRef="Catch_B"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="Diagram_1" name="Connections">
    <bpmndi:BPMNPlane id="Plane_1" bpmnElement="Collab_1">
      <bpmndi:BPMNShape id="Shape_Pool_A" bpmnElement="Pool_A" isHorizontal="true"><dc:Bounds x="20" y="20" width="640" height="220"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Lane_A" bpmnElement="Lane_A" isHorizontal="true"><dc:Bounds x="50" y="20" width="610" height="220"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_A" bpmnElement="Task_A"><dc:Bounds x="120" y="70" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_A2" bpmnElement="Task_A2"><dc:Bounds x="300" y="70" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Gateway_A" bpmnElement="Gateway_A"><dc:Bounds x="460" y="85" width="50" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Data_A" bpmnElement="Data_A"><dc:Bounds x="540" y="160" width="36" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Boundary_Cancel_Task" bpmnElement="Boundary_Cancel_Task"><dc:Bounds x="102" y="90" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Pool_B" bpmnElement="Pool_B" isHorizontal="true"><dc:Bounds x="20" y="260" width="640" height="220"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_B" bpmnElement="Task_B"><dc:Bounds x="120" y="310" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Gateway_B" bpmnElement="Gateway_B"><dc:Bounds x="300" y="320" width="50" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Data_B" bpmnElement="Data_B"><dc:Bounds x="410" y="330" width="36" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Note_B" bpmnElement="Note_B"><dc:Bounds x="500" y="320" width="90" height="40"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_EB_Parallel" bpmnElement="EB_Parallel"><dc:Bounds x="120" y="410" width="50" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Catch_B" bpmnElement="Catch_B"><dc:Bounds x="230" y="417" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Edge_MF_Msg_Valid" bpmnElement="MF_Msg_Valid"><di:waypoint x="170" y="150"/><di:waypoint x="170" y="310"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_MF_Msg_Gateway" bpmnElement="MF_Msg_Gateway"><di:waypoint x="220" y="120"/><di:waypoint x="325" y="320"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_MF_Msg_Same" bpmnElement="MF_Msg_Same"><di:waypoint x="220" y="100"/><di:waypoint x="300" y="100"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_MF_Msg_Data" bpmnElement="MF_Msg_Data"><di:waypoint x="220" y="140"/><di:waypoint x="410" y="350"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Seq_A1" bpmnElement="Seq_A1"><di:waypoint x="220" y="110"/><di:waypoint x="460" y="110"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_Into_EB" bpmnElement="Flow_Into_EB"><di:waypoint x="220" y="350"/><di:waypoint x="145" y="410"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_Out_EB" bpmnElement="Flow_Out_EB"><di:waypoint x="170" y="435"/><di:waypoint x="230" y="435"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>
"#;

fn sample_page() -> (Engine, DocsPage) {
    let mut engine = Engine::new();
    engine.import_bpmn(SAMPLE.as_bytes(), "Connections").expect("the sample BPMN imports");
    let page = engine.bpmn_docs_page(0).expect("the page's BPMN picture");
    (engine, page)
}

fn shape_of(page: &DocsPage, id: &str) -> String {
    page.elements.iter().find(|element| element.id == id).and_then(|element| element.shape.clone()).unwrap_or_else(|| panic!("no drawn shape for {id} in {:?}", page.elements.iter().map(|e| (&e.id, &e.shape)).collect::<Vec<_>>()))
}

fn target<'a>(guide: &'a Value, shape: &str) -> &'a Value {
    &guide["targets"][shape]
}

#[test]
fn connection_guide_offers_only_legal_bpmn_targets_with_a_plain_reason() {
    let (mut engine, page) = sample_page();
    let task = shape_of(&page, "Task_A");
    let task_b = shape_of(&page, "Task_B");
    let task_a2 = shape_of(&page, "Task_A2");
    let gateway_a = shape_of(&page, "Gateway_A");
    let gateway_b = shape_of(&page, "Gateway_B");
    let data_a = shape_of(&page, "Data_A");
    let note_b = shape_of(&page, "Note_B");
    let lane = shape_of(&page, "Lane_A");
    let pool_a = shape_of(&page, "Pool_A");
    let pool_b = shape_of(&page, "Pool_B");
    let boundary = shape_of(&page, "Boundary_Cancel_Task");

    let guide = engine.bpmn_connection_guide(0, &task, None).unwrap();
    assert_eq!(guide["bpmn"], true);
    assert_eq!(guide["from"]["kind"], "task");
    assert_eq!(target(&guide, &task_b)["allowed"], true, "a task in another pool: message flow");
    assert_eq!(target(&guide, &task_b)["kind"], "messageFlow");
    assert_eq!(target(&guide, &gateway_a)["allowed"], true, "a flow node in the same pool: sequence flow");
    assert_eq!(target(&guide, &gateway_a)["kind"], "sequenceFlow");
    assert_eq!(target(&guide, &task_a2)["kind"], "sequenceFlow");
    assert_eq!(target(&guide, &data_a)["allowed"], true, "data in the same pool: data association");
    assert_eq!(target(&guide, &data_a)["kind"], "dataAssociation");
    assert_eq!(target(&guide, &note_b)["allowed"], true, "an annotation: association");
    assert_eq!(target(&guide, &note_b)["kind"], "association");
    assert_eq!(target(&guide, &pool_b)["allowed"], true, "a pool in another pool: message flow");
    assert_eq!(target(&guide, &pool_b)["kind"], "messageFlow");

    let gateway = target(&guide, &gateway_b);
    assert_eq!(gateway["allowed"], false, "a gateway cannot be a message-flow endpoint");
    assert!(gateway["reason"].as_str().is_some_and(|reason| reason.contains("gateway")), "{gateway}");
    let pool = target(&guide, &pool_a);
    assert_eq!(pool["allowed"], false, "a pool and its own element are the same pool");
    assert!(pool["reason"].as_str().is_some_and(|reason| reason.contains("same pool")), "{pool}");
    let lane_target = target(&guide, &lane);
    assert_eq!(lane_target["allowed"], false);
    assert!(lane_target["reason"].as_str().is_some_and(|reason| reason.contains("lane")), "{lane_target}");
    let boundary_target = target(&guide, &boundary);
    assert_eq!(boundary_target["allowed"], false, "a boundary event is entered from its activity only");
    assert!(boundary_target["reason"].as_str().is_some_and(|reason| reason.contains("boundary")), "{boundary_target}");

    // a non-BPMN shape is not a BPMN connection target
    let rectangle = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let guide = engine.bpmn_connection_guide(0, &task, None).unwrap();
    assert_eq!(target(&guide, &rectangle)["allowed"], false);
    assert!(target(&guide, &rectangle)["reason"].as_str().is_some_and(|reason| reason.contains("BPMN shapes")), "{guide}");

    // a connector that already is a message flow keeps its kind while an end moves
    let message_flow = shape_of(&page, "MF_Msg_Valid");
    let guide = engine.bpmn_connection_guide(0, &task, Some(&message_flow)).unwrap();
    assert_eq!(guide["from"]["existingKind"], "messageFlow");
    assert_eq!(target(&guide, &task_b)["allowed"], true);
    let same_pool = target(&guide, &task_a2);
    assert_eq!(same_pool["allowed"], false, "a message-flow end cannot move inside the same pool");
    assert!(same_pool["reason"].as_str().is_some_and(|reason| reason.contains("different pools")), "{same_pool}");

    // advice is given for BPMN shapes only
    let other = engine.bpmn_connection_guide(0, &rectangle, None).unwrap();
    assert_eq!(other["bpmn"], false);
}

#[test]
fn check_process_reports_message_flow_endpoints_event_gateway_start_and_cancel_host_with_the_drawn_shapes() {
    let (engine, page) = sample_page();
    let issues = engine.check_bpmn(0).unwrap();
    let has = |rule: &str, element: &str| issues.iter().any(|issue| issue.rule == rule && issue.shape.as_deref() == Some(shape_of(&page, element).as_str()));
    assert!(has("message-flow-endpoint", "MF_Msg_Gateway"), "a gateway is not a message-flow endpoint: {issues:?}");
    assert!(has("message-flow-endpoint", "MF_Msg_Data"), "a data object is not a message-flow endpoint: {issues:?}");
    assert!(has("message-flow-same-pool", "MF_Msg_Same"), "a message flow inside one pool: {issues:?}");
    assert!(!issues.iter().any(|issue| issue.message.contains("MF_Msg_Valid") && issue.rule.starts_with("message-flow")), "task to task across pools is legal: {issues:?}");
    assert!(has("event-gateway-incoming", "EB_Parallel"), "a process-starting event-based gateway with an incoming flow: {issues:?}");
    assert!(has("boundary-event-cancel-host", "Boundary_Cancel_Task"), "a cancel boundary event belongs on a transaction sub-process: {issues:?}");
    assert!(issues.iter().any(|issue| issue.rule == "message-flow-endpoint" && issue.message.contains("MF_Msg_Gateway") && issue.message.contains("gateway")), "{issues:?}");
}
