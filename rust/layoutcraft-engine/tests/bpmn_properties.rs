//! BPMN element properties, transform commands and default/conditional flow markers (BP-77): Shape Data rows, stencil master
//! transforms, markers drawn through the line ends, one-step undo and refusal, and the exported model.
use layoutcraft_bpmn::model::{EventPosition, GatewayKind, NodeKind, TaskKind};
use layoutcraft_engine::bpmn_docs::DocsPage;
use layoutcraft_engine::Engine;
use serde_json::{json, Value};

const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" id="Definitions_1" targetNamespace="https://layoutcraft.invalid/tests/properties">
  <bpmn:message id="Message_Order" name="Order"/>
  <bpmn:process id="Process_Test" name="Test process" isExecutable="false">
    <bpmn:startEvent id="Start" name="Order arrives">
      <bpmn:outgoing>F1</bpmn:outgoing>
      <bpmn:messageEventDefinition id="MessageEventDefinition_1" messageRef="Message_Order"/>
    </bpmn:startEvent>
    <bpmn:userTask id="Task_A" name="Check order">
      <bpmn:incoming>F1</bpmn:incoming>
      <bpmn:outgoing>F2</bpmn:outgoing>
    </bpmn:userTask>
    <bpmn:exclusiveGateway id="Gateway_A" name="In stock?" default="F4">
      <bpmn:incoming>F2</bpmn:incoming>
      <bpmn:outgoing>F3</bpmn:outgoing>
      <bpmn:outgoing>F4</bpmn:outgoing>
    </bpmn:exclusiveGateway>
    <bpmn:serviceTask id="Task_B" name="Pack goods">
      <bpmn:incoming>F3</bpmn:incoming>
      <bpmn:outgoing>F5</bpmn:outgoing>
      <bpmn:standardLoopCharacteristics/>
    </bpmn:serviceTask>
    <bpmn:boundaryEvent id="Timer_B" name="2 days" attachedToRef="Task_B" cancelActivity="false">
      <bpmn:timerEventDefinition id="TimerEventDefinition_1">
        <bpmn:timeDuration xsi:type="bpmn:tFormalExpression">P2D</bpmn:timeDuration>
      </bpmn:timerEventDefinition>
    </bpmn:boundaryEvent>
    <bpmn:endEvent id="End_1" name="Done">
      <bpmn:incoming>F5</bpmn:incoming>
    </bpmn:endEvent>
    <bpmn:endEvent id="End_2" name="Rejected">
      <bpmn:incoming>F4</bpmn:incoming>
    </bpmn:endEvent>
    <bpmn:sequenceFlow id="F1" sourceRef="Start" targetRef="Task_A"/>
    <bpmn:sequenceFlow id="F2" sourceRef="Task_A" targetRef="Gateway_A"/>
    <bpmn:sequenceFlow id="F3" name="yes" sourceRef="Gateway_A" targetRef="Task_B">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">x &gt; 0</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="F4" name="no" sourceRef="Gateway_A" targetRef="End_2"/>
    <bpmn:sequenceFlow id="F5" sourceRef="Task_B" targetRef="End_1"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="Diagram_1" name="Test">
    <bpmndi:BPMNPlane id="Plane_1" bpmnElement="Process_Test">
      <bpmndi:BPMNShape id="Shape_Start" bpmnElement="Start"><dc:Bounds x="70" y="140" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_A" bpmnElement="Task_A"><dc:Bounds x="160" y="120" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Gateway_A" bpmnElement="Gateway_A" isMarkerVisible="true"><dc:Bounds x="300" y="130" width="50" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_B" bpmnElement="Task_B"><dc:Bounds x="420" y="120" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Timer_B" bpmnElement="Timer_B"><dc:Bounds x="452" y="192" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_1" bpmnElement="End_1"><dc:Bounds x="600" y="140" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_2" bpmnElement="End_2"><dc:Bounds x="600" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Edge_F1" bpmnElement="F1"><di:waypoint x="106" y="158"/><di:waypoint x="160" y="160"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F2" bpmnElement="F2"><di:waypoint x="260" y="160"/><di:waypoint x="300" y="155"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F3" bpmnElement="F3"><di:waypoint x="325" y="180"/><di:waypoint x="420" y="160"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F4" bpmnElement="F4"><di:waypoint x="325" y="130"/><di:waypoint x="600" y="58"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F5" bpmnElement="F5"><di:waypoint x="520" y="160"/><di:waypoint x="600" y="158"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>
