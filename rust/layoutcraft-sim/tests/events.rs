//! SIM-24 message, signal and link event matching (docs/79-simulation.md, docs/95-simulation-message-signal-link.md).
use layoutcraft_bpmn::model::{MessageFlow, Process};
use layoutcraft_sim::{
    simulate_level1_processes, simulate_level2_processes, ActivityResult, ActivityTimeResult, Error, FlowResult, Level1Options, Level1Results,
    Level2Options, Level2Results, Parameters,
};

fn document(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
{body}
</bpmn:definitions>
"#
    )
}

fn parse(body: &str) -> (Vec<Process>, Vec<MessageFlow>) {
    let text = document(body);
    let (definitions, report) = layoutcraft_bpmn::read_str(&text).expect("the test model should be read");
    assert!(report.is_empty(), "the test model should read as written: {:?}", report.findings);
    let processes = definitions.processes().cloned().collect();
    let message_flows = definitions.collaborations().flat_map(|collaboration| collaboration.message_flows.iter().cloned()).collect();
    (processes, message_flows)
}

fn flow<'a>(result: &'a Level1Results, id: &str) -> &'a FlowResult {
    result.flows.iter().find(|flow| flow.id == id).unwrap_or_else(|| panic!("no flow result for {id}"))
}

fn activity<'a>(result: &'a Level1Results, id: &str) -> &'a ActivityResult {
    result.activities.iter().find(|activity| activity.id == id).unwrap_or_else(|| panic!("no activity result for {id}"))
}

fn l2_flow<'a>(result: &'a Level2Results, id: &str) -> &'a FlowResult {
    result.flows.iter().find(|flow| flow.id == id).unwrap_or_else(|| panic!("no flow result for {id}"))
}

fn l2_activity<'a>(result: &'a Level2Results, id: &str) -> &'a ActivityTimeResult {
    result.activities.iter().find(|activity| activity.id == id).unwrap_or_else(|| panic!("no activity result for {id}"))
}

fn link_body() -> &'static str {
    r#"  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateThrowEvent id="link_throw" name="Jump"><bpmn:incoming>f0</bpmn:incoming><bpmn:linkEventDefinition id="ld1" name="jump"/></bpmn:intermediateThrowEvent>
    <bpmn:intermediateCatchEvent id="link_catch" name="Land"><bpmn:outgoing>f1</bpmn:outgoing><bpmn:linkEventDefinition id="ld2" name="jump"/></bpmn:intermediateCatchEvent>
    <bpmn:task id="work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="link_throw"/>
    <bpmn:sequenceFlow id="f1" sourceRef="link_catch" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>
  </bpmn:process>"#
}

#[test]
fn a_link_throw_jumps_to_the_catch_with_the_same_name() {
    let (processes, message_flows) = parse(link_body());
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let parameters = Parameters::new().with_trigger_count("start", 2);
    let result = simulate_level1_processes(&refs, &message_flows_refs, &parameters, &Level1Options::default()).expect("the link pair should run");
    assert_eq!(result.trigger_tokens, 2);
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f0").tokens, 2);
    assert_eq!(flow(&result, "f1").tokens, 2);
    assert_eq!(flow(&result, "f2").tokens, 2);
    assert_eq!(activity(&result, "link_throw").tokens, 2);
    assert_eq!(activity(&result, "link_catch").tokens, 2);
    assert_eq!(activity(&result, "work").tokens, 2);
    assert!(result.stuck.is_empty());
}

