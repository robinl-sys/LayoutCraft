//! Visio BPMN-stencil mapping (docs/91-visio-bpmn-mapping.md, BP-61 slice): a `.vsdx` drawing made with the Visio BPMN
//! stencil carries its BPMN meaning in Shape Data rows (`BpmnElementType`, `BpmnActivityType`, `BpmnTaskType`, `BpmnEventType`,
//! `BpmnTriggerOrResult...`, `BpmnSubProcessType`, `BpmnConnectingObjectType`, ...). `Engine::map_visio_bpmn` replaces those shapes
//! with the matching LayoutCraft BPMN stencil masters and writes our `BPMN_*` rows (id, type, documentation, default/condition
//! markers), keeping the shape's text, style, size and glued connectors. It is one undo step per call (one for the whole document
//! with `map_visio_bpmn_all`); shapes whose Visio data is not measured or not a valid BPMN combination are left as they are and
//! listed in `unmapped`. Changes nothing when no Visio BPMN shape is found.

use std::collections::{BTreeSet, HashMap};

use layoutcraft_bpmn::model::{EventPosition, GatewayKind, TaskKind};
use layoutcraft_bpmn::notation::{self, DataKind, Repeat, Sign, Spec, SubKind};
use serde_json::{json, Value};

use crate::bpmn_docs::DOC_ROW;
use crate::bpmn_props_engine::type_name_of_spec;
use crate::Engine;

const BPMN_ELEMENT: &str = "BpmnElementType";
const BPMN_CONNECTING: &str = "BpmnConnectingObjectType";

struct Outcome {
    shapes: usize,
    connectors: usize,
    unmapped: Vec<Value>,
    notes: Vec<String>,
    changed: bool,
}

fn row(rows: &HashMap<String, String>, name: &str) -> String {
    rows.get(name).map(|value| value.trim().to_string()).unwrap_or_default()
}

fn repeat_from_visio(value: &str) -> Repeat {
    match value.trim() {
        "Standard" => Repeat::Loop,
        "Parallel MultiInstance" | "Parallel Multi-Instance" => Repeat::Parallel,
        "Sequential MultiInstance" | "Sequential Multi-Instance" => Repeat::Sequential,
        _ => Repeat::None,
    }
}

fn repeat_for(rows: &HashMap<String, String>) -> Repeat {
    let repeat = repeat_from_visio(&row(rows, "BpmnLoopType"));
    if repeat != Repeat::None {
        repeat
    } else if row(rows, "BpmnIsForCompensation") == "1" {
        Repeat::Compensation
    } else {
        Repeat::None
    }
}

fn sign_from_visio(value: &str) -> Option<Sign> {
    Some(match value.trim() {
        "" | "None" => Sign::None,
        "Message" => Sign::Message,
        "Timer" => Sign::Timer,
        "Error" => Sign::Error,
        "Cancel" => Sign::Cancel,
        "Compensation" => Sign::Compensation,
        "Conditional" => Sign::Conditional,
        "Link" => Sign::Link,
        "Signal" => Sign::Signal,
        "Multiple" => Sign::Multiple,
        "Escalation" => Sign::Escalation,
        "Terminate" => Sign::Terminate,
        "Parallel Multiple" | "ParallelMultiple" => Sign::ParallelMultiple,
        _ => return None,
    })
}

fn task_kind_from_visio(value: &str) -> Result<TaskKind, String> {
    Ok(match value.trim() {
        "" | "None" | "Abstract" => TaskKind::None,
        "User" => TaskKind::User,
        "Service" => TaskKind::Service,
        "Send" => TaskKind::Send,
        "Receive" | "Instantiating Receive" => TaskKind::Receive,
        "Manual" => TaskKind::Manual,
        "Script" => TaskKind::Script,
        "Business Rule" => TaskKind::BusinessRule,
        other => return Err(format!("unknown Visio task type \"{other}\"")),
    })
}

fn event_sign(position: EventPosition, interrupting: bool, rows: &HashMap<String, String>) -> Result<Sign, String> {
    let names: &[&str] = match (position, interrupting) {
        (EventPosition::Start, false) => &["BpmnTriggerOrResult_Start_NonInterrupting", "BpmnTriggerOrResult_Start", "BpmnTriggerOrResult"],
        (EventPosition::Start, true) => &["BpmnTriggerOrResult_Start", "BpmnTriggerOrResult"],
        (EventPosition::Boundary, false) => &["BpmnTriggerOrResult_Intermediate_NonInterrupting", "BpmnTriggerOrResult"],
        (EventPosition::Boundary, true) => &["BpmnTriggerOrResult_Intermediate", "BpmnTriggerOrResult"],
        (EventPosition::End, _) => &["BpmnTriggerOrResult_End", "BpmnTriggerOrResult_End_Throwing", "BpmnTriggerOrResult"],
        (EventPosition::IntermediateCatch | EventPosition::IntermediateThrow, _) => &["BpmnTriggerOrResult_Intermediate", "BpmnTriggerOrResult"],
    };
    let raw = names.iter().map(|name| row(rows, name)).find(|value| !value.is_empty()).unwrap_or_default();
    let sign = sign_from_visio(&raw).ok_or_else(|| format!("unknown Visio event trigger \"{raw}\""))?;
    let allowed = notation::available_signs(position, interrupting);
    if allowed.contains(&sign) {
        Ok(sign)
    } else {
        Err(format!("the Visio trigger \"{raw}\" is not a BPMN event for {position:?}"))
    }
}

