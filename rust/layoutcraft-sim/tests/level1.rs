//! Level 1 (process validation) on small hand-written BPMN processes of our own (docs/79-simulation.md).
use layoutcraft_bpmn::model::Process;
use layoutcraft_sim::{simulate_level1, ActivityResult, EndEventResult, Error, FlowResult, Level1Options, Level1Results, Parameters, DEFAULT_SEED};

fn document(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
{body}
  </bpmn:process>
</bpmn:definitions>
"#
    )
}

fn parse_process_lenient(body: &str) -> Process {
    let text = document(body);
    let (definitions, _report) = layoutcraft_bpmn::read_str(&text).expect("the test process should be read");
    let process = definitions.processes().next().expect("the test process should have a process").clone();
    process
}

fn parse_process(body: &str) -> Process {
    let text = document(body);
    let (definitions, report) = layoutcraft_bpmn::read_str(&text).expect("the test process should be read");
    assert!(report.is_empty(), "the test process should read as written: {:?}", report.findings);
    let process = definitions.processes().next().expect("the test process should have a process").clone();
    process
}

fn flow<'a>(result: &'a Level1Results, id: &str) -> &'a FlowResult {
    result.flows.iter().find(|flow| flow.id == id).unwrap_or_else(|| panic!("no flow result for {id}"))
}

fn activity<'a>(result: &'a Level1Results, id: &str) -> &'a ActivityResult {
    result.activities.iter().find(|activity| activity.id == id).unwrap_or_else(|| panic!("no activity result for {id}"))
}

fn end_event<'a>(result: &'a Level1Results, id: &str) -> &'a EndEventResult {
    result.end_events.iter().find(|end| end.id == id).unwrap_or_else(|| panic!("no end event result for {id}"))
}

fn one_task() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work" name="Work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>"#
}

/// start -> gateway -> (yes: task A -> end A) and (no: task B -> end B)
fn xor_split() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:exclusiveGateway id="g" name="Which way?"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_yes</bpmn:outgoing><bpmn:outgoing>f_no</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:task id="task_a" name="A"><bpmn:incoming>f_yes</bpmn:incoming><bpmn:outgoing>f_end_a</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b" name="B"><bpmn:incoming>f_no</bpmn:incoming><bpmn:outgoing>f_end_b</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_end_a</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_end_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g"/>
    <bpmn:sequenceFlow id="f_yes" sourceRef="g" targetRef="task_a"/>
    <bpmn:sequenceFlow id="f_no" sourceRef="g" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_end_a" sourceRef="task_a" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_end_b" sourceRef="task_b" targetRef="end_b"/>"#
}

#[test]
fn a_single_path_counts_every_element_and_finishes_all_tokens() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 7);
    let options = Level1Options { seed: 21, ..Level1Options::default() };
    let result = simulate_level1(&process, &parameters, &options).expect("the single path should run");

    assert_eq!(result.seed, 21);
    assert_eq!(result.trigger_tokens, 7);
    assert_eq!(result.tokens_created, 7);
    assert_eq!(result.finished_tokens, 7);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f1").tokens, 7);
    assert_eq!(flow(&result, "f2").tokens, 7);
    assert_eq!(flow(&result, "f1").source, "start");
    assert_eq!(flow(&result, "f1").target, "work");
    assert_eq!(activity(&result, "work").tokens, 7);
    assert_eq!(activity(&result, "work").kind, "task");
    assert_eq!(end_event(&result, "end").tokens, 7);
    assert!(result.stuck.is_empty());
    assert!(result.notes.is_empty());
}

#[test]
fn the_default_options_use_the_default_seed() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 1);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the single path should run");
    assert_eq!(result.seed, DEFAULT_SEED);
}

#[test]
fn the_same_seed_gives_the_same_result_and_a_different_seed_gives_another() {
    let process = parse_process(xor_split());
    let parameters = Parameters::new().with_trigger_count("start", 500).with_probability("f_yes", 70.0);
    let options = Level1Options { seed: 5, ..Level1Options::default() };
    let first = simulate_level1(&process, &parameters, &options).expect("the split should run");
    let second = simulate_level1(&process, &parameters, &options).expect("the split should run");
    let other = simulate_level1(&process, &parameters, &Level1Options { seed: 6, ..options }).expect("the split should run");

    assert_eq!(first, second);
    assert_ne!(flow(&first, "f_yes").tokens, flow(&other, "f_yes").tokens);
    assert_eq!(first.seed, 5);
    assert_eq!(other.seed, 6);
}

