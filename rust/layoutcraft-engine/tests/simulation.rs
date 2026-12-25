//! Process simulation on a drawn page (docs/79-simulation.md): Shape Data rows in, results and findings out; no file on disk.
use layoutcraft_engine::simulation::{ComparisonSection, SimulationLevel, SimulationOptions, SimulationResults};
use layoutcraft_engine::Engine;

fn row(name: &str, value: &str) -> String {
    serde_json::json!({"name": name, "label": name, "value": value, "type": 0, "invisible": true}).to_string()
}

/// Adds (or changes) one Shape Data row on a shape or connector.
fn set_row(engine: &mut Engine, id: &str, name: &str, value: &str) {
    engine.edit(0, 17, &format!("{id}\n{}", row(name, value)), 0.0, 0.0, 0.0, 0.0, 0).expect("the Shape Data row should be set");
}

/// A page drawn by hand with the BPMN stencil: Start event -> Task -> End event, with a connector on each side.
fn drawn_three_shapes() -> (Engine, String, String, String, String, String) {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Simulation hand drawing").expect("a blank page");
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("BPMN").expect("the BPMN stencil")).expect("stencil JSON");
    let index = opened["index"].as_u64().expect("stencil index") as usize;
    let master = |name: &str| -> String {
        opened["masters"]
            .as_array()
            .expect("masters")
            .iter()
            .find(|master| master["name"] == name)
            .unwrap_or_else(|| panic!("no BPMN master named {name}"))["id"]
            .as_str()
            .expect("master id")
            .to_string()
    };
    let start = engine.stencil_drop(0, index, &master("Start event"), 1.0, 3.0).expect("start shape");
    let task = engine.stencil_drop(0, index, &master("Task"), 3.0, 3.0).expect("task shape");
    let end = engine.stencil_drop(0, index, &master("End event"), 5.0, 3.0).expect("end shape");
    let to_task = engine.add_connector(0, &start, None, &task, None).expect("start to task");
    let to_end = engine.add_connector(0, &task, None, &end, None).expect("task to end");
    (engine, start, task, end, to_task, to_end)
}

fn shape_by_bpmn_id<'a>(engine: &'a Engine, id: &str) -> &'a layoutcraft_model::Shape {
    engine.document().expect("a document").pages[0]
        .shapes
        .iter()
        .find(|shape| {
            shape.data.iter().any(|row| row.name == "BPMN_Id" && row.value == id) && !shape.data.iter().any(|row| row.name == "BPMN_LabelOf")
        })
        .unwrap_or_else(|| panic!("no shape for BPMN id {id}"))
}

fn inline_bpmn() -> Vec<u8> {
    br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f1</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work" name="Work"><bpmn:incoming>f1</bpmn:incoming><bpmn:outgoing>f2</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f2</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f1" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f2" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#
    .to_vec()
}

#[test]
fn a_drawing_with_shape_data_simulates_without_a_file_on_disk() {
    let (mut engine, start, _task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "4");

    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Validation(results)) = &run.results else { panic!("expected Level 1 results: {:?}", run.issues) };
    assert_eq!(results.seed, SimulationOptions::validation().seed);
    assert_eq!(results.trigger_tokens, 4);
    assert_eq!(results.finished_tokens, 4);
    assert_eq!(results.unfinished_tokens, 0);
    assert!(results.all_finished);
    assert_eq!(results.flows.len(), 2);
    assert!(results.flows.iter().all(|flow| flow.tokens == 4), "{:?}", results.flows);
    assert_eq!(results.activities.len(), 1);
    assert_eq!(results.activities[0].tokens, 4);
    assert_eq!(results.activities[0].kind, "task");
    assert_eq!(results.end_events.len(), 1);
    assert_eq!(results.end_events[0].tokens, 4);
    assert_eq!(run.level, layoutcraft_engine::simulation::SimulationLevel::Validation);
}

#[test]
fn level_2_reads_durations_and_inter_arrivals_from_shape_data() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "3");
    set_row(&mut engine, &start, "SIM_InterArrival", "10 min");
    set_row(&mut engine, &task, "SIM_Duration", "5 min");

    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.finished_tokens, 3);
    assert_eq!(results.makespan, Some(25.0), "arrivals at 0, 10 and 20, each task taking 5 minutes");
    let throughput = results.throughput.as_ref().expect("throughput stats");
    assert_eq!((throughput.count, throughput.min, throughput.max, throughput.mean, throughput.sum), (3, 5.0, 5.0, 5.0, 15.0));
    let work = results.activities.iter().find(|activity| activity.tokens == 3).expect("the task");
    let service = work.service.as_ref().expect("service stats");
    assert_eq!((service.count, service.mean), (3, 5.0));
    assert_eq!(work.wait.as_ref().map(|stats| stats.max), Some(0.0));
}

#[test]
fn missing_data_is_reported_with_the_shape_it_is_about() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();

    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a missing trigger count is an error");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(start.as_str()), "the start shape is named: {error:?}");
    assert!(error.message.contains("no trigger count"), "{}", error.message);
    assert_eq!(run.error_shapes(), vec![start.clone()], "the error shape is what a read-only view frames on the drawing");

    set_row(&mut engine, &start, "SIM_TriggerCount", "many");
    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a trigger count that is not a whole number is an error");
    assert_eq!(error.shape.as_deref(), Some(start.as_str()));
    assert!(error.message.contains("not a whole number"), "{}", error.message);

    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a missing duration is an error");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(task.as_str()), "the task shape is named: {error:?}");
    assert!(error.message.contains("no service time"), "{}", error.message);
    assert_eq!(run.error_shapes(), vec![task.clone()]);
}

#[test]
fn a_bad_duration_text_is_reported_with_the_shape_it_is_about() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &task, "SIM_Duration", "a long time");

    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("bad duration text is an error");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(task.as_str()));
    assert!(error.message.contains("not valid"), "{}", error.message);
}

#[test]
fn a_non_bpmn_page_gets_a_plain_message() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Blank").expect("a blank page");
    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("a blank page is not an engine failure");
    assert!(run.results.is_none());
    let error = run.error().expect("a page without a BPMN process is an error finding");
    assert_eq!(error.rule, "no-process");
    assert!(error.shape.is_none());
    assert!(error.message.contains("no BPMN process"), "{}", error.message);
    assert!(error.message.contains("BPMN stencil"), "{}", error.message);
}

