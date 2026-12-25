//! Level 2 (time analysis) on small hand-written BPMN processes of our own (docs/79-simulation.md).
use layoutcraft_bpmn::model::Process;
use layoutcraft_sim::{
    simulate_level2, ActivityTimeResult, Distribution, Error, FlowResult, Level2Options, Level2Results, Parameters, Stats, DEFAULT_MAX_TIME,
    DEFAULT_SEED,
};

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

fn parse_process(body: &str) -> Process {
    let text = document(body);
    let (definitions, report) = layoutcraft_bpmn::read_str(&text).expect("the test process should be read");
    assert!(report.is_empty(), "the test process should read as written: {:?}", report.findings);
    let process = definitions.processes().next().expect("the test process should have a process").clone();
    process
}

fn flow<'a>(result: &'a Level2Results, id: &str) -> &'a FlowResult {
    result.flows.iter().find(|flow| flow.id == id).unwrap_or_else(|| panic!("no flow result for {id}"))
}

fn activity<'a>(result: &'a Level2Results, id: &str) -> &'a ActivityTimeResult {
    result.activities.iter().find(|activity| activity.id == id).unwrap_or_else(|| panic!("no activity result for {id}"))
}

fn stats<'a>(value: Option<&'a Stats>, what: &str) -> &'a Stats {
    value.unwrap_or_else(|| panic!("no {what} stats"))
}

fn constant(minutes: f64) -> Distribution {
    Distribution::Constant(minutes)
}

fn one_task() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work" name="Work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>"#
}

fn two_tasks() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="first" name="First"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:task id="second" name="Second"><bpmn:incoming>f2</bpmn:incoming><bpmn:outgoing>f3</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f3</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="first"/>
    <bpmn:sequenceFlow id="f2" sourceRef="first" targetRef="second"/>
    <bpmn:sequenceFlow id="f3" sourceRef="second" targetRef="end"/>"#
}

#[test]
fn one_task_with_a_constant_duration_gives_exact_min_max_mean_and_sum() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 3).with_duration("work", constant(10.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the one-task process should run");

    assert_eq!(result.seed, DEFAULT_SEED);
    assert_eq!(result.trigger_tokens, 3);
    assert_eq!(result.finished_tokens, 3);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(result.makespan, Some(10.0), "without an inter-arrival all three tokens start at time 0");
    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (3, 10.0, 10.0, 10.0, 30.0));
    assert_eq!(throughput.std_dev, 0.0, "identical throughput times have no spread");
    assert_eq!(result.total_wait, 0.0, "Level 2 has unlimited capacity, so nothing waits");

    let work = activity(&result, "work");
    assert_eq!(work.tokens, 3);
    let wait = stats(work.wait.as_ref(), "work wait");
    assert_eq!((wait.count, wait.min, wait.max, wait.mean, wait.sum), (3, 0.0, 0.0, 0.0, 0.0));
    let service = stats(work.service.as_ref(), "work service");
    assert_eq!((service.count, service.min, service.max, service.mean, service.sum), (3, 10.0, 10.0, 10.0, 30.0));
    let activity_throughput = stats(work.throughput.as_ref(), "work throughput");
    assert_eq!(
        (activity_throughput.count, activity_throughput.min, activity_throughput.max, activity_throughput.mean, activity_throughput.sum),
        (3, 10.0, 10.0, 10.0, 30.0)
    );
    assert_eq!(flow(&result, "f1").tokens, 3);
    assert_eq!(flow(&result, "f2").tokens, 3);
}