#[test]
fn an_xor_gateway_without_probabilities_splits_equally_and_both_paths_activate() {
    let process = parse_process(xor_split());
    let parameters = Parameters::new().with_trigger_count("start", 1_000);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the split should run");

    let yes = flow(&result, "f_yes").tokens;
    let no = flow(&result, "f_no").tokens;
    assert_eq!(yes + no, 1_000);
    assert!(yes > 400 && no > 400, "both ways out should get about half: {yes} and {no}");
    assert_eq!(result.finished_tokens, 1_000);
    assert!(result.all_finished);
    assert_eq!(activity(&result, "task_a").tokens, yes);
    assert_eq!(activity(&result, "task_b").tokens, no);
    assert_eq!(end_event(&result, "end_a").tokens, yes);
    assert_eq!(end_event(&result, "end_b").tokens, no);
}

#[test]
fn an_explicit_probability_leaves_the_rest_to_the_other_flow() {
    let process = parse_process(xor_split());
    let parameters = Parameters::new().with_trigger_count("start", 2_000).with_probability("f_yes", 70.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the split should run");

    let yes = flow(&result, "f_yes").tokens;
    let no = flow(&result, "f_no").tokens;
    assert_eq!(yes + no, 2_000);
    assert!(yes > 1_300 && yes < 1_500, "f_yes at 70 percent should get about 1400 of 2000: {yes}");
    assert!(no > 0 && no < 700);
}

#[test]
fn a_deterministic_route_gives_hand_computed_counts() {
    let process = parse_process(xor_split());
    let parameters = Parameters::new().with_trigger_count("start", 5).with_probability("f_yes", 100.0).with_probability("f_no", 0.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the split should run");

    assert_eq!(flow(&result, "f_yes").tokens, 5);
    assert_eq!(flow(&result, "f_no").tokens, 0);
    assert_eq!(activity(&result, "task_a").tokens, 5);
    assert_eq!(activity(&result, "task_b").tokens, 0);
    assert_eq!(result.finished_tokens, 5);
    assert!(result.all_finished);
}

#[test]
fn conditions_on_the_flows_of_an_exclusive_gateway_do_not_stop_the_probability_routing() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:exclusiveGateway id="g"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_a</bpmn:outgoing><bpmn:outgoing>f_b</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_a</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g"/>
    <bpmn:sequenceFlow id="f_a" sourceRef="g" targetRef="end_a"><bpmn:conditionExpression>bpmn:amount gt 100</bpmn:conditionExpression></bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="f_b" sourceRef="g" targetRef="end_b"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 4).with_probability("f_a", 100.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the gateway should route by probability");
    assert_eq!(flow(&result, "f_a").tokens, 4);
    assert_eq!(flow(&result, "f_b").tokens, 0);
}

#[test]
fn a_default_flow_takes_the_remainder() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:exclusiveGateway id="g" default="f_default"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_a</bpmn:outgoing><bpmn:outgoing>f_default</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_a</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_default"><bpmn:incoming>f_default</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g"/>
    <bpmn:sequenceFlow id="f_a" sourceRef="g" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_default" sourceRef="g" targetRef="end_default"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1_000).with_probability("f_a", 80.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the default flow should take the remainder");
    let a = flow(&result, "f_a").tokens;
    let default = flow(&result, "f_default").tokens;
    assert_eq!(a + default, 1_000);
    assert!(a > 700 && default > 100 && default < 300, "80/20 should give about 800 and 200: {a} and {default}");

    let bad = Parameters::new().with_trigger_count("start", 1).with_probability("f_default", 20.0);
    let error = simulate_level1(&process, &bad, &Level1Options::default()).expect_err("a default flow cannot carry a probability");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "f_default"), "{error}");
}

#[test]
fn a_parallel_split_makes_a_token_on_each_way_and_the_join_waits_for_both() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="before"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:parallelGateway id="split"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f_b</bpmn:outgoing><bpmn:outgoing>f_c</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="branch_b"><bpmn:incoming>f_b</bpmn:incoming><bpmn:outgoing>f_jb</bpmn:outgoing></bpmn:task>
    <bpmn:task id="branch_c"><bpmn:incoming>f_c</bpmn:incoming><bpmn:outgoing>f_jc</bpmn:outgoing></bpmn:task>
    <bpmn:parallelGateway id="join"><bpmn:incoming>f_jb</bpmn:incoming><bpmn:incoming>f_jc</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="after"><bpmn:incoming>f2</bpmn:incoming><bpmn:outgoing>f3</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f3</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="before"/>
    <bpmn:sequenceFlow id="f1" sourceRef="before" targetRef="split"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="split" targetRef="branch_b"/>
    <bpmn:sequenceFlow id="f_c" sourceRef="split" targetRef="branch_c"/>
    <bpmn:sequenceFlow id="f_jb" sourceRef="branch_b" targetRef="join"/>
    <bpmn:sequenceFlow id="f_jc" sourceRef="branch_c" targetRef="join"/>
    <bpmn:sequenceFlow id="f2" sourceRef="join" targetRef="after"/>
    <bpmn:sequenceFlow id="f3" sourceRef="after" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 5);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the parallel split and join should run");

    assert_eq!(flow(&result, "f_b").tokens, 5);
    assert_eq!(flow(&result, "f_c").tokens, 5);
    assert_eq!(flow(&result, "f_jb").tokens, 5);
    assert_eq!(flow(&result, "f_jc").tokens, 5);
    assert_eq!(activity(&result, "branch_b").tokens, 5);
    assert_eq!(activity(&result, "branch_c").tokens, 5);
    assert_eq!(flow(&result, "f2").tokens, 5, "the join should fire once for each pair");
    assert_eq!(activity(&result, "after").tokens, 5);
    assert_eq!(end_event(&result, "end").tokens, 5);
    assert_eq!(result.finished_tokens, 5);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(result.tokens_created, 10, "five trigger tokens and one forked token for each");
}