#[test]
fn a_parameter_edit_is_one_undo_step_and_changes_the_result() {
    let (mut engine, start, _task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    let before = engine.simulate_page(0, &SimulationOptions::validation()).expect("runs");
    let Some(SimulationResults::Validation(results)) = before.results else { panic!("expected results") };
    assert_eq!(results.finished_tokens, 2);

    let depth = engine.undo_depth();
    set_row(&mut engine, &start, "SIM_TriggerCount", "5");
    let changed = engine.simulate_page(0, &SimulationOptions::validation()).expect("runs");
    let Some(SimulationResults::Validation(results)) = changed.results else { panic!("expected results") };
    assert_eq!(results.finished_tokens, 5);
    assert_eq!(engine.undo_depth(), depth + 1, "one Shape Data edit is one undo step");

    assert!(engine.undo().expect("undo"), "the edit is undone");
    let restored = engine.simulate_page(0, &SimulationOptions::validation()).expect("runs");
    let Some(SimulationResults::Validation(results)) = restored.results else { panic!("expected results") };
    assert_eq!(results.finished_tokens, 2, "the earlier trigger count is back");
}

#[test]
fn an_imported_bpmn_drawing_reads_its_shape_data_rows() {
    let mut engine = Engine::new();
    engine.import_bpmn(&inline_bpmn(), "Inline").expect("the inline BPMN should import");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("the start shape has an id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "3");

    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the imported page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Validation(results)) = &run.results else { panic!("expected Level 1 results") };
    assert_eq!(results.finished_tokens, 3);
    assert_eq!(results.activities.len(), 1);
    assert_eq!(results.activities[0].id, "work");
    assert_eq!(results.activities[0].tokens, 3);
}

fn connector_by_bpmn_id(engine: &Engine, id: &str) -> String {
    let list: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).expect("the connectors")).expect("connector JSON");
    for item in list.as_array().into_iter().flatten() {
        let Some(visio) = item["id"].as_str() else { continue };
        let Ok(text) = engine.shape_sheet_json(0, visio) else { continue };
        let Ok(sheet) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        for section in sheet["sections"].as_array().into_iter().flatten() {
            if section["name"] != "Property" {
                continue;
            }
            for row in section["rows"].as_array().into_iter().flatten() {
                let value = row["cells"].as_array().and_then(|cells| cells.iter().find(|cell| cell["name"] == "Value")).and_then(|cell| cell["value"].as_str());
                if row["name"] == "BPMN_Id" && value == Some(id) {
                    return visio.to_string();
                }
            }
        }
    }
    panic!("no connector for BPMN id {id}");
}

#[test]
fn inclusive_gateway_probabilities_and_event_delays_are_read_from_shape_data() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:inclusiveGateway id="split"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>fa</bpmn:outgoing><bpmn:outgoing>fb</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:task id="task_a"><bpmn:incoming>fa</bpmn:incoming><bpmn:outgoing>f_aj</bpmn:outgoing></bpmn:task>
    <bpmn:task id="task_b"><bpmn:incoming>fb</bpmn:incoming><bpmn:outgoing>f_bj</bpmn:outgoing></bpmn:task>
    <bpmn:inclusiveGateway id="join"><bpmn:incoming>f_aj</bpmn:incoming><bpmn:incoming>f_bj</bpmn:incoming><bpmn:outgoing>f_wait</bpmn:outgoing></bpmn:inclusiveGateway>
    <bpmn:intermediateCatchEvent id="wait"><bpmn:incoming>f_wait</bpmn:incoming><bpmn:outgoing>f_out</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f_out</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="split"/>
    <bpmn:sequenceFlow id="fa" sourceRef="split" targetRef="task_a"/>
    <bpmn:sequenceFlow id="fb" sourceRef="split" targetRef="task_b"/>
    <bpmn:sequenceFlow id="f_aj" sourceRef="task_a" targetRef="join"/>
    <bpmn:sequenceFlow id="f_bj" sourceRef="task_b" targetRef="join"/>
    <bpmn:sequenceFlow id="f_wait" sourceRef="join" targetRef="wait"/>
    <bpmn:sequenceFlow id="f_out" sourceRef="wait" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Inclusive").expect("the inline BPMN should import");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let task_a = shape_by_bpmn_id(&engine, "task_a").visio_id.clone().expect("task_a id");
    let task_b = shape_by_bpmn_id(&engine, "task_b").visio_id.clone().expect("task_b id");
    let wait = shape_by_bpmn_id(&engine, "wait").visio_id.clone().expect("wait id");
    let fa = connector_by_bpmn_id(&engine, "fa");
    let fb = connector_by_bpmn_id(&engine, "fb");
    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    set_row(&mut engine, &fa, "SIM_Probability", "100");
    set_row(&mut engine, &fb, "SIM_Probability", "100");
    set_row(&mut engine, &task_a, "SIM_Duration", "3 min");
    set_row(&mut engine, &task_b, "SIM_Duration", "5 min");
    set_row(&mut engine, &wait, "SIM_Duration", "2 min");

    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Validation(results)) = &run.results else { panic!("expected Level 1 results: {:?}", run.issues) };
    assert_eq!(results.trigger_tokens, 2);
    assert_eq!(results.finished_tokens, 2);
    assert!(results.all_finished);
    assert_eq!(results.flows.iter().find(|flow| flow.id == "fa").map(|flow| flow.tokens), Some(2));
    assert_eq!(results.flows.iter().find(|flow| flow.id == "fb").map(|flow| flow.tokens), Some(2));
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f_wait").map(|flow| flow.tokens), Some(2));

    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.makespan, Some(7.0), "the 5 minute inclusive branch plus the 2 minute timer wait");
    let wait_result = results.activities.iter().find(|activity| activity.id == "wait").expect("the timer event");
    assert_eq!(wait_result.service.as_ref().map(|stats| stats.mean), Some(2.0));
    assert_eq!(results.throughput.as_ref().map(|stats| stats.mean), Some(7.0));
}

#[test]
fn unused_simulation_rows_are_notes_not_errors() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &task, "SIM_Duration", "5 min");
    set_row(&mut engine, &task, "SIM_Speed", "fast");

    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    assert!(run.results.is_some(), "notes do not stop the run");
    let duration_note = run
        .issues
        .iter()
        .find(|issue| issue.rule == "unused-parameter" && issue.message.contains("SIM_Duration"))
        .expect("a note about SIM_Duration");
    assert_eq!(duration_note.shape.as_deref(), Some(task.as_str()));
    assert!(duration_note.message.contains("Level 2"), "{}", duration_note.message);
    let unknown_note = run
        .issues
        .iter()
        .find(|issue| issue.rule == "unused-parameter" && issue.message.contains("SIM_Speed"))
        .expect("a note about the unknown row");
    assert_eq!(unknown_note.shape.as_deref(), Some(task.as_str()));
    assert_eq!(unknown_note.severity, "note");

    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results") };
    assert_eq!(results.makespan, Some(5.0), "SIM_Duration is used by Time analysis");
}

