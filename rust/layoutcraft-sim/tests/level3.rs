//! Level 3 (resource analysis) hand-written BPMN fixtures (docs/79-simulation.md, docs/96-simulation-resources.md).
use layoutcraft_bpmn::model::Process;
use layoutcraft_sim::{
    simulate_level2, simulate_level3, Distribution, Error, Level2Options, Level2Results, Level3Results, Parameters, ResourceNeed, ResourceResult,
    Stats,
};

fn need(resource: &str, quantity: u64) -> ResourceNeed {
    ResourceNeed { resource: resource.to_string(), quantity }
}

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

fn constant(minutes: f64) -> Distribution {
    Distribution::Constant(minutes)
}

fn stats<'a>(value: Option<&'a Stats>, what: &str) -> &'a Stats {
    value.unwrap_or_else(|| panic!("no {what} stats"))
}

fn resource<'a>(result: &'a Level3Results, id: &str) -> &'a ResourceResult {
    result.resources.iter().find(|resource| resource.id == id).unwrap_or_else(|| panic!("no resource result for {id}"))
}

fn one_task() -> &'static str {
    r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work" name="Work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>"#
}

#[test]
fn one_resource_with_two_simultaneous_tokens_queues_the_second_for_ten_minutes() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the resource queue should run");
    let time: &Level2Results = &result.time;
    assert_eq!(time.makespan, Some(20.0), "the second token starts at minute 10 and finishes at minute 20");
    assert_eq!(time.finished_tokens, 2);
    assert!(time.all_finished);
    let work = time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(work.tokens, 2);
    let wait = stats(work.wait.as_ref(), "work wait");
    assert_eq!((wait.count, wait.min, wait.max, wait.mean, wait.sum), (2, 0.0, 10.0, 5.0, 10.0));
    let service = stats(work.service.as_ref(), "work service");
    assert_eq!((service.count, service.min, service.max, service.mean, service.sum), (2, 10.0, 10.0, 10.0, 20.0));
    let throughput = stats(work.throughput.as_ref(), "work throughput");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (2, 10.0, 20.0, 15.0, 30.0));
    assert_eq!(throughput.std_dev, 5.0, "population standard deviation of 10 and 20");
    assert_eq!(wait.std_dev, 5.0, "population standard deviation of 0 and 10");
    assert_eq!(service.std_dev, 0.0);
    assert_eq!(result.time.total_wait, 10.0, "the second token waited 10 minutes for the doctor");

    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.capacity, doctor.acquisitions), (1, 2));
    assert_eq!((doctor.busy_time, doctor.idle_time, doctor.utilization), (20.0, 0.0, 100.0));
    let resource_wait = stats(doctor.wait.as_ref(), "resource wait");
    assert_eq!((resource_wait.count, resource_wait.min, resource_wait.max, resource_wait.mean, resource_wait.sum), (2, 0.0, 10.0, 5.0, 10.0));
    assert_eq!(resource_wait.std_dev, 5.0);
    assert_eq!(doctor.bottleneck_rank, Some(1));
    assert_eq!(doctor.activities, vec!["work".to_string()]);
}

#[test]
fn a_resource_with_capacity_two_starts_two_tokens_together_and_has_no_queue_wait() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource("team", "Team", 2)
        .with_resource_requirement("work", vec!["team".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the resource pool should run");
    assert_eq!(result.time.makespan, Some(10.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.wait.as_ref(), "work wait").max, 0.0);
    let team = resource(&result, "team");
    assert_eq!((team.capacity, team.acquisitions), (2, 2));
    assert_eq!((team.busy_time, team.idle_time, team.utilization), (20.0, 0.0, 100.0));
    let wait = stats(team.wait.as_ref(), "team wait");
    assert_eq!((wait.count, wait.min, wait.max, wait.mean, wait.sum), (2, 0.0, 0.0, 0.0, 0.0));
}

#[test]
fn a_staggered_token_waits_five_minutes_for_the_resource() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_inter_arrival("start", constant(5.0))
        .with_duration("work", constant(10.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the staggered queue should run");
    assert_eq!(result.time.makespan, Some(20.0), "arrivals 0 and 5; services 0-10 and 10-20");
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    let wait = stats(work.wait.as_ref(), "work wait");
    assert_eq!((wait.min, wait.max, wait.sum), (0.0, 5.0, 5.0));
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.busy_time, doctor.idle_time, doctor.utilization), (20.0, 0.0, 100.0));
    assert_eq!(stats(doctor.wait.as_ref(), "doctor wait").mean, 2.5);
}