#[test]
fn two_serial_tasks_sum_their_means() {
    let process = parse_process(two_tasks());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_inter_arrival("start", constant(20.0))
        .with_duration("first", constant(5.0))
        .with_duration("second", constant(7.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the two-task process should run");

    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (2, 12.0, 12.0, 12.0, 24.0));
    assert_eq!(result.makespan, Some(32.0), "arrivals at 0 and 20, each taking 12");
    assert_eq!(stats(activity(&result, "first").service.as_ref(), "first service").mean, 5.0);
    assert_eq!(stats(activity(&result, "second").service.as_ref(), "second service").mean, 7.0);
    assert_eq!(stats(activity(&result, "first").throughput.as_ref(), "first throughput").mean, 5.0);
    assert_eq!(stats(activity(&result, "second").throughput.as_ref(), "second throughput").mean, 7.0);
    assert_eq!(stats(activity(&result, "second").wait.as_ref(), "second wait").max, 0.0);
    assert_eq!(stats(activity(&result, "first").wait.as_ref(), "first wait").max, 0.0);
}

#[test]
fn arrivals_follow_the_inter_arrival_interval_and_default_to_all_at_once() {
    let process = parse_process(one_task());
    let batch = Parameters::new().with_trigger_count("start", 3).with_duration("work", constant(5.0));
    let batch_result = simulate_level2(&process, &batch, &Level2Options::default()).expect("the batch should run");
    assert_eq!(batch_result.makespan, Some(5.0));

    let spaced = batch.with_inter_arrival("start", constant(10.0));
    let spaced_result = simulate_level2(&process, &spaced, &Level2Options::default()).expect("the spaced arrivals should run");
    assert_eq!(spaced_result.makespan, Some(25.0), "arrivals at 0, 10 and 20, each taking 5");
    let throughput = stats(spaced_result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (3, 5.0, 5.0, 5.0, 15.0));
}

#[test]
fn a_parallel_split_and_join_wait_for_the_slower_branch() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:parallelGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_a</bpmn:outgoing><bpmn:outgoing>f_b</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="branch_a"><bpmn:incoming>f_a</bpmn:incoming><bpmn:outgoing>f_ja</bpmn:outgoing></bpmn:task>
    <bpmn:task id="branch_b"><bpmn:incoming>f_b</bpmn:incoming><bpmn:outgoing>f_jb</bpmn:outgoing></bpmn:task>
    <bpmn:parallelGateway id="join"><bpmn:incoming>f_ja</bpmn:incoming><bpmn:incoming>f_jb</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="after"><bpmn:incoming>f2</bpmn:incoming><bpmn:outgoing>f3</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f3</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="f_a" sourceRef="split" targetRef="branch_a"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="split" targetRef="branch_b"/>
    <bpmn:sequenceFlow id="f_ja" sourceRef="branch_a" targetRef="join"/>
    <bpmn:sequenceFlow id="f_jb" sourceRef="branch_b" targetRef="join"/>
    <bpmn:sequenceFlow id="f2" sourceRef="join" targetRef="after"/>
    <bpmn:sequenceFlow id="f3" sourceRef="after" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("branch_a", constant(5.0))
        .with_duration("branch_b", constant(12.0))
        .with_duration("after", constant(3.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the parallel process should run");

    assert_eq!(result.makespan, Some(15.0), "the join waits for branch_b at 12, then after takes 3");
    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (1, 15.0, 15.0, 15.0, 15.0));
    assert_eq!(stats(activity(&result, "branch_a").service.as_ref(), "branch_a service").mean, 5.0);
    assert_eq!(stats(activity(&result, "branch_b").service.as_ref(), "branch_b service").mean, 12.0);
    assert_eq!(stats(activity(&result, "after").service.as_ref(), "after service").mean, 3.0);
    assert_eq!(activity(&result, "after").tokens, 1);
    assert_eq!(flow(&result, "f2").tokens, 1);
    assert_eq!(result.finished_tokens, 1);
    assert!(result.all_finished);
}

#[test]
fn a_seeded_distribution_run_is_stable_and_reproducible() {
    let process = parse_process(one_task());
    let duration = Distribution::parse("uniform(5, 15) min").expect("the duration text should parse");
    let parameters = Parameters::new().with_trigger_count("start", 100).with_duration("work", duration);
    let options = Level2Options { seed: 42, ..Level2Options::default() };
    let first = simulate_level2(&process, &parameters, &options).expect("the distribution run should run");
    let second = simulate_level2(&process, &parameters, &options).expect("the distribution run should run");
    let other = simulate_level2(&process, &parameters, &Level2Options { seed: 43, ..options }).expect("the distribution run should run");

    assert_eq!(first, second, "the same seed gives the same result");
    assert_ne!(first.throughput, other.throughput, "a different seed gives another sample");
    let service = stats(first.throughput.as_ref(), "process throughput");
    assert_eq!(service.count, 100);
    assert!(service.min >= 5.0 && service.max <= 15.0, "samples stay in the range: {} to {}", service.min, service.max);
    assert!(service.min < service.max, "a distribution run should not give one value");
    let activity_service = stats(activity(&first, "work").service.as_ref(), "work service");
    assert_eq!(activity_service, service, "with one task the activity time is the process time");
}

#[test]
fn a_missing_duration_is_a_plain_error_naming_the_activity() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 1);
    let error = simulate_level2(&process, &parameters, &Level2Options::default()).expect_err("an activity needs a service time");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("no service time"), "{error}");
}