#[test]
fn a_parallel_split_without_a_join_finishes_every_branch() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:parallelGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_a</bpmn:outgoing><bpmn:outgoing>f_b</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_a</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="f_a" sourceRef="split" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="split" targetRef="end_b"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 3);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the split should run");
    assert_eq!(end_event(&result, "end_a").tokens, 3);
    assert_eq!(end_event(&result, "end_b").tokens, 3);
    assert_eq!(result.finished_tokens, 6);
    assert_eq!(end_event(&result, "end_a").tokens + end_event(&result, "end_b").tokens, result.finished_tokens);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(result.tokens_created, 6);
}

#[test]
fn a_dead_end_leaves_tokens_unfinished_and_names_the_element() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:exclusiveGateway id="g"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_dead</bpmn:outgoing><bpmn:outgoing>f_live</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:task id="dead" name="Stops"><bpmn:incoming>f_dead</bpmn:incoming></bpmn:task>
    <bpmn:task id="live"><bpmn:incoming>f_live</bpmn:incoming><bpmn:outgoing>f_end</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f_end</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g"/>
    <bpmn:sequenceFlow id="f_dead" sourceRef="g" targetRef="dead"/>
    <bpmn:sequenceFlow id="f_live" sourceRef="g" targetRef="live"/>
    <bpmn:sequenceFlow id="f_end" sourceRef="live" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 200).with_probability("f_dead", 50.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the split should run");

    let dead = flow(&result, "f_dead").tokens;
    let live = flow(&result, "f_live").tokens;
    assert_eq!(dead + live, 200);
    assert!(dead > 0 && live > 0);
    assert!(!result.all_finished);
    assert_eq!(result.finished_tokens, live);
    assert_eq!(result.unfinished_tokens, dead);
    assert_eq!(result.finished_tokens + result.unfinished_tokens, result.trigger_tokens);
    let stuck = result.stuck.iter().find(|stuck| stuck.element == "dead").expect("the dead-end task should be listed");
    assert_eq!(stuck.tokens, dead);
    assert_eq!(stuck.reason, "no outgoing flow");
    assert_eq!(stuck.name.as_deref(), Some("Stops"));
    assert_eq!(end_event(&result, "end").tokens, live);
}

#[test]
fn a_parallel_join_that_never_gets_all_its_tokens_reports_the_tokens_waiting() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="only_one_way"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_to_join</bpmn:outgoing></bpmn:task>
    <bpmn:parallelGateway id="join"><bpmn:incoming>f_to_join</bpmn:incoming><bpmn:incoming>f_never</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="dead" name="Unreachable"><bpmn:incoming>f_never</bpmn:incoming></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="only_one_way"/>
    <bpmn:sequenceFlow id="f_to_join" sourceRef="only_one_way" targetRef="join"/>
    <bpmn:sequenceFlow id="f_never" sourceRef="dead" targetRef="join"/>
    <bpmn:sequenceFlow id="f2" sourceRef="join" targetRef="end"/>"#;
    // Nothing leads to "dead", so the second way into the join never gets a token and the join never fires.
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 3);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the run should finish with waiting tokens");
    assert_eq!(flow(&result, "f_to_join").tokens, 3);
    assert_eq!(flow(&result, "f2").tokens, 0, "the join never fires");
    assert_eq!(result.finished_tokens, 0);
    assert_eq!(result.unfinished_tokens, 3);
    assert!(!result.all_finished);
    let waiting = result.stuck.iter().find(|stuck| stuck.element == "join").expect("the join should be listed");
    assert_eq!(waiting.tokens, 3);
    assert_eq!(waiting.reason, "waiting at a parallel join");
}

#[test]
fn a_loop_stops_at_the_step_limit_with_a_plain_error() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work" name="Work"><bpmn:incoming>f0</bpmn:incoming><bpmn:incoming>f_back</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:exclusiveGateway id="g"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f_back</bpmn:outgoing><bpmn:outgoing>f_exit</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:endEvent id="end"><bpmn:incoming>f_exit</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="g"/>
    <bpmn:sequenceFlow id="f_back" sourceRef="g" targetRef="work"/>
    <bpmn:sequenceFlow id="f_exit" sourceRef="g" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1).with_probability("f_back", 100.0);
    let options = Level1Options { max_steps: 25, ..Level1Options::default() };
    let error = simulate_level1(&process, &parameters, &options).expect_err("an endless loop should stop at the limit");
    assert!(matches!(error, Error::LimitReached { limit: 25, what: "steps for one token", .. }), "{error}");
    let text = error.to_string();
    assert!(text.contains("limit of 25 steps for one token"), "{text}");
}