fn map_spec(master: &str, rows: &HashMap<String, String>, horizontal: bool) -> Result<Option<Spec>, String> {
    let master_lower = master.to_ascii_lowercase();
    let element = row(rows, BPMN_ELEMENT);
    match element.as_str() {
        "Sub-Process" => {
            let activity = row(rows, "BpmnActivityType");
            let is_task = activity == "Task" || (activity.is_empty() && !master_lower.contains("sub-process") && !master_lower.contains("subprocess"));
            let repeat = repeat_for(rows);
            if is_task {
                let kind = task_kind_from_visio(&row(rows, "BpmnTaskType"))?;
                Ok(Some(Spec::Task { kind, repeat }))
            } else {
                let sub_type = row(rows, "BpmnSubProcessType");
                if sub_type == "Reusable" || sub_type == "Reference" {
                    return Ok(Some(Spec::CallActivity { repeat }));
                }
                let kind = if row(rows, "BpmnIsATransaction") == "1" {
                    SubKind::Transaction
                } else if row(rows, "BpmnAdHoc") == "1" {
                    SubKind::AdHoc
                } else if row(rows, "BpmnBoundaryType") == "Event" {
                    SubKind::Event
                } else {
                    SubKind::Plain
                };
                let collapsed = row(rows, "BpmnIsCollapsed") == "1" || master_lower.contains("collapsed");
                if collapsed {
                    Ok(Some(Spec::Collapsed { kind, repeat }))
                } else {
                    Ok(Some(Spec::Expanded { kind }))
                }
            }
        }
        "Event" => {
            let event_type = row(rows, "BpmnEventType");
            let boundary_master = master_lower.contains("boundary");
            let (position, interrupting) = match event_type.as_str() {
                "Start" => (EventPosition::Start, true),
                "Start (Non-Interrupting)" => (EventPosition::Start, false),
                "Intermediate (Throwing)" => (EventPosition::IntermediateThrow, true),
                "Intermediate (Non-Interrupting)" => (EventPosition::Boundary, false),
                "Intermediate" => {
                    if boundary_master {
                        (EventPosition::Boundary, true)
                    } else {
                        (EventPosition::IntermediateCatch, true)
                    }
                }
                "End" => (EventPosition::End, true),
                "" if master_lower.contains("start event") => (EventPosition::Start, true),
                "" if master_lower.contains("end event") => (EventPosition::End, true),
                "" if master_lower.contains("intermediate event") => {
                    if boundary_master {
                        (EventPosition::Boundary, true)
                    } else {
                        (EventPosition::IntermediateCatch, true)
                    }
                }
                other => return Err(format!("unknown Visio event type \"{other}\"")),
            };
            let sign = event_sign(position, interrupting, rows)?;
            Ok(Some(Spec::Event { position, interrupting, sign }))
        }
        "Gateway" => {
            let raw = [row(rows, "BpmnGatewayType"), row(rows, "BpmnGatewayKind")].into_iter().find(|value| !value.is_empty()).unwrap_or_default();
            let lower = raw.to_ascii_lowercase();
            let kind = if lower.contains("parallel event") {
                GatewayKind::EventBased
            } else if lower.contains("event") || master_lower.contains("event-based") {
                GatewayKind::EventBased
            } else if lower.contains("parallel") || master_lower.contains("parallel") {
                GatewayKind::Parallel
            } else if lower.contains("inclusive") || master_lower.contains("inclusive") {
                GatewayKind::Inclusive
            } else if lower.contains("complex") || master_lower.contains("complex") {
                GatewayKind::Complex
            } else if lower.contains("exclusive") || master_lower.contains("exclusive") {
                GatewayKind::Exclusive
            } else {
                return Err("gateway kind is not in the measured Shape Data or master name".to_string());
            };
            let parallel_event = kind == GatewayKind::EventBased && (lower.contains("parallel") || master_lower.contains("parallel"));
            let sign_shown = kind != GatewayKind::EventBased;
            Ok(Some(Spec::Gateway { kind, sign_shown, parallel_event }))
        }
        "Pool" => Ok(Some(Spec::Pool { horizontal })),
        "Lane" => Ok(Some(Spec::Lane { horizontal })),
        "Artifact" => match row(rows, "BpmnArtifactType").as_str() {
            "Data Object" => Ok(Some(Spec::Data { kind: DataKind::Object, collection: row(rows, "BpmnCollection") == "1" })),
            "Group" => Ok(Some(Spec::Group)),
            "Annotation" | "Text Annotation" => Ok(Some(Spec::TextAnnotation)),
            "" => Ok(None),
            other => Err(format!("unknown Visio artifact type \"{other}\"")),
        },
        "Connecting Object" => Ok(None),
        "" => Ok(None),
        "Process Diagram" => Ok(None),
        other => Err(format!("unknown Visio BPMN element type \"{other}\"")),
    }
}