#[test]
fn an_interrupting_boundary_timer_releases_the_resource_for_the_next_token() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:parallelGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="task_a"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>f_an</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>f_bn</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="task_a"><bpmn:outgoing>f_boundary</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_an</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_bn</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_boundary"><bpmn:incoming>f_boundary</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="task_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_an" sourceRef="task_a" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_bn" sourceRef="task_b" targetRef="end_b"/>
    <bpmn:sequenceFlow id="f_boundary" sourceRef="be" targetRef="end_boundary"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("task_a", constant(10.0))
        .with_duration("task_b", constant(10.0))
        .with_duration("be", constant(3.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_requirement("task_a", vec!["doctor".to_string()])
        .with_resource_requirement("task_b", vec!["doctor".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the interrupted resource queue should run");
    assert_eq!(result.time.makespan, Some(13.0), "task_a holds the resource 0-3; its boundary interruption frees it for task_b at 3-13");
    assert_eq!(result.time.finished_tokens, 2);
    assert_eq!(result.time.flows.iter().find(|flow| flow.id == "f_an").map(|flow| flow.tokens), Some(0));
    assert_eq!(result.time.flows.iter().find(|flow| flow.id == "f_bn").map(|flow| flow.tokens), Some(1));
    let doctor = resource(&result, "doctor");
    assert_eq!(doctor.acquisitions, 2);
    assert_eq!(doctor.busy_time, 13.0);
    assert_eq!(doctor.idle_time, 0.0);
    assert_eq!(doctor.utilization, 100.0);
    assert_eq!(stats(doctor.wait.as_ref(), "doctor wait").max, 3.0);
    let task_b = result.time.activities.iter().find(|activity| activity.id == "task_b").expect("task_b");
    assert_eq!(stats(task_b.wait.as_ref(), "task_b wait").mean, 3.0);
}

#[test]
fn resource_counts_and_costs_are_charged_by_capacity_and_busy_time() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource_details("team", "Team", 2, 100.0, 60.0)
        .with_resource_requirement("work", vec!["team".to_string()])
        .with_activity_fixed_cost("work", 5.0);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the costed resource pool should run");
    assert_eq!(result.time.makespan, Some(10.0));
    let team = resource(&result, "team");
    assert_eq!((team.capacity, team.acquisitions), (2, 2));
    assert_eq!(team.busy_time, 20.0);
    assert_eq!(team.fixed_cost, 200.0, "two capacity units times 100 fixed per unit");
    assert_eq!(team.hourly_cost, 60.0);
    assert_eq!(team.unit_cost, 20.0, "20 busy minutes = 1/3 hour at 60 per hour");
    assert_eq!(team.total_cost, 220.0);
    assert_eq!(result.costs.activity_fixed_cost, 10.0, "two activity starts at 5 fixed each");
    assert_eq!(result.costs.resource_fixed_cost, 200.0);
    assert_eq!(result.costs.resource_unit_cost, 20.0);
    assert_eq!(result.costs.total_fixed_cost, 210.0);
    assert_eq!(result.costs.total_unit_cost, 20.0);
    assert_eq!(result.costs.total_cost, 230.0);

    let queued = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource_details("doctor", "Doctor", 1, 50.0, 120.0)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level3(&process, &queued, &Level2Options::default()).expect("the queued costed resource should run");
    let doctor = resource(&result, "doctor");
    assert_eq!(doctor.busy_time, 20.0);
    assert_eq!((doctor.fixed_cost, doctor.unit_cost, doctor.total_cost), (50.0, 40.0, 90.0));
    assert_eq!(result.costs.total_cost, 90.0);
}

#[test]
fn an_activity_requiring_two_resources_waits_for_both_without_holding_one() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:parallelGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:parallelGateway>
    <bpmn:task id="task_a"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>f_an</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>f_bn</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end_a"><bpmn:incoming>f_an</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_b"><bpmn:incoming>f_bn</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="task_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_an" sourceRef="task_a" targetRef="end_a"/>
    <bpmn:sequenceFlow id="f_bn" sourceRef="task_b" targetRef="end_b"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("task_a", constant(10.0))
        .with_duration("task_b", constant(5.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("room", "Room", 1)
        .with_resource_requirement("task_a", vec!["doctor".to_string()])
        .with_resource_requirement("task_b", vec!["doctor".to_string(), "room".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the combined requirement should run");
    assert_eq!(result.time.makespan, Some(15.0), "task_a holds the doctor 0-10; task_b needs doctor and room together at 10-15");
    let task_b = result.time.activities.iter().find(|activity| activity.id == "task_b").expect("task_b");
    assert_eq!(stats(task_b.wait.as_ref(), "task_b wait").mean, 10.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.acquisitions, doctor.busy_time, doctor.idle_time), (2, 15.0, 0.0));
    let doctor_wait = stats(doctor.wait.as_ref(), "doctor wait");
    assert_eq!((doctor_wait.count, doctor_wait.min, doctor_wait.max, doctor_wait.sum), (2, 0.0, 10.0, 10.0));
    let room = resource(&result, "room");
    assert_eq!((room.acquisitions, room.busy_time, room.idle_time), (1, 5.0, 10.0), "the room is not held while task_b waits for the doctor");
    assert_eq!(stats(room.wait.as_ref(), "room wait").mean, 10.0);
}

#[test]
fn an_or_requirement_takes_the_first_free_alternative_and_backtracks_when_needed() {
    let process = parse_process(one_task());
    let alternatives = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("nurse", "Nurse", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 1), need("nurse", 1)]]);
    let result = simulate_level3(&process, &alternatives, &Level2Options::default()).expect("the alternative requirement should run");
    assert_eq!(result.time.makespan, Some(10.0), "the first token takes the doctor and the second the free nurse");
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.wait.as_ref(), "work wait").max, 0.0);
    for id in ["doctor", "nurse"] {
        let resource = resource(&result, id);
        assert_eq!((resource.acquisitions, resource.busy_time, resource.idle_time), (1, 10.0, 0.0), "{id}");
        assert_eq!(stats(resource.wait.as_ref(), "{id} wait").max, 0.0);
    }
    let first = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(5.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("nurse", "Nurse", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 1), need("nurse", 1)]]);
    let result = simulate_level3(&process, &first, &Level2Options::default()).expect("the first-listed alternative should run");
    assert_eq!((resource(&result, "doctor").acquisitions, resource(&result, "nurse").acquisitions), (1, 0), "first listed alternative wins");

    let combined = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(5.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("nurse", "Nurse", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 1), need("nurse", 1)], vec![need("doctor", 1)]]);
    let result = simulate_level3(&process, &combined, &Level2Options::default()).expect("backtracking to a feasible set should run");
    assert_eq!(result.time.makespan, Some(5.0));
    assert_eq!((resource(&result, "doctor").acquisitions, resource(&result, "nurse").acquisitions), (1, 1));
}

