//! Process simulation on a drawn page (docs/79-simulation.md): Shape Data rows in, results and findings out; no file on disk.
use layoutcraft_engine::simulation::{SimulationOptions, SimulationResults};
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