#[test]
fn the_token_limit_stops_a_run_that_creates_too_many_tokens() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 5);
    let options = Level1Options { max_tokens: 3, ..Level1Options::default() };
    let error = simulate_level1(&process, &parameters, &options).expect_err("more trigger tokens than the limit should stop");
    assert!(matches!(error, Error::LimitReached { limit: 3, what: "tokens in all", .. }), "{error}");
    assert!(error.to_string().contains("limit of 3 tokens in all"), "{error}");
}

#[test]
fn missing_and_invalid_trigger_counts_are_plain_errors() {
    let process = parse_process(one_task());
    let missing = simulate_level1(&process, &Parameters::new(), &Level1Options::default()).expect_err("a start event needs a trigger count");
    assert!(matches!(missing, Error::InvalidParameter { ref element, .. } if element == "start"), "{missing}");
    assert!(missing.to_string().contains("no trigger count"), "{missing}");

    let zero = Parameters::new().with_trigger_count("start", 0);
    let error = simulate_level1(&process, &zero, &Level1Options::default()).expect_err("zero tokens is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "start"), "{error}");

    let wrong_element = Parameters::new().with_trigger_count("work", 2);
    let error = simulate_level1(&process, &wrong_element, &Level1Options::default()).expect_err("a trigger count on a task is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
}

#[test]
fn invalid_probabilities_are_plain_errors() {
    let process = parse_process(xor_split());
    let run = |parameters: Parameters| simulate_level1(&process, &parameters, &Level1Options::default());

    for bad_value in [-1.0, 100.5, f64::NAN, f64::INFINITY] {
        let error = run(Parameters::new().with_trigger_count("start", 1).with_probability("f_yes", bad_value))
            .expect_err("a probability outside 0 to 100 should be refused");
        assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "f_yes"), "{error}");
    }

    let unknown_flow = run(Parameters::new().with_trigger_count("start", 1).with_probability("f_missing", 50.0))
        .expect_err("a probability on an unknown flow is refused");
    assert!(matches!(unknown_flow, Error::InvalidParameter { ref element, .. } if element == "f_missing"), "{unknown_flow}");

    let task_flow = parse_process(one_task());
    let error =
        simulate_level1(&task_flow, &Parameters::new().with_trigger_count("start", 1).with_probability("f2", 50.0), &Level1Options::default())
            .expect_err("a probability on a flow out of a task is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "f2"), "{error}");

    let too_much = run(Parameters::new().with_trigger_count("start", 1).with_probability("f_yes", 60.0).with_probability("f_no", 60.0))
        .expect_err("probabilities adding up to more than 100 are refused");
    assert!(matches!(too_much, Error::InvalidParameter { ref element, .. } if element == "g"), "{too_much}");

    let too_little = run(Parameters::new().with_trigger_count("start", 1).with_probability("f_yes", 60.0).with_probability("f_no", 30.0))
        .expect_err("probabilities adding up to less than 100 with no flow left to take the rest are refused");
    assert!(matches!(too_little, Error::InvalidParameter { ref element, .. } if element == "g"), "{too_little}");

    let all_zero = run(Parameters::new().with_trigger_count("start", 1).with_probability("f_yes", 0.0).with_probability("f_no", 0.0))
        .expect_err("no positive probability is refused");
    assert!(matches!(all_zero, Error::InvalidParameter { ref element, .. } if element == "g"), "{all_zero}");
}

fn inclusive_split_join() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:inclusiveGateway id="split" name="Split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:task id="task_a" name="A"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>f_aj</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b" name="B"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>f_bj</bpmn:outgoing></bpmn:task>
    <bpmn:inclusiveGateway id="join" name="Join"><bpmn:incoming>f_aj</bpmn:incoming><bpmn:incoming>f_bj</bpmn:incoming><bpmn:outgoing>f_out</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:endEvent id="end"><bpmn:incoming>f_out</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="task_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_aj" sourceRef="task_a" targetRef="join"/>
    <bpmn:sequenceFlow id="f_bj" sourceRef="task_b" targetRef="join"/>
    <bpmn:sequenceFlow id="f_out" sourceRef="join" targetRef="end"/>"#
}