impl Engine {
    fn visio_shape_info(&self, page: usize, id: &str) -> Option<(String, HashMap<String, String>)> {
        let text = self.shape_sheet_json(page, id).ok()?;
        let sheet: Value = serde_json::from_str(&text).ok()?;
        let master = sheet["master"].as_str().unwrap_or("").to_string();
        let mut rows = HashMap::new();
        for section in sheet["sections"].as_array()? {
            if section["name"] != "Property" {
                continue;
            }
            for row_value in section["rows"].as_array()? {
                let Some(name) = row_value["name"].as_str() else { continue };
                let value = row_value["cells"]
                    .as_array()
                    .and_then(|cells| cells.iter().find(|cell| cell["name"] == "Value"))
                    .and_then(|cell| cell["value"].as_str())
                    .unwrap_or("");
                rows.insert(name.to_string(), value.to_string());
            }
        }
        Some((master, rows))
    }

    fn map_visio_bpmn_page(&mut self, page: usize) -> Result<Outcome, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let mut shapes: Vec<(String, f64, f64)> = page_data
            .shapes
            .iter()
            .filter(|shape| shape.group.is_none())
            .filter_map(|shape| Some((shape.visio_id.clone()?, shape.w, shape.h)))
            .collect();
        // a BPMN stencil group (an expanded sub-process, or a container-like master) is one root shape on the page: its
        // members are its decorations, not BPMN elements of their own. Map the root group once, when it is not already a shape.
        for group in &page_data.groups {
            if !group["parentId"].is_null() {
                continue;
            }
            let Some(id) = group["visioId"].as_str() else { continue };
            if shapes.iter().any(|(known, ..)| known == id) {
                continue;
            }
            let width = group["frame"]["w"].as_f64().unwrap_or(0.0);
            let height = group["frame"]["h"].as_f64().unwrap_or(0.0);
            shapes.push((id.to_string(), width, height));
        }
        let connector_ids: Vec<String> = serde_json::from_str::<Value>(&self.connectors_json(page)?)
            .map_err(|error| error.to_string())?
            .as_array()
            .map(|items| items.iter().filter_map(|item| item["id"].as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let mut outcome = Outcome { shapes: 0, connectors: 0, unmapped: Vec::new(), notes: Vec::new(), changed: false };
        for (visio, width, height) in shapes {
            let Some((master, rows)) = self.visio_shape_info(page, &visio) else { continue };
            if !rows.contains_key(BPMN_ELEMENT) || rows.contains_key("BPMN_Type") || rows.contains_key("BPMN_Id") {
                continue;
            }
            match map_spec(&master, &rows, width >= height) {
                Ok(Some(spec)) => {
                    let replaced = self.bpmn_master_for(spec).and_then(|(stencil_index, master_id)| self.replace_shape(page, stencil_index, &format!("{visio}|{master_id}")));
                    let new_id = match replaced {
                        Ok(new_id) => new_id,
                        Err(reason) => {
                            outcome.unmapped.push(json!({"page": page, "shape": visio, "reason": reason}));
                            continue;
                        }
                    };
                    let id_value = rows.get("BpmnId").map(|value| value.trim()).filter(|value| !value.is_empty()).map(str::to_string).unwrap_or_else(|| format!("Shape_{visio}"));
                    self.bpmn_set_row(page, &new_id, "BPMN_Id", Some(&id_value))?;
                    self.bpmn_set_row(page, &new_id, "BPMN_Type", Some(&type_name_of_spec(spec)))?;
                    if let Some(text) = rows.get("BpmnDocumentation").map(|value| value.trim()).filter(|value| !value.is_empty()) {
                        self.bpmn_set_row(page, &new_id, DOC_ROW, Some(text))?;
                    }
                    if matches!(spec, Spec::Expanded { .. }) && repeat_for(&rows) != Repeat::None {
                        outcome.notes.push(format!("The Visio loop type or compensation marker on expanded sub-process {visio} is not represented by the expanded master."));
                    }
                    outcome.shapes += 1;
                    outcome.changed = true;
                }
                Ok(None) => {}
                Err(reason) => outcome.unmapped.push(json!({"page": page, "shape": visio, "reason": reason})),
            }
        }
        let mut touched = BTreeSet::new();
        for visio in connector_ids {
            let Some((_master, rows)) = self.visio_shape_info(page, &visio) else { continue };
            if rows.contains_key("BPMN_Type") || rows.contains_key("BPMN_Id") {
                continue;
            }
            let Some(kind_text) = rows.get(BPMN_CONNECTING).map(|value| value.trim()).filter(|value| !value.is_empty()) else { continue };
            let kind = match kind_text {
                "Sequence Flow" => "sequenceFlow",
                "Message Flow" => "messageFlow",
                "Association" => "association",
                other => {
                    outcome.unmapped.push(json!({"page": page, "shape": visio, "reason": format!("unknown Visio connector type \"{other}\"")}));
                    continue;
                }
            };
            let id_value = rows.get("BpmnId").map(|value| value.trim()).filter(|value| !value.is_empty()).map(str::to_string).unwrap_or_else(|| format!("Flow_{visio}"));
            self.bpmn_set_row(page, &visio, "BPMN_Id", Some(&id_value))?;
            self.bpmn_set_row(page, &visio, "BPMN_Type", Some(kind))?;
            if let Some(text) = rows.get("BpmnDocumentation").map(|value| value.trim()).filter(|value| !value.is_empty()) {
                self.bpmn_set_row(page, &visio, DOC_ROW, Some(text))?;
            }
            if kind == "sequenceFlow" {
                let condition_type = row(&rows, "BpmnConditionType");
                if condition_type == "Default" {
                    self.bpmn_set_row(page, &visio, "BPMN_Default", Some("true"))?;
                } else if condition_type == "Expression" {
                    outcome.notes.push(format!("The Visio connection {visio} is a conditional sequence flow, but no condition text is in the measured Shape Data; BPMN_Condition is left empty."));
                }
                touched.insert(visio);
            }
            outcome.connectors += 1;
            outcome.changed = true;
        }
        if !touched.is_empty() {
            let refreshed = self.bpmn_refresh_markers(page, &touched)?;
            outcome.changed |= refreshed;
        }
        Ok(outcome)
    }

    /// Map the shapes and connectors on `page` that carry Visio BPMN-stencil Shape Data (`BpmnElementType`, `BpmnConnectingObjectType`,
    /// ...) to LayoutCraft BPMN stencil shapes and `BPMN_*` rows, in ONE undo step. Shapes whose property combination is unknown or
    /// not a valid BPMN event/gateway are left untouched and listed in `unmapped`; notes list what was not carried. Returns
    /// `{page, shapes, connectors, unmapped, notes, changed}` and changes nothing when no Visio BPMN shape is found.
    pub fn map_visio_bpmn(&mut self, page: usize) -> Result<Value, String> {
        let depth = self.undo_depth();
        let result = self.map_visio_bpmn_page(page);
        match result {
            Ok(outcome) => {
                if outcome.changed {
                    self.collapse_history(depth);
                }
                Ok(json!({
                    "page": page,
                    "shapes": outcome.shapes,
                    "connectors": outcome.connectors,
                    "unmapped": outcome.unmapped,
                    "notes": outcome.notes,
                    "changed": outcome.changed,
                }))
            }
            Err(error) => {
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                Err(error)
            }
        }
    }

    /// Map every page of the open drawing like `map_visio_bpmn`, in ONE undo step for the whole drawing. Returns
    /// `{pages, shapes, connectors, unmapped, notes, changed}`; nothing is mapped when the drawing has none.
    pub fn map_visio_bpmn_all(&mut self) -> Result<Value, String> {
        let pages = self.page_count().ok_or("no document")?;
        let depth = self.undo_depth();
        let mut shapes = 0usize;
        let mut connectors = 0usize;
        let mut unmapped: Vec<Value> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let mut changed = false;
        for page in 0..pages {
            match self.map_visio_bpmn_page(page) {
                Ok(outcome) => {
                    shapes += outcome.shapes;
                    connectors += outcome.connectors;
                    unmapped.extend(outcome.unmapped);
                    notes.extend(outcome.notes);
                    changed |= outcome.changed;
                }
                Err(error) => {
                    while self.undo_depth() > depth {
                        let _ = self.undo();
                    }
                    return Err(format!("page {}: {error}", page + 1));
                }
            }
        }
        if changed {
            self.collapse_history(depth);
        }
        Ok(json!({"pages": pages, "shapes": shapes, "connectors": connectors, "unmapped": unmapped, "notes": notes, "changed": changed}))
    }
}
