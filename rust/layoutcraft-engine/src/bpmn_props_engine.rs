//! Engine glue for BPMN element properties and transform commands (`docs/82-bpmn-properties.md`, BP-77).
//!
//! The Shape Data rows named in `docs/72-bpmn.md` stay the storage: conditions, default flows, timer values, references and call targets
//! are read and written by their row names, never hand-typed. What an element *is* (task kind, event position and trigger, sub-process
//! type, loop marker, call activity) is changed by replacing its stencil master with the matching one, keeping its Shape Data,
//! documentation, style, text and connectors. A sequence flow that is the default of its source gets the slash marker at its start and
//! one with a condition the hollow diamond; both are the stencil's own line ends, so they are drawn by every exporter and survive the
//! file. Every refused call changes nothing; every accepted call is one undo step.

use std::collections::{BTreeSet, HashMap};

use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::notation::{self, FlowMarker, Sign, Spec};
use serde_json::{json, Map, Value};

use crate::Engine;

const DETAIL_ROWS: [&str; 5] = ["BPMN_Condition", "BPMN_Timer", "BPMN_TimerKind", "BPMN_Ref", "BPMN_Calls"];
const TRANSFORM_KEYS: [&str; 10] = ["toTask", "toSubProcess", "toCallActivity", "taskKind", "subProcessKind", "loop", "eventPosition", "eventSign", "eventInterrupting", "gatewayKind"];
const VALUE_KEYS: [&str; 7] = ["condition", "default", "defaultFlow", "timer", "timerKind", "reference", "callTarget"];

#[derive(Clone)]
struct FlowConn {
    visio: String,
    id: String,
    kind: String,
    source: Option<String>,
    rows: HashMap<String, String>,
    label: String,
}

fn category_of_spec(spec: Spec) -> &'static str {
    match spec {
        Spec::Task { .. } => "task",
        Spec::CallActivity { .. } | Spec::Collapsed { kind: notation::SubKind::CallActivity, .. } => "callActivity",
        Spec::Collapsed { .. } | Spec::Expanded { .. } => "subProcess",
        Spec::Event { .. } => "event",
        Spec::Gateway { .. } => "gateway",
        Spec::Pool { .. } => "pool",
        Spec::Lane { .. } => "lane",
        Spec::Data { .. } | Spec::DataStore => "data",
        Spec::TextAnnotation | Spec::Group => "artifact",
        Spec::Message => "message",
    }
}

pub(crate) fn type_name_of_spec(spec: Spec) -> String {
    match spec {
        Spec::Event { position, .. } => position.xml_name().to_string(),
        Spec::Gateway { kind, .. } => kind.xml_name().to_string(),
        Spec::Task { kind, .. } => kind.xml_name().to_string(),
        Spec::CallActivity { .. } => "callActivity".to_string(),
        Spec::Collapsed { kind, .. } | Spec::Expanded { kind } => match kind {
            notation::SubKind::Plain | notation::SubKind::Event => "subProcess",
            notation::SubKind::Transaction => "transaction",
            notation::SubKind::AdHoc => "adHocSubProcess",
            notation::SubKind::CallActivity => "callActivity",
        }
        .to_string(),
        Spec::Data { .. } => "dataObject".to_string(),
        Spec::DataStore => "dataStoreReference".to_string(),
        Spec::TextAnnotation => "textAnnotation".to_string(),
        Spec::Group => "group".to_string(),
        Spec::Message => "message".to_string(),
        Spec::Pool { .. } => "participant".to_string(),
        Spec::Lane { .. } => "lane".to_string(),
    }
}

fn is_activity_category(category: &str) -> bool {
    matches!(category, "task" | "callActivity" | "subProcess")
}

fn gateway_has_default(kind: GatewayKind) -> bool {
    matches!(kind, GatewayKind::Exclusive | GatewayKind::Inclusive | GatewayKind::Complex)
}