#[test]
fn invalid_or_misplaced_durations_and_inter_arrivals_are_plain_errors() {
    let process = parse_process(one_task());
    let run = |parameters: Parameters| simulate_level2(&process, &parameters, &Level2Options::default());

    let on_start = run(Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(2.0)).with_duration("start", constant(2.0)))
        .expect_err("a start event has no service time");
    assert!(matches!(on_start, Error::InvalidParameter { ref element, .. } if element == "start"), "{on_start}");

    let unknown = run(Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(2.0)).with_duration("nowhere", constant(2.0)))
        .expect_err("a duration on an unknown element is refused");
    assert!(matches!(unknown, Error::InvalidParameter { ref element, .. } if element == "nowhere"), "{unknown}");

    let reversed = Distribution::Uniform { min: 10.0, max: 5.0 };
    let bad_duration =
        run(Parameters::new().with_trigger_count("start", 1).with_duration("work", reversed)).expect_err("an invalid distribution is refused");
    assert!(matches!(bad_duration, Error::InvalidParameter { ref element, .. } if element == "work"), "{bad_duration}");
    assert!(bad_duration.to_string().contains("not valid"), "{bad_duration}");

    let inter_on_task =
        run(Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(2.0)).with_inter_arrival("work", constant(3.0)))
            .expect_err("an inter-arrival belongs on a top-level start event");
    assert!(matches!(inter_on_task, Error::InvalidParameter { ref element, .. } if element == "work"), "{inter_on_task}");

    let bad_inter = run(Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(2.0))
        .with_inter_arrival("start", Distribution::Exponential { mean: 0.0 }))
    .expect_err("an invalid inter-arrival distribution is refused");
    assert!(matches!(bad_inter, Error::InvalidParameter { ref element, .. } if element == "start"), "{bad_inter}");
}

#[test]
fn the_time_limit_stops_a_run_with_a_plain_error() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(10.0));
    let options = Level2Options { max_time: 5.0, ..Level2Options::default() };
    let error = simulate_level2(&process, &parameters, &options).expect_err("the task ends after the time limit");
    assert!(matches!(error, Error::TimeLimitReached { ref element, limit } if element == "work" && limit == 5.0), "{error}");
    assert!(error.to_string().contains("limit of 5 simulated minutes"), "{error}");

    let arriving = Parameters::new().with_trigger_count("start", 2).with_inter_arrival("start", constant(10.0)).with_duration("work", constant(1.0));
    let error = simulate_level2(&process, &arriving, &Level2Options { max_time: 5.0, ..Level2Options::default() })
        .expect_err("the second arrival is after the time limit");
    assert!(matches!(error, Error::TimeLimitReached { ref element, limit } if element == "start" && limit == 5.0), "{error}");
    assert_eq!(DEFAULT_MAX_TIME, 1_000_000.0);
}

