//! Process > BPMN Properties (`docs/82-bpmn-properties.md`, BP-77): dedicated fields for the `BPMN_*` Shape Data rows, a
//! reference and reusable-target picker, and the BPMN-aware transform commands. The engine does the work; this window only shows
//! the snapshot `Engine::get_bpmn_properties` returns and sends one `Engine::set_bpmn_properties` / `transform_bpmn_element` call.

use eframe::egui;
use layoutcraft_engine::Engine;
use serde_json::{json, Map, Value};

use crate::i18n;

#[derive(Clone, Debug, Default)]
pub(crate) struct PropsDraft {
    pub(crate) task_kind: String,
    pub(crate) loop_kind: String,
    pub(crate) sub_process_kind: String,
    pub(crate) event_position: String,
    pub(crate) event_sign: String,
    pub(crate) interrupting: bool,
    pub(crate) timer_kind: String,
    pub(crate) timer: String,
    pub(crate) condition: String,
    pub(crate) reference: String,
    pub(crate) call_target: String,
    pub(crate) default_flow: String,
    pub(crate) default: bool,
    pub(crate) gateway_kind: String,
}

impl PropsDraft {
    fn from_snapshot(snapshot: &Value) -> Self {
        let values = &snapshot["values"];
        let text = |key: &str| values[key].as_str().unwrap_or("").to_string();
        Self {
            task_kind: text("taskKind"),
            loop_kind: text("loop"),
            sub_process_kind: text("subProcessKind"),
            event_position: text("eventPosition"),
            event_sign: text("eventSign"),
            interrupting: values["interrupting"].as_bool().unwrap_or(true),
            timer_kind: text("timerKind"),
            timer: text("timer"),
            condition: text("condition"),
            reference: text("reference"),
            call_target: text("callTarget"),
            default_flow: text("defaultFlow"),
            default: values["default"].as_bool().unwrap_or(false),
            gateway_kind: text("gatewayKind"),
        }
    }
}

#[derive(Default)]
pub(crate) struct BpmnPropsWindow {
    pub open: bool,
    page: Option<usize>,
    revision: Option<String>,
    shape: Option<String>,
    snapshot: Option<Value>,
    failure: Option<String>,
    status: String,
    pub(crate) draft: Option<PropsDraft>,
}

pub(crate) struct Outcome {
    pub changed: bool,
    pub select: Option<String>,
}

impl BpmnPropsWindow {
    fn load(&mut self, engine: &Engine, page: usize, selected: Option<&str>) {
        self.page = Some(page);
        self.shape = selected.map(str::to_string);
        self.revision = engine.revision();
        self.snapshot = None;
        self.draft = None;
        self.failure = None;
        let Some(shape) = selected else { return };
        match engine.get_bpmn_properties(page, shape) {
            Ok(snapshot) if snapshot["bpmn"].as_bool() == Some(true) => {
                self.draft = Some(PropsDraft::from_snapshot(&snapshot));
                self.snapshot = Some(snapshot);
            }
            Ok(_) => self.failure = Some(i18n::tr("bpmnprops.not_bpmn")),
            Err(error) => self.failure = Some(i18n::engine(&error)),
        }
    }
}

fn task_options() -> Vec<(String, String)> {
    ["task", "userTask", "serviceTask", "sendTask", "receiveTask", "manualTask", "scriptTask", "businessRuleTask"]
        .into_iter()
        .map(|value| (value.to_string(), i18n::tr(&format!("bpmnprops.task.{value}"))))
        .collect()
}

fn loop_options() -> Vec<(String, String)> {
    ["none", "standard", "parallel", "sequential", "compensation"]
        .into_iter()
        .map(|value| (value.to_string(), i18n::tr(&format!("bpmnprops.loop.{value}"))))
        .collect()
}

fn sub_process_options() -> Vec<(String, String)> {
    ["embedded", "event", "transaction", "adHoc"]
        .into_iter()
        .map(|value| (value.to_string(), i18n::tr(&format!("bpmnprops.subprocess.{value}"))))
        .collect()
}

