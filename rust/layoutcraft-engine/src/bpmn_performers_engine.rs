//! Engine glue for BPMN performers and resources (`bpmn_performers.rs`, BP-79, docs/84-bpmn-performers.md).
//!
//! Definitions and process assignments live in the document metadata part (`layoutcraft/bpmn-metadata.json`); activity assignments
//! live in the `BPMN_Performers` Shape Data row of the activity shape. A `.bpmn` file maps them to standard `<resource>` roots and
//! `<performer><resourceRef>…</resourceRef></performer>` elements; the performer kind is carried as `lcd:kind` in our own extension
//! namespace and the description as the resource's `<documentation>`. Every edit is one undo step and changes nothing when refused.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::xml::{Attr, Element, Name, Node};
use serde_json::{json, Value};

use crate::bpmn_docs::{selector_matches, BpmnMeta, META_NS, META_PREFIX};
use crate::bpmn_performers::*;
use crate::Engine;

const MODEL: &str = layoutcraft_bpmn::model::MODEL;
const PERFORMER_LOCALS: [&str; 4] = ["performer", "humanPerformer", "potentialOwner", "resourceRole"];

fn is_performer_element(element: &Element) -> bool {
    PERFORMER_LOCALS.contains(&element.name.local.as_str())
}

fn resource_ref_of(element: &Element) -> Option<String> {
    if let Some(value) = element.attr("resourceRef").map(str::trim).filter(|value| !value.is_empty()) {
        return Some(value.to_string());
    }
    element
        .elements()
        .find(|child| child.name.local == "resourceRef")
        .map(|child| child.text().trim().to_string())
        .filter(|value| !value.is_empty())
}

fn resource_kind_of(element: &Element) -> PerformerKind {
    element
        .attrs
        .iter()
        .find(|attr| attr.name.local == "kind" && (attr.name.ns.as_deref() == Some(META_NS) || attr.name.ns.is_none()))
        .and_then(|attr| PerformerKind::parse(&attr.value))
        .unwrap_or_default()
}