#[test]
fn the_token_limit_stops_a_run_and_a_loop_stops_at_the_step_limit() {
    let process = parse_process(one_task());
    let parameters = Parameters::new().with_trigger_count("start", 5).with_duration("work", constant(1.0));
    let error = simulate_level2(&process, &parameters, &Level2Options { max_tokens: 3, ..Level2Options::default() }).expect_err("too many tokens");
    assert!(matches!(error, Error::LimitReached { limit: 3, what: "tokens in all", .. }), "{error}");

    let loop_body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:incoming>f_back</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:exclusiveGateway id="g"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f_back</bpmn:outgoing><bpmn:outgoing>f_exit</bpmn:outgoing></bpmn:exclusiveGateway>
    <bpmn:endEvent id="end"><bpmn:incoming>f_exit</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="g"/>
    <bpmn:sequenceFlow id="f_back" sourceRef="g" targetRef="work"/>
    <bpmn:sequenceFlow id="f_exit" sourceRef="g" targetRef="end"/>"#;
    let loop_process = parse_process(loop_body);
    let loop_parameters = Parameters::new().with_trigger_count("start", 1).with_probability("f_back", 100.0).with_duration("work", constant(1.0));
    let error = simulate_level2(&loop_process, &loop_parameters, &Level2Options { max_steps: 25, ..Level2Options::default() })
        .expect_err("an endless loop stops at the step limit");
    assert!(matches!(error, Error::LimitReached { limit: 25, what: "steps for one token", .. }), "{error}");
}

#[test]
fn an_embedded_sub_process_is_timed_by_its_internal_activities_and_an_empty_one_needs_a_duration() {
    let with_content = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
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
    let process = parse_process(with_content);
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("inner_task", constant(7.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the embedded sub-process should run");

    assert_eq!(result.makespan, Some(7.0));
    let sub = activity(&result, "sub");
    assert_eq!(sub.tokens, 1);
    assert_eq!(stats(sub.service.as_ref(), "sub service").mean, 0.0, "the container takes no time of its own");
    assert_eq!(stats(activity(&result, "inner_task").service.as_ref(), "inner task service").mean, 7.0);
    assert_eq!(result.finished_tokens, 1);

    let container_duration =
        Parameters::new().with_trigger_count("start", 1).with_duration("inner_task", constant(7.0)).with_duration("sub", constant(3.0));
    let error =
        simulate_level2(&process, &container_duration, &Level2Options::default()).expect_err("a sub-process with content has no own duration");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "sub"), "{error}");

    let empty = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="sub"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="sub"/>
    <bpmn:sequenceFlow id="f1" sourceRef="sub" targetRef="end"/>"#;
    let empty_process = parse_process(empty);
    let missing = Parameters::new().with_trigger_count("start", 1);
    let error = simulate_level2(&empty_process, &missing, &Level2Options::default()).expect_err("an empty sub-process needs a duration");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "sub"), "{error}");
    let given = missing.with_duration("sub", constant(4.0));
    let result = simulate_level2(&empty_process, &given, &Level2Options::default()).expect("the empty sub-process should run");
    assert_eq!(result.makespan, Some(4.0));
}