#[test]
fn a_quantity_holds_several_units_and_scales_busy_time_and_cost() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(10.0))
        .with_resource_details("team", "Team", 3, 0.0, 60.0)
        .with_resource_groups("work", vec![vec![need("team", 2)]]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the quantity requirement should run");
    assert_eq!(result.time.makespan, Some(20.0), "each token needs two of three units, so the second waits for the first to finish");
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.wait.as_ref(), "work wait").mean, 5.0);
    let team = resource(&result, "team");
    assert_eq!((team.capacity, team.acquisitions), (3, 2));
    assert_eq!(team.busy_time, 40.0, "two tokens for 10 minutes holding two units each");
    assert_eq!(team.idle_time, 20.0);
    assert!((team.utilization - 40.0 / 60.0 * 100.0).abs() < 1e-9, "{}", team.utilization);
    assert_eq!(team.unit_cost, 40.0, "40 busy unit-minutes = 2/3 hour at 60 per hour");
    assert_eq!(result.costs.total_cost, 40.0);
    let team_wait = stats(team.wait.as_ref(), "team wait");
    assert_eq!((team_wait.count, team_wait.min, team_wait.max, team_wait.sum), (2, 0.0, 10.0, 10.0));
}

#[test]
fn standard_deviation_total_wait_and_bottleneck_ranking_follow_the_hand_calculation() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="task_a"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="task_a"/>
    <bpmn:sequenceFlow id="f1" sourceRef="task_a" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f2" sourceRef="task_b" targetRef="end"/>"#;
    let process = parse_process(body);
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("task_a", constant(10.0))
        .with_duration("task_b", constant(5.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("nurse", "Nurse", 1)
        .with_resource("assistant", "Assistant", 1)
        .with_resource_requirement("task_a", vec!["doctor".to_string()])
        .with_resource_requirement("task_b", vec!["nurse".to_string()]);
    let result = simulate_level3(&process, &parameters, &Level2Options::default()).expect("the ranked resource run should pass");
    assert_eq!(result.time.makespan, Some(25.0), "token 1: task_a 0-10, task_b 10-15; token 2: task_a 10-20, task_b 20-25");
    assert_eq!(result.time.total_wait, 10.0, "token 2 waited once for the doctor; the nurse was free at 20");
    let throughput = stats(result.time.throughput.as_ref(), "process throughput");
    assert_eq!((throughput.min, throughput.max, throughput.mean, throughput.sum), (15.0, 25.0, 20.0, 40.0));
    assert_eq!(throughput.std_dev, 5.0, "population standard deviation of 15 and 25");

    let task_a = result.time.activities.iter().find(|activity| activity.id == "task_a").expect("task_a");
    let task_b = result.time.activities.iter().find(|activity| activity.id == "task_b").expect("task_b");
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.acquisitions, doctor.busy_time, doctor.idle_time), (2, 20.0, 5.0));
    assert!((doctor.utilization - 80.0).abs() < 1e-9, "{}", doctor.utilization);
    let doctor_wait = stats(doctor.wait.as_ref(), "doctor wait");
    assert_eq!((doctor_wait.min, doctor_wait.max, doctor_wait.mean, doctor_wait.std_dev, doctor_wait.sum), (0.0, 10.0, 5.0, 5.0, 10.0));
    assert_eq!(doctor.bottleneck_rank, Some(1), "Doctor is the most loaded resource");
    assert_eq!(doctor.activities, vec!["task_a".to_string()]);
    let nurse = resource(&result, "nurse");
    assert_eq!((nurse.acquisitions, nurse.busy_time, nurse.idle_time), (2, 10.0, 15.0));
    assert!((nurse.utilization - 40.0).abs() < 1e-9, "{}", nurse.utilization);
    let nurse_wait = stats(nurse.wait.as_ref(), "nurse wait");
    assert_eq!((nurse_wait.min, nurse_wait.max, nurse_wait.mean, nurse_wait.std_dev, nurse_wait.sum), (0.0, 0.0, 0.0, 0.0, 0.0));
    assert_eq!(nurse.bottleneck_rank, Some(2), "Nurse is the second most loaded resource");
    assert_eq!(nurse.activities, vec!["task_b".to_string()]);
    let assistant = resource(&result, "assistant");
    assert_eq!((assistant.acquisitions, assistant.busy_time, assistant.utilization), (0, 0.0, 0.0));
    assert_eq!(assistant.bottleneck_rank, None, "a resource that was never acquired is not ranked");
    assert!(assistant.activities.is_empty());
    assert!(assistant.wait.is_none());
    assert_eq!(task_a.wait.as_ref().map(|stats| stats.std_dev), Some(5.0));
    assert_eq!(task_b.wait.as_ref().map(|stats| stats.std_dev), Some(0.0));
}