#[test]
fn event_based_gateway_and_timer_boundary_delays_are_read_from_shape_data() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:eventBasedGateway id="g_event"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_timer</bpmn:outgoing><bpmn:outgoing>f_message</bpmn:outgoing></bpmn:eventBasedGateway>
    <bpmn:intermediateCatchEvent id="catch_timer"><bpmn:incoming>f_timer</bpmn:incoming><bpmn:outgoing>f_end_t</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:intermediateCatchEvent id="catch_message"><bpmn:incoming>f_message</bpmn:incoming><bpmn:outgoing>f_end_m</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end_t"><bpmn:incoming>f_end_t</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_m"><bpmn:incoming>f_end_m</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="g_event"/>
    <bpmn:sequenceFlow id="f_timer" sourceRef="g_event" targetRef="catch_timer"/>
    <bpmn:sequenceFlow id="f_message" sourceRef="g_event" targetRef="catch_message"/>
    <bpmn:sequenceFlow id="f_end_t" sourceRef="catch_timer" targetRef="end_t"/>
    <bpmn:sequenceFlow id="f_end_m" sourceRef="catch_message" targetRef="end_m"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Event gateway").expect("the inline BPMN should import");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let catch_timer = shape_by_bpmn_id(&engine, "catch_timer").visio_id.clone().expect("catch_timer id");
    let catch_message = shape_by_bpmn_id(&engine, "catch_message").visio_id.clone().expect("catch_message id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &catch_timer, "SIM_Duration", "4 min");
    set_row(&mut engine, &catch_message, "SIM_Duration", "7 min");
    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.makespan, Some(4.0), "the 4 minute timer catch wins over the 7 minute message catch");
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f_timer").map(|flow| flow.tokens), Some(1));
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f_message").map(|flow| flow.tokens), Some(0));
    assert_eq!(results.activities.iter().find(|activity| activity.id == "catch_timer").and_then(|activity| activity.service.as_ref()).map(|stats| stats.mean), Some(4.0));

    let mut boundary_engine = Engine::new();
    let boundary_bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f_normal</bpmn:outgoing></bpmn:task>
    <bpmn:boundaryEvent id="be" attachedToRef="work"><bpmn:outgoing>f_boundary</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:boundaryEvent>
    <bpmn:endEvent id="end_normal"><bpmn:incoming>f_normal</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="end_boundary"><bpmn:incoming>f_boundary</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f_normal" sourceRef="work" targetRef="end_normal"/>
    <bpmn:sequenceFlow id="f_boundary" sourceRef="be" targetRef="end_boundary"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    boundary_engine.import_bpmn(boundary_bpmn, "Boundary").expect("the boundary BPMN should import");
    let start = shape_by_bpmn_id(&boundary_engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&boundary_engine, "work").visio_id.clone().expect("work id");
    let be = shape_by_bpmn_id(&boundary_engine, "be").visio_id.clone().expect("boundary id");
    set_row(&mut boundary_engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut boundary_engine, &work, "SIM_Duration", "10 min");
    set_row(&mut boundary_engine, &be, "SIM_Duration", "3 min");
    let run = boundary_engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.makespan, Some(3.0), "the 3 minute timer boundary interrupts the 10 minute task");
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f_boundary").map(|flow| flow.tokens), Some(1));
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f_normal").map(|flow| flow.tokens), Some(0));
    assert_eq!(results.end_events.iter().find(|end| end.id == "end_boundary").map(|end| end.tokens), Some(1));
}

#[test]
fn standard_loop_counts_and_event_subprocess_timers_are_read_from_shape_data() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="looped"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:standardLoopCharacteristics/></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="looped"/>
    <bpmn:sequenceFlow id="f1" sourceRef="looped" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Loop").expect("the loop BPMN should import");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let looped = shape_by_bpmn_id(&engine, "looped").visio_id.clone().expect("looped id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &looped, "SIM_Duration", "4 min");
    set_row(&mut engine, &looped, "SIM_LoopCount", "3");
    let run = engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.makespan, Some(12.0), "three 4-minute loop iterations");
    assert_eq!(results.activities.iter().find(|activity| activity.id == "looped").and_then(|activity| activity.service.as_ref()).map(|stats| stats.mean), Some(12.0));

    let mut sub_engine = Engine::new();
    let sub_bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="main"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:subProcess id="es" triggeredByEvent="true">
      <bpmn:startEvent id="es_start"><bpmn:outgoing>fs</bpmn:outgoing><bpmn:timerEventDefinition/></bpmn:startEvent>
      <bpmn:task id="es_task"><bpmn:incoming>fs</bpmn:incoming><bpmn:outgoing>fe</bpmn:outgoing></bpmn:task>
      <bpmn:endEvent id="es_end"><bpmn:incoming>fe</bpmn:incoming></bpmn:endEvent>
      <bpmn:sequenceFlow id="fs" sourceRef="es_start" targetRef="es_task"/>
      <bpmn:sequenceFlow id="fe" sourceRef="es_task" targetRef="es_end"/>
    </bpmn:subProcess>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="main"/>
    <bpmn:sequenceFlow id="f1" sourceRef="main" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    sub_engine.import_bpmn(sub_bpmn, "Event sub").expect("the event sub-process BPMN should import");
    let start = shape_by_bpmn_id(&sub_engine, "start").visio_id.clone().expect("start id");
    let main = shape_by_bpmn_id(&sub_engine, "main").visio_id.clone().expect("main id");
    let es_start = shape_by_bpmn_id(&sub_engine, "es_start").visio_id.clone().expect("es_start id");
    let es_task = shape_by_bpmn_id(&sub_engine, "es_task").visio_id.clone().expect("es_task id");
    set_row(&mut sub_engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut sub_engine, &main, "SIM_Duration", "10 min");
    set_row(&mut sub_engine, &es_start, "SIM_Duration", "3 min");
    set_row(&mut sub_engine, &es_task, "SIM_Duration", "4 min");
    let run = sub_engine.simulate_page(0, &SimulationOptions::time()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Time(results)) = &run.results else { panic!("expected Level 2 results: {:?}", run.issues) };
    assert_eq!(results.makespan, Some(7.0), "the interrupting event sub-process starts at minute 3 and takes 4 minutes");
    assert_eq!(results.finished_tokens, 1);
    assert_eq!(results.flows.iter().find(|flow| flow.id == "f1").map(|flow| flow.tokens), Some(0));
    assert_eq!(results.flows.iter().find(|flow| flow.id == "fs").map(|flow| flow.tokens), Some(1));
}