#[test]
fn intermediate_events_take_an_optional_delay_and_call_activities_require_one() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateCatchEvent id="wait_one"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:callActivity id="call" name="Call"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:callActivity>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="wait_one"/>
    <bpmn:sequenceFlow id="f1" sourceRef="wait_one" targetRef="call"/>
    <bpmn:sequenceFlow id="f2" sourceRef="call" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("call", constant(6.0)).with_duration("wait_one", constant(2.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("an intermediate event takes an optional delay");
    assert_eq!(result.makespan, Some(8.0), "the timer wait of 2 minutes comes before the 6 minute call activity");
    assert_eq!(stats(activity(&result, "wait_one").service.as_ref(), "event service").mean, 2.0);
    assert_eq!(stats(activity(&result, "wait_one").throughput.as_ref(), "event throughput").mean, 2.0);
    assert_eq!(stats(activity(&result, "call").service.as_ref(), "call service").mean, 6.0);

    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("call", constant(6.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the process should run");
    assert_eq!(result.makespan, Some(6.0));
    assert_eq!(stats(activity(&result, "wait_one").service.as_ref(), "event service").mean, 0.0);
    assert_eq!(stats(activity(&result, "call").service.as_ref(), "call service").mean, 6.0);
    assert!(result.notes.iter().any(|note| note.element == "call"), "the call activity is noted");
}

#[test]
fn an_inclusive_join_waits_for_the_slower_activated_branch() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:inclusiveGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:task id="task_a"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>f_aj</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>f_bj</bpmn:outgoing></bpmn:task>
    <bpmn:inclusiveGateway id="join"><bpmn:incoming>f_aj</bpmn:incoming><bpmn:incoming>f_bj</bpmn:incoming><bpmn:outgoing>f_out</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:endEvent id="end"><bpmn:incoming>f_out</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="task_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_aj" sourceRef="task_a" targetRef="join"/>
    <bpmn:sequenceFlow id="f_bj" sourceRef="task_b" targetRef="join"/>
    <bpmn:sequenceFlow id="f_out" sourceRef="join" targetRef="end"/>"#;
    let process = parse_process(body);
    let both = Parameters::new()
        .with_trigger_count("start", 1)
        .with_probability("fa", 100.0)
        .with_probability("fb", 100.0)
        .with_duration("task_a", constant(10.0))
        .with_duration("task_b", constant(4.0));
    let result = simulate_level2(&process, &both, &Level2Options::default()).expect("both inclusive branches should run");
    assert_eq!(result.makespan, Some(10.0), "the inclusive join waits for the 10 minute branch");
    assert_eq!(stats(result.throughput.as_ref(), "process throughput").mean, 10.0);
    assert_eq!(flow(&result, "f_out").tokens, 1);
    assert_eq!(result.finished_tokens, 1);
    assert!(result.all_finished);

    let only_a = Parameters::new()
        .with_trigger_count("start", 1)
        .with_probability("fa", 100.0)
        .with_probability("fb", 0.0)
        .with_duration("task_a", constant(10.0))
        .with_duration("task_b", constant(4.0));
    let result = simulate_level2(&process, &only_a, &Level2Options::default()).expect("one inclusive branch should run");
    assert_eq!(result.makespan, Some(10.0));
    assert_eq!(flow(&result, "fb").tokens, 0);
    assert_eq!(flow(&result, "f_out").tokens, 1);
    assert!(result.all_finished);
}

fn event_based_gateway_body() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:eventBasedGateway id="g_event"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_timer</bpmn:outgoing><bpmn:outgoing>f_message</bpmn:outgoing></bpmn:eventBasedGateway>
    <bpmn:intermediateCatchEvent id="catch_timer"><bpmn:incoming>f_timer</bpmn:incoming><bpmn:outgoing>f_end_t</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:intermediateCatchEvent id="catch_message"><bpmn:incoming>f_message</bpmn:incoming><bpmn:outgoing>f_end_m</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end_t"><bpmn:incoming>f_end_t</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_m"><bpmn:incoming>f_end_m</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g_event"/>
    <bpmn:sequenceFlow id="f_timer" sourceRef="g_event" targetRef="catch_timer"/>
    <bpmn:sequenceFlow id="f_message" sourceRef="g_event" targetRef="catch_message"/>
    <bpmn:sequenceFlow id="f_end_t" sourceRef="catch_timer" targetRef="end_t"/>
    <bpmn:sequenceFlow id="f_end_m" sourceRef="catch_message" targetRef="end_m"/>"#
}

#[test]
fn an_event_based_gateway_picks_the_catching_event_with_the_shortest_wait() {
    let process = parse_process(event_based_gateway_body());
    let message_first = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("catch_timer", constant(10.0))
        .with_duration("catch_message", constant(3.0));
    let result = simulate_level2(&process, &message_first, &Level2Options::default()).expect("the event-based gateway should run");
    assert_eq!(result.makespan, Some(3.0));
    assert_eq!(flow(&result, "f_timer").tokens, 0);
    assert_eq!(flow(&result, "f_message").tokens, 1);
    assert_eq!(activity(&result, "catch_timer").tokens, 0);
    assert_eq!(activity(&result, "catch_message").tokens, 1);
    assert_eq!(stats(activity(&result, "catch_message").service.as_ref(), "message event service").mean, 3.0);
    assert_eq!(stats(result.throughput.as_ref(), "process throughput").mean, 3.0);
    assert_eq!(result.finished_tokens, 1);
    assert!(result.all_finished);

    let timer_first = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("catch_timer", constant(2.0))
        .with_duration("catch_message", constant(9.0));
    let result = simulate_level2(&process, &timer_first, &Level2Options::default()).expect("the event-based gateway should run");
    assert_eq!(result.makespan, Some(2.0));
    assert_eq!(flow(&result, "f_timer").tokens, 1);
    assert_eq!(flow(&result, "f_message").tokens, 0);
    assert_eq!(activity(&result, "catch_timer").tokens, 1);
    assert_eq!(activity(&result, "catch_message").tokens, 0);

    let tie = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("catch_timer", constant(5.0))
        .with_duration("catch_message", constant(5.0));
    let result = simulate_level2(&process, &tie, &Level2Options::default()).expect("the event-based gateway should run");
    assert_eq!(flow(&result, "f_timer").tokens, 1, "a tie takes the first outgoing catching event in model order");
    assert_eq!(flow(&result, "f_message").tokens, 0);

    let no_wait = Parameters::new().with_trigger_count("start", 1).with_duration("catch_timer", constant(10.0));
    let result = simulate_level2(&process, &no_wait, &Level2Options::default()).expect("the event-based gateway should run");
    assert_eq!(result.makespan, Some(0.0), "a catching event without SIM_Duration has no wait and wins");
    assert_eq!(flow(&result, "f_message").tokens, 1);
    assert_eq!(flow(&result, "f_timer").tokens, 0);

    let probability = message_first.with_probability("f_timer", 50.0);
    let error = simulate_level2(&process, &probability, &Level2Options::default()).expect_err("probabilities are a Validation-level routing input");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "f_timer"), "{error}");
    assert!(error.to_string().contains("Validation"), "{error}");
}