#[test]
fn missing_or_invalid_resource_data_is_reported_and_level_2_refuses_resources() {
    let process = parse_process(one_task());
    let base = Parameters::new().with_trigger_count("start", 1).with_duration("work", constant(5.0));

    let unknown = base.clone().with_resource_requirement("work", vec!["nobody".to_string()]);
    let error = simulate_level3(&process, &unknown, &Level2Options::default()).expect_err("an undefined resource is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("not defined"), "{error}");

    let wrong_kind = base.clone().with_resource("doctor", "Doctor", 1).with_resource_requirement("start", vec!["doctor".to_string()]);
    let error = simulate_level3(&process, &wrong_kind, &Level2Options::default()).expect_err("a requirement on a start event is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "start"), "{error}");
    assert!(error.to_string().contains("timed activity"), "{error}");

    let multiple = base
        .clone()
        .with_resource("doctor", "Doctor", 1)
        .with_resource("room", "Room", 1)
        .with_resource_requirement("work", vec!["doctor".to_string(), "room".to_string()]);
    let result = simulate_level3(&process, &multiple, &Level2Options::default()).expect("two resources required together now run");
    assert_eq!(result.time.makespan, Some(5.0));
    assert_eq!((resource(&result, "doctor").busy_time, resource(&result, "room").busy_time), (5.0, 5.0));

    let over_capacity = base
        .clone()
        .with_resource("doctor", "Doctor", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 2)]]);
    let error = simulate_level3(&process, &over_capacity, &Level2Options::default()).expect_err("a quantity above capacity is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("more than its capacity"), "{error}");

    let zero_quantity = base.clone().with_resource("doctor", "Doctor", 1).with_resource_groups("work", vec![vec![need("doctor", 0)]]);
    let error = simulate_level3(&process, &zero_quantity, &Level2Options::default()).expect_err("a zero quantity is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("at least 1"), "{error}");

    let empty_group = base.clone().with_resource("doctor", "Doctor", 1).with_resource_groups("work", vec![vec![]]);
    let error = simulate_level3(&process, &empty_group, &Level2Options::default()).expect_err("an empty alternative group is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("at least one resource"), "{error}");

    let undefined_alternative = base
        .clone()
        .with_resource("doctor", "Doctor", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 1), need("nobody", 1)]]);
    let error = simulate_level3(&process, &undefined_alternative, &Level2Options::default()).expect_err("an undefined alternative is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("not defined"), "{error}");

    let impossible = base
        .clone()
        .with_resource("doctor", "Doctor", 1)
        .with_resource_groups("work", vec![vec![need("doctor", 1)], vec![need("doctor", 1)]]);
    let error = simulate_level3(&process, &impossible, &Level2Options::default()).expect_err("requirements that can never fit together are refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("cannot be met together"), "{error}");

    let zero = base.clone().with_resource("doctor", "Doctor", 0);
    let error = simulate_level3(&process, &zero, &Level2Options::default()).expect_err("capacity zero is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "doctor"), "{error}");

    let bad_fixed = base.clone().with_resource_details("doctor", "Doctor", 1, -1.0, 0.0);
    let error = simulate_level3(&process, &bad_fixed, &Level2Options::default()).expect_err("a negative fixed cost is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "doctor"), "{error}");
    let bad_hourly = base.clone().with_resource_details("doctor", "Doctor", 1, 0.0, f64::NAN);
    let error = simulate_level3(&process, &bad_hourly, &Level2Options::default()).expect_err("a non-finite hourly cost is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "doctor"), "{error}");
    let bad_activity_cost = base.clone().with_activity_fixed_cost("start", 5.0);
    let error = simulate_level3(&process, &bad_activity_cost, &Level2Options::default()).expect_err("an activity fixed cost on a start event is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "start"), "{error}");
    let negative_activity_cost = base.clone().with_activity_fixed_cost("work", -2.0);
    let error = simulate_level3(&process, &negative_activity_cost, &Level2Options::default()).expect_err("a negative activity fixed cost is refused");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");

    let with_resources = base.with_resource("doctor", "Doctor", 1).with_resource_requirement("work", vec!["doctor".to_string()]);
    let error = simulate_level2(&process, &with_resources, &Level2Options::default()).expect_err("Level 2 does not use resources");
    assert!(matches!(error, Error::InvalidParameter { .. }), "{error}");
    assert!(error.to_string().contains("Level 3"), "{error}");
}