fn documentation_text(element: &Element) -> String {
    element
        .elements()
        .filter(|child| child.name.local == "documentation")
        .map(|child| child.text().trim().to_string())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn push_unique(out: &mut Vec<String>, id: String) {
    if !out.iter().any(|known| known == &id) {
        out.push(id);
    }
}

/// Pull resource roots and performer elements of an imported `.bpmn` model into the metadata and shape rows.
pub(crate) fn extract_performers(defs: &Definitions, meta: &mut BpmnMeta, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) {
    let mut definitions: Vec<PerformerDef> = Vec::new();
    let mut known: BTreeSet<String> = BTreeSet::new();
    for root in &defs.roots {
        let Root::Other(element) = root else { continue };
        if element.name.local != "resource" {
            continue;
        }
        let Some(id) = element.attr("id").map(str::trim).filter(|id| !id.is_empty()).map(str::to_string) else { continue };
        let name = element.attr("name").map(str::trim).filter(|name| !name.is_empty()).map(str::to_string).unwrap_or_else(|| id.clone());
        let def = PerformerDef {
            id: id.clone(),
            name,
            kind: resource_kind_of(element),
            description: documentation_text(element),
            resource_count: None,
            resource_fixed_cost: None,
            resource_hourly_cost: None,
            calendar: None,
        };
        if let Err(error) = def.validate() {
            notes.push(format!("The resource \"{id}\" is not a valid performer ({error}) and was ignored."));
            continue;
        }
        if !known.insert(id.clone()) {
            notes.push(format!("The resource \"{id}\" is defined more than once; the later definition was ignored."));
            continue;
        }
        definitions.push(def);
    }
    meta.performers = definitions;
    let mut process_performers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    fn walk(content: &FlowContent, known: &BTreeSet<String>, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) {
        for item in &content.items {
            let FlowItem::Node(node) = item else { continue };
            if let Some(activity) = node.kind.activity() {
                let mut ids = Vec::new();
                for element in &activity.resources {
                    if !is_performer_element(element) {
                        continue;
                    }
                    let Some(reference) = resource_ref_of(element) else { continue };
                    if known.contains(&reference) {
                        push_unique(&mut ids, reference);
                    } else {
                        notes.push(format!("The performer reference \"{reference}\" on {} names no resource in the file and was ignored.", node.id));
                    }
                }
                if !ids.is_empty() {
                    rows.entry(node.id.clone()).or_default().push((PERFORMERS_ROW.to_string(), row_text(&ids)));
                }
            }
            if let NodeKind::SubProcess(sub) = &node.kind {
                walk(&sub.content, known, rows, notes);
            }
        }
    }
    for process in defs.processes() {
        let mut ids = Vec::new();
        for element in &process.content.tail {
            if !is_performer_element(element) {
                continue;
            }
            let Some(reference) = resource_ref_of(element) else { continue };
            if known.contains(&reference) {
                push_unique(&mut ids, reference);
            } else {
                notes.push(format!("The performer reference \"{reference}\" on process {} names no resource in the file and was ignored.", process.id));
            }
        }
        if !ids.is_empty() {
            process_performers.insert(process.id.clone(), ids);
        }
        walk(&process.content, &known, rows, notes);
    }
    meta.process_performers = process_performers;
}

fn sanitize_id(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

fn performer_element(owner: &str, index: usize, resource_id: &str) -> Element {
    let mut element = Element::new(MODEL, "performer");
    element.set_attr("id", &format!("Performer_{}_{}", sanitize_id(owner), index + 1));
    let mut reference = Element::with_text(MODEL, "resourceRef", resource_id);
    reference.name.prefix = None;
    element.children.push(Node::Element(reference));
    element
}

fn resource_element(def: &PerformerDef, existing: Option<Element>) -> Element {
    let mut element = existing.unwrap_or_else(|| Element::new(MODEL, "resource"));
    element.name = Name::new(MODEL, "resource");
    element.attrs.retain(|attr| !(attr.name.ns.is_none() && matches!(attr.name.local.as_str(), "id" | "name")) && !((attr.name.ns.as_deref() == Some(META_NS) || attr.name.ns.is_none()) && attr.name.local == "kind"));
    element.attrs.push(Attr { name: Name::new("", "id"), value: def.id.clone() });
    element.attrs.push(Attr { name: Name::new("", "name"), value: def.name.clone() });
    element.attrs.push(Attr { name: Name { ns: Some(META_NS.to_string()), local: "kind".into(), prefix: Some(META_PREFIX.to_string()) }, value: def.kind.as_str().to_string() });
    element.children.retain(|node| !matches!(node, Node::Element(child) if child.name.ns.as_deref() == Some(MODEL) && child.name.local == "documentation"));
    if !def.description.is_empty() {
        let mut documentation = Element::with_text(MODEL, "documentation", &def.description);
        documentation.name.prefix = None;
        element.children.insert(0, Node::Element(documentation));
    }
    element
}

fn activity_mut(kind: &mut NodeKind) -> Option<&mut Activity> {
    match kind {
        NodeKind::Task(_, activity) | NodeKind::CallActivity { activity, .. } => Some(activity),
        NodeKind::SubProcess(sub) => Some(&mut sub.activity),
        _ => None,
    }
}

fn apply_content_performers(content: &mut FlowContent, known: &HashMap<String, PerformerDef>, all_rows: &HashMap<String, HashMap<String, String>>, managed: &BTreeSet<String>) {
    for item in &mut content.items {
        let FlowItem::Node(node) = item else { continue };
        let node_id = node.id.clone();
        let ids: Vec<String> = all_rows
            .get(&node_id)
            .and_then(|rows| rows.get(PERFORMERS_ROW))
            .map(|text| parse_ids(text).into_iter().filter(|id| known.contains_key(id)).collect())
            .unwrap_or_default();
        if let Some(activity) = activity_mut(&mut node.kind) {
            activity.resources.retain(|element| !(is_performer_element(element) && resource_ref_of(element).is_some_and(|reference| managed.contains(&reference) || !known.contains_key(&reference))));
            if !ids.is_empty() {
                let mut performers: Vec<Element> = ids.iter().enumerate().map(|(index, id)| performer_element(&node_id, index, id)).collect();
                performers.append(&mut activity.resources);
                activity.resources = performers;
            }
        }
        if let NodeKind::SubProcess(sub) = &mut node.kind {
            apply_content_performers(&mut sub.content, known, all_rows, managed);
        }
    }
}

/// Put the performer definitions and assignments of the drawing into the BPMN model being exported: standard `<resource>` roots,
/// `<performer><resourceRef>…</resourceRef></performer>` on processes and activities, the kind as `lcd:kind` and the description as
/// the resource's `<documentation>`. Other content of a resource root is kept.
pub(crate) fn apply_performers(defs: &mut Definitions, meta: &BpmnMeta, all_rows: &HashMap<String, HashMap<String, String>>) {
    let known: HashMap<String, PerformerDef> = meta.performers.iter().map(|def| (def.id.clone(), def.clone())).collect();
    let mut managed: BTreeSet<String> = meta.performers.iter().map(|def| def.id.clone()).collect();
    let mut existing_resources: HashMap<String, Element> = HashMap::new();
    let mut roots: Vec<Root> = Vec::new();
    for root in std::mem::take(&mut defs.roots) {
        match root {
            Root::Other(element) if element.name.local == "resource" => {
                if let Some(id) = element.attr("id").map(str::to_string) {
                    managed.insert(id.clone());
                    existing_resources.insert(id, element);
                }
            }
            other => roots.push(other),
        }
    }
    for def in &meta.performers {
        roots.push(Root::Other(resource_element(def, existing_resources.remove(&def.id))));
    }
    defs.roots = roots;
    for root in &mut defs.roots {
        let Root::Process(process) = root else { continue };
        process.content.tail.retain(|element| !(is_performer_element(element) && resource_ref_of(element).is_some_and(|reference| managed.contains(&reference) || !known.contains_key(&reference))));
        if let Some(ids) = meta.process_performers.get(&process.id) {
            let ids: Vec<&String> = ids.iter().filter(|id| known.contains_key(id.as_str())).collect();
            if !ids.is_empty() {
                let mut performers: Vec<Element> = ids.iter().enumerate().map(|(index, id)| performer_element(&process.id, index, id)).collect();
                performers.append(&mut process.content.tail);
                process.content.tail = performers;
            }
        }
        apply_content_performers(&mut process.content, &known, all_rows, &managed);
    }
}

fn next_id(meta: &BpmnMeta) -> String {
    let mut number = 1;
    loop {
        let id = format!("perf_{number}");
        if meta.performers.iter().all(|def| def.id != id) {
            return id;
        }
        number += 1;
    }
}

fn find_performer<'a>(meta: &'a BpmnMeta, key: &str) -> Option<&'a PerformerDef> {
    meta.performers.iter().find(|def| def.id == key || def.name.eq_ignore_ascii_case(key.trim()))
}