fn boundary_body(cancel_activity: Option<&str>) -> String {
    let cancel = cancel_activity.map(|value| format!(" cancelActivity=\"{value}\"")).unwrap_or_default();
    format!(
        r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_normal</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="work"{cancel}><bpmn:outgoing>f_boundary</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end_normal"><bpmn:incoming>f_normal</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_boundary"><bpmn:incoming>f_boundary</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f_normal" sourceRef="work" targetRef="end_normal"/>
    <bpmn:sequenceFlow id="f_boundary" sourceRef="be" targetRef="end_boundary"/>"#
    )
}

#[test]
fn timer_boundary_events_interrupt_or_run_beside_their_activity() {
    let interrupting = parse_process(&boundary_body(None));
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(10.0)).with_duration("be", constant(2.0));
    let result = simulate_level2(&interrupting, &parameters, &Level2Options::default()).expect("the interrupting boundary should run");
    assert_eq!(result.makespan, Some(2.0), "the boundary timer cancels the 10 minute task at minute 2");
    assert_eq!(result.finished_tokens, 1);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f_normal").tokens, 0);
    assert_eq!(flow(&result, "f_boundary").tokens, 1);
    assert_eq!(result.end_events.iter().find(|end| end.id == "end_normal").map(|end| end.tokens), Some(0));
    assert_eq!(result.end_events.iter().find(|end| end.id == "end_boundary").map(|end| end.tokens), Some(1));
    let work = activity(&result, "work");
    assert_eq!(work.tokens, 1);
    assert_eq!(stats(work.service.as_ref(), "work service").mean, 2.0, "the interrupted task only ran for 2 minutes");
    assert_eq!(stats(work.throughput.as_ref(), "work throughput").mean, 2.0);

    let non_interrupting = parse_process(&boundary_body(Some("false")));
    let result = simulate_level2(&non_interrupting, &parameters, &Level2Options::default()).expect("the non-interrupting boundary should run");
    assert_eq!(result.makespan, Some(10.0), "the main task still finishes at minute 10");
    assert_eq!(result.tokens_created, 2, "the non-interrupting boundary spawns a second token");
    assert_eq!(result.finished_tokens, 2);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f_normal").tokens, 1);
    assert_eq!(flow(&result, "f_boundary").tokens, 1);
    assert_eq!(stats(activity(&result, "work").service.as_ref(), "work service").mean, 10.0);
    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.sum), (2, 2.0, 10.0, 12.0));

    let late_boundary = Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(3.0)).with_duration("be", constant(10.0));
    let result = simulate_level2(&interrupting, &late_boundary, &Level2Options::default()).expect("the late boundary should not fire");
    assert_eq!(result.makespan, Some(3.0));
    assert_eq!(result.finished_tokens, 1);
    assert_eq!(flow(&result, "f_normal").tokens, 1);
    assert_eq!(flow(&result, "f_boundary").tokens, 0);
    assert_eq!(stats(activity(&result, "work").service.as_ref(), "work service").mean, 3.0);

    let missing_boundary = Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(3.0));
    let error = simulate_level2(&interrupting, &missing_boundary, &Level2Options::default()).expect_err("a timer boundary needs a duration");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "be"), "{error}");
    assert!(error.to_string().contains("boundary event has no waiting time"), "{error}");
}