#[test]
fn an_inclusive_split_takes_every_activated_flow_and_its_join_waits_for_them() {
    let process = parse_process(inclusive_split_join());
    let parameters = Parameters::new().with_trigger_count("start", 3).with_probability("fa", 100.0).with_probability("fb", 100.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("both inclusive branches should run");

    assert_eq!(result.trigger_tokens, 3);
    assert_eq!(result.tokens_created, 6, "each trigger forks one token for the second activated branch");
    assert_eq!(result.finished_tokens, 3);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    for id in ["f0", "fa", "fb", "f_aj", "f_bj", "f_out"] {
        assert_eq!(flow(&result, id).tokens, 3, "{id}");
    }
    assert_eq!(activity(&result, "task_a").tokens, 3);
    assert_eq!(activity(&result, "task_b").tokens, 3);
    assert_eq!(end_event(&result, "end").tokens, 3);
    assert!(result.stuck.is_empty());
}

#[test]
fn an_inclusive_join_does_not_wait_for_an_unselected_branch() {
    let process = parse_process(inclusive_split_join());
    let parameters = Parameters::new().with_trigger_count("start", 2).with_probability("fa", 100.0).with_probability("fb", 0.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("one inclusive branch should run");

    assert_eq!(result.trigger_tokens, 2);
    assert_eq!(result.tokens_created, 2);
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "fa").tokens, 2);
    assert_eq!(flow(&result, "fb").tokens, 0);
    assert_eq!(flow(&result, "f_aj").tokens, 2);
    assert_eq!(flow(&result, "f_bj").tokens, 0);
    assert_eq!(flow(&result, "f_out").tokens, 2);
    assert_eq!(activity(&result, "task_b").tokens, 0);
    assert!(result.stuck.is_empty());
}

#[test]
fn inclusive_activation_probabilities_are_independent_and_equal_split_when_unset() {
    let process = parse_process(inclusive_split_join());
    let parameters = Parameters::new().with_trigger_count("start", 1_000);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the inclusive split should run");

    let a = flow(&result, "fa").tokens;
    let b = flow(&result, "fb").tokens;
    assert!(a > 0 && b > 0, "both branches should be activated at least once: {a} and {b}");
    assert!(a < 1_000 && b < 1_000, "independent activation should leave some tokens on one branch only: {a} and {b}");
    assert_eq!(a + b, result.tokens_created, "every selected branch carries one token");
    assert_eq!(flow(&result, "f_out").tokens, 1_000);
    assert_eq!(result.finished_tokens, 1_000);
    assert!(result.all_finished);
    assert!(result.stuck.is_empty());
}

#[test]
fn an_inclusive_default_flow_takes_the_rest_and_cannot_have_a_probability() {
    let process = parse_process(inclusive_split_join());
    let parameters = Parameters::new().with_trigger_count("start", 500).with_probability("fa", 40.0);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the inclusive split should run");
    let a = flow(&result, "fa").tokens;
    let b = flow(&result, "fb").tokens;
    assert!(a > 0 && b > 0, "both branches should activate: {a} and {b}");
    assert_eq!(result.finished_tokens, 500);
    assert!(result.all_finished);

    let body = inclusive_split_join().replace(r#"id="split" name="Split""#, r#"id="split" name="Split" default="fb""#);
    let default_process = parse_process(&body);
    let refused = simulate_level1(
        &default_process,
        &Parameters::new().with_trigger_count("start", 1).with_probability("fb", 50.0),
        &Level1Options::default(),
    )
    .expect_err("the default flow cannot also have an activation probability");
    assert!(matches!(refused, Error::InvalidParameter { ref element, .. } if element == "fb"), "{refused}");

    let all_zero = simulate_level1(
        &process,
        &Parameters::new().with_trigger_count("start", 1).with_probability("fa", 0.0).with_probability("fb", 0.0),
        &Level1Options::default(),
    )
    .expect_err("no positive activation probability is refused");
    assert!(matches!(all_zero, Error::InvalidParameter { ref element, .. } if element == "split"), "{all_zero}");
}

#[test]
fn nested_inclusive_splits_are_refused_explicitly() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:inclusiveGateway id="outer"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_a</bpmn:outgoing><bpmn:outgoing>f_b</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:inclusiveGateway id="inner"><bpmn:incoming>f_a</bpmn:incoming><bpmn:outgoing>f_c</bpmn:outgoing><bpmn:outgoing>f_d</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_c</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_d</bpmn:incoming><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="outer"/>
    <bpmn:sequenceFlow id="f_a" sourceRef="outer" targetRef="inner"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="outer" targetRef="end_b"/>
    <bpmn:sequenceFlow id="f_c" sourceRef="inner" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_d" sourceRef="inner" targetRef="end_b"/>"#;
    let error = simulate_level1(&parse_process(body), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a nested inclusive split is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "inner"), "{error}");
}