fn position_options() -> Vec<(String, String)> {
    ["start", "intermediateCatch", "intermediateThrow", "end", "boundary"]
        .into_iter()
        .map(|value| (value.to_string(), i18n::tr(&format!("bpmnprops.position.{value}"))))
        .collect()
}

fn sign_options(snapshot: &Value, position: &str, interrupting: bool) -> Vec<(String, String)> {
    let signs: Vec<String> = snapshot["options"]["eventSigns"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["position"].as_str() == Some(position) && entry["interrupting"].as_bool() == Some(interrupting))
        .and_then(|entry| entry["signs"].as_array())
        .map(|signs| signs.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    signs.into_iter().map(|sign| {
        let label = i18n::tr(&format!("bpmnprops.sign.{sign}"));
        (sign, label)
    }).collect()
}

fn gateway_options() -> Vec<(String, String)> {
    ["exclusive", "inclusive", "parallel", "eventBased", "complex"]
        .into_iter()
        .map(|value| (value.to_string(), i18n::tr(&format!("bpmnprops.gateway.{value}"))))
        .collect()
}

fn timer_options() -> Vec<(String, String)> {
    [("", "bpmnprops.none"), ("timeDate", "bpmnprops.timer.timeDate"), ("timeCycle", "bpmnprops.timer.timeCycle"), ("timeDuration", "bpmnprops.timer.timeDuration")]
        .into_iter()
        .map(|(value, key)| (value.to_string(), i18n::tr(key)))
        .collect()
}

fn reference_kind(sign: &str) -> Option<&'static str> {
    match sign {
        "message" => Some("message"),
        "error" => Some("error"),
        "escalation" => Some("escalation"),
        "signal" => Some("signal"),
        _ => None,
    }
}

fn gateway_allows_default(kind: &str) -> bool {
    matches!(kind, "exclusive" | "inclusive" | "complex")
}

fn combo(ui: &mut egui::Ui, id: &str, current: &mut String, options: &[(String, String)]) -> bool {
    let mut changed = false;
    let selected = options.iter().find(|(value, _)| value == current).map(|(_, label)| label.clone()).unwrap_or_else(|| current.clone());
    egui::ComboBox::from_id_salt(id).selected_text(selected).show_ui(ui, |ui| {
        for (value, label) in options {
            if ui.selectable_value(current, value.clone(), label).changed() {
                changed = true;
            }
        }
    });
    changed
}

fn reference_options(snapshot: &Value, kind: &str, current: &str) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), i18n::tr("bpmnprops.none"))];
    for entry in snapshot["references"][kind].as_array().into_iter().flatten() {
        let id = entry["id"].as_str().unwrap_or("").to_string();
        let name = entry["name"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let label = if name.is_empty() || name == id { id.clone() } else { format!("{name} ({id})") };
        options.push((id, label));
    }
    if !current.is_empty() && !options.iter().any(|(value, _)| value == current) {
        options.push((current.to_string(), current.to_string()));
    }
    options
}

fn target_options(snapshot: &Value, current: &str) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), i18n::tr("bpmnprops.none"))];
    for entry in snapshot["callTargets"].as_array().into_iter().flatten() {
        let id = entry["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let name = entry["name"].as_str().unwrap_or("").to_string();
        let kind = entry["kind"].as_str().unwrap_or("");
        let label = if name.is_empty() || name == id {
            if kind.is_empty() { id.clone() } else { format!("{id} ({kind})") }
        } else if kind.is_empty() {
            format!("{name} ({id})")
        } else {
            format!("{name} ({id}, {kind})")
        };
        options.push((id, label));
    }
    if !current.is_empty() && !options.iter().any(|(value, _)| value == current) {
        options.push((current.to_string(), current.to_string()));
    }
    options
}