fn activity_kind(kind: &str) -> bool {
    selector_matches("anyActivity", kind)
}

fn write_performers_row(engine: &mut Engine, page: usize, shape: &str, ids: &[String]) -> Result<bool, String> {
    let text = row_text(ids);
    let current = engine.shape_data(page, shape).get(PERFORMERS_ROW).cloned();
    if current.as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    let row = json!({"name": PERFORMERS_ROW, "label": "Performers", "value": text, "type": 0, "invisible": true});
    engine.edit(page, 17, &format!("{shape}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)?;
    Ok(true)
}

impl Engine {
    /// The performers of `page`: the definitions, their default-resource view for simulation, each process with its assigned ids,
    /// and each element with whether it is an activity and its assigned ids. Changes nothing.
    pub fn bpmn_performers_page(&self, page: usize) -> Result<PerformersPage, String> {
        let docs = self.bpmn_docs_page(page)?;
        let meta = self.bpmn_meta();
        let definitions = meta.performers.clone();
        let processes = docs
            .processes
            .iter()
            .map(|process| PerformerProcess { id: process.id.clone(), name: process.name.clone(), shape: process.shape.clone(), performers: meta.process_performers.get(&process.id).cloned().unwrap_or_default() })
            .collect();
        let elements = docs
            .elements
            .iter()
            .map(|element| {
                let activity = activity_kind(&element.kind);
                let performers = if activity {
                    element.shape.as_deref().map(|shape| parse_ids(self.shape_data(page, shape).get(PERFORMERS_ROW).map(String::as_str).unwrap_or(""))).unwrap_or_default()
                } else {
                    Vec::new()
                };
                PerformerElement { id: element.id.clone(), shape: element.shape.clone(), name: element.name.clone(), kind: element.kind.clone(), activity, performers }
            })
            .collect();
        Ok(PerformersPage { page, page_name: docs.page_name, default_resources: definitions.clone(), definitions, processes, elements })
    }

    /// The same picture as JSON text.
    pub fn bpmn_performers_json(&self, page: usize) -> Result<String, String> {
        serde_json::to_string(&self.bpmn_performers_page(page)?).map_err(|e| e.to_string())
    }

    /// Add a performer definition or update one with `id`: `name`, `kind` (`role` or `entity`) and optional `description`.
    /// Names are unique (without case). Returns the stored definition as JSON; ONE undo step.
    pub fn define_bpmn_performer(&mut self, spec: &Value) -> Result<String, String> {
        spec.as_object().ok_or("the performer definition must be a JSON object")?;
        let mut meta = self.bpmn_meta();
        let wanted_id = spec.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).map(str::to_string);
        let existing = wanted_id.as_deref().and_then(|id| meta.performers.iter().find(|def| def.id == id)).cloned();
        let mut def = PerformerDef::from_spec(spec, existing.as_ref(), || next_id(&meta))?;
        if let Some(other) = meta.performers.iter().find(|other| other.id != def.id && other.name.eq_ignore_ascii_case(def.name.trim())) {
            return Err(format!("the performer name \"{}\" is already used by \"{}\"", def.name.trim(), other.name.trim()));
        }
        def.id = def.id.trim().to_string();
        def.name = def.name.trim().to_string();
        let same = existing.as_ref().is_some_and(|old| *old == def);
        if same {
            return Ok(serde_json::to_string(&def).map_err(|e| e.to_string())?);
        }
        if let Some(old) = existing {
            if let Some(slot) = meta.performers.iter_mut().find(|slot| slot.id == old.id) {
                *slot = def.clone();
            }
        } else {
            meta.performers.push(def.clone());
        }
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(serde_json::to_string(&def).map_err(|e| e.to_string())?)
    }

    /// Remove a performer definition by id or name, its process assignments and its `BPMN_Performers` rows on every page. ONE undo step.
    pub fn remove_bpmn_performer(&mut self, key: &str) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let def = find_performer(&meta, key).cloned().ok_or_else(|| format!("no performer \"{key}\""))?;
        let depth = self.undo_depth();
        let result = (|| -> Result<(), String> {
            meta.performers.retain(|item| item.id != def.id);
            meta.process_performers.retain(|_, ids| {
                ids.retain(|id| id != &def.id);
                !ids.is_empty()
            });
            self.write_bpmn_meta(&meta, true)?;
            let pages = self.document().map(|document| document.pages.len()).unwrap_or(0);
            for page in 0..pages {
                let shapes: Vec<String> = self.document().and_then(|document| document.pages.get(page)).map(|data| data.shapes.iter().filter_map(|shape| shape.visio_id.clone()).collect()).unwrap_or_default();
                for shape in shapes {
                    let Some(text) = self.shape_data(page, &shape).get(PERFORMERS_ROW).cloned() else { continue };
                    let ids = parse_ids(&text);
                    if ids.iter().any(|id| id == &def.id) {
                        let left: Vec<String> = ids.into_iter().filter(|id| id != &def.id).collect();
                        write_performers_row(self, page, &shape, &left)?;
                    }
                }
            }
            Ok(())
        })();
        if result.is_err() {
            while self.undo_depth() > depth {
                let _ = self.undo();
            }
            return result.map(|_| String::new());
        }
        self.collapse_history(depth);
        Ok(def.name)
    }

    /// Move a performer definition earlier (`delta` < 0) or later (`delta` > 0) in the definition order. ONE undo step; a move past
    /// either end changes nothing.
    pub fn move_bpmn_performer(&mut self, key: &str, delta: i32) -> Result<(), String> {
        let mut meta = self.bpmn_meta();
        let at = meta.performers.iter().position(|def| def.id == key || def.name.eq_ignore_ascii_case(key.trim())).ok_or_else(|| format!("no performer \"{key}\""))?;
        let to = at as i64 + i64::from(delta);
        if delta == 0 || to < 0 || to >= meta.performers.len() as i64 {
            return Ok(());
        }
        let def = meta.performers.remove(at);
        meta.performers.insert(to as usize, def);
        self.write_bpmn_meta(&meta, true)
    }

    /// Apply process and/or activity performer assignments on `page` in ONE undo step. `edits` is a JSON object with optional
    /// `"processId"` and `"processPerformers": [ids]`, and optional `"shape"` and `"elementPerformers": [ids]` (shape must be an
    /// activity). An empty list clears the assignment. Any refusal changes nothing.
    pub fn apply_bpmn_performer_edits(&mut self, page: usize, edits: &Value) -> Result<(), String> {
        let object = edits.as_object().ok_or("edits must be a JSON object")?;
        let docs = self.bpmn_docs_page(page)?;
        let meta = self.bpmn_meta();
        let parse_list = |value: &Value| -> Result<Vec<String>, String> {
            let list = value.as_array().ok_or("the performer list must be a list of performer ids")?;
            let ids: Vec<String> = list.iter().map(|item| item.as_str().map(str::to_string).ok_or_else(|| "performer ids must be text".to_string())).collect::<Result<_, _>>()?;
            validate_ids(&ids, &meta.performers)
        };
        let process_edit = match object.get("processPerformers").filter(|value| !value.is_null()) {
            None => None,
            Some(value) => {
                let process = match object.get("processId").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()) {
                    Some(id) => docs.processes.iter().find(|process| process.id == id).ok_or_else(|| format!("page {page} has no BPMN process {id}"))?,
                    None => docs.processes.first().ok_or_else(|| format!("page {page} has no BPMN process to assign performers to"))?,
                };
                Some((process.id.clone(), parse_list(value)?))
            }
        };
        let element_edit = match object.get("elementPerformers").filter(|value| !value.is_null()) {
            None => None,
            Some(value) => {
                let shape = object.get("shape").and_then(Value::as_str).filter(|shape| !shape.is_empty()).ok_or("shape is required with elementPerformers")?;
                let element = docs.elements.iter().find(|element| element.shape.as_deref() == Some(shape)).ok_or_else(|| format!("shape {shape} is not a BPMN element on page {page}"))?;
                if !activity_kind(&element.kind) {
                    return Err(format!("performers can be assigned to activities (tasks, sub-processes and call activities); {} is a {}", element.name, element.kind));
                }
                Some((shape.to_string(), parse_list(value)?))
            }
        };
        let mut meta = meta;
        let mut meta_changed = false;
        if let Some((process_id, ids)) = &process_edit {
            let current = meta.process_performers.get(process_id).cloned().unwrap_or_default();
            if &current != ids {
                if ids.is_empty() {
                    meta.process_performers.remove(process_id);
                } else {
                    meta.process_performers.insert(process_id.clone(), ids.clone());
                }
                meta_changed = true;
            }
        }
        let depth = self.undo_depth();
        let result = (|| -> Result<(), String> {
            if meta_changed {
                meta.version = 1;
                self.write_bpmn_meta(&meta, true)?;
            }
            if let Some((shape, ids)) = element_edit {
                write_performers_row(self, page, &shape, &ids)?;
            }
            Ok(())
        })();
        if result.is_err() {
            while self.undo_depth() > depth {
                let _ = self.undo();
            }
            return result;
        }
        self.collapse_history(depth);
        Ok(())
    }

    /// Set the performers of a process on `page` (`process_id` None: the first process). ONE undo step.
    pub fn set_bpmn_process_performers(&mut self, page: usize, process_id: Option<&str>, ids: &[String]) -> Result<(), String> {
        let mut edits = json!({"processPerformers": ids});
        if let Some(process_id) = process_id {
            edits["processId"] = json!(process_id);
        }
        self.apply_bpmn_performer_edits(page, &edits)
    }

    /// Set the performers of an activity shape on `page`. ONE undo step.
    pub fn set_bpmn_element_performers(&mut self, page: usize, shape: &str, ids: &[String]) -> Result<(), String> {
        self.apply_bpmn_performer_edits(page, &json!({"shape": shape, "elementPerformers": ids}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_performer_elements_use_a_clean_id_and_a_resource_reference_child() {
        let element = performer_element("Task-A 1", 0, "perf_1");
        assert_eq!(element.name.local, "performer");
        assert_eq!(element.attr("id"), Some("Performer_Task_A_1_1"));
        let reference = element.elements().next().unwrap();
        assert_eq!(reference.name.local, "resourceRef");
        assert_eq!(reference.text(), "perf_1");
        let def = PerformerDef {
            id: "perf_1".into(),
            name: "Buyer".into(),
            kind: PerformerKind::Role,
            description: "Orders".into(),
            resource_count: None,
            resource_fixed_cost: None,
            resource_hourly_cost: None,
            calendar: None,
        };
        let root = resource_element(&def, None);
        assert_eq!(root.attr("name"), Some("Buyer"));
        assert!(root.elements().any(|child| child.name.local == "documentation" && child.text() == "Orders"));
        assert!(is_performer_element(&element));
        assert!(!is_performer_element(&root));
    }
}