fn event_based_gateway() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:eventBasedGateway id="g_event" name="Wait for one"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_timer</bpmn:outgoing><bpmn:outgoing>f_message</bpmn:outgoing></bpmn:eventBasedGateway>
    <bpmn:intermediateCatchEvent id="catch_timer" name="Timer"><bpmn:incoming>f_timer</bpmn:incoming><bpmn:outgoing>f_end_t</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:intermediateCatchEvent id="catch_message" name="Message"><bpmn:incoming>f_message</bpmn:incoming><bpmn:outgoing>f_end_m</bpmn:outgoing><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end_t"><bpmn:incoming>f_end_t</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_m"><bpmn:incoming>f_end_m</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g_event"/>
    <bpmn:sequenceFlow id="f_timer" sourceRef="g_event" targetRef="catch_timer"/>
    <bpmn:sequenceFlow id="f_message" sourceRef="g_event" targetRef="catch_message"/>
    <bpmn:sequenceFlow id="f_end_t" sourceRef="catch_timer" targetRef="end_t"/>
    <bpmn:sequenceFlow id="f_end_m" sourceRef="catch_message" targetRef="end_m"/>"#
}

#[test]
fn an_event_based_gateway_routes_one_catching_event_way_at_validation() {
    let process = parse_process(event_based_gateway());
    let equal = simulate_level1(&process, &Parameters::new().with_trigger_count("start", 1_000), &Level1Options::default())
        .expect("the event-based gateway should validate");
    let timer = flow(&equal, "f_timer").tokens;
    let message = flow(&equal, "f_message").tokens;
    assert!(timer > 0 && message > 0, "both catching event routes should be used: {timer} and {message}");
    assert_eq!(timer + message, 1_000);
    assert_eq!(equal.finished_tokens, 1_000);
    assert!(equal.all_finished);

    let forced = simulate_level1(&process, &Parameters::new().with_trigger_count("start", 3).with_probability("f_timer", 100.0), &Level1Options::default())
        .expect("the event-based gateway should validate");
    assert_eq!(flow(&forced, "f_timer").tokens, 3);
    assert_eq!(flow(&forced, "f_message").tokens, 0);
    assert_eq!(activity(&forced, "catch_timer").tokens, 3);
    assert_eq!(activity(&forced, "catch_message").tokens, 0);
}

#[test]
fn an_event_based_gateway_requires_catching_event_targets_and_refuses_parallel() {
    let task_case = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:eventBasedGateway id="g_event"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:eventBasedGateway>
    <bpmn:task id="middle"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g_event"/>
    <bpmn:sequenceFlow id="f1" sourceRef="g_event" targetRef="middle"/>
    <bpmn:sequenceFlow id="f2" sourceRef="middle" targetRef="end"/>"#;
    let error = simulate_level1(&parse_process(task_case), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a task after an event-based gateway is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "g_event"), "{error}");
    assert!(error.to_string().contains("catching events"), "{error}");

    let none_case = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:eventBasedGateway id="g_event"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:eventBasedGateway>
    <bpmn:intermediateCatchEvent id="middle"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g_event"/>
    <bpmn:sequenceFlow id="f1" sourceRef="g_event" targetRef="middle"/>
    <bpmn:sequenceFlow id="f2" sourceRef="middle" targetRef="end"/>"#;
    let error = simulate_level1(&parse_process(none_case), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a none intermediate event after an event-based gateway is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "g_event"), "{error}");

    let parallel = event_based_gateway().replace(
        r#"<bpmn:eventBasedGateway id="g_event" name="Wait for one">"#,
        r#"<bpmn:eventBasedGateway id="g_event" name="Wait for one" eventGatewayType="Parallel">"#,
    );
    let error = simulate_level1(&parse_process(&parallel), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a parallel event-based gateway is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "g_event"), "{error}");
    assert!(error.to_string().contains("parallel event-based"), "{error}");
}

fn standard_loop_body() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="looped" name="Repeat"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:standardLoopCharacteristics/></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="looped"/>
    <bpmn:sequenceFlow id="f1" sourceRef="looped" targetRef="end"/>"#
}