fn reference_kind(sign: Sign) -> Option<&'static str> {
    match sign {
        Sign::Message => Some("message"),
        Sign::Error => Some("error"),
        Sign::Escalation => Some("escalation"),
        Sign::Signal => Some("signal"),
        _ => None,
    }
}

fn allowed_detail_rows(spec: Spec) -> &'static [&'static str] {
    match spec {
        Spec::Event { sign, .. } => {
            if reference_kind(sign).is_some() {
                &["BPMN_Ref"]
            } else if sign == Sign::Timer {
                &["BPMN_Timer", "BPMN_TimerKind"]
            } else if sign == Sign::Conditional {
                &["BPMN_Condition"]
            } else {
                &[]
            }
        }
        Spec::CallActivity { .. } | Spec::Collapsed { kind: notation::SubKind::CallActivity, .. } => &["BPMN_Calls"],
        _ => &[],
    }
}

fn row_plain(rows: &HashMap<String, String>, name: &str) -> String {
    rows.get(name).map(|value| value.trim().to_string()).unwrap_or_default()
}

fn row_flag(rows: &HashMap<String, String>, name: &str) -> bool {
    rows.get(name).is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
}

fn as_text<'a>(changes: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match changes.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err(format!("The BPMN property \"{key}\" takes text.")),
    }
}

fn as_bool(changes: &Value, key: &str) -> Result<Option<bool>, String> {
    match changes.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(format!("The BPMN property \"{key}\" takes true or false.")),
    }
}

impl Engine {
    pub(crate) fn bpmn_shape_specs(&self, page: usize) -> Result<HashMap<String, (Spec, String)>, String> {
        let masters: Vec<Value> = serde_json::from_str(&self.page_masters_json(page)?).map_err(|e| e.to_string())?;
        let mut out = HashMap::new();
        for master in &masters {
            let (Some(id), Some(name)) = (master["id"].as_str(), master["name"].as_str()) else { continue };
            let Some(spec) = notation::spec_of_name(name) else { continue };
            for shape in self.shapes_by(page, Some(id), None)? {
                out.insert(shape, (spec, name.to_string()));
            }
        }
        Ok(out)
    }

    fn bpmn_flow_connectors(&self, page: usize, specs: &HashMap<String, (Spec, String)>) -> Result<Vec<FlowConn>, String> {
        let connectors: Vec<Value> = serde_json::from_str(&self.connectors_json(page)?).map_err(|e| e.to_string())?;
        let page_data = self.document().and_then(|document| document.pages.get(page));
        let labels: HashMap<String, String> = page_data
            .map(|page| page.connectors.iter().filter_map(|connector| Some((connector.visio_id.clone()?, connector.label.trim().to_string()))).collect())
            .unwrap_or_default();
        let mut out = Vec::new();
        for connector in &connectors {
            let Some(visio) = connector["id"].as_str() else { continue };
            let source = connector["begin"]["glue"]["sheet"].as_str().map(str::to_string);
            let target = connector["end"]["glue"]["sheet"].as_str().map(str::to_string);
            let rows = self.shape_data(page, visio);
            let declared = rows.get("BPMN_Type").map(String::as_str).unwrap_or("");
            let kind = if matches!(declared, "sequenceFlow" | "messageFlow" | "association" | "dataAssociation") {
                declared.to_string()
            } else {
                let (Some(source), Some(target)) = (source.as_deref(), target.as_deref()) else { continue };
                let (Some((from, _)), Some((to, _))) = (specs.get(source), specs.get(target)) else { continue };
                let is_artifact = |spec: Spec| matches!(spec, Spec::TextAnnotation | Spec::Group);
                let is_data = |spec: Spec| matches!(spec, Spec::Data { .. } | Spec::DataStore);
                if is_artifact(*from) || is_artifact(*to) {
                    "association".to_string()
                } else if is_data(*from) || is_data(*to) {
                    "dataAssociation".to_string()
                } else if matches!(from, Spec::Pool { .. }) && matches!(to, Spec::Pool { .. }) && source != target {
                    "messageFlow".to_string()
                } else {
                    "sequenceFlow".to_string()
                }
            };
            let id = rows.get("BPMN_Id").cloned().filter(|id| !id.is_empty()).unwrap_or_else(|| format!("Flow_{visio}"));
            out.push(FlowConn {
                visio: visio.to_string(),
                id,
                kind,
                source,
                label: labels.get(visio).cloned().unwrap_or_default(),
                rows,
            });
        }
        Ok(out)
    }