#[test]
fn two_pool_message_flow_and_missing_message_pairs_work_from_shape_data() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:collaboration id="collab">
    <bpmn:participant id="pa" name="A" processRef="p_a"/>
    <bpmn:participant id="pb" name="B" processRef="p_b"/>
    <bpmn:messageFlow id="mf_order" sourceRef="send_msg" targetRef="catch_msg"/>
  </bpmn:collaboration>
  <bpmn:process id="p_a" isExecutable="false">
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
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Two pools").expect("the collaboration BPMN should import");
    let start_a = shape_by_bpmn_id(&engine, "start_a").visio_id.clone().expect("start_a id");
    let start_b = shape_by_bpmn_id(&engine, "start_b").visio_id.clone().expect("start_b id");
    set_row(&mut engine, &start_a, "SIM_TriggerCount", "1");
    set_row(&mut engine, &start_b, "SIM_TriggerCount", "1");
    let run = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Validation(results)) = &run.results else { panic!("expected Level 1 results: {:?}", run.issues) };
    assert_eq!(results.trigger_tokens, 2);
    assert_eq!(results.finished_tokens, 2);
    assert!(results.all_finished);
    assert_eq!(results.flows.iter().find(|flow| flow.id == "mf_order").map(|flow| flow.tokens), Some(1));
    assert_eq!(results.activities.iter().find(|activity| activity.id == "send_msg").map(|activity| activity.tokens), Some(1));
    assert_eq!(results.activities.iter().find(|activity| activity.id == "catch_msg").map(|activity| activity.tokens), Some(1));
    assert!(run.issues.iter().any(|issue| issue.rule == "process-chosen" && issue.message.contains("all were simulated")), "{:?}", run.issues);

    let mut bad = Engine::new();
    let bad_bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:intermediateCatchEvent id="wait" name="Order"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="wait"/>
    <bpmn:sequenceFlow id="f1" sourceRef="wait" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    bad.import_bpmn(bad_bpmn, "Missing message").expect("the message BPMN should import");
    let start = shape_by_bpmn_id(&bad, "start").visio_id.clone().expect("start id");
    let wait_shape = shape_by_bpmn_id(&bad, "wait").visio_id.clone().expect("wait id");
    set_row(&mut bad, &start, "SIM_TriggerCount", "1");
    let run = bad.simulate_page(0, &SimulationOptions::validation()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a missing message pair is an error finding");
    assert_eq!(error.rule, "invalid-model");
    assert_eq!(error.shape.as_deref(), Some(wait_shape.as_str()), "{error:?}");
    assert!(error.message.contains("message catch"), "{}", error.message);
}

#[test]
fn resource_analysis_reads_performers_and_resource_rows_and_queues_tokens() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Resources").expect("the BPMN should import");
    let defined: serde_json::Value =
        serde_json::from_str(&engine.define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role"})).expect("the performer should be defined"))
            .expect("performer JSON");
    let performer_id = defined["id"].as_str().expect("performer id").to_string();
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    set_row(&mut engine, &work, "SIM_Duration", "10 min");
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(20.0), "one 10-minute server queues the second token until minute 10");
    assert_eq!(results.time.finished_tokens, 2);
    let doctor = results.resources.iter().find(|resource| resource.id == performer_id).expect("the Doctor resource");
    assert_eq!(doctor.name, "Doctor");
    assert_eq!((doctor.capacity, doctor.acquisitions), (1, 2));
    assert_eq!((doctor.busy_time, doctor.idle_time, doctor.utilization), (20.0, 0.0, 100.0));
    assert_eq!(doctor.wait.as_ref().map(|stats| stats.mean), Some(5.0));
    assert_eq!(doctor.wait.as_ref().map(|stats| stats.std_dev), Some(5.0));
    assert_eq!(doctor.bottleneck_rank, Some(1));
    assert_eq!(doctor.activities, vec!["work".to_string()]);
    assert_eq!(results.time.total_wait, 10.0);
    let json = run.to_json();
    assert_eq!(json["results"]["totalWait"], 10.0);
    assert_eq!(json["results"]["throughput"]["stdDev"], 5.0);
    assert_eq!(json["results"]["activities"][0]["wait"]["stdDev"], 5.0);
    assert_eq!(json["results"]["resources"][0]["bottleneckRank"], 1);
    assert_eq!(json["results"]["resources"][0]["wait"]["stdDev"], 5.0);
    assert_eq!(json["results"]["resources"][0]["activities"][0], "work");

    // With SIM_Resource empty, the activity's performer assignment from the Performers model is the resource claim.
    set_row(&mut engine, &work, "SIM_Resource", "");
    set_row(&mut engine, &work, "BPMN_Performers", &performer_id);
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(20.0));
    assert_eq!(results.resources.iter().find(|resource| resource.id == performer_id).map(|resource| resource.acquisitions), Some(2));

    // Performer resource settings (count and costs) plus an activity fixed cost shape row give two parallel servers and costs.
    let updated = engine
        .define_bpmn_performer(&serde_json::json!({
            "id": performer_id,
            "name": "Doctor",
            "kind": "role",
            "resourceCount": 2,
            "resourceFixedCost": 100,
            "resourceHourlyCost": 60
        }))
        .expect("the performer resource settings should save");
    let updated: serde_json::Value = serde_json::from_str(&updated).expect("performer JSON");
    assert_eq!(updated["resourceCount"], 2);
    assert_eq!(updated["resourceFixedCost"], 100.0);
    assert_eq!(updated["resourceHourlyCost"], 60.0);
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");
    set_row(&mut engine, &work, "SIM_ActivityCost", "5");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(10.0), "two capacity units start both tokens together");
    let doctor = results.resources.iter().find(|resource| resource.id == performer_id).expect("the Doctor resource");
    assert_eq!((doctor.capacity, doctor.acquisitions, doctor.busy_time), (2, 2, 20.0));
    assert_eq!((doctor.fixed_cost, doctor.hourly_cost, doctor.unit_cost, doctor.total_cost), (200.0, 60.0, 20.0, 220.0));
    assert_eq!((results.costs.activity_fixed_cost, results.costs.resource_fixed_cost, results.costs.resource_unit_cost), (10.0, 200.0, 20.0));
    assert_eq!((results.costs.total_fixed_cost, results.costs.total_unit_cost, results.costs.total_cost), (210.0, 20.0, 230.0));
    let json = run.to_json();
    assert_eq!(json["results"]["cost"]["total"], 230.0);
    assert_eq!(json["results"]["resources"][0]["totalCost"], 220.0);

    let mut undefined = Engine::new();
    undefined.import_bpmn(bpmn, "Missing resource").expect("the BPMN should import");
    let start = shape_by_bpmn_id(&undefined, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&undefined, "work").visio_id.clone().expect("work id");
    set_row(&mut undefined, &start, "SIM_TriggerCount", "1");
    set_row(&mut undefined, &work, "SIM_Duration", "10 min");
    set_row(&mut undefined, &work, "SIM_Resource", "Nobody");
    let run = undefined.simulate_page(0, &SimulationOptions::resources()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("an undefined resource is an error finding");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(work.as_str()), "{error:?}");
    assert!(error.message.contains("not defined"), "{}", error.message);
}