#[test]
fn a_standard_loop_repeats_an_activity_for_its_sim_loop_count() {
    let process = parse_process(standard_loop_body());
    let parameters = Parameters::new().with_trigger_count("start", 2).with_loop_count("looped", 3);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("a standard loop with a loop count should run");
    assert_eq!(result.trigger_tokens, 2);
    assert_eq!(result.tokens_created, 2);
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert_eq!(activity(&result, "looped").tokens, 6, "two tokens repeat the task three times each");
    assert_eq!(flow(&result, "f0").tokens, 2);
    assert_eq!(flow(&result, "f1").tokens, 2);
    assert_eq!(end_event(&result, "end").tokens, 2);

    let missing = simulate_level1(&process, &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a standard loop needs a loop count");
    assert!(matches!(missing, Error::InvalidParameter { ref element, .. } if element == "looped"), "{missing}");
    assert!(missing.to_string().contains("SIM_LoopCount"), "{missing}");

    let zero = simulate_level1(&process, &Parameters::new().with_trigger_count("start", 1).with_loop_count("looped", 0), &Level1Options::default())
        .expect_err("a loop count of zero is refused");
    assert!(matches!(zero, Error::InvalidParameter { ref element, .. } if element == "looped"), "{zero}");

    let misplaced = simulate_level1(&parse_process(one_task()), &Parameters::new().with_trigger_count("start", 1).with_loop_count("work", 2), &Level1Options::default())
        .expect_err("a loop count on a task without a loop marker is refused");
    assert!(matches!(misplaced, Error::InvalidParameter { ref element, .. } if element == "work"), "{misplaced}");

    let sub_loop = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="sub" name="Looping sub"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:standardLoopCharacteristics/>
      <bpmn:startEvent id="s2"><bpmn:outgoing>fs</bpmn:outgoing></bpmn:startEvent>
      <bpmn:task id="inner"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="e2"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="s2" targetRef="inner"/>
      <bpmn:sequenceFlow id="fe" sourceRef="inner" targetRef="e2"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="sub"/>
    <bpmn:sequenceFlow id="f1" sourceRef="sub" targetRef="end"/>"#;
    let error = simulate_level1(&parse_process(sub_loop), &Parameters::new().with_trigger_count("start", 1).with_loop_count("sub", 2), &Level1Options::default())
        .expect_err("a standard loop on an expanded sub-process is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "sub"), "{error}");
}

#[test]
fn a_timer_event_sub_process_is_refused_at_validation() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="es" triggeredByEvent="true">
      <bpmn:startEvent id="es_start"><bpmn:outgoing>fs</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:startEvent>
      <bpmn:task id="es_task"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="es_end"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="es_start" targetRef="es_task"/>
      <bpmn:sequenceFlow id="fe" sourceRef="es_task" targetRef="es_end"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f0</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="end"/>"#;
    let error = simulate_level1(&parse_process(body), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("an event sub-process needs time analysis");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "es"), "{error}");
    assert!(error.to_string().contains("Level 2"), "{error}");
}

#[test]
fn a_timer_boundary_event_is_refused_at_validation() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="work"><bpmn:outgoing>f_b</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="be" targetRef="end_b"/>"#;
    let error = simulate_level1(&parse_process(body), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default())
        .expect_err("a timer boundary event needs time analysis");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "be"), "{error}");
    assert!(error.to_string().contains("Level 2"), "{error}");
}

#[test]
fn unsupported_gateways_are_refused_with_the_element_id() {
    for (tag, id) in [("complexGateway", "g_complex")] {
        let body = format!(
            r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:{tag} id="{id}"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:{tag}>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="{id}"/>
    <bpmn:sequenceFlow id="f1" sourceRef="{id}" targetRef="end"/>"#
        );
        let process = parse_process(&body);
        let parameters = Parameters::new().with_trigger_count("start", 1);
        let error = simulate_level1(&process, &parameters, &Level1Options::default()).expect_err("the gateway kind is not simulated");
        assert!(matches!(error, Error::Unsupported { ref element, .. } if element == id), "{error}");
        assert!(error.to_string().contains(tag), "{error}");
    }
}