    /// Write a BPMN Shape Data row. An empty value is written as an empty own row instead of removing the row: an imported
    /// drawing keeps what its file said for rows the page does not mention, so a cleared condition, default, timer, reference
    /// or call target has to say "empty" on the page to override the file.
    pub(crate) fn bpmn_set_row(&mut self, page: usize, shape: &str, name: &str, value: Option<&str>) -> Result<bool, String> {
        let desired = value.map(str::trim).unwrap_or("").to_string();
        let current = self.shape_data(page, shape).get(name).cloned();
        if current.as_deref() == Some(desired.as_str()) {
            return Ok(false);
        }
        let row = json!({"name": name, "label": name, "value": desired, "type": 0, "invisible": true});
        self.edit(page, 17, &format!("{shape}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        Ok(true)
    }

    fn bpmn_begin_arrow(&self, page: usize, shape: &str) -> Option<u32> {
        let sheet = self.shape_sheet_json(page, shape).ok()?;
        let sheet: Value = serde_json::from_str(&sheet).ok()?;
        let value = sheet["cells"].as_array()?.iter().find(|cell| cell["name"] == "BeginArrow")?["value"].as_str()?;
        value.trim().parse::<f64>().ok().filter(|number| number.is_finite()).map(|number| number.round() as u32)
    }

    pub(crate) fn bpmn_refresh_markers(&mut self, page: usize, connectors: &BTreeSet<String>) -> Result<bool, String> {
        let mut changed = false;
        for visio in connectors {
            let rows = self.shape_data(page, visio);
            if rows.get("BPMN_Type").map(String::as_str) != Some("sequenceFlow") {
                continue;
            }
            let marker = notation::flow_marker(row_flag(&rows, "BPMN_Default"), !row_plain(&rows, "BPMN_Condition").is_empty());
            let arrow = match marker {
                FlowMarker::None => 0,
                FlowMarker::DefaultSlash => 9,
                FlowMarker::ConditionalDiamond => 22,
            };
            if self.bpmn_begin_arrow(page, visio) != Some(arrow) {
                self.edit(page, 10, &format!("{visio}\n{}", json!({"beginArrow": arrow})), 0.0, 0.0, 0.0, 0.0, 0)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    pub(crate) fn bpmn_master_for(&mut self, spec: Spec) -> Result<(i32, String), String> {
        let bundle: Value = serde_json::from_str(&self.stencil_bundled("BPMN")?).map_err(|e| e.to_string())?;
        let index = bundle["index"].as_u64().ok_or("no stencil index")? as i32;
        let name = notation::master_name(&spec);
        let id = bundle["masters"]
            .as_array()
            .and_then(|list| list.iter().find(|master| master["name"].as_str() == Some(name.as_str())))
            .and_then(|master| master["id"].as_str())
            .ok_or_else(|| format!("The master \"{name}\" is not in the BPMN stencil."))?;
        Ok((index, id.to_string()))
    }

    /// The BPMN properties of a selected shape or connection as JSON: what element it is, its current Shape Data values, the
    /// references and call targets found in the page's model and the outgoing sequence flows. A non-BPMN shape returns `bpmn: false`.
    pub fn get_bpmn_properties(&self, page: usize, shape: &str) -> Result<Value, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let exists = page_data.shapes.iter().any(|item| item.visio_id.as_deref() == Some(shape)) || page_data.connectors.iter().any(|item| item.visio_id.as_deref() == Some(shape));
        if !exists {
            return Err(format!("shape {shape} not found"));
        }
        let specs = self.bpmn_shape_specs(page)?;
        let flows = self.bpmn_flow_connectors(page, &specs)?;
        let (spec, master, rows, category): (Option<Spec>, Option<String>, HashMap<String, String>, String) = if let Some((spec, master)) = specs.get(shape) {
            (Some(*spec), Some(master.clone()), self.shape_data(page, shape), category_of_spec(*spec).to_string())
        } else if let Some(flow) = flows.iter().find(|flow| flow.visio == shape) {
            (None, None, flow.rows.clone(), flow.kind.clone())
        } else {
            return Ok(json!({"bpmn": false, "shape": shape}));
        };
        let is_shape = spec.is_some();
        let shape_flows: Vec<&FlowConn> = if is_shape {
            flows.iter().filter(|flow| flow.kind == "sequenceFlow" && flow.source.as_deref() == Some(shape)).collect()
        } else {
            Vec::new()
        };
        let id = rows.get("BPMN_Id").cloned().filter(|id| !id.is_empty()).unwrap_or_else(|| if is_shape { format!("Shape_{shape}") } else { format!("Flow_{shape}") });
        let element_type = rows.get("BPMN_Type").cloned().filter(|text| !text.is_empty()).unwrap_or_else(|| spec.map(type_name_of_spec).unwrap_or_else(|| category.to_string()));
        let event = match spec {
            Some(Spec::Event { position, interrupting, sign }) => Some((position, interrupting, sign)),
            _ => None,
        };
        let default_flow = if is_activity_category(&category) || category == "gateway" {
            shape_flows.iter().find(|flow| row_flag(&flow.rows, "BPMN_Default")).map(|flow| flow.id.clone()).unwrap_or_default()
        } else {
            String::new()
        };
        let default_on_flow = if category == "sequenceFlow" { row_flag(&rows, "BPMN_Default") } else { false };
        let condition = if category == "sequenceFlow" || event.is_some_and(|(_, _, sign)| sign == Sign::Conditional) { row_plain(&rows, "BPMN_Condition") } else { String::new() };
        let timer = if event.is_some_and(|(_, _, sign)| sign == Sign::Timer) { row_plain(&rows, "BPMN_Timer") } else { String::new() };
        let timer_kind = if event.is_some_and(|(_, _, sign)| sign == Sign::Timer) { row_plain(&rows, "BPMN_TimerKind") } else { String::new() };
        let reference = if event.is_some_and(|(_, _, sign)| reference_kind(sign).is_some()) { row_plain(&rows, "BPMN_Ref") } else { String::new() };
        let call_target = if category == "callActivity" { row_plain(&rows, "BPMN_Calls") } else { String::new() };
        let values = json!({
            "taskKind": match spec { Some(Spec::Task { kind, .. }) => notation::task_kind_name(kind), _ => "" },
            "loop": match spec {
                Some(Spec::Task { repeat, .. }) | Some(Spec::Collapsed { repeat, .. }) | Some(Spec::CallActivity { repeat }) => notation::repeat_name(repeat),
                _ => "",
            },
            "subProcessKind": if category == "subProcess" {
                match spec {
                    Some(Spec::Collapsed { kind, .. }) | Some(Spec::Expanded { kind }) => notation::sub_kind_name(kind),
                    _ => "",
                }
            } else {
                ""
            },
            "eventPosition": event.map(|(position, _, _)| notation::position_name(position)).unwrap_or(""),
            "eventSign": event.map(|(_, _, sign)| notation::sign_name(sign)).unwrap_or(""),
            "interrupting": event.map(|(_, interrupting, _)| interrupting).unwrap_or(true),
            "gatewayKind": match spec { Some(Spec::Gateway { kind, .. }) => notation::gateway_kind_name(kind), _ => "" },
            "timerKind": timer_kind,
            "timer": timer,
            "condition": condition,
            "reference": reference,
            "callTarget": call_target,
            "defaultFlow": default_flow,
            "default": default_on_flow,
        });
        let outgoing: Vec<Value> = shape_flows
            .iter()
            .map(|flow| json!({"id": flow.id, "shape": flow.visio, "name": flow.label, "default": row_flag(&flow.rows, "BPMN_Default"), "condition": row_plain(&flow.rows, "BPMN_Condition")}))
            .collect();
        let task_kinds: Vec<&str> = [TaskKind::None, TaskKind::User, TaskKind::Service, TaskKind::Send, TaskKind::Receive, TaskKind::Manual, TaskKind::Script, TaskKind::BusinessRule].into_iter().map(notation::task_kind_name).collect();
        let mut event_signs = Vec::new();
        for position in [EventPosition::Start, EventPosition::IntermediateCatch, EventPosition::IntermediateThrow, EventPosition::End, EventPosition::Boundary] {
            for interrupting in [true, false] {
                if !matches!(position, EventPosition::Start | EventPosition::Boundary) && !interrupting {
                    continue;
                }
                let signs: Vec<&str> = notation::available_signs(position, interrupting).into_iter().map(notation::sign_name).collect();
                if signs.is_empty() {
                    continue;
                }
                event_signs.push(json!({"position": notation::position_name(position), "interrupting": interrupting, "signs": signs}));
            }
        }
        let mut refs: Map<String, Value> = Map::new();
        for key in ["message", "signal", "error", "escalation"] {
            refs.insert(key.to_string(), json!([]));
        }
        let mut targets: Vec<Value> = Vec::new();
        if let Ok(exported) = self.export_bpmn(page) {
            if let Ok((defs, _)) = layoutcraft_bpmn::read(exported.text.as_bytes()) {
                let mut seen_targets = BTreeSet::new();
                for root in &defs.roots {
                    match root {
                        Root::Simple(kind, simple) => {
                            let key = match kind {
                                SimpleKind::Message => Some("message"),
                                SimpleKind::Signal => Some("signal"),
                                SimpleKind::Error => Some("error"),
                                SimpleKind::Escalation => Some("escalation"),
                                SimpleKind::DataStore => None,
                            };
                            if let Some(key) = key {
                                let name = simple.name.clone().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| simple.id.clone());
                                if let Some(Value::Array(list)) = refs.get_mut(key) {
                                    list.push(json!({"id": simple.id, "name": name}));
                                }
                            }
                        }
                        Root::Process(process) => {
                            if seen_targets.insert(process.id.clone()) {
                                let name = process.name.clone().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| process.id.clone());
                                targets.push(json!({"id": process.id, "name": name, "kind": "process"}));
                            }
                        }
                        Root::Other(element) if element.name.local.starts_with("global") => {
                            if let Some(id) = element.attr("id") {
                                if seen_targets.insert(id.to_string()) {
                                    let name = element.attr("name").filter(|name| !name.trim().is_empty()).unwrap_or(id);
                                    targets.push(json!({"id": id, "name": name, "kind": element.name.local}));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(json!({
            "bpmn": true,
            "shape": shape,
            "id": id,
            "type": element_type,
            "master": master,
            "category": category,
            "values": values,
            "options": {
                "taskKinds": task_kinds,
                "loops": ["none", "standard", "parallel", "sequential", "compensation"],
                "subProcessKinds": ["embedded", "event", "transaction", "adHoc"],
                "eventPositions": ["start", "intermediateCatch", "intermediateThrow", "end", "boundary"],
                "eventSigns": event_signs,
                "gatewayKinds": ["exclusive", "inclusive", "parallel", "eventBased", "complex"],
            },
            "references": Value::Object(refs),
            "callTargets": targets,
            "outgoing": outgoing,
        }))
    }

    /// Change one BPMN element or sequence flow in one undo step: transform it (task kind, event position/trigger, catch/throw,
    /// sub-process type, loop type, call activity) and/or set its Shape Data rows (condition, default, default flow, timer, reference,
    /// call target). Every change is validated against the final kind of the element before anything is written; a refused call
    /// changes nothing. Returns the element's properties after the change with `changed` telling whether anything was written.
    pub fn set_bpmn_properties(&mut self, page: usize, shape: &str, changes: &Value) -> Result<Value, String> {
        let changes = changes.as_object().ok_or("The BPMN properties must be a JSON object.")?;
        for key in changes.keys() {
            if !TRANSFORM_KEYS.contains(&key.as_str()) && !VALUE_KEYS.contains(&key.as_str()) {
                return Err(format!("Unknown BPMN property \"{key}\"."));
            }
        }
        if self.document().and_then(|document| document.pages.get(page)).is_none() {
            return Err("no such page".to_string());
        }
        let specs = self.bpmn_shape_specs(page)?;
        let flows = self.bpmn_flow_connectors(page, &specs)?;
        let old_spec = specs.get(shape).map(|(spec, _)| *spec);
        let category = if let Some(spec) = old_spec {
            category_of_spec(spec)
        } else if let Some(flow) = flows.iter().find(|flow| flow.visio == shape) {
            flow.kind.as_str()
        } else {
            return Err("The selected shape is not a BPMN element.".to_string());
        };
        let value = Value::Object(changes.clone());
        // 1. the kind of element after all transforms of this call
        let mut final_spec = old_spec;
        if let Some(mut spec) = final_spec {
            for key in ["toTask", "toSubProcess", "toCallActivity"] {
                if let Some(flag) = as_bool(&value, key)? {
                    if flag {
                        spec = notation::transform_spec(spec, key, "")?;
                    }
                }
            }
            for key in ["taskKind", "subProcessKind", "loop", "eventPosition", "eventSign", "eventInterrupting", "gatewayKind"] {
                if let Some(text) = as_text(&value, key)? {
                    spec = notation::transform_spec(spec, key, text)?;
                }
            }
            final_spec = Some(spec);
        } else {
            for key in TRANSFORM_KEYS {
                if key.starts_with("to") {
                    if as_bool(&value, key)? == Some(true) {
                        return Err("A connection has no BPMN element type to transform.".to_string());
                    }
                } else if value.get(key).is_some_and(|item| !item.is_null()) {
                    return Err("A connection has no BPMN element type to transform.".to_string());
                }
            }
        }
        let final_category = final_spec.map(category_of_spec).unwrap_or(category);
        let final_event = match final_spec {
            Some(Spec::Event { position, interrupting, sign }) => Some((position, interrupting, sign)),
            _ => None,
        };
        let final_gateway = match final_spec {
            Some(Spec::Gateway { kind, .. }) => Some(kind),
            _ => None,
        };
        // 2. validate the values against the final kind
        let condition = as_text(&value, "condition")?;
        if condition.is_some() && !(final_category == "sequenceFlow" || final_event.is_some_and(|(_, _, sign)| sign == Sign::Conditional)) {
            return Err("A condition can be set on a sequence flow or a conditional event.".to_string());
        }
        let default = as_bool(&value, "default")?;
        if default.is_some() && final_category != "sequenceFlow" {
            return Err("Only a sequence flow can be the default flow of its source.".to_string());
        }
        let default_flow = as_text(&value, "defaultFlow")?;
        if default_flow.is_some() {
            let allowed = is_activity_category(final_category) || final_category == "gateway";
            if !allowed {
                return Err("Only an activity or a gateway has a default flow.".to_string());
            }
            if final_gateway.is_some_and(|kind| !gateway_has_default(kind)) {
                return Err("A parallel or event-based gateway has no default flow.".to_string());
            }
            let wanted = default_flow.unwrap_or("").trim();
            if !wanted.is_empty() {
                let found = flows.iter().any(|flow| flow.kind == "sequenceFlow" && flow.source.as_deref() == Some(shape) && flow.id == wanted);
                if !found {
                    return Err(format!("The flow \"{wanted}\" is not an outgoing sequence flow of this element."));
                }
            }
        }
        let timer = as_text(&value, "timer")?;
        let timer_kind = as_text(&value, "timerKind")?;
        if (timer.is_some() || timer_kind.is_some()) && !final_event.is_some_and(|(_, _, sign)| sign == Sign::Timer) {
            return Err("A timer value can be set only on an event whose trigger is the timer.".to_string());
        }
        if let Some(kind) = timer_kind {
            let trimmed = kind.trim();
            if !trimmed.is_empty() && !matches!(trimmed, "timeDate" | "timeCycle" | "timeDuration") {
                return Err(format!("\"{trimmed}\" is not a timer kind (timeDate, timeCycle or timeDuration)."));
            }
        }
        let reference = as_text(&value, "reference")?;
        if reference.is_some() && !final_event.is_some_and(|(_, _, sign)| reference_kind(sign).is_some()) {
            return Err("A reference can be set only on a message, signal, error or escalation event.".to_string());
        }
        let call_target = as_text(&value, "callTarget")?;
        if call_target.is_some() && final_category != "callActivity" {
            return Err("A call target can be set only on a call activity.".to_string());
        }
        // 3. write, rolling back everything if a later step is refused
        let implicit_id = self.shape_data(page, shape).get("BPMN_Id").is_none_or(|id| id.is_empty());
        let depth = self.undo_depth();
        let result: Result<(String, bool), String> = (|| {
            let mut target = shape.to_string();
            let mut changed = false;
            if let Some(spec) = final_spec.filter(|spec| Some(*spec) != old_spec) {
                let (stencil_index, master_id) = self.bpmn_master_for(spec)?;
                target = self.replace_shape(page, stencil_index, &format!("{target}|{master_id}"))?;
                changed = true;
                if implicit_id {
                    // a shape drawn by hand has no BPMN_Id row yet: keep the id its export had before the transform
                    changed |= self.bpmn_set_row(page, &target, "BPMN_Id", Some(&format!("Shape_{shape}")))?;
                }
                changed |= self.bpmn_set_row(page, &target, "BPMN_Type", Some(&type_name_of_spec(spec)))?;
                let allowed = allowed_detail_rows(spec);
                for row in DETAIL_ROWS {
                    if !allowed.contains(&row) && self.shape_data(page, &target).contains_key(row) {
                        changed |= self.bpmn_set_row(page, &target, row, None)?;
                    }
                }
            }
            let mut touched: BTreeSet<String> = BTreeSet::new();
            if let Some(condition) = condition {
                changed |= self.bpmn_set_row(page, &target, "BPMN_Condition", Some(condition))?;
                if final_category == "sequenceFlow" {
                    if !condition.trim().is_empty() && !self.shape_data(page, &target).contains_key("BPMN_Type") {
                        changed |= self.bpmn_set_row(page, &target, "BPMN_Type", Some("sequenceFlow"))?;
                    }
                    touched.insert(target.clone());
                }
            }
            if let Some(timer) = timer {
                changed |= self.bpmn_set_row(page, &target, "BPMN_Timer", Some(timer))?;
            }
            if let Some(kind) = timer_kind {
                changed |= self.bpmn_set_row(page, &target, "BPMN_TimerKind", Some(kind))?;
            }
            if let Some(reference) = reference {
                changed |= self.bpmn_set_row(page, &target, "BPMN_Ref", Some(reference))?;
            }
            if let Some(call_target) = call_target {
                changed |= self.bpmn_set_row(page, &target, "BPMN_Calls", Some(call_target))?;
            }
            if let Some(wanted) = default_flow {
                let wanted = wanted.trim().to_string();
                changed |= self.apply_default_flow(page, &target, &wanted, &mut touched)?;
            }
            if let Some(want) = default {
                let flow = flows
                    .iter()
                    .find(|flow| flow.visio == target)
                    .ok_or_else(|| "The selected connection is not a BPMN sequence flow.".to_string())?;
                if want {
                    let source = flow.source.clone().ok_or_else(|| "The sequence flow is not attached to a source element, so it cannot be the default flow.".to_string())?;
                    changed |= self.apply_default_flow(page, &source, &flow.id, &mut touched)?;
                    if !self.shape_data(page, &target).contains_key("BPMN_Type") {
                        changed |= self.bpmn_set_row(page, &target, "BPMN_Type", Some("sequenceFlow"))?;
                    }
                } else if row_flag(&flow.rows, "BPMN_Default") {
                    changed |= self.bpmn_set_row(page, &target, "BPMN_Default", None)?;
                    touched.insert(target.clone());
                }
            }
            if !touched.is_empty() {
                changed |= self.bpmn_refresh_markers(page, &touched)?;
            }
            Ok((target, changed))
        })();
        if result.is_err() {
            while self.undo_depth() > depth {
                let _ = self.undo();
            }
            return result.map(|_| Value::Null);
        }
        self.collapse_history(depth);
        let (target, changed) = result?;
        let mut snapshot = self.get_bpmn_properties(page, &target)?;
        if let Value::Object(map) = &mut snapshot {
            map.insert("changed".to_string(), json!(changed));
        }
        Ok(snapshot)
    }

    fn apply_default_flow(&mut self, page: usize, source: &str, flow_id: &str, touched: &mut BTreeSet<String>) -> Result<bool, String> {
        let specs = self.bpmn_shape_specs(page)?;
        let flows = self.bpmn_flow_connectors(page, &specs)?;
        let outgoing: Vec<FlowConn> = flows.into_iter().filter(|flow| flow.kind == "sequenceFlow" && flow.source.as_deref() == Some(source)).collect();
        let mut changed = false;
        for flow in outgoing {
            touched.insert(flow.visio.clone());
            let wanted = !flow_id.is_empty() && flow.id == flow_id;
            let is_default = row_flag(&flow.rows, "BPMN_Default");
            if is_default != wanted {
                if wanted {
                    changed |= self.bpmn_set_row(page, &flow.visio, "BPMN_Default", Some("true"))?;
                    if !flow.rows.contains_key("BPMN_Type") {
                        changed |= self.bpmn_set_row(page, &flow.visio, "BPMN_Type", Some("sequenceFlow"))?;
                    }
                } else {
                    changed |= self.bpmn_set_row(page, &flow.visio, "BPMN_Default", None)?;
                }
            }
        }
        Ok(changed)
    }

    /// Apply one BPMN-aware transform command (`toTask`, `toSubProcess`, `toCallActivity`, `taskKind`, `subProcessKind`, `loop`,
    /// `eventPosition`, `eventSign`, `eventInterrupting`, `gatewayKind`) to a BPMN element. One undo step; refused calls change nothing.
    pub fn transform_bpmn_element(&mut self, page: usize, shape: &str, action: &str, value: &str) -> Result<Value, String> {
        if !TRANSFORM_KEYS.contains(&action) {
            return Err(format!("Unknown BPMN transform \"{action}\"."));
        }
        let changes = if action.starts_with("to") {
            let flag = match value.trim() {
                "" | "true" | "1" => true,
                "false" | "0" => false,
                _ => return Err(format!("\"{value}\" is not true or false.")),
            };
            json!({ action: flag })
        } else {
            json!({ action: value })
        };
        self.set_bpmn_properties(page, shape, &changes)
    }
}