#[test]
fn resource_requirement_syntax_supports_and_or_and_quantity() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Resource requirements").expect("the BPMN should import");
    for (name, count) in [("Doctor", 1), ("Nurse", 1), ("Team", 3)] {
        engine
            .define_bpmn_performer(&serde_json::json!({"name": name, "kind": "role", "resourceCount": count}))
            .expect("the performer should be defined");
    }
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    set_row(&mut engine, &work, "SIM_Duration", "10 min");

    // `;` requires every group together: both tokens need Doctor and Nurse.
    set_row(&mut engine, &work, "SIM_Resource", "Doctor ; Nurse");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(20.0));
    for name in ["Doctor", "Nurse"] {
        let resource = results.resources.iter().find(|resource| resource.name == name).expect("a resource");
        assert_eq!((resource.acquisitions, resource.busy_time), (2, 20.0), "{name}");
        assert_eq!(resource.wait.as_ref().map(|stats| stats.max), Some(10.0), "{name}");
    }

    // `|` chooses one alternative per group: one token takes Doctor and the other the free Nurse.
    set_row(&mut engine, &work, "SIM_Resource", "Doctor | Nurse");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(10.0));
    for name in ["Doctor", "Nurse"] {
        let resource = results.resources.iter().find(|resource| resource.name == name).expect("a resource");
        assert_eq!((resource.acquisitions, resource.busy_time), (1, 10.0), "{name}");
    }

    // A quantity holds several units and multiplies busy time.
    set_row(&mut engine, &work, "SIM_Resource", "Team x2");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(20.0), "two tokens need two of the three Team units each");
    let team = results.resources.iter().find(|resource| resource.name == "Team").expect("the Team resource");
    assert_eq!((team.capacity, team.acquisitions, team.busy_time, team.idle_time), (3, 2, 40.0, 20.0));
    set_row(&mut engine, &work, "SIM_Resource", "Team*2");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);

    set_row(&mut engine, &work, "SIM_Resource", "Team x0");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a zero quantity is an error finding");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(work.as_str()), "{error:?}");
    assert!(error.message.contains("at least 1"), "{}", error.message);

    set_row(&mut engine, &work, "SIM_Resource", "Doctor | Nobody");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("an undefined alternative is an error finding");
    assert!(error.message.contains("not defined"), "{}", error.message);
}

#[test]
fn calendar_analysis_uses_the_performer_calendar_and_level_3_ignores_it() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Calendars").expect("the BPMN should import");
    let defined: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role", "calendar": "Mo-Fr 08:00-17:00"}))
            .expect("the performer with a calendar should be defined"),
    )
    .expect("performer JSON");
    assert_eq!(defined["calendar"], "Mo-Fr 08:00-17:00");
    let bad = engine.define_bpmn_performer(&serde_json::json!({"name": "Bad", "kind": "role", "calendar": "Mo-Fr 17:00-08:00"}));
    assert!(bad.is_err() && bad.expect_err("a bad calendar is refused").contains("calendar"), "a bad calendar is refused");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &work, "SIM_Duration", "10 h");
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");

    // Level 3 assumes 24/7 availability even when the performer has a calendar.
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(600.0), "10 hours without a calendar");
    let doctor = results.resources.iter().find(|resource| resource.name == "Doctor").expect("the Doctor resource");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.calendar.as_deref()), (600.0, 600.0, None));

    // Level 4 starts Monday 08:00 (480 min wait), works Monday 08:00-17:00 (540) and Tuesday 08:00-09:00 (60).
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    assert_eq!(run.level_name(), "calendars");
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(1980.0));
    assert_eq!(results.time.total_wait, 480.0);
    let work_result = results.time.activities.iter().find(|activity| activity.id == "work").expect("the task");
    assert_eq!(work_result.wait.as_ref().map(|stats| stats.mean), Some(480.0));
    assert_eq!(work_result.service.as_ref().map(|stats| stats.mean), Some(1500.0));
    let doctor = results.resources.iter().find(|resource| resource.name == "Doctor").expect("the Doctor resource");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (600.0, 600.0, 0.0, 100.0));
    assert_eq!(doctor.calendar.as_deref(), Some("Mo-Fr 08:00-17:00"));
    let json = run.to_json();
    assert_eq!(json["level"], "calendars");
    assert_eq!(json["results"]["level"], "calendars");
    assert_eq!(json["results"]["makespan"], 1980.0);
    assert_eq!(json["results"]["totalWait"], 480.0);
    assert_eq!(json["results"]["resources"][0]["availableTime"], 600.0);
    assert_eq!(json["results"]["resources"][0]["calendar"], "Mo-Fr 08:00-17:00");
}

#[test]
fn calendar_analysis_reads_start_date_holidays_and_rejects_a_bad_date() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Calendar dates").expect("the BPMN should import");
    engine
        .define_bpmn_performer(&serde_json::json!({
            "name": "Doctor",
            "kind": "role",
            "calendar": "Mo-Fr 08:00-17:00; Holidays 2024-01-08"
        }))
        .expect("the performer with a holiday should be defined");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &start, "SIM_StartDate", "2024-01-05 16:00");
    set_row(&mut engine, &work, "SIM_Duration", "2 h");
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    // Friday 2024-01-05 16:00 is minute 0; Monday 2024-01-08 is a holiday, so work resumes Tuesday 09:00 at minute 5340.
    assert_eq!(results.time.makespan, Some(5340.0));
    assert_eq!(results.time.total_wait, 0.0);
    let doctor = results.resources.iter().find(|resource| resource.name == "Doctor").expect("the Doctor resource");
    assert_eq!((doctor.available_time, doctor.busy_time, doctor.idle_time, doctor.utilization), (120.0, 120.0, 0.0, 100.0));
    assert_eq!(doctor.calendar.as_deref(), Some("Mo-Fr 08:00-17:00; Holidays 2024-01-08"));

    // Level 3 ignores the start date and reports it as an unused row.
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    assert!(run.issues.iter().any(|issue| issue.rule == "unused-parameter" && issue.message.contains("SIM_StartDate")), "{:?}", run.issues);
    assert_eq!(run.issues.iter().find(|issue| issue.message.contains("SIM_StartDate")).and_then(|issue| issue.shape.as_deref()), Some(start.as_str()));

    set_row(&mut engine, &start, "SIM_StartDate", "2024-02-30 00:00");
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should be read");
    assert!(run.results.is_none());
    let error = run.error().expect("a bad start date is an error finding");
    assert_eq!(error.rule, "invalid-parameter");
    assert_eq!(error.shape.as_deref(), Some(start.as_str()), "{error:?}");
    assert!(error.message.contains("not valid"), "{}", error.message);
}

