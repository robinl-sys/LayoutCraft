//! Level 4 (calendar analysis) hand-written BPMN fixtures (docs/79-simulation.md, docs/100-simulation-calendars.md).
use layoutcraft_bpmn::model::Process;
use layoutcraft_sim::{
    simulate_level3, simulate_level4, Calendar, Distribution, Error, Level2Options, Level3Results, Parameters, ResourceResult, SimulationStart,
    Stats,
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
fn a_resource_without_a_calendar_runs_24_7_at_level_4() {
    let process = parse_process(one_task());
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(10.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the 24/7 resource should run");
    assert_eq!(result.time.makespan, Some(10.0));
    assert_eq!(result.time.total_wait, 0.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (10.0, 10.0, 0.0, 100.0));
    assert_eq!(doctor.calendar, None, "no calendar means 24/7 availability");
}

#[test]
fn business_hours_work_crosses_a_night_and_weekend_with_hand_calculated_times() {
    let process = parse_process(one_task());
    let calendar = Calendar::parse("Mo-Fr 08:00-17:00").expect("the business-hours calendar");
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(600.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", calendar)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the business-hours run should pass");
    // Monday 00:00 -> Monday 08:00 (480 min wait); 600 open minutes are Monday 08:00-17:00 (540) plus Tuesday 08:00-09:00 (60).
    assert_eq!(result.time.makespan, Some(1980.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    let wait = stats(work.wait.as_ref(), "work wait");
    assert_eq!((wait.min, wait.max, wait.sum), (480.0, 480.0, 480.0));
    let service = stats(work.service.as_ref(), "work service");
    assert_eq!(service.mean, 1500.0, "wall clock from Monday 08:00 to Tuesday 09:00 includes the closed night");
    let throughput = stats(work.throughput.as_ref(), "work throughput");
    assert_eq!(throughput.mean, 1980.0);
    assert_eq!(result.time.total_wait, 480.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (600.0, 600.0, 0.0, 100.0));
    assert_eq!(stats(doctor.wait.as_ref(), "doctor wait").mean, 480.0);
    assert_eq!(doctor.calendar.as_deref(), Some("Mo-Fr 08:00-17:00"));

    // A task from Friday 16:00 for 120 open minutes works Friday 16:00-17:00 and finishes Monday 09:00.
    let weekend_body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="before"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:task id="work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="before"/>
    <bpmn:sequenceFlow id="f1" sourceRef="before" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>"#;
    let process = parse_process(weekend_body);
    let weekend = Calendar::parse("Fr 16:00-17:00; Mo 08:00-17:00").expect("the weekend calendar");
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("before", constant(6720.0))
        .with_duration("work", constant(120.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", weekend)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the weekend-crossing run should pass");
    assert_eq!(result.time.makespan, Some(10620.0), "Friday 16:00 (6720) works 60 min, then Monday 08:00-09:00 (10620)");
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.service.as_ref(), "weekend service").mean, 3900.0, "wall clock Friday 16:00 to Monday 09:00");
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time), (660.0, 120.0, 540.0), "open minutes up to the horizon");
    assert!((doctor.utilization - 120.0 / 660.0 * 100.0).abs() < 1e-9, "{}", doctor.utilization);
}

#[test]
fn queueing_waits_for_the_next_open_and_busy_time_counts_only_open_minutes() {
    let process = parse_process(one_task());
    let calendar = Calendar::parse("Mo-Fr 08:00-17:00").expect("the business-hours calendar");
    let parameters = Parameters::new()
        .with_trigger_count("start", 2)
        .with_duration("work", constant(600.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", calendar)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the queued calendar run should pass");
    assert_eq!(result.time.makespan, Some(3480.0), "token 1 Monday 08:00-Tuesday 09:00, token 2 Tuesday 09:00-Wednesday 10:00");
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    let wait = stats(work.wait.as_ref(), "work wait");
    assert_eq!((wait.count, wait.min, wait.max, wait.mean, wait.sum), (2, 480.0, 1980.0, 1230.0, 2460.0));
    assert_eq!(result.time.total_wait, 2460.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.acquisitions, doctor.available_time, doctor.busy_time, doctor.idle_time), (2, 1200.0, 1200.0, 0.0));
    assert_eq!(doctor.utilization, 100.0);
    let doctor_wait = stats(doctor.wait.as_ref(), "doctor wait");
    assert_eq!((doctor_wait.min, doctor_wait.max, doctor_wait.mean), (480.0, 1980.0, 1230.0));
}

#[test]
fn calendars_of_required_resources_intersect_and_disjoint_calendars_are_refused() {
    let process = parse_process(one_task());
    let doctor_calendar = Calendar::parse("Mo-Fr 08:00-17:00").expect("the doctor calendar");
    let room_calendar = Calendar::parse("Mo-Fr 09:00-17:00").expect("the room calendar");
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(600.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("room", "Room", 1)
        .with_resource_calendar("doctor", doctor_calendar)
        .with_resource_calendar("room", room_calendar)
        .with_resource_requirement("work", vec!["doctor".to_string(), "room".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the intersecting calendars should run");
    // Both are open at Monday 09:00 (540); common open time is 09:00-17:00 (480 a day), so 600 minutes ends Tuesday 11:00 (2100).
    assert_eq!(result.time.makespan, Some(2100.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.wait.as_ref(), "work wait").mean, 540.0);
    assert_eq!(stats(work.service.as_ref(), "work service").mean, 1560.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time), (720.0, 600.0, 120.0));
    assert!((doctor.utilization - 600.0 / 720.0 * 100.0).abs() < 1e-9, "{}", doctor.utilization);
    assert_eq!(doctor.bottleneck_rank, Some(2));
    let room = resource(&result, "room");
    assert_eq!((room.available_time, room.busy_time, room.idle_time, room.utilization), (600.0, 600.0, 0.0, 100.0));
    assert_eq!(room.bottleneck_rank, Some(1));
    assert_eq!(room.calendar.as_deref(), Some("Mo-Fr 09:00-17:00"));

    let disjoint = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(600.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource("room", "Room", 1)
        .with_resource_calendar("doctor", Calendar::parse("Mo 08:00-12:00").unwrap())
        .with_resource_calendar("room", Calendar::parse("Mo 13:00-17:00").unwrap())
        .with_resource_requirement("work", vec!["doctor".to_string(), "room".to_string()]);
    let error = simulate_level4(&process, &disjoint, &Level2Options::default()).expect_err("disjoint calendars cannot work together");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("never overlap"), "{error}");
    // Level 3 assumes 24/7 availability, so the same calendars do not affect it.
    let level3 = simulate_level3(&process, &disjoint, &Level2Options::default()).expect("Level 3 ignores calendars");
    assert_eq!(level3.time.makespan, Some(600.0));
    assert_eq!(resource(&level3, "doctor").calendar, None);
    assert_eq!(resource(&level3, "doctor").available_time, 600.0);
}

#[test]
fn a_timer_boundary_keeps_wall_clock_time_while_service_pauses_in_a_closed_period() {
    let body = r#"    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="work"><bpmn:outgoing>f2</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_boundary"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
    <bpmn:sequenceFlow id="f2" sourceRef="be" targetRef="end_boundary"/>"#;
    let process = parse_process(body);
    let calendar = Calendar::parse("Mo-Fr 08:00-17:00").expect("the business-hours calendar");
    let parameters = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(600.0))
        .with_duration("be", constant(900.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", calendar)
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the boundary timer run should pass");
    // Service starts Monday 08:00 (480); the 900-minute wall-clock timer fires Monday 23:00 (1380), during the closed night.
    assert_eq!(result.time.makespan, Some(1380.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the interrupted task");
    assert_eq!(stats(work.service.as_ref(), "interrupted service").mean, 900.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (540.0, 540.0, 0.0, 100.0));
    assert_eq!(result.time.flows.iter().find(|flow| flow.id == "f1").map(|flow| flow.tokens), Some(0));
    assert_eq!(result.time.flows.iter().find(|flow| flow.id == "f2").map(|flow| flow.tokens), Some(1));
}

#[test]
fn a_start_date_and_time_anchor_the_weekly_calendar_to_the_real_weekday() {
    let process = parse_process(one_task());
    // Friday 2024-01-05 16:00 is minute 0. The calendar is open Friday 16:00-17:00, then closed for the weekend.
    let start = SimulationStart::parse("2024-01-05 16:00").expect("the Friday start");
    let parameters = Parameters::new()
        .with_simulation_start(start)
        .with_trigger_count("start", 1)
        .with_duration("work", constant(120.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", Calendar::parse("Mo-Fr 08:00-17:00").expect("the business-hours calendar"))
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &parameters, &Level2Options::default()).expect("the anchored calendar run should pass");
    // 60 minutes Friday 16:00-17:00, then Monday 2024-01-08 08:00 (simulated 3840) plus the remaining 60 minutes: 3900.
    assert_eq!(result.time.makespan, Some(3900.0));
    assert_eq!(result.time.total_wait, 0.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (120.0, 120.0, 0.0, 100.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.service.as_ref(), "anchored service").mean, 3900.0, "Friday 16:00 to Monday 09:00 includes the weekend");
}

#[test]
fn holidays_close_whole_days_and_monthly_and_yearly_rules_open_on_their_dates() {
    let process = parse_process(one_task());
    let holidays = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(60.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", Calendar::parse("Mo-Fr 08:00-17:00; Holidays 2024-01-01").expect("the holiday calendar"))
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &holidays, &Level2Options::default()).expect("the holiday run should pass");
    // Default start Monday 2024-01-01 00:00 is a holiday, so the first open minute is Tuesday 08:00 (1920) and it ends at 1980.
    assert_eq!(result.time.makespan, Some(1980.0));
    let work = result.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(stats(work.wait.as_ref(), "holiday wait").mean, 1920.0);
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.utilization), (60.0, 60.0, 100.0));

    let monthly = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(60.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", Calendar::parse("Monthly 15 09:00-17:00").expect("the monthly calendar"))
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &monthly, &Level2Options::default()).expect("the monthly run should pass");
    assert_eq!(result.time.makespan, Some(14.0 * 1440.0 + 600.0), "Monday 2024-01-15 09:00 (20700) plus 60 minutes");

    let yearly = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(60.0))
        .with_resource("doctor", "Doctor", 1)
        .with_resource_calendar("doctor", Calendar::parse("Yearly 01-02 09:00-12:00").expect("the yearly calendar"))
        .with_resource_requirement("work", vec!["doctor".to_string()]);
    let result = simulate_level4(&process, &yearly, &Level2Options::default()).expect("the yearly run should pass");
    assert_eq!(result.time.makespan, Some(1440.0 + 600.0), "Tuesday 2024-01-02 09:00 (1980) plus 60 minutes");
    let doctor = resource(&result, "doctor");
    assert_eq!((doctor.available_time, doctor.busy_time), (60.0, 60.0));

    let disjoint = Parameters::new()
        .with_trigger_count("start", 1)
        .with_duration("work", constant(60.0))
        .with_resource("a", "A", 1)
        .with_resource("b", "B", 1)
        .with_resource_calendar("a", Calendar::parse("Yearly 01-01 09:00-12:00").unwrap())
        .with_resource_calendar("b", Calendar::parse("Yearly 12-25 09:00-12:00").unwrap())
        .with_resource_requirement("work", vec!["a".to_string(), "b".to_string()]);
    let error = simulate_level4(&process, &disjoint, &Level2Options::default()).expect_err("yearly dates that never meet cannot work together");
    assert!(matches!(error, Error::InvalidParameter { ref element, .. } if element == "work"), "{error}");
    assert!(error.to_string().contains("never overlap"), "{error}");
}