"#;

fn order_page() -> Engine {
    let mut engine = Engine::new();
    engine.import_bpmn(SAMPLE.as_bytes(), "Sample").expect("the sample BPMN imports");
    engine
}

fn shape_of(page: &DocsPage, id: &str) -> String {
    page.elements.iter().find(|element| element.id == id).and_then(|element| element.shape.clone()).unwrap_or_else(|| panic!("no drawn shape for {id} in {:?}", page.elements.iter().map(|e| (&e.id, &e.shape)).collect::<Vec<_>>()))
}

fn begin_arrow(engine: &Engine, shape: &str) -> u32 {
    let sheet: Value = serde_json::from_str(&engine.shape_sheet_json(0, shape).unwrap()).unwrap();
    sheet["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["name"] == "BeginArrow")
        .and_then(|cell| cell["value"].as_str())
        .and_then(|value| value.trim().parse::<f64>().ok())
        .map(|value| value.round() as u32)
        .unwrap_or(0)
}

fn props(engine: &Engine, shape: &str) -> Value {
    engine.get_bpmn_properties(0, shape).unwrap()
}

fn set(engine: &mut Engine, shape: &str, changes: Value) -> Result<Value, String> {
    engine.set_bpmn_properties(0, shape, &changes)
}

fn exported(engine: &Engine) -> layoutcraft_bpmn::model::Definitions {
    let exported = engine.export_bpmn(0).unwrap();
    layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap().0
}

fn node<'a>(defs: &'a layoutcraft_bpmn::model::Definitions, id: &str) -> &'a layoutcraft_bpmn::model::FlowNode {
    defs.processes().flat_map(|process| process.content.nodes()).find(|node| node.id == id).unwrap_or_else(|| {
        let known: Vec<&str> = defs.processes().flat_map(|process| process.content.nodes()).map(|node| node.id.as_str()).collect();
        panic!("no node {id}; known: {known:?}")
    })
}