#[test]
fn named_calendars_and_the_default_calendar_resolve_for_level_4() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Named calendars").expect("the BPMN should import");
    let day: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_calendar(&serde_json::json!({"name": "Day shift", "availability": "Mo-Fr 08:00-17:00"}))
            .expect("the day calendar should be defined"),
    )
    .expect("calendar JSON");
    let day_id = day["id"].as_str().expect("calendar id").to_string();
    engine
        .define_bpmn_calendar(&serde_json::json!({"name": "Night shift", "availability": "Daily 18:00-23:00"}))
        .expect("the night calendar should be defined");
    assert!(engine.define_bpmn_calendar(&serde_json::json!({"name": "Day shift", "availability": "Daily 09:00-12:00"})).is_err());
    assert!(engine.define_bpmn_calendar(&serde_json::json!({"name": "Broken", "availability": "Mo 25:00-26:00"})).is_err());
    let calendars: serde_json::Value = serde_json::from_str(&engine.bpmn_calendars_json().unwrap()).unwrap();
    assert_eq!(calendars["definitions"].as_array().unwrap().len(), 2);

    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &work, "SIM_Duration", "10 h");
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");
    // A performer naming a calendar definition resolves to its availability.
    let doctor: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role", "calendar": "day shift"}))
            .expect("the performer should be defined"),
    )
    .unwrap();
    let doctor_id = doctor["id"].as_str().expect("performer id").to_string();
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(1980.0));
    assert_eq!(results.resources[0].calendar.as_deref(), Some("Mo-Fr 08:00-17:00"));
    assert_eq!(results.resources[0].available_time, 600.0);

    // A blank performer calendar falls back to the default calendar.
    engine
        .define_bpmn_performer(&serde_json::json!({"id": doctor_id, "calendar": ""}))
        .expect("the performer calendar should clear");
    assert!(engine.set_bpmn_default_calendar("Day shift").is_ok());
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(1980.0), "the default Day shift calendar applies");
    assert_eq!(results.resources[0].calendar.as_deref(), Some("Mo-Fr 08:00-17:00"));

    // Changing the default to Night shift changes the dated schedule: 10 hours are Monday 18:00-23:00 and Tuesday 18:00-23:00.
    engine.set_bpmn_default_calendar("Night shift").expect("the night default should set");
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(2820.0));
    assert_eq!(results.time.total_wait, 1080.0);
    assert_eq!(results.resources[0].calendar.as_deref(), Some("Daily 18:00-23:00"));
    assert_eq!((results.resources[0].available_time, results.resources[0].busy_time), (600.0, 600.0));

    // A named reference by id works too.
    engine
        .define_bpmn_performer(&serde_json::json!({"id": doctor_id, "calendar": day_id}))
        .expect("the calendar id reference should save");
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(1980.0));

    // Clearing the default and the reference returns to 24/7.
    engine.set_bpmn_default_calendar("").expect("the default should clear");
    engine.define_bpmn_performer(&serde_json::json!({"id": doctor_id, "calendar": ""})).expect("the reference should clear");
    let run = engine.simulate_page(0, &SimulationOptions::calendars()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);
    let Some(SimulationResults::Calendars(results)) = &run.results else { panic!("expected Level 4 results: {:?}", run.issues) };
    assert_eq!(results.time.makespan, Some(600.0));
    assert_eq!(results.resources[0].calendar, None);
}