#[test]
fn unsupported_constructs_are_refused_with_the_element_id() {
    let run = |body: &str| simulate_level1(&parse_process(body), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default());

    let boundary = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="work"><bpmn:outgoing>f_b</bpmn:outgoing></bpmn:boundaryEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="be" targetRef="end_b"/>"#;
    let error = run(boundary).expect_err("a boundary event is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "be"), "{error}");

    let event_sub = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="es" triggeredByEvent="true"><bpmn:startEvent id="s2"/></bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f0</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="end"/>"#;
    let error = run(event_sub).expect_err("an event sub-process is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "es"), "{error}");

    let ad_hoc = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:adHocSubProcess id="adhoc"><bpmn:startEvent id="s2"/><bpmn:endEvent id="e2"/></bpmn:adHocSubProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f0</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="end"/>"#;
    let error = run(ad_hoc).expect_err("an ad-hoc sub-process is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "adhoc"), "{error}");

    let multi_instance = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="many"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:multiInstanceLoopCharacteristics/></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="many"/>
    <bpmn:sequenceFlow id="f1" sourceRef="many" targetRef="end"/>"#;
    let error = run(multi_instance).expect_err("a multi-instance marker is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "many"), "{error}");

    let conditional_task_flow = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"><bpmn:conditionExpression>yes</bpmn:conditionExpression></bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>"#;
    let error = run(conditional_task_flow).expect_err("a conditional flow out of a task is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "f1"), "{error}");

    let default_on_task = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="chooser" default="f2"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="chooser"/>
    <bpmn:sequenceFlow id="f1" sourceRef="chooser" targetRef="end"/>
    <bpmn:sequenceFlow id="f2" sourceRef="chooser" targetRef="end"/>"#;
    let error = run(default_on_task).expect_err("a default flow on a task is not simulated");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "chooser"), "{error}");
}

#[test]
fn an_embedded_sub_process_is_simulated_as_part_of_its_parent() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="sub" name="Sub">
      <bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing>
      <bpmn:startEvent id="inner_start"><bpmn:outgoing>fs</bpmn:outgoing></bpmn:startEvent>
      <bpmn:task id="inner_task"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="inner_end"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="inner_start" targetRef="inner_task"/>
      <bpmn:sequenceFlow id="fe" sourceRef="inner_task" targetRef="inner_end"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="sub"/>
    <bpmn:sequenceFlow id="f2" sourceRef="sub" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 3);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the embedded sub-process should run");

    assert_eq!(activity(&result, "sub").tokens, 3);
    assert_eq!(activity(&result, "sub").kind, "subProcess");
    assert_eq!(activity(&result, "inner_task").tokens, 3);
    assert_eq!(flow(&result, "fs").tokens, 3);
    assert_eq!(flow(&result, "fe").tokens, 3);
    assert_eq!(end_event(&result, "inner_end").tokens, 3);
    assert_eq!(flow(&result, "f2").tokens, 3);
    assert_eq!(end_event(&result, "end").tokens, 3);
    assert_eq!(result.finished_tokens, 3);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
}

#[test]
fn a_call_activity_is_an_activity_with_a_note() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:callActivity id="call" name="Call the other process" calledElement="other"/>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="call"/>
    <bpmn:sequenceFlow id="f1" sourceRef="call" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 2);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the call activity should run as an activity");
    assert_eq!(activity(&result, "call").tokens, 2);
    assert_eq!(activity(&result, "call").kind, "callActivity");
    assert_eq!(result.finished_tokens, 2);
    let note = result.notes.iter().find(|note| note.element == "call").expect("a call activity should be noted");
    assert!(note.message.contains("simulated as an activity"), "{}", note.message);
}

#[test]
fn intermediate_events_and_an_end_event_with_a_definition_are_simulated_as_plain_nodes() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateCatchEvent id="wait_one"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:intermediateThrowEvent id="tell_one"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:intermediateThrowEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming><bpmn:terminateEventDefinition/></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="wait_one"/>
    <bpmn:sequenceFlow id="f1" sourceRef="wait_one" targetRef="tell_one"/>
    <bpmn:sequenceFlow id="f2" sourceRef="tell_one" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("the plain nodes should run");
    assert_eq!(activity(&result, "wait_one").tokens, 1);
    assert_eq!(activity(&result, "wait_one").kind, "intermediateCatchEvent");
    assert_eq!(activity(&result, "tell_one").tokens, 1);
    assert_eq!(activity(&result, "tell_one").kind, "intermediateThrowEvent");
    assert_eq!(end_event(&result, "end").tokens, 1);
    let note = result.notes.iter().find(|note| note.element == "end").expect("a defined end event should be noted");
    assert!(note.message.contains("plain end event"), "{}", note.message);
}

#[test]
fn invalid_models_are_plain_errors() {
    let run =
        |body: &str| simulate_level1(&parse_process_lenient(body), &Parameters::new().with_trigger_count("start", 1), &Level1Options::default());

    let no_start = r#"    <bpmn:task id="work"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>"#;
    let error = run(no_start).expect_err("a process without a start event cannot run");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "p1"), "{error}");
    assert!(error.to_string().contains("no start event"), "{error}");

    let no_end = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f1</bpmn:incoming></bpmn:task>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="work"/>"#;
    let error = run(no_end).expect_err("a process without an end event cannot run");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "p1"), "{error}");
    assert!(error.to_string().contains("no end event"), "{error}");

    let dangling = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:endEvent id="end"/>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="nowhere"/>"#;
    let error = run(dangling).expect_err("a dangling flow cannot run");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "f1"), "{error}");
    assert!(error.to_string().contains("nowhere"), "{error}");

    let sub_without_start = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="sub">
      <bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing>
      <bpmn:task id="inner_task"><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="inner_end"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fe" sourceRef="inner_task" targetRef="inner_end"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="sub"/>
    <bpmn:sequenceFlow id="f2" sourceRef="sub" targetRef="end"/>"#;
    let error = run(sub_without_start).expect_err("a sub-process with content needs a start event");
    assert!(matches!(error, Error::InvalidModel { ref element, .. } if element == "sub"), "{error}");
    assert!(error.to_string().contains("no start event"), "{error}");
}

#[test]
fn data_objects_and_artifacts_do_not_bother_the_run() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:dataObjectReference id="doc" dataObjectRef="d1"/>
    <bpmn:textAnnotation id="note"><bpmn:text>A note</bpmn:text></bpmn:textAnnotation>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 2);
    let result = simulate_level1(&process, &parameters, &Level1Options::default()).expect("data and artifacts do not stop the run");
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
}