fn outgoing_options(snapshot: &Value, current: &str) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), i18n::tr("bpmnprops.none"))];
    for entry in snapshot["outgoing"].as_array().into_iter().flatten() {
        let id = entry["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let name = entry["name"].as_str().unwrap_or("").trim();
        let label = if name.is_empty() { id.clone() } else { format!("{name} ({id})") };
        options.push((id, label));
    }
    if !current.is_empty() && !options.iter().any(|(value, _)| value == current) {
        options.push((current.to_string(), current.to_string()));
    }
    options
}

fn add_change(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.insert(key.to_string(), value);
}

fn diff_changes(snapshot: &Value, draft: &PropsDraft) -> Value {
    let old = &snapshot["values"];
    let category = snapshot["category"].as_str().unwrap_or("");
    let mut map = Map::new();
    let text = |key: &str| old[key].as_str().unwrap_or("");
    match category {
        "task" => {
            if draft.task_kind != text("taskKind") {
                add_change(&mut map, "taskKind", json!(draft.task_kind));
            }
            if draft.loop_kind != text("loop") {
                add_change(&mut map, "loop", json!(draft.loop_kind));
            }
            if draft.default_flow != text("defaultFlow") {
                add_change(&mut map, "defaultFlow", json!(draft.default_flow));
            }
        }
        "callActivity" => {
            if draft.call_target != text("callTarget") {
                add_change(&mut map, "callTarget", json!(draft.call_target));
            }
            if draft.loop_kind != text("loop") {
                add_change(&mut map, "loop", json!(draft.loop_kind));
            }
            if draft.default_flow != text("defaultFlow") {
                add_change(&mut map, "defaultFlow", json!(draft.default_flow));
            }
        }
        "subProcess" => {
            if draft.sub_process_kind != text("subProcessKind") {
                add_change(&mut map, "subProcessKind", json!(draft.sub_process_kind));
            }
            if !text("loop").is_empty() && draft.loop_kind != text("loop") {
                add_change(&mut map, "loop", json!(draft.loop_kind));
            }
            if draft.default_flow != text("defaultFlow") {
                add_change(&mut map, "defaultFlow", json!(draft.default_flow));
            }
        }
        "event" => {
            if draft.event_position != text("eventPosition") {
                add_change(&mut map, "eventPosition", json!(draft.event_position));
            }
            if draft.event_sign != text("eventSign") {
                add_change(&mut map, "eventSign", json!(draft.event_sign));
            }
            if matches!(draft.event_position.as_str(), "start" | "boundary") && draft.interrupting != old["interrupting"].as_bool().unwrap_or(true) {
                add_change(&mut map, "eventInterrupting", json!(if draft.interrupting { "true" } else { "false" }));
            }
            match draft.event_sign.as_str() {
                "timer" => {
                    if draft.timer_kind != text("timerKind") {
                        add_change(&mut map, "timerKind", json!(draft.timer_kind));
                    }
                    if draft.timer != text("timer") {
                        add_change(&mut map, "timer", json!(draft.timer));
                    }
                }
                "conditional" => {
                    if draft.condition != text("condition") {
                        add_change(&mut map, "condition", json!(draft.condition));
                    }
                }
                sign if reference_kind(sign).is_some() => {
                    if draft.reference != text("reference") {
                        add_change(&mut map, "reference", json!(draft.reference));
                    }
                }
                _ => {}
            }
        }
        "gateway" => {
            if draft.gateway_kind != text("gatewayKind") {
                add_change(&mut map, "gatewayKind", json!(draft.gateway_kind));
            }
            if draft.default_flow != text("defaultFlow") {
                add_change(&mut map, "defaultFlow", json!(draft.default_flow));
            }
        }
        "sequenceFlow" => {
            if draft.condition != text("condition") {
                add_change(&mut map, "condition", json!(draft.condition));
            }
            if draft.default != old["default"].as_bool().unwrap_or(false) {
                add_change(&mut map, "default", json!(draft.default));
            }
        }
        _ => {}
    }
    Value::Object(map)
}