#[test]
fn scenarios_override_rows_duplicate_and_replications_aggregate() {
    let mut engine = Engine::new();
    let bpmn = br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
    engine.import_bpmn(bpmn, "Scenarios").expect("the BPMN should import");
    engine
        .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role", "resourceCount": 1, "resourceFixedCost": 10, "resourceHourlyCost": 60}))
        .expect("the performer should be defined");
    let start = shape_by_bpmn_id(&engine, "start").visio_id.clone().expect("start id");
    let work = shape_by_bpmn_id(&engine, "work").visio_id.clone().expect("work id");
    set_row(&mut engine, &start, "SIM_TriggerCount", "1");
    set_row(&mut engine, &work, "SIM_Duration", "10 min");
    set_row(&mut engine, &work, "SIM_Resource", "Doctor");
    let base = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    let Some(SimulationResults::Resources(base_results)) = &base.results else { panic!("expected Level 3 results") };
    assert_eq!((base_results.time.makespan, base_results.costs.total_cost), (Some(10.0), 20.0));

    let depth = engine.undo_depth();
    let fast: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_scenario(&serde_json::json!({
                "name": "Fast",
                "description": "Shorter work",
                "level": "resources",
                "seed": 5,
                "replications": 2,
                "overrides": {"work": {"SIM_Duration": "5 min"}}
            }))
            .expect("the Fast scenario should save"),
    )
    .unwrap();
    assert_eq!(fast["id"], "scn_1");
    assert_eq!((fast["seed"].as_u64(), fast["replications"].as_u64()), (Some(5), Some(2)));
    assert_eq!(fast["overrides"]["work"]["SIM_Duration"], "5 min");
    assert_eq!(engine.undo_depth(), depth + 1, "defining a scenario is one undo step");
    let slow: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_scenario(&serde_json::json!({"name": "Slow", "level": "resources", "overrides": {"work": {"SIM_Duration": "8 min"}}}))
            .expect("the Slow scenario should save"),
    )
    .unwrap();
    let slow_id = slow["id"].as_str().unwrap().to_string();
    assert_eq!(engine.bpmn_scenarios_page().definitions.len(), 2);

    // Running a scenario once uses its overrides and level; the base drawing is unchanged.
    let single = engine.simulate_page_scenario(0, "Fast", &SimulationOptions::validation()).expect("the scenario should run");
    assert_eq!((single.level, single.seed), (SimulationLevel::Resources, 5));
    let Some(SimulationResults::Resources(results)) = &single.results else { panic!("expected Level 3 results") };
    assert_eq!((results.time.makespan, results.costs.total_cost), (Some(5.0), 15.0));
    let base = engine.simulate_page(0, &SimulationOptions::resources()).expect("the base page should simulate");
    let Some(SimulationResults::Resources(results)) = &base.results else { panic!("expected Level 3 results") };
    assert_eq!((results.time.makespan, results.costs.total_cost), (Some(10.0), 20.0));

    // Replications run seeds 5 and 6 and aggregate key cells: makespan, throughput mean, total waiting, cost and resources.
    let multi = engine.simulate_scenario(0, "Fast", &SimulationOptions::resources(), None).expect("the replicated scenario should run");
    assert_eq!((multi.level, multi.seed, multi.replications), (SimulationLevel::Resources, 5, 2));
    assert_eq!(multi.scenario.as_deref(), Some("Fast"));
    assert_eq!(multi.runs.iter().map(|run| run.seed).collect::<Vec<_>>(), vec![5, 6]);
    assert!(multi.runs.iter().all(|run| run.error().is_none()));
    let aggregate = multi.aggregate.as_ref().expect("the deterministic replications aggregate");
    assert_eq!(aggregate.runs, 2);
    let makespan = aggregate.makespan.as_ref().unwrap();
    assert_eq!((makespan.count, makespan.min, makespan.max, makespan.mean, makespan.sum), (2, 5.0, 5.0, 5.0, 10.0));
    assert_eq!(aggregate.throughput_mean.as_ref().map(|stats| stats.mean), Some(5.0));
    assert_eq!(aggregate.total_wait.as_ref().map(|stats| stats.sum), Some(0.0));
    let total_cost = aggregate.total_cost.as_ref().unwrap();
    assert_eq!((total_cost.count, total_cost.mean, total_cost.sum), (2, 15.0, 30.0));
    assert_eq!(aggregate.activities["work"].service_mean.as_ref().map(|stats| stats.mean), Some(5.0));
    let doctor = &aggregate.resources["perf_1"];
    assert_eq!((doctor.available_time.mean, doctor.busy_time.mean, doctor.utilization.mean, doctor.total_cost.mean), (5.0, 5.0, 100.0, 15.0));

    let slow_run = engine.simulate_scenario(0, "Slow", &SimulationOptions::resources(), None).expect("the Slow scenario should run");
    assert_eq!(slow_run.replications, 1);
    let Some(SimulationResults::Resources(results)) = &slow_run.runs[0].results else { panic!("expected Level 3 results") };
    assert_eq!((results.time.makespan, results.costs.total_cost), (Some(8.0), 18.0));

    // Duplicate copies the overrides; default names are numbered.
    let copy1: serde_json::Value = serde_json::from_str(&engine.duplicate_bpmn_scenario("Fast", None).expect("the copy should save")).unwrap();
    assert_eq!(copy1["name"], "Fast copy");
    assert_eq!(copy1["overrides"]["work"]["SIM_Duration"], "5 min");
    let copy2: serde_json::Value = serde_json::from_str(&engine.duplicate_bpmn_scenario("Fast", None).expect("the second copy should save")).unwrap();
    assert_eq!(copy2["name"], "Fast copy 2");
    let named: serde_json::Value = serde_json::from_str(&engine.duplicate_bpmn_scenario("Slow", Some("Custom")).expect("the named copy should save")).unwrap();
    assert_eq!(named["name"], "Custom");
    assert!(engine.duplicate_bpmn_scenario("Fast", Some("custom")).is_err(), "copy names are unique without case");
    assert!(engine.define_bpmn_scenario(&serde_json::json!({"name": "fast"})).is_err(), "names are unique without case");
    assert!(engine.define_bpmn_scenario(&serde_json::json!({"name": "Bad", "overrides": {"work": {"SIM_Speed": "x"}}})).is_err());
    assert!(engine.define_bpmn_scenario(&serde_json::json!({"name": "Bad", "level": "speed"})).is_err());

    // Updating by id keeps the id; removing returns the name.
    let updated: serde_json::Value = serde_json::from_str(
        &engine
            .define_bpmn_scenario(&serde_json::json!({"id": slow_id, "name": "Slow", "overrides": {"work": {"SIM_Duration": "7 min"}}}))
            .expect("the scenario should update"),
    )
    .unwrap();
    assert_eq!(updated["id"], slow_id.as_str());
    let run = engine.simulate_page_scenario(0, &slow_id, &SimulationOptions::resources()).expect("the updated scenario should run");
    let Some(SimulationResults::Resources(results)) = &run.results else { panic!("expected Level 3 results") };
    assert_eq!(results.time.makespan, Some(7.0));

    // Side-by-side comparison marks only the cells that differ.
    let comparison = engine
        .compare_scenarios(0, Some("Fast"), Some(&slow_id), &SimulationOptions::resources(), None)
        .expect("the scenarios should compare");
    assert_eq!((comparison.left.scenario.as_deref(), comparison.right.scenario.as_deref()), (Some("Fast"), Some("Slow")));
    assert_eq!((comparison.left.level, comparison.right.level), (SimulationLevel::Resources, SimulationLevel::Resources));
    let cell = |section, metric: &str| {
        comparison
            .cells
            .iter()
            .find(|cell| cell.section == section && cell.metric == metric)
            .unwrap_or_else(|| panic!("no {section:?} {metric} cell"))
    };
    let makespan = cell(ComparisonSection::Summary, "makespanMean");
    assert_eq!((makespan.left, makespan.right, makespan.changed), (Some(5.0), Some(7.0), true));
    let finished = cell(ComparisonSection::Summary, "finishedTokens");
    assert_eq!((finished.left, finished.right, finished.changed), (Some(1.0), Some(1.0), false));
    let service = comparison.cells.iter().find(|cell| cell.element.as_deref() == Some("work") && cell.metric == "serviceMean").expect("work serviceMean");
    assert_eq!((service.left, service.right, service.changed), (Some(5.0), Some(7.0), true));
    let busy = cell(ComparisonSection::Resource, "busyTimeMean");
    assert_eq!((busy.left, busy.right, busy.changed), (Some(5.0), Some(7.0), true));
    let utilization = cell(ComparisonSection::Resource, "utilizationMean");
    assert_eq!((utilization.left, utilization.right, utilization.changed), (Some(100.0), Some(100.0), false));
    assert_eq!(comparison.cells.iter().filter(|cell| cell.changed).count(), 8);
    let base = engine
        .compare_scenarios(0, None, Some("Fast"), &SimulationOptions::resources(), None)
        .expect("the base and scenario should compare");
    assert!(base.left.scenario.is_none() && base.left.level == SimulationLevel::Resources);
    assert!(base.cells.iter().any(|cell| cell.metric == "finishedTokens" && !cell.changed));
    let base_makespan = base.cells.iter().find(|cell| cell.metric == "makespanMean").expect("base makespan");
    assert_eq!((base_makespan.left, base_makespan.right, base_makespan.changed), (Some(10.0), Some(5.0), true));
    let error = engine.compare_scenarios(0, Some("No such"), None, &SimulationOptions::resources(), None).expect_err("an unknown left scenario is an error");
    assert!(error.starts_with("The left scenario:"), "{error}");
    assert_eq!(engine.remove_bpmn_scenario("Fast").unwrap(), "Fast");
    assert!(engine.remove_bpmn_scenario("Fast").is_err());
    assert!(engine.simulate_page_scenario(0, "No such", &SimulationOptions::resources()).is_err());
}