#[test]
fn missing_message_signal_and_link_pairs_are_reported_clearly() {
    let missing_signal_throw = r#"  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateThrowEvent id="send"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:signalEventDefinition/></bpmn:intermediateThrowEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="send"/>
    <bpmn:sequenceFlow id="f1" sourceRef="send" targetRef="end"/>
  </bpmn:process>"#;
    let (processes, message_flows) = parse(missing_signal_throw);
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let error = simulate_level1_processes(&refs, &message_flows_refs, &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a signal throw without a catch is refused");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "send"), "{error}");
    assert!(error.to_string().contains("matching signal catch"), "{error}");

    let missing_message_catch = r#"  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateCatchEvent id="wait" name="Order"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="wait"/>
    <bpmn:sequenceFlow id="f1" sourceRef="wait" targetRef="end"/>
  </bpmn:process>"#;
    let (processes, message_flows) = parse(missing_message_catch);
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let error = simulate_level1_processes(&refs, &message_flows_refs, &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a message catch without a throw or flow is refused");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "wait"), "{error}");
    assert!(error.to_string().contains("message catch"), "{error}");

    let missing_link = link_body().replace(r#"<bpmn:linkEventDefinition id="ld2" name="jump"/>"#, r#"<bpmn:linkEventDefinition id="ld2" name="other"/>"#);
    let (processes, message_flows) = parse(&missing_link);
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let error = simulate_level1_processes(&refs, &message_flows_refs, &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a link throw without a same-named catch is refused");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "link_throw"), "{error}");
    assert!(error.to_string().contains("matching link catch"), "{error}");
}

#[test]
fn a_signal_throw_broadcasts_to_every_waiting_signal_catch() {
    let body = r#"  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start_catch"><bpmn:outgoing>fs</bpmn:outgoing></bpmn:startEvent>
    <bpmn:parallelGateway id="split"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:intermediateCatchEvent id="catch_a" name="Go"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>fae</bpmn:outgoing><bpmn:signalEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:intermediateCatchEvent id="catch_b" name="Go"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>fbe</bpmn:outgoing><bpmn:signalEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end_a"><bpmn:incoming>fae</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>fbe</bpmn:incoming></bpmn:endEvent>
    <bpmn:startEvent id="start_throw"><bpmn:outgoing>ft</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="delay"><bpmn:incoming>ft</bpmn:incoming><bpmn:outgoing>fd</bpmn:outgoing></bpmn:task>
    <bpmn:intermediateThrowEvent id="throw_sig" name="Go"><bpmn:incoming>fd</bpmn:incoming><bpmn:outgoing>fte</bpmn:outgoing><bpmn:signalEventDefinition/></bpmn:intermediateThrowEvent>
    <bpmn:endEvent id="end_t"><bpmn:incoming>fte</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="fs" sourceRef="start_catch" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="catch_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="catch_b"/>
    <bpmn:sequenceFlow id="fae" sourceRef="catch_a" targetRef="end_a"/>
    <bpmn:sequenceFlow id="fbe" sourceRef="catch_b" targetRef="end_b"/>
    <bpmn:sequenceFlow id="ft" sourceRef="start_throw" targetRef="delay"/>
    <bpmn:sequenceFlow id="fd" sourceRef="delay" targetRef="throw_sig"/>
    <bpmn:sequenceFlow id="fte" sourceRef="throw_sig" targetRef="end_t"/>
  </bpmn:process>"#;
    let (processes, message_flows) = parse(body);
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let parameters = Parameters::new().with_trigger_count("start_catch", 1).with_trigger_count("start_throw", 1);
    let result = simulate_level1_processes(&refs, &message_flows_refs, &parameters, &Level1Options::default()).expect("the signal broadcast should run");
    assert_eq!(result.trigger_tokens, 2);
    assert_eq!(result.tokens_created, 3, "two triggers plus one parallel fork");
    assert_eq!(result.finished_tokens, 3, "both waiting catches and the thrower finish");
    assert!(result.all_finished);
    assert!(result.stuck.is_empty());
    assert_eq!(activity(&result, "catch_a").tokens, 1);
    assert_eq!(activity(&result, "catch_b").tokens, 1);
    assert_eq!(activity(&result, "throw_sig").tokens, 1);
    assert_eq!(flow(&result, "fae").tokens, 1);
    assert_eq!(flow(&result, "fbe").tokens, 1);
    assert_eq!(flow(&result, "fte").tokens, 1);
}

fn two_pool_body(with_flow: bool) -> String {
    let collaboration = if with_flow {
        r#"  <bpmn:collaboration id="collab">
    <bpmn:participant id="pa" name="A" processRef="p_a"/>
    <bpmn:participant id="pb" name="B" processRef="p_b"/>
    <bpmn:messageFlow id="mf_order" sourceRef="send_msg" targetRef="catch_msg"/>
  </bpmn:collaboration>
"#
    } else {
        ""
    };
    format!(
        r#"{collaboration}  <bpmn:process id="p_a" isExecutable="false">
    <bpmn:startEvent id="start_a"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateThrowEvent id="send_msg" name="Order"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:messageEventDefinition/></bpmn:intermediateThrowEvent>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start_a" targetRef="send_msg"/>
    <bpmn:sequenceFlow id="f1" sourceRef="send_msg" targetRef="end_a"/>
  </bpmn:process>
  <bpmn:process id="p_b" isExecutable="false">
    <bpmn:startEvent id="start_b"><bpmn:outgoing>f2</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateCatchEvent id="catch_msg" name="Order"><bpmn:incoming>f2</bpmn:incoming><bpmn:outgoing>f3</bpmn:outgoing><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:task id="task_b"><bpmn:incoming>f3</bpmn:incoming><bpmn:outgoing>f4</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f4</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f2" sourceRef="start_b" targetRef="catch_msg"/>
    <bpmn:sequenceFlow id="f3" sourceRef="catch_msg" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f4" sourceRef="task_b" targetRef="end_b"/>
  </bpmn:process>"#
    )
}

#[test]
fn a_two_pool_message_flow_carries_the_token_across_pools() {
    let (processes, message_flows) = parse(&two_pool_body(true));
    assert_eq!(message_flows.len(), 1);
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let parameters = Parameters::new().with_trigger_count("start_a", 1).with_trigger_count("start_b", 1);
    let result = simulate_level1_processes(&refs, &message_flows_refs, &parameters, &Level1Options::default()).expect("the two pools should run");
    assert_eq!(result.trigger_tokens, 2);
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert!(result.stuck.is_empty());
    for id in ["f0", "f1", "f2", "f3", "f4", "mf_order"] {
        assert_eq!(flow(&result, id).tokens, 1, "{id}");
    }
    assert_eq!(activity(&result, "send_msg").tokens, 1);
    assert_eq!(activity(&result, "catch_msg").tokens, 1);
    assert_eq!(activity(&result, "task_b").tokens, 1);
    assert_eq!(result.end_events.iter().find(|end| end.id == "end_a").map(|end| end.tokens), Some(1));
    assert_eq!(result.end_events.iter().find(|end| end.id == "end_b").map(|end| end.tokens), Some(1));

    let (processes, message_flows) = parse(&two_pool_body(false));
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let by_name = simulate_level1_processes(&refs, &message_flows_refs, &parameters, &Level1Options::default()).expect("matching by name should run");
    assert_eq!(by_name.finished_tokens, 2);
    assert_eq!(activity(&by_name, "catch_msg").tokens, 1);
}

#[test]
fn level_2_message_flow_releases_a_waiting_catch_and_keeps_the_times() {
    let (processes, message_flows) = parse(&two_pool_body(true));
    let refs: Vec<&Process> = processes.iter().collect();
    let message_flows_refs: Vec<&MessageFlow> = message_flows.iter().collect();
    let parameters = Parameters::new()
        .with_trigger_count("start_a", 1)
        .with_trigger_count("start_b", 1)
        .with_duration("task_b", layoutcraft_sim::Distribution::Constant(5.0));
    let result = simulate_level2_processes(&refs, &message_flows_refs, &parameters, &Level2Options::default()).expect("the two pools should run");
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert_eq!(result.makespan, Some(5.0), "the catch is released at minute 0 and task_b takes 5 minutes");
    assert_eq!(l2_flow(&result, "mf_order").tokens, 1);
    assert_eq!(l2_activity(&result, "catch_msg").tokens, 1);
    assert_eq!(l2_activity(&result, "task_b").tokens, 1);
    assert_eq!(l2_activity(&result, "task_b").service.as_ref().map(|stats| stats.mean), Some(5.0));
}