/// Draws the Process > BPMN Properties window. Returns whether the drawing changed and the shape id it is now (a transform gives a
/// new stencil instance a new id; the caller selects it so the next action stays on the element).
pub(crate) fn show(ctx: &egui::Context, window: &mut BpmnPropsWindow, engine: &mut Engine, page: usize, selected: Option<&str>) -> Outcome {
    let mut outcome = Outcome { changed: false, select: None };
    if !window.open {
        return outcome;
    }
    let revision = engine.revision();
    if window.page != Some(page) || window.shape.as_deref() != selected || window.revision != revision {
        window.status.clear();
        window.load(engine, page, selected);
    }
    let mut open = true;
    let mut save = false;
    let mut transform: Option<&'static str> = None;
    egui::Window::new(i18n::tr("bpmnprops.title")).open(&mut open).collapsible(false).default_width(560.0).show(ctx, |ui| {
        let Some(snapshot) = window.snapshot.clone() else {
            match &window.failure {
                Some(failure) => {
                    ui.label(egui::RichText::new(failure).weak());
                }
                None => {
                    ui.label(i18n::tr("bpmnprops.select_element"));
                }
            }
            if !window.status.is_empty() {
                ui.separator();
                ui.label(window.status.as_str());
            }
            return;
        };
        let category = snapshot["category"].as_str().unwrap_or("");
        let master = snapshot["master"].as_str().unwrap_or("");
        ui.label(egui::RichText::new(i18n::trf("bpmnprops.heading", &[("name", snapshot["id"].as_str().unwrap_or("")), ("type", snapshot["type"].as_str().unwrap_or(""))])).strong());
        ui.separator();
        let Some(draft) = window.draft.as_mut() else { return };
        let mut position_changed = false;
        let mut interrupting_changed = false;
        match category {
            "task" => {
                egui::Grid::new("bpmnprops-task").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.task_type"));
                    combo(ui, "bpmnprops-task-kind", &mut draft.task_kind, &task_options());
                    ui.end_row();
                    ui.label(i18n::tr("bpmnprops.loop"));
                    combo(ui, "bpmnprops-task-loop", &mut draft.loop_kind, &loop_options());
                    ui.end_row();
                    if !snapshot["outgoing"].as_array().is_none_or(|list| list.is_empty()) {
                        ui.label(i18n::tr("bpmnprops.default_flow"));
                        let options = outgoing_options(&snapshot, &draft.default_flow);
                    combo(ui, "bpmnprops-task-default", &mut draft.default_flow, &options);
                        ui.end_row();
                    }
                });
            }
            "callActivity" => {
                egui::Grid::new("bpmnprops-call").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.call_target"));
                    let options = target_options(&snapshot, &draft.call_target);
                    combo(ui, "bpmnprops-call-target", &mut draft.call_target, &options);
                    ui.end_row();
                    ui.label("");
                    ui.add(egui::TextEdit::singleline(&mut draft.call_target).desired_width(280.0).hint_text(i18n::tr("bpmnprops.new_target")));
                    ui.end_row();
                    ui.label(i18n::tr("bpmnprops.loop"));
                    combo(ui, "bpmnprops-call-loop", &mut draft.loop_kind, &loop_options());
                    ui.end_row();
                    if !snapshot["outgoing"].as_array().is_none_or(|list| list.is_empty()) {
                        ui.label(i18n::tr("bpmnprops.default_flow"));
                        let options = outgoing_options(&snapshot, &draft.default_flow);
                        combo(ui, "bpmnprops-call-default", &mut draft.default_flow, &options);
                        ui.end_row();
                    }
                });
            }
            "subProcess" => {
                egui::Grid::new("bpmnprops-sub").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.sub_process_type"));
                    combo(ui, "bpmnprops-sub-kind", &mut draft.sub_process_kind, &sub_process_options());
                    ui.end_row();
                    if !snapshot["values"]["loop"].as_str().unwrap_or("").is_empty() {
                        ui.label(i18n::tr("bpmnprops.loop"));
                        combo(ui, "bpmnprops-sub-loop", &mut draft.loop_kind, &loop_options());
                        ui.end_row();
                    }
                    if !snapshot["outgoing"].as_array().is_none_or(|list| list.is_empty()) {
                        ui.label(i18n::tr("bpmnprops.default_flow"));
                        let options = outgoing_options(&snapshot, &draft.default_flow);
                        combo(ui, "bpmnprops-sub-default", &mut draft.default_flow, &options);
                        ui.end_row();
                    }
                });
            }
            "event" => {
                egui::Grid::new("bpmnprops-event").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.event_position"));
                    position_changed = combo(ui, "bpmnprops-event-position", &mut draft.event_position, &position_options());
                    ui.end_row();
                    if matches!(draft.event_position.as_str(), "start" | "boundary") {
                        ui.label(i18n::tr("bpmnprops.interrupting"));
                        interrupting_changed = ui.checkbox(&mut draft.interrupting, i18n::tr("bpmnprops.interrupting")).changed();
                        ui.end_row();
                    }
                    ui.label(i18n::tr("bpmnprops.event_trigger"));
                    combo(ui, "bpmnprops-event-sign", &mut draft.event_sign, &sign_options(&snapshot, &draft.event_position, draft.interrupting));
                    ui.end_row();
                    match draft.event_sign.as_str() {
                        "timer" => {
                            ui.label(i18n::tr("bpmnprops.timer_kind"));
                            combo(ui, "bpmnprops-timer-kind", &mut draft.timer_kind, &timer_options());
                            ui.end_row();
                            ui.label(i18n::tr("bpmnprops.timer_value"));
                            ui.add(egui::TextEdit::singleline(&mut draft.timer).desired_width(280.0).hint_text(i18n::tr("bpmnprops.timer_hint")));
                            ui.end_row();
                        }
                        "conditional" => {
                            ui.label(i18n::tr("bpmnprops.condition"));
                            ui.add(egui::TextEdit::singleline(&mut draft.condition).desired_width(280.0));
                            ui.end_row();
                        }
                        sign if reference_kind(sign).is_some() => {
                            let kind = reference_kind(sign).unwrap_or("message");
                            ui.label(i18n::tr("bpmnprops.reference"));
                            let options = reference_options(&snapshot, kind, &draft.reference);
                            combo(ui, "bpmnprops-reference", &mut draft.reference, &options);
                            ui.end_row();
                            ui.label("");
                            ui.add(egui::TextEdit::singleline(&mut draft.reference).desired_width(280.0).hint_text(i18n::tr("bpmnprops.new_reference")));
                            ui.end_row();
                        }
                        _ => {}
                    }
                });
                if position_changed || interrupting_changed {
                    if !matches!(draft.event_position.as_str(), "start" | "boundary") {
                        draft.interrupting = true;
                    }
                    let available = sign_options(&snapshot, &draft.event_position, draft.interrupting);
                    if !available.iter().any(|(value, _)| *value == draft.event_sign) {
                        draft.event_sign = available.first().map(|(value, _)| value.clone()).unwrap_or_default();
                    }
                }
            }
            "gateway" => {
                egui::Grid::new("bpmnprops-gateway").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.gateway_type"));
                    combo(ui, "bpmnprops-gateway-kind", &mut draft.gateway_kind, &gateway_options());
                    ui.end_row();
                    if gateway_allows_default(&draft.gateway_kind) && !snapshot["outgoing"].as_array().is_none_or(|list| list.is_empty()) {
                        ui.label(i18n::tr("bpmnprops.default_flow"));
                        let options = outgoing_options(&snapshot, &draft.default_flow);
                        combo(ui, "bpmnprops-gateway-default", &mut draft.default_flow, &options);
                        ui.end_row();
                    }
                });
            }
            "sequenceFlow" => {
                egui::Grid::new("bpmnprops-flow").num_columns(2).show(ui, |ui| {
                    ui.label(i18n::tr("bpmnprops.condition"));
                    ui.add(egui::TextEdit::singleline(&mut draft.condition).desired_width(320.0));
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut draft.default, i18n::tr("bpmnprops.is_default"));
                    ui.end_row();
                });
            }
            _ => {
                ui.label(i18n::tr("bpmnprops.no_properties"));
            }
        }
        ui.separator();
        let is_expanded = master.starts_with("Expanded ");
        ui.horizontal(|ui| {
            if category == "task" {
                if ui.button(i18n::tr("bpmnprops.to_sub_process")).clicked() {
                    transform = Some("toSubProcess");
                }
                if ui.button(i18n::tr("bpmnprops.to_call_activity")).clicked() {
                    transform = Some("toCallActivity");
                }
            } else if category == "callActivity" {
                if ui.button(i18n::tr("bpmnprops.to_task")).clicked() {
                    transform = Some("toTask");
                }
                if ui.button(i18n::tr("bpmnprops.to_sub_process")).clicked() {
                    transform = Some("toSubProcess");
                }
            } else if category == "subProcess" && !is_expanded {
                if ui.button(i18n::tr("bpmnprops.to_task")).clicked() {
                    transform = Some("toTask");
                }
                if ui.button(i18n::tr("bpmnprops.to_call_activity")).clicked() {
                    transform = Some("toCallActivity");
                }
            }
            if matches!(category, "task" | "callActivity" | "subProcess" | "event" | "gateway" | "sequenceFlow") {
                if ui.button(i18n::tr("bpmnprops.save")).clicked() {
                    save = true;
                }
            }
        });
        if !window.status.is_empty() {
            ui.label(window.status.as_str());
        }
    });
    window.open = open;
    let Some(shape) = window.shape.clone() else { return outcome };
    if let Some(action) = transform {
        match engine.transform_bpmn_element(page, &shape, action, "") {
            Ok(snapshot) => {
                let changed = snapshot["changed"].as_bool().unwrap_or(false);
                let target = snapshot["shape"].as_str().unwrap_or(&shape).to_string();
                outcome.changed |= changed;
                outcome.select = Some(target.clone());
                window.load(engine, page, Some(&target));
                window.status = i18n::tr(if changed { "bpmnprops.saved" } else { "bpmnprops.no_changes" });
            }
            Err(error) => window.status = i18n::engine(&error),
        }
        return outcome;
    }
    if save {
        let Some(snapshot) = window.snapshot.clone() else { return outcome };
        let Some(draft) = window.draft.clone() else { return outcome };
        let changes = diff_changes(&snapshot, &draft);
        if changes.as_object().is_none_or(|map| map.is_empty()) {
            window.status = i18n::tr("bpmnprops.no_changes");
            return outcome;
        }
        match engine.set_bpmn_properties(page, &shape, &changes) {
            Ok(result) => {
                let changed = result["changed"].as_bool().unwrap_or(false);
                let target = result["shape"].as_str().unwrap_or(&shape).to_string();
                outcome.changed |= changed;
                outcome.select = Some(target.clone());
                window.load(engine, page, Some(&target));
                window.status = i18n::tr(if changed { "bpmnprops.saved" } else { "bpmnprops.no_changes" });
            }
            Err(error) => window.status = i18n::engine(&error),
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_draft_diffs_only_what_changed_for_the_element_kind() {
        let snapshot = json!({
            "category": "task",
            "values": {"taskKind": "userTask", "loop": "none", "defaultFlow": "Flow_1", "eventPosition": "", "eventSign": "", "interrupting": true, "timerKind": "", "timer": "", "condition": "", "reference": "", "callTarget": "", "default": false, "gatewayKind": "", "subProcessKind": ""},
            "outgoing": [{"id": "Flow_1", "shape": "5"}],
        });
        let mut draft = PropsDraft::from_snapshot(&snapshot);
        assert_eq!(diff_changes(&snapshot, &draft), json!({}));
        draft.task_kind = "serviceTask".to_string();
        draft.loop_kind = "standard".to_string();
        let changes = diff_changes(&snapshot, &draft);
        assert_eq!(changes, json!({"taskKind": "serviceTask", "loop": "standard"}));
    }
}