#[test]
fn simulation_results_export_as_csv_and_excel_workbook() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();
    let blocked = engine.simulate_page(0, &SimulationOptions::validation()).expect("the page should be read");
    assert!(blocked.results.is_none());
    assert!(blocked.to_csv("Page-1", "Base").is_none(), "a run without results has no CSV");
    let error = blocked.to_xlsx("Page-1", "Base").expect_err("a run without results has no workbook");
    assert!(error.contains("no results"), "{error}");

    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    set_row(&mut engine, &task, "SIM_Duration", "5 min");
    set_row(&mut engine, &task, "SIM_Resource", "Doctor");
    set_row(&mut engine, &task, "SIM_ActivityCost", "2");
    set_row(&mut engine, &start, "SIM_StartDate", "2024-01-05 16:00");
    engine
        .define_bpmn_performer(&serde_json::json!({
            "name": "Doctor", "kind": "role", "resourceCount": 1, "resourceFixedCost": 10, "resourceHourlyCost": 60
        }))
        .expect("the performer should be defined");
    let run = engine.simulate_page(0, &SimulationOptions::resources()).expect("the page should simulate");
    assert!(run.error().is_none(), "{:?}", run.issues);

    let csv = run.to_csv("Page-1", "Base").expect("CSV for a run with results");
    assert!(csv.starts_with("Page,Scenario,Level,Seed,Trigger tokens,Finished tokens,Unfinished tokens,All finished,Throughput count"), "{csv}");
    assert!(csv.contains("\r\n\r\nActivities\r\nActivity,Name,Type,Tokens,Wait count"), "{csv}");
    assert!(csv.contains("\r\n\r\nResources\r\nResource,Name,Capacity,Available,Busy,Idle,Utilization,Acquisitions"), "{csv}");
    assert!(csv.contains("\r\n\r\nCosts\r\nActivity fixed,Resource fixed,Resource unit,Total fixed,Total unit,Total"), "{csv}");
    assert!(csv.contains("\r\n\r\nSequence flows\r\nFlow,Name,Source,Target,Tokens"), "{csv}");
    assert!(csv.contains("\r\n\r\nEnd events\r\nEnd event,Name,Tokens"), "{csv}");
    assert!(csv.contains("Page-1,Base,resources,"), "{csv}");

    let bytes = run.to_xlsx("Page-1", "Base").expect("workbook for a run with results");
    assert!(bytes.starts_with(b"PK"), "an Office package");
    let sheet = |name: &str| layoutcraft_engine::workbook::workbook_csv(&bytes, Some(name)).expect("the sheet should read back");
    let summary = sheet("Summary");
    assert!(summary.starts_with("Page,Scenario,Level,Seed,Trigger tokens,Finished tokens,Unfinished tokens,All finished,Throughput count,Throughput min,Throughput max,Throughput mean,Throughput sum,Makespan,Throughput std dev,Total wait\n"), "{summary}");
    assert!(summary.contains("Page-1,Base,resources,"), "{summary}");
    let activities = sheet("Activities");
    assert!(activities.starts_with("Activity,Name,Type,Tokens,Wait count,Wait min,Wait max,Wait mean,Wait sum,Wait std dev,Service count,Service min,Service max,Service mean,Service sum,Service std dev,Throughput count,Throughput min,Throughput max,Throughput mean,Throughput sum,Throughput std dev\n"), "{activities}");
    assert!(activities.lines().skip(1).any(|line| line.split(',').nth(2) == Some("task") && line.split(',').nth(3) == Some("2")), "{activities}");
    let resources = sheet("Resources");
    assert!(resources.starts_with("Resource,Name,Capacity,Available,Busy,Idle,Utilization,Acquisitions,Wait count,Wait min,Wait max,Wait mean,Wait sum,Wait std dev,Fixed cost,Hourly cost,Unit cost,Total cost,Bottleneck rank,Activities,Calendar\n"), "{resources}");
    assert!(resources.contains("Doctor"), "{resources}");
    let costs = sheet("Costs");
    assert!(costs.starts_with("Activity fixed,Resource fixed,Resource unit,Total fixed,Total unit,Total\n"), "{costs}");
    assert_eq!(sheet("Sequence flows").lines().next(), Some("Flow,Name,Source,Target,Tokens"));
    assert_eq!(sheet("End events").lines().next(), Some("End event,Name,Tokens"));
    let notes = sheet("Notes");
    assert!(notes.starts_with("Severity,Rule,Message,Shape\n"), "notes sheet: {notes}");
    assert!(notes.contains("unused-parameter"), "the unused SIM_StartDate note is in the workbook: {notes}");
    assert!(layoutcraft_engine::workbook::workbook_csv(&bytes, Some("No such sheet")).is_err());
}

#[test]
fn simulation_reports_progress_and_stops_on_request() {
    let (mut engine, start, task, _end, _to_task, _to_end) = drawn_three_shapes();
    set_row(&mut engine, &start, "SIM_TriggerCount", "50");
    set_row(&mut engine, &task, "SIM_Duration", "1 min");

    let mut seen: Vec<layoutcraft_engine::simulation::SimulationProgress> = Vec::new();
    let mut calls = 0usize;
    let run = engine
        .simulate_page_with_control(0, &SimulationOptions::time(), &mut |progress| {
            seen.push(progress);
            calls += 1;
            calls < 5
        })
        .expect("the page is read");
    assert!(run.cancelled(), "the run is marked cancelled: {:?}", run.issues);
    assert!(run.results.is_none(), "a cancelled run has no results");
    let error = run.error().expect("a cancelled run has an error finding");
    assert_eq!(error.rule, "cancelled");
    assert!(error.message.contains("stopped"), "{}", error.message);
    assert!(seen.len() >= 5, "the callback saw progress: {seen:?}");
    assert!(seen.iter().any(|progress| progress.events_processed > 0 && progress.tokens_created > 0), "{seen:?}");

    let mut progress_count = 0usize;
    let controlled = engine
        .simulate_page_with_control(0, &SimulationOptions::time(), &mut |_progress| {
            progress_count += 1;
            true
        })
        .expect("the page is read");
    let plain = engine.simulate_page(0, &SimulationOptions::time()).expect("the page is read");
    assert_eq!(controlled.to_json(), plain.to_json(), "an always-continue callback changes nothing");
    assert!(progress_count > 5, "the callback was called through the run: {progress_count}");

    let mut level1_calls = 0usize;
    let cancelled1 = engine
        .simulate_page_with_control(0, &SimulationOptions::validation(), &mut |progress| {
            assert_eq!(progress.simulated_time, 0.0);
            level1_calls += 1;
            level1_calls < 3
        })
        .expect("the page is read");
    assert!(cancelled1.cancelled() && cancelled1.results.is_none());

    engine.define_bpmn_scenario(&serde_json::json!({"name": "Fast", "overrides": {"a": {"SIM_Duration": "2 min"}}})).unwrap();
    let scenario = engine
        .simulate_page_scenario_with_control(0, "Fast", &SimulationOptions::time(), &mut |_progress| false)
        .expect("the scenario is read");
    assert!(scenario.cancelled(), "a scenario control callback can cancel too: {:?}", scenario.issues);
}