#[test]
fn a_boundary_event_on_an_expanded_sub_process_is_refused_explicitly() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:subProcess id="sub"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing>
      <bpmn:startEvent id="s2"><bpmn:outgoing>fs</bpmn:outgoing></bpmn:startEvent>
      <bpmn:task id="inner"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="e2"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="s2" targetRef="inner"/>
      <bpmn:sequenceFlow id="fe" sourceRef="inner" targetRef="e2"/>
    </bpmn:subProcess>
    <bpmn:boundaryEvent id="be" attachedToRef="sub"><bpmn:outgoing>f_b</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_b</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="sub"/>
    <bpmn:sequenceFlow id="f1" sourceRef="sub" targetRef="end"/>
    <bpmn:sequenceFlow id="f_b" sourceRef="be" targetRef="end_b"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("inner", constant(5.0)).with_duration("be", constant(2.0));
    let error = simulate_level2(&process, &parameters, &Level2Options::default()).expect_err("a boundary on an expanded sub-process is refused");
    assert!(matches!(error, Error::Unsupported { ref element, .. } if element == "be"), "{error}");
    assert!(error.to_string().contains("expanded sub-processes"), "{error}");
}

#[test]
fn a_standard_loop_activity_sums_its_duration_over_the_loop_count() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="looped"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:standardLoopCharacteristics/></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="looped"/>
    <bpmn:sequenceFlow id="f1" sourceRef="looped" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new().with_trigger_count("start", 1).with_duration("looped", constant(5.0)).with_loop_count("looped", 3);
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the standard loop should run");
    assert_eq!(result.makespan, Some(15.0), "three iterations of a 5 minute task");
    assert_eq!(result.finished_tokens, 1);
    assert_eq!(flow(&result, "f1").tokens, 1);
    let work = activity(&result, "looped");
    assert_eq!(work.tokens, 1, "the token entered the activity once");
    assert_eq!(stats(work.service.as_ref(), "looped service").mean, 15.0);
    assert_eq!(stats(work.throughput.as_ref(), "looped throughput").mean, 15.0);
    assert_eq!(stats(result.throughput.as_ref(), "process throughput").mean, 15.0);
}