#[test]
fn properties_show_existing_shape_data_and_the_page_model() {
    let engine = order_page();
    let page = engine.bpmn_docs_page(0).unwrap();
    let task = props(&engine, &shape_of(&page, "Task_A"));
    assert_eq!(task["bpmn"], true);
    assert_eq!(task["category"], "task");
    assert_eq!(task["type"], "userTask");
    assert_eq!(task["values"]["taskKind"], "userTask");
    assert_eq!(task["values"]["loop"], "none");
    assert_eq!(task["outgoing"].as_array().unwrap().len(), 1);
    assert_eq!(task["outgoing"][0]["id"], "F2");
    let kinds: Vec<&str> = task["options"]["taskKinds"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(kinds.contains(&"serviceTask") && kinds.contains(&"businessRuleTask"));

    let start = props(&engine, &shape_of(&page, "Start"));
    assert_eq!(start["category"], "event");
    assert_eq!(start["values"]["eventPosition"], "start");
    assert_eq!(start["values"]["eventSign"], "message");
    assert_eq!(start["values"]["reference"], "Message_Order");
    let refs = start["references"]["message"].as_array().unwrap();
    assert!(refs.iter().any(|reference| reference["id"] == "Message_Order" && reference["name"] == "Order"), "{refs:?}");

    let timer = props(&engine, &shape_of(&page, "Timer_B"));
    assert_eq!(timer["category"], "event");
    assert_eq!(timer["values"]["eventPosition"], "boundary");
    assert_eq!(timer["values"]["eventSign"], "timer");
    assert_eq!(timer["values"]["interrupting"], false);
    assert_eq!(timer["values"]["timer"], "P2D");
    assert_eq!(timer["values"]["timerKind"], "timeDuration");

    let gateway = props(&engine, &shape_of(&page, "Gateway_A"));
    assert_eq!(gateway["category"], "gateway");
    assert_eq!(gateway["values"]["gatewayKind"], "exclusive");
    assert_eq!(gateway["values"]["defaultFlow"], "F4");
    let outgoing = gateway["outgoing"].as_array().unwrap();
    assert_eq!(outgoing.len(), 2);
    assert!(outgoing.iter().any(|flow| flow["id"] == "F4" && flow["default"] == true));
    assert!(outgoing.iter().any(|flow| flow["id"] == "F3" && flow["condition"] == "x > 0" && flow["default"] == false));

    let packed = props(&engine, &shape_of(&page, "Task_B"));
    assert_eq!(packed["values"]["taskKind"], "serviceTask");
    assert_eq!(packed["values"]["loop"], "standard");

    let condition = props(&engine, &shape_of(&page, "F3"));
    assert_eq!(condition["category"], "sequenceFlow");
    assert_eq!(condition["values"]["condition"], "x > 0");
    assert_eq!(condition["values"]["default"], false);
    let default = props(&engine, &shape_of(&page, "F4"));
    assert_eq!(default["values"]["default"], true);

    // the imported default flow has the slash at its start and the conditional flow the hollow diamond
    assert_eq!(begin_arrow(&engine, &shape_of(&page, "F4")), 9);
    assert_eq!(begin_arrow(&engine, &shape_of(&page, "F3")), 22);
    assert_eq!(begin_arrow(&engine, &shape_of(&page, "F2")), 0);

    // a non-BPMN shape is reported as such
    let mut other = Engine::new();
    other.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let box_id = other.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    assert_eq!(other.get_bpmn_properties(0, &box_id).unwrap()["bpmn"], false);
}

#[test]
fn task_subprocess_call_activity_and_loop_transforms_keep_data_and_are_one_undo_step() {
    let mut engine = order_page();
    let page = engine.bpmn_docs_page(0).unwrap();
    let task = shape_of(&page, "Task_A");
    engine.set_bpmn_element_documentation(0, &task, "Keep this description.", "plain").unwrap();

    let depth = engine.undo_depth();
    let changed = set(&mut engine, &task, json!({"taskKind": "serviceTask"})).unwrap();
    assert_eq!(changed["changed"], true);
    let service_shape = changed["shape"].as_str().unwrap().to_string();
    assert_ne!(service_shape, task, "a new master instance gets the next shape id");
    assert_eq!(changed["values"]["taskKind"], "serviceTask");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let defs = exported(&engine);
    assert!(matches!(node(&defs, "Task_A").kind, NodeKind::Task(TaskKind::Service, _)));
    assert_eq!(engine.bpmn_docs_page(0).unwrap().elements.iter().find(|element| element.id == "Task_A").unwrap().documentation, "Keep this description.", "the documentation row survives a master transform");
    engine.undo().unwrap();
    assert!(matches!(node(&exported(&engine), "Task_A").kind, NodeKind::Task(TaskKind::User, _)));

    // to a collapsed sub-process, then a loop marker, then a call activity with a reusable target
    let depth = engine.undo_depth();
    let sub = set(&mut engine, &task, json!({"toSubProcess": true})).unwrap();
    assert_eq!(sub["changed"], true);
    let sub_shape = sub["shape"].as_str().unwrap().to_string();
    assert_ne!(sub_shape, task, "a new master instance gets the next shape id and keeps the glue");
    assert_eq!(sub["category"], "subProcess");
    assert_eq!(sub["type"], "subProcess");
    assert_eq!(sub["id"], "Task_A");
    assert_eq!(engine.undo_depth(), depth + 1);
    let defs = exported(&engine);
    assert!(matches!(node(&defs, "Task_A").kind, NodeKind::SubProcess(_)));
    // the outgoing flow still starts at the transformed shape (connectors followed the new id)
    assert_eq!(sub["outgoing"].as_array().unwrap().len(), 1);

    let sub_loop = set(&mut engine, &sub_shape, json!({"loop": "parallel", "subProcessKind": "transaction"})).unwrap();
    let sub_loop_shape = sub_loop["shape"].as_str().unwrap().to_string();
    assert_ne!(sub_loop_shape, sub_shape, "another master is another shape instance");
    assert_eq!(sub_loop["changed"], true);
    assert_eq!(sub_loop["values"]["loop"], "parallel");
    assert_eq!(sub_loop["values"]["subProcessKind"], "transaction");
    assert_eq!(engine.undo_depth(), depth + 2, "one step for the two values");

    let call = set(&mut engine, &sub_loop_shape, json!({"toCallActivity": true, "callTarget": "Process_Test", "loop": "standard"})).unwrap();
    let call_shape = call["shape"].as_str().unwrap().to_string();
    assert_eq!(call["category"], "callActivity");
    assert_eq!(call["values"]["callTarget"], "Process_Test");
    assert_eq!(call["values"]["loop"], "standard");
    assert!(call["callTargets"].as_array().unwrap().iter().any(|target| target["id"] == "Process_Test" && target["kind"] == "process"), "{}", call["callTargets"]);
    let defs = exported(&engine);
    match &node(&defs, "Task_A").kind {
        NodeKind::CallActivity { called_element, activity } => {
            assert_eq!(called_element.as_deref(), Some("Process_Test"));
            assert_eq!(activity.loop_characteristics.as_ref().map(|loop_marker| loop_marker.kind), Some(layoutcraft_bpmn::model::LoopKind::Standard));
        }
        other => panic!("expected a call activity, got {other:?}"),
    }
    assert_eq!(engine.undo_depth(), depth + 3);

    let task_again = set(&mut engine, &call_shape, json!({"toTask": true})).unwrap();
    assert_eq!(task_again["category"], "task");
    assert_eq!(task_again["values"]["callTarget"], "");
    assert_eq!(task_again["values"]["taskKind"], "task");
    assert_eq!(engine.undo_depth(), depth + 4);
    assert!(matches!(node(&exported(&engine), "Task_A").kind, NodeKind::Task(TaskKind::None, _)));

    // one undo back to the call activity, with its data rows and target
    engine.undo().unwrap();
    let back = props(&engine, &call_shape);
    assert_eq!(back["category"], "callActivity");
    assert_eq!(back["values"]["callTarget"], "Process_Test");

    // saved and reopened: the new master, its data rows and the documentation are in the drawing
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let page = reopened.bpmn_docs_page(0).unwrap();
    let saved = page.elements.iter().find(|element| element.id == "Task_A").expect("the transformed element is still Task_A");
    assert_eq!(saved.documentation, "Keep this description.");
    let saved_props = reopened.get_bpmn_properties(0, saved.shape.as_deref().unwrap()).unwrap();
    assert_eq!(saved_props["category"], "callActivity");
    assert_eq!(saved_props["values"]["callTarget"], "Process_Test");
    assert_eq!(saved_props["values"]["loop"], "standard");
}

#[test]
fn event_transforms_clean_inapplicable_rows_and_refuse_what_the_notation_cannot_show() {
    let mut engine = order_page();
    let page = engine.bpmn_docs_page(0).unwrap();
    let start = shape_of(&page, "Start");
    let depth = engine.undo_depth();

    // message start -> link throw, with the old message reference cleared since a link event has no reference row
    let throw = set(&mut engine, &start, json!({"eventPosition": "intermediateThrow", "eventSign": "link"})).unwrap();
    let throw_shape = throw["shape"].as_str().unwrap().to_string();
    assert_eq!(throw["values"]["eventPosition"], "intermediateThrow");
    assert_eq!(throw["values"]["eventSign"], "link");
    assert_eq!(throw["values"]["reference"], "");
    assert_eq!(engine.undo_depth(), depth + 1);
    let defs = exported(&engine);
    let defs = &defs;
    match &node(defs, "Start").kind {
        NodeKind::Event(event) => {
            assert_eq!(event.position, EventPosition::IntermediateThrow);
            assert!(matches!(event.definitions.first().map(|definition| &definition.kind), Some(layoutcraft_bpmn::model::EventDefinitionKind::Link { .. })));
        }
        other => panic!("expected an intermediate throw event, got {other:?}"),
    }
    // a link throw event cannot take a message reference, and a refused call changes nothing
    let depth = engine.undo_depth();
    assert!(set(&mut engine, &throw_shape, json!({"reference": "Message_Order"})).is_err());
    assert!(set(&mut engine, &throw_shape, json!({"timer": "P1D"})).is_err());
    assert!(set(&mut engine, &throw_shape, json!({"eventSign": "terminate"})).is_err());
    assert!(set(&mut engine, &throw_shape, json!({"eventInterrupting": "false"})).is_err());
    assert!(set(&mut engine, &throw_shape, json!({"callTarget": "Process_Test"})).is_err());
    assert!(set(&mut engine, &throw_shape, json!({"nonsense": "x"})).is_err());
    assert_eq!(engine.undo_depth(), depth);

    // message throw with a reference, then a timer catch with a timer value and kind
    let message = set(&mut engine, &throw_shape, json!({"eventSign": "message", "reference": "Order"})).unwrap();
    let message_shape = message["shape"].as_str().unwrap().to_string();
    assert_eq!(message["values"]["reference"], "Order");
    let defs = exported(&engine);
    match &node(&defs, "Start").kind {
        NodeKind::Event(event) => assert!(matches!(event.definitions.first().map(|definition| &definition.kind), Some(layoutcraft_bpmn::model::EventDefinitionKind::Message { message_ref: Some(_) }))),
        other => panic!("expected a message throw event, got {other:?}"),
    }
    // clearing the reference while the event stays a message throw writes an empty row, so the imported file's reference does not come back
    let cleared = set(&mut engine, &message_shape, json!({"reference": ""})).unwrap();
    assert_eq!(cleared["values"]["reference"], "");
    let defs = exported(&engine);
    match &node(&defs, "Start").kind {
        NodeKind::Event(event) => assert!(matches!(event.definitions.first().map(|definition| &definition.kind), Some(layoutcraft_bpmn::model::EventDefinitionKind::Message { message_ref: None }))),
        other => panic!("expected a message throw event, got {other:?}"),
    }
    set(&mut engine, &message_shape, json!({"reference": "Order"})).unwrap();

    // a throw event has no timer catch: the position change to catch makes the timer sign available
    let timer = set(&mut engine, &message_shape, json!({"eventPosition": "intermediateCatch", "eventSign": "timer", "timerKind": "timeCycle", "timer": "R3/PT1H"})).unwrap();
    let timer_shape = timer["shape"].as_str().unwrap().to_string();
    assert_eq!(timer["values"]["eventPosition"], "intermediateCatch");
    assert_eq!(timer["values"]["eventSign"], "timer");
    assert_eq!(timer["values"]["reference"], "", "the message reference row is removed when the trigger becomes a timer");
    assert_eq!(timer["values"]["timer"], "R3/PT1H");
    assert_eq!(timer["values"]["timerKind"], "timeCycle");
    let defs = exported(&engine);
    match &node(&defs, "Start").kind {
        NodeKind::Event(event) => match &event.definitions[0].kind {
            layoutcraft_bpmn::model::EventDefinitionKind::Timer { kind, value } => {
                assert_eq!(*kind, Some(layoutcraft_bpmn::model::TimerKind::Cycle));
                assert_eq!(value.as_ref().map(|expression| expression.text.as_str()), Some("R3/PT1H"));
            }
            other => panic!("expected a timer definition, got {other:?}"),
        },
        other => panic!("expected a timer catch event, got {other:?}"),
    }
    let depth = engine.undo_depth();
    assert!(set(&mut engine, &timer_shape, json!({"timerKind": "bogus"})).is_err());
    assert!(set(&mut engine, &timer_shape, json!({"reference": "Order"})).is_err());
    assert_eq!(engine.undo_depth(), depth);

    // boundary timer without and with interruption (the fixture's Timer_B is non-interrupting)
    let wait = shape_of(&page, "Timer_B");
    let interrupting = set(&mut engine, &wait, json!({"eventInterrupting": "true", "timerKind": "timeDuration"})).unwrap();
    assert_eq!(interrupting["values"]["interrupting"], true);
    assert_eq!(interrupting["values"]["timer"], "P2D");
    let defs = exported(&engine);
    match &node(&defs, "Timer_B").kind {
        NodeKind::Event(event) => {
            assert_eq!(event.position, EventPosition::Boundary);
            assert_eq!(event.cancel_activity, None);
        }
        other => panic!("expected a boundary event, got {other:?}"),
    }
    // a parallel gateway has no default flow, and a task is not an event
    let gateway = shape_of(&page, "Gateway_A");
    let parallel = set(&mut engine, &gateway, json!({"gatewayKind": "parallel"})).unwrap();
    let parallel_shape = parallel["shape"].as_str().unwrap().to_string();
    assert_eq!(parallel["values"]["gatewayKind"], "parallel");
    let depth = engine.undo_depth();
    assert!(set(&mut engine, &parallel_shape, json!({"defaultFlow": "F3"})).is_err());
    assert!(set(&mut engine, &parallel_shape, json!({"eventSign": "message"})).is_err());
    assert!(set(&mut engine, &parallel_shape, json!({"toSubProcess": true})).is_err());
    assert_eq!(engine.undo_depth(), depth);
    let defs = exported(&engine);
    assert!(matches!(node(&defs, "Gateway_A").kind, NodeKind::Gateway(layoutcraft_bpmn::model::Gateway { kind: GatewayKind::Parallel, .. })));
}

#[test]
fn default_and_condition_editing_moves_the_markers_updates_the_model_and_check_process_sees_it() {
    let mut engine = order_page();
    let page = engine.bpmn_docs_page(0).unwrap();
    let gateway = shape_of(&page, "Gateway_A");
    let flow_s3 = shape_of(&page, "F3");
    let flow_s4 = shape_of(&page, "F4");

    // move the default to the conditional flow in one call: the slash replaces the diamond on S3, S4 loses its slash
    let depth = engine.undo_depth();
    let changed = set(&mut engine, &flow_s3, json!({"condition": "x >= 1", "default": true})).unwrap();
    assert_eq!(changed["changed"], true);
    assert_eq!(changed["values"]["condition"], "x >= 1");
    assert_eq!(changed["values"]["default"], true);
    assert_eq!(begin_arrow(&engine, &flow_s3), 9);
    assert_eq!(begin_arrow(&engine, &flow_s4), 0);
    assert_eq!(engine.undo_depth(), depth + 1);
    let defs = exported(&engine);
    let gateway_node = node(&defs, "Gateway_A");
    match &gateway_node.kind {
        NodeKind::Gateway(gateway) => assert_eq!(gateway.default_flow.as_deref(), Some("F3")),
        other => panic!("expected a gateway, got {other:?}"),
    }
    let flow = defs.processes().flat_map(|process| process.content.flows()).find(|flow| flow.id == "F3").unwrap();
    assert_eq!(flow.condition.as_ref().map(|condition| condition.text.as_str()), Some("x >= 1"));
    let flow = defs.processes().flat_map(|process| process.content.flows()).find(|flow| flow.id == "F4").unwrap();
    assert!(!flow.common.attrs.iter().any(|attr| attr.name.local == "default"));
    // the gateway's own view of its outgoing flows and default is current
    let refreshed = props(&engine, &gateway);
    assert_eq!(refreshed["values"]["defaultFlow"], "F3");
    assert!(refreshed["outgoing"].as_array().unwrap().iter().any(|flow| flow["id"] == "F3" && flow["default"] == true && flow["condition"] == "x >= 1"));

    // undo takes back both rows and both markers in one step
    engine.undo().unwrap();
    let page = engine.bpmn_docs_page(0).unwrap();
    let flow_s3 = shape_of(&page, "F3");
    let flow_s4 = shape_of(&page, "F4");
    assert_eq!(begin_arrow(&engine, &flow_s3), 22);
    assert_eq!(begin_arrow(&engine, &flow_s4), 9);
    assert_eq!(props(&engine, &flow_s4)["values"]["default"], true);

    // clearing S3's condition and the gateway's default leaves Check Process reporting the unlabelled way out
    set(&mut engine, &shape_of(&page, "Gateway_A"), json!({"defaultFlow": ""})).unwrap();
    set(&mut engine, &flow_s3, json!({"condition": ""})).unwrap();
    assert_eq!(begin_arrow(&engine, &flow_s3), 0);
    let issues = engine.check_bpmn(0).unwrap();
    assert!(issues.iter().any(|issue| issue.rule == "gateway-condition" && issue.shape.as_deref() == Some(flow_s3.as_str())), "{issues:?}");
    // making S3 the default again clears the warning, without a condition
    set(&mut engine, &flow_s3, json!({"default": true})).unwrap();
    assert_eq!(begin_arrow(&engine, &flow_s3), 9);
    let issues = engine.check_bpmn(0).unwrap();
    assert!(!issues.iter().any(|issue| issue.rule == "gateway-condition" && issue.shape.as_deref() == Some(flow_s3.as_str())), "{issues:?}");
    // the default flow must be an outgoing flow of the element; a refused call changes nothing
    let depth = engine.undo_depth();
    assert!(set(&mut engine, &shape_of(&page, "Task_A"), json!({"defaultFlow": "F3"})).is_err());
    assert!(set(&mut engine, &shape_of(&page, "Task_A"), json!({"condition": "x > 1"})).is_err());
    assert!(set(&mut engine, &flow_s3, json!({"defaultFlow": "F3"})).is_err());
    assert_eq!(engine.undo_depth(), depth);

    // save and reopen: the rows and the markers are in the drawing
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let after = reopened.bpmn_docs_page(0).unwrap();
    let s3 = shape_of(&after, "F3");
    let s4 = shape_of(&after, "F4");
    assert_eq!(props(&reopened, &s3)["values"]["default"], true);
    assert_eq!(props(&reopened, &s3)["values"]["condition"], "");
    assert_eq!(props(&reopened, &s4)["values"]["default"], false);
    assert_eq!(begin_arrow(&reopened, &s3), 9);
    assert_eq!(begin_arrow(&reopened, &s4), 0);
}

#[test]
fn a_hand_drawn_bpmn_shape_keeps_its_generated_id_through_a_transform() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let bundle: Value = serde_json::from_str(&engine.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = bundle["index"].as_u64().unwrap() as usize;
    let master = bundle["masters"].as_array().unwrap().iter().find(|master| master["name"] == "User task").unwrap()["id"].as_str().unwrap().to_string();
    let shape = engine.stencil_drop(0, index, &master, 3.0, 3.0).unwrap();
    let before = props(&engine, &shape);
    assert_eq!(before["bpmn"], true);
    assert_eq!(before["category"], "task");
    assert_eq!(before["id"], format!("Shape_{shape}"), "a hand-drawn shape exports under an id made from its shape id");
    let after = set(&mut engine, &shape, json!({"taskKind": "serviceTask"})).unwrap();
    let new_shape = after["shape"].as_str().unwrap().to_string();
    assert_ne!(new_shape, shape);
    assert_eq!(after["id"], format!("Shape_{shape}"), "the generated BPMN id survives the new master instance");
    let defs = exported(&engine);
    let id = format!("Shape_{shape}");
    assert!(defs.processes().flat_map(|process| process.content.nodes()).any(|node| node.id == id && matches!(node.kind, NodeKind::Task(TaskKind::Service, _))), "the exported model keeps the id and has the new task type");
}