fn event_subprocess_body(interrupting: Option<&str>) -> String {
    let attr = interrupting.map(|value| format!(" isInterrupting=\"{value}\"")).unwrap_or_default();
    format!(
        r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="main"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:subProcess id="es" triggeredByEvent="true">
      <bpmn:startEvent id="es_start"{attr}><bpmn:outgoing>fs</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:startEvent>
      <bpmn:task id="es_task"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="es_end"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="es_start" targetRef="es_task"/>
      <bpmn:sequenceFlow id="fe" sourceRef="es_task" targetRef="es_end"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="main"/>
    <bpmn:sequenceFlow id="f1" sourceRef="main" targetRef="end"/>"#
    )
}

#[test]
fn a_non_interrupting_timer_event_sub_process_runs_beside_the_main_flow() {
    let process = parse_process(&event_subprocess_body(Some("false")));
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("main", constant(10.0))
        .with_duration("es_start", constant(3.0))
        .with_duration("es_task", constant(4.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the event sub-process should run");
    assert_eq!(result.makespan, Some(10.0), "the main task still finishes at minute 10");
    assert_eq!(result.trigger_tokens, 1);
    assert_eq!(result.tokens_created, 2, "the event sub-process token is created at minute 3");
    assert_eq!(result.finished_tokens, 2);
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f0").tokens, 1);
    assert_eq!(flow(&result, "f1").tokens, 1);
    assert_eq!(flow(&result, "fs").tokens, 1);
    assert_eq!(flow(&result, "fe").tokens, 1);
    assert_eq!(stats(activity(&result, "main").service.as_ref(), "main service").mean, 10.0);
    assert_eq!(stats(activity(&result, "es_task").service.as_ref(), "event task service").mean, 4.0);
    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.sum), (2, 4.0, 10.0, 14.0));
}

#[test]
fn an_interrupting_timer_event_sub_process_cancels_the_main_flow_token() {
    let process = parse_process(&event_subprocess_body(None));
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("main", constant(10.0))
        .with_duration("es_start", constant(3.0))
        .with_duration("es_task", constant(4.0));
    let result = simulate_level2(&process, &parameters, &Level2Options::default()).expect("the event sub-process should run");
    assert_eq!(result.makespan, Some(7.0), "the event sub-process starts at minute 3 and takes 4 minutes");
    assert_eq!(result.trigger_tokens, 1);
    assert_eq!(result.tokens_created, 2);
    assert_eq!(result.finished_tokens, 1, "the main token was cancelled at minute 3");
    assert_eq!(result.unfinished_tokens, 0);
    assert!(result.all_finished);
    assert_eq!(flow(&result, "f0").tokens, 1);
    assert_eq!(flow(&result, "f1").tokens, 0, "the cancelled main task never leaves along its flow");
    assert_eq!(flow(&result, "fs").tokens, 1);
    assert_eq!(flow(&result, "fe").tokens, 1);
    assert_eq!(stats(activity(&result, "main").service.as_ref(), "main service").mean, 3.0, "the cancelled task records elapsed time");
    assert_eq!(stats(activity(&result, "es_task").service.as_ref(), "event task service").mean, 4.0);
    let throughput = stats(result.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.sum), (1, 4.0, 4.0, 4.0));

    let late = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("main", constant(2.0))
        .with_duration("es_start", constant(10.0))
        .with_duration("es_task", constant(1.0));
    let result = simulate_level2(&process, &late, &Level2Options::default()).expect("the late event sub-process should not fire");
    assert_eq!(result.makespan, Some(2.0));
    assert_eq!(result.finished_tokens, 1);
    assert_eq!(result.tokens_created, 1, "a timer after the main flow finished does not create a token");
    assert_eq!(flow(&result, "fs").tokens, 0);
    assert_eq!(activity(&result, "es_task").tokens, 0);

    let missing = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("main", constant(10.0))
        .with_duration("es_task", constant(4.0));
    let error = simulate_level2(&process, &missing, &Level2Options::default()).expect_err("the event sub-process timer needs a duration");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "es_start"), "{error}");
    assert!(error.to_string().contains("event sub-process start event has no waiting time"), "{error}");
}
