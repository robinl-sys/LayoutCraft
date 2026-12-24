//! Engine glue for BPMN documentation and extended attributes (`bpmn_docs.rs`, BP-75 and BP-76).
//!
//! Per-element documentation is the Shape Data row `BPMN_Documentation`; attribute values are the row a definition names. Process
//! documentation and the attribute definitions live in the document metadata part (`layoutcraft/bpmn-metadata.json`) and are carried
//! in the model JSON as `bpmnMetadata`. Every write is one undo step and changes nothing when refused.

use std::collections::{BTreeMap, HashMap, HashSet};

use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::xml::Element;
use layoutcraft_model::DataRow;
use serde_json::{json, Value};

use crate::bpmn::{node_type, BpmnExport};
use crate::bpmn_docs::*;
use crate::Engine;

const NO_BPMN: &str = "The page has no shapes of the BPMN stencil to write.";

fn rows_of_shape(data: &[DataRow]) -> HashMap<String, String> {
    data.iter().map(|row| (row.name.clone(), row.value.clone())).collect()
}

fn join_docs(common: &Common) -> String {
    let parts: Vec<&str> = common.documentation.iter().map(|doc| doc.text.trim()).filter(|text| !text.is_empty()).collect();
    documentation_storage_imported(&parts.join("\n"))
}

fn doc_from_rows(rows: Option<&HashMap<String, String>>, common: &Common) -> String {
    match rows.and_then(|rows| rows.get(DOC_ROW)) {
        Some(value) => value.clone(),
        None => join_docs(common),
    }
}

fn attr_values(rows: Option<&HashMap<String, String>>, defs: &[AttributeDef], kind: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let Some(rows) = rows else { return values };
    for def in defs.iter().filter(|def| def.applies_to(kind)) {
        if let Some(value) = rows.get(&def.row).filter(|value| !value.is_empty()) {
            values.insert(def.id.clone(), value.clone());
        }
    }
    values
}

fn fallback_shape(id: &str, shape_ids: &HashSet<String>, connector_ids: &HashSet<String>) -> Option<String> {
    if let Some(rest) = id.strip_prefix("Shape_") {
        if shape_ids.contains(rest) {
            return Some(rest.to_string());
        }
    }
    if let Some(rest) = id.strip_prefix("Flow_") {
        if connector_ids.contains(rest) {
            return Some(rest.to_string());
        }
    }
    None
}

fn collect_lane_docs(
    set: &LaneSet,
    element_visio: &HashMap<String, String>,
    rows: &HashMap<String, HashMap<String, String>>,
    defs: &[AttributeDef],
    out: &mut Vec<DocsElement>,
    seen: &mut HashSet<String>,
) {
    for lane in &set.lanes {
        if seen.insert(lane.id.clone()) {
            let shape = element_visio.get(&lane.id).cloned();
            let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
            out.push(DocsElement {
                id: lane.id.clone(),
                shape,
                name: lane.name.clone().unwrap_or_else(|| lane.id.clone()),
                kind: "lane".to_string(),
                documentation: doc_from_rows(shape_rows, &lane.common),
                attributes: attr_values(shape_rows, defs, "lane"),
            });
        }
        if let Some(child) = &lane.child_lane_set {
            collect_lane_docs(child, element_visio, rows, defs, out, seen);
        }
    }
}

fn collect_content_docs(
    content: &FlowContent,
    element_visio: &HashMap<String, String>,
    rows: &HashMap<String, HashMap<String, String>>,
    defs: &[AttributeDef],
    out: &mut Vec<DocsElement>,
    seen: &mut HashSet<String>,
) {
    for set in &content.lane_sets {
        collect_lane_docs(set, element_visio, rows, defs, out, seen);
    }
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                let kind = node_type(node);
                if seen.insert(node.id.clone()) {
                    let shape = element_visio.get(&node.id).cloned();
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    out.push(DocsElement {
                        id: node.id.clone(),
                        shape,
                        name: node.name.clone().unwrap_or_else(|| node.id.clone()),
                        kind: kind.clone(),
                        documentation: doc_from_rows(shape_rows, &node.common),
                        attributes: attr_values(shape_rows, defs, &kind),
                    });
                }
                if let NodeKind::SubProcess(sub) = &node.kind {
                    collect_content_docs(&sub.content, element_visio, rows, defs, out, seen);
                }
            }
            FlowItem::Flow(flow) => {
                if seen.insert(flow.id.clone()) {
                    let kind = "sequenceFlow".to_string();
                    let shape = element_visio.get(&flow.id).cloned();
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    out.push(DocsElement {
                        id: flow.id.clone(),
                        shape,
                        name: flow.name.clone().unwrap_or_else(|| flow.id.clone()),
                        kind: kind.clone(),
                        documentation: doc_from_rows(shape_rows, &flow.common),
                        attributes: attr_values(shape_rows, defs, &kind),
                    });
                }
            }
            FlowItem::DataObject(object) => {
                if seen.insert(object.id.clone()) {
                    let kind = "dataObject".to_string();
                    let shape = element_visio.get(&object.id).cloned();
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    out.push(DocsElement {
                        id: object.id.clone(),
                        shape,
                        name: object.name.clone().unwrap_or_else(|| object.id.clone()),
                        kind: kind.clone(),
                        documentation: doc_from_rows(shape_rows, &object.common),
                        attributes: attr_values(shape_rows, defs, &kind),
                    });
                }
            }
            FlowItem::DataObjectReference(reference) | FlowItem::DataStoreReference(reference) => {
                let kind = if matches!(item, FlowItem::DataObjectReference(_)) { "dataObjectReference" } else { "dataStoreReference" };
                if seen.insert(reference.id.clone()) {
                    let shape = element_visio.get(&reference.id).cloned();
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    out.push(DocsElement {
                        id: reference.id.clone(),
                        shape,
                        name: reference.name.clone().unwrap_or_else(|| reference.id.clone()),
                        kind: kind.to_string(),
                        documentation: doc_from_rows(shape_rows, &reference.common),
                        attributes: attr_values(shape_rows, defs, kind),
                    });
                }
            }
            FlowItem::Artifact(artifact) => {
                let (id, name, kind, common) = match artifact {
                    Artifact::TextAnnotation { id, text, common, .. } => (id.as_str(), text.clone(), "textAnnotation", common),
                    Artifact::Association { id, common, .. } => (id.as_str(), id.clone(), "association", common),
                    Artifact::Group { id, common, .. } => (id.as_str(), id.clone(), "group", common),
                };
                if seen.insert(id.to_string()) {
                    let shape = element_visio.get(id).cloned();
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    out.push(DocsElement {
                        id: id.to_string(),
                        shape,
                        name,
                        kind: kind.to_string(),
                        documentation: doc_from_rows(shape_rows, common),
                        attributes: attr_values(shape_rows, defs, kind),
                    });
                }
            }
            FlowItem::Other(_) => {}
        }
    }
}

impl Engine {
    /// The BPMN document metadata stored in the open drawing (empty when there is none yet, or it cannot be read).
    pub(crate) fn bpmn_meta(&self) -> BpmnMeta {
        self.document()
            .and_then(|document| document.extra.get(layoutcraft_vsdx::bpmnmeta::EXTRA_KEY))
            .cloned()
            .and_then(|value| BpmnMeta::from_value(&value).ok())
            .unwrap_or_default()
    }

    /// The BPMN metadata as JSON, for diagnostics and the MCP read tool.
    pub fn bpmn_meta_json(&self) -> Result<String, String> {
        if self.document().is_none() {
            return Err("no document".to_string());
        }
        Ok(serde_json::to_string(&self.bpmn_meta()).map_err(|e| e.to_string())?)
    }

    pub(crate) fn write_bpmn_meta(&mut self, meta: &BpmnMeta, history: bool) -> Result<(), String> {
        meta.validate()?;
        let package = self.package.as_ref().ok_or("no document")?;
        let value = if meta.is_empty() { None } else { Some(meta.to_value()) };
        let bytes = layoutcraft_vsdx::bpmnmeta::write(package, value.as_ref()).map_err(|e| e.to_string())?;
        if bytes == self.bytes {
            return Ok(());
        }
        if history {
            self.commit(bytes)
        } else {
            self.adopt(bytes)
        }
    }

    /// Every Shape Data row by Visio shape or connector id on `page` (shapes from the model, connectors from their sheets).
    fn page_rows(&self, page: usize) -> Result<HashMap<String, HashMap<String, String>>, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or_else(|| format!("no page {page}"))?;
        let mut rows = HashMap::new();
        for shape in &page_data.shapes {
            if let Some(id) = &shape.visio_id {
                rows.insert(id.clone(), rows_of_shape(&shape.data));
            }
        }
        for connector in &page_data.connectors {
            if let Some(id) = &connector.visio_id {
                rows.insert(id.clone(), self.shape_data(page, id));
            }
        }
        Ok(rows)
    }

    /// The BPMN element id of every BPMN shape and connector on `page`: their own `BPMN_Id` row, else the id the export gives them.
    fn element_ids_by_shape(&self, page: usize, rows: &HashMap<String, HashMap<String, String>>) -> HashMap<String, String> {
        let mut out = HashMap::new();
        let Some(document) = self.document() else { return out };
        let Some(page_data) = document.pages.get(page) else { return out };
        let mut shape_ids = HashSet::new();
        for shape in &page_data.shapes {
            let Some(visio) = shape.visio_id.as_deref() else { continue };
            shape_ids.insert(visio.to_string());
            let Some(own) = rows.get(visio) else { continue };
            if own.contains_key("BPMN_LabelOf") {
                continue;
            }
            if let Some(id) = own.get("BPMN_Id").filter(|id| !id.is_empty()) {
                out.entry(visio.to_string()).or_insert_with(|| id.clone());
            }
        }
        let mut connector_ids = HashSet::new();
        for connector in &page_data.connectors {
            let Some(visio) = connector.visio_id.as_deref() else { continue };
            connector_ids.insert(visio.to_string());
            if let Some(id) = rows.get(visio).and_then(|own| own.get("BPMN_Id")).filter(|id| !id.is_empty()) {
                out.entry(visio.to_string()).or_insert_with(|| id.clone());
            }
        }
        // a shape drawn by hand from the stencil has no BPMN_Id row until it is exported
        for visio in &shape_ids {
            out.entry(visio.clone()).or_insert_with(|| format!("Shape_{visio}"));
        }
        for visio in &connector_ids {
            out.entry(visio.clone()).or_insert_with(|| format!("Flow_{visio}"));
        }
        out
    }

    fn parse_exported(&self, exported: &BpmnExport) -> Result<Definitions, String> {
        let (defs, _report) = layoutcraft_bpmn::read(exported.text.as_bytes()).map_err(|e| e.to_string())?;
        Ok(defs)
    }

    /// The documentation and attribute picture of `page`, for the window and the MCP read tool.
    pub fn bpmn_docs_page(&self, page: usize) -> Result<DocsPage, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or_else(|| format!("no page {page}"))?;
        let meta = self.bpmn_meta();
        let rows = self.page_rows(page)?;
        let exported = match self.export_bpmn(page) {
            Ok(exported) => exported,
            Err(error) if error == NO_BPMN => {
                return Ok(DocsPage { page, page_name: page_data.name.clone(), processes: Vec::new(), elements: Vec::new(), attributes: meta.attributes });
            }
            Err(error) => return Err(error),
        };
        let defs = self.parse_exported(&exported)?;
        let shape_by_visio = self.element_ids_by_shape(page, &rows);
        let mut element_visio: HashMap<String, String> = HashMap::new();
        for (visio, id) in &shape_by_visio {
            element_visio.entry(id.clone()).or_insert_with(|| visio.clone());
        }
        let shape_ids: HashSet<String> = page_data.shapes.iter().filter_map(|shape| shape.visio_id.clone()).collect();
        let connector_ids: HashSet<String> = page_data.connectors.iter().filter_map(|connector| connector.visio_id.clone()).collect();
        let shape_of = |id: &str| element_visio.get(id).cloned().or_else(|| fallback_shape(id, &shape_ids, &connector_ids));

        let mut processes = Vec::new();
        let mut process_shape: HashMap<String, String> = HashMap::new();
        for collaboration in defs.collaborations() {
            for participant in &collaboration.participants {
                if let Some(process_ref) = &participant.process_ref {
                    if let Some(shape) = shape_of(&participant.id) {
                        process_shape.entry(process_ref.clone()).or_insert(shape);
                    }
                }
            }
        }
        for process in defs.processes() {
            let shape = process_shape.get(&process.id).cloned().or_else(|| shape_of(&process.id));
            let documentation = match meta.processes.get(&process.id) {
                Some(text) => text.clone(),
                None => join_docs(&process.common),
            };
            processes.push(DocsProcess {
                id: process.id.clone(),
                name: process.name.clone().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| process.id.clone()),
                shape,
                documentation,
            });
        }

        let mut elements = Vec::new();
        let mut seen = HashSet::new();
        for collaboration in defs.collaborations() {
            for participant in &collaboration.participants {
                if seen.insert(participant.id.clone()) {
                    let shape = shape_of(&participant.id);
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    elements.push(DocsElement {
                        id: participant.id.clone(),
                        shape,
                        name: participant.name.clone().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| participant.id.clone()),
                        kind: "participant".to_string(),
                        documentation: doc_from_rows(shape_rows, &participant.common),
                        attributes: attr_values(shape_rows, &meta.attributes, "participant"),
                    });
                }
            }
            for flow in &collaboration.message_flows {
                if seen.insert(flow.id.clone()) {
                    let shape = shape_of(&flow.id);
                    let shape_rows = shape.as_ref().and_then(|shape| rows.get(shape));
                    elements.push(DocsElement {
                        id: flow.id.clone(),
                        shape,
                        name: flow.name.clone().unwrap_or_else(|| flow.id.clone()),
                        kind: "messageFlow".to_string(),
                        documentation: doc_from_rows(shape_rows, &flow.common),
                        attributes: attr_values(shape_rows, &meta.attributes, "messageFlow"),
                    });
                }
            }
        }
        for process in defs.processes() {
            collect_content_docs(&process.content, &element_visio, &rows, &meta.attributes, &mut elements, &mut seen);
        }
        Ok(DocsPage { page, page_name: page_data.name.clone(), processes, elements, attributes: meta.attributes })
    }

    /// The documentation page as JSON (`DocsPage`), for the window and MCP.
    pub fn bpmn_docs_json(&self, page: usize) -> Result<String, String> {
        let page = self.bpmn_docs_page(page)?;
        serde_json::to_string(&page).map_err(|e| e.to_string())
    }

    /// Set (or clear) the documentation of a BPMN element (shape or connector) on `page`. `format` is `plain` or `html`; the stored
    /// row carries the HTML subset or plain text. ONE undo step; an empty text keeps an empty row so an imported file's own
    /// documentation does not come back on export.
    pub fn set_bpmn_element_documentation(&mut self, page: usize, shape_id: &str, content: &str, format: &str) -> Result<(), String> {
        let stored = documentation_storage(content, format)?;
        let docs = self.bpmn_docs_page(page)?;
        let element = docs.elements.iter().find(|element| element.shape.as_deref() == Some(shape_id)).ok_or_else(|| format!("shape {shape_id} is not a BPMN element on page {page}"))?;
        let current = self.shape_data(page, shape_id);
        let previous = current.get(DOC_ROW).cloned();
        if previous.as_deref() == Some(stored.as_str()) {
            return Ok(());
        }
        if stored.is_empty() && previous.is_none() {
            return Ok(());
        }
        let _ = element;
        // an existing row stays when cleared, so the empty value overrides documentation carried from an imported file
        if stored.is_empty() && previous.is_none() {
            return Ok(());
        }
        let row = json!({"name": DOC_ROW, "label": "Documentation", "value": stored, "prompt": "", "format": "", "type": 0, "invisible": true});
        self.edit(page, 17, &format!("{shape_id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)
    }

    /// Set (or clear) the process-level documentation of a process on `page`. `process_id` `None` means the first process of the
    /// page. Stored in the document metadata part (`bpmn-metadata.json`); ONE undo step.
    pub fn set_bpmn_process_documentation(&mut self, page: usize, process_id: Option<&str>, content: &str, format: &str) -> Result<(), String> {
        let stored = documentation_storage(content, format)?;
        let docs = self.bpmn_docs_page(page)?;
        let process = match process_id {
            Some(id) => docs.processes.iter().find(|process| process.id == id).ok_or_else(|| format!("page {page} has no BPMN process {id}"))?,
            None => docs.processes.first().ok_or_else(|| format!("page {page} has no BPMN process to document"))?,
        };
        let mut meta = self.bpmn_meta();
        let previous = meta.processes.get(&process.id).cloned();
        if previous.as_deref() == Some(stored.as_str()) {
            return Ok(());
        }
        if stored.is_empty() && previous.is_none() && process.documentation.trim().is_empty() {
            return Ok(());
        }
        meta.version = 1;
        meta.processes.insert(process.id.clone(), stored);
        self.write_bpmn_meta(&meta, true)
    }

    /// Apply several documentation and attribute-value edits on `page` as ONE undo step. `edits` is a JSON object:
    /// `{"processId": "...", "processDocumentation": "...", "processFormat": "plain"|"html", "shape": "...",
    ///   "elementDocumentation": "...", "elementFormat": "plain"|"html",
    ///   "values": [{"shape": "...", "attribute": "...", "value": ...}]}`. Each part is optional. Any refusal changes nothing.
    pub fn apply_bpmn_docs_edits(&mut self, page: usize, edits: &Value) -> Result<(), String> {
        let object = edits.as_object().ok_or("edits must be a JSON object")?;
        let depth = self.undo_depth();
        let result = (|| -> Result<(), String> {
            if let Some(documents) = object.get("documents").filter(|value| !value.is_null()) {
                let list = documents.as_array().ok_or("documents must be a list")?;
                for document in list {
                    let target = document.get("target").and_then(Value::as_str).ok_or("each document edit needs target \"process\" or \"element\"")?;
                    let text = document.get("text").and_then(Value::as_str).ok_or("each document edit needs text")?;
                    let format = document.get("format").and_then(Value::as_str).unwrap_or("plain");
                    match target {
                        "process" => {
                            let process_id = document.get("id").and_then(Value::as_str).filter(|id| !id.is_empty());
                            self.set_bpmn_process_documentation(page, process_id, text, format)?;
                        }
                        "element" => {
                            let shape = document.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()).ok_or("an element document edit needs the shape id as id")?;
                            self.set_bpmn_element_documentation(page, shape, text, format)?;
                        }
                        other => return Err(format!("unknown document target \"{other}\" (process or element)")),
                    }
                }
            }
            if let Some(text) = object.get("processDocumentation").filter(|value| !value.is_null()) {
                let text = text.as_str().ok_or("processDocumentation must be text")?;
                let format = object.get("processFormat").and_then(Value::as_str).unwrap_or("plain");
                let process_id = object.get("processId").and_then(Value::as_str).filter(|id| !id.is_empty());
                self.set_bpmn_process_documentation(page, process_id, text, format)?;
            }
            if let Some(text) = object.get("elementDocumentation").filter(|value| !value.is_null()) {
                let text = text.as_str().ok_or("elementDocumentation must be text")?;
                let format = object.get("elementFormat").and_then(Value::as_str).unwrap_or("plain");
                let shape = object.get("shape").and_then(Value::as_str).filter(|shape| !shape.is_empty()).ok_or("elementDocumentation needs the shape id")?;
                self.set_bpmn_element_documentation(page, shape, text, format)?;
            }
            if let Some(values) = object.get("values").filter(|value| !value.is_null()) {
                let list = values.as_array().ok_or("values must be a list")?;
                for item in list {
                    let shape = item.get("shape").and_then(Value::as_str).filter(|shape| !shape.is_empty()).ok_or("each value needs a shape id")?;
                    let attribute = item.get("attribute").and_then(Value::as_str).filter(|attribute| !attribute.is_empty()).ok_or("each value needs an attribute id or name")?;
                    let value = item.get("value").cloned().unwrap_or(Value::Null);
                    self.set_bpmn_attribute_value(page, shape, attribute, &value)?;
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.collapse_history(depth);
                Ok(())
            }
            Err(error) => {
                while self.undo_depth() > depth && self.undo().unwrap_or(false) {}
                Err(error)
            }
        }
    }

    /// Add or update an extended attribute definition from JSON (see `AttributeSchema::define`). ONE undo step. Existing values
    /// are checked against a changed definition before anything is written.
    pub fn define_bpmn_attribute(&mut self, definition: &Value) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let mut schema = meta.schema();
        let before = schema.attributes.clone();
        let def = schema.define(definition)?;
        // changing a definition must not leave an existing value invalid
        let changed = before.iter().find(|old| old.id == def.id).is_some_and(|old| old.kind != def.kind || old.options != def.options || old.min != def.min || old.max != def.max || old.columns != def.columns);
        if changed {
            let pages = self.document().map(|document| document.pages.len()).unwrap_or(0);
            let mut problems = Vec::new();
            for page in 0..pages {
                let rows = self.page_rows(page)?;
                let ids = self.element_ids_by_shape(page, &rows);
                for (visio, element_id) in &ids {
                    let Some(value) = rows.get(visio).and_then(|rows| rows.get(&def.row)).filter(|value| !value.is_empty()) else { continue };
                    // stored as text; table and multiChoice values are JSON text and parse back through validation
                    let parsed: Value = if matches!(def.kind, AttrType::Table | AttrType::MultiChoice) { serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.clone())) } else { Value::String(value.clone()) };
                    if let Err(error) = validate_attribute_value(&def, &parsed) {
                        problems.push(format!("{element_id} ({visio}): {error}"));
                    }
                }
            }
            if !problems.is_empty() {
                return Err(format!("the attribute \"{}\" has values that the new definition refuses: {}", def.name, problems.join("; ")));
            }
        }
        meta.version = 1;
        meta.attributes = schema.attributes;
        self.write_bpmn_meta(&meta, true)?;
        serde_json::to_string(&def).map_err(|e| e.to_string())
    }

    /// Remove an extended attribute definition and its value rows from every page, as ONE undo step. Returns its name.
    pub fn remove_bpmn_attribute(&mut self, key: &str) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let mut schema = meta.schema();
        let def = schema.remove(key)?;
        let depth = self.undo_depth();
        let result = (|| -> Result<(), String> {
            let pages = self.document().map(|document| document.pages.len()).unwrap_or(0);
            for page in 0..pages {
                let rows = self.page_rows(page)?;
                for (visio, own) in rows {
                    if own.get(&def.row).is_some() {
                        self.edit(page, 18, &format!("{visio}\n{}", def.row), 0.0, 0.0, 0.0, 0.0, 0)?;
                    }
                }
            }
            meta.version = 1;
            meta.attributes = schema.attributes;
            self.write_bpmn_meta(&meta, true)
        })();
        match result {
            Ok(()) => {
                self.collapse_history(depth);
                Ok(def.name)
            }
            Err(error) => {
                while self.undo_depth() > depth && self.undo().unwrap_or(false) {}
                Err(error)
            }
        }
    }

    /// Move an attribute `delta` places in the definition order. ONE undo step.
    pub fn move_bpmn_attribute(&mut self, key: &str, delta: i32) -> Result<(), String> {
        let mut meta = self.bpmn_meta();
        let mut schema = meta.schema();
        schema.move_def(key, delta)?;
        meta.version = 1;
        meta.attributes = schema.attributes;
        self.write_bpmn_meta(&meta, true)
    }

    /// Set (or clear) an extended attribute's value on a BPMN element (shape or connector) of `page`. The value is validated
    /// against its definition and stored in the Shape Data row the definition names. ONE undo step.
    pub fn set_bpmn_attribute_value(&mut self, page: usize, shape_id: &str, key: &str, value: &Value) -> Result<(), String> {
        let meta = self.bpmn_meta();
        let def = meta.schema().find(key).cloned().ok_or_else(|| format!("no attribute \"{key}\""))?;
        let docs = self.bpmn_docs_page(page)?;
        let element = docs.elements.iter().find(|element| element.shape.as_deref() == Some(shape_id)).ok_or_else(|| format!("shape {shape_id} is not a BPMN element on page {page}"))?;
        if !def.applies_to(&element.kind) {
            return Err(format!("the attribute \"{}\" does not apply to {} ({}); its element types are {}", def.name, element.kind, element.id, def.applies_to.join(", ")));
        }
        let stored = validate_attribute_value(&def, value)?;
        let current = self.shape_data(page, shape_id);
        let previous = current.get(&def.row).cloned();
        if previous.as_deref() == Some(stored.as_str()) {
            return Ok(());
        }
        if stored.is_empty() {
            if previous.is_none() {
                return Ok(());
            }
            return self.edit(page, 18, &format!("{shape_id}\n{}", def.row), 0.0, 0.0, 0.0, 0.0, 0);
        }
        let row = json!({"name": def.row, "label": def.name, "value": stored, "prompt": def.description, "format": "", "type": 0, "invisible": false});
        self.edit(page, 17, &format!("{shape_id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)
    }

    /// The attribute definitions as the exchange XML.
    pub fn export_bpmn_attributes_xml(&self) -> Result<String, String> {
        if self.document().is_none() {
            return Err("no document".to_string());
        }
        Ok(self.bpmn_meta().schema().to_xml())
    }

    /// Import attribute definitions from the exchange XML (or a Bizagi definitions document). `append` true adds to the definitions
    /// already in the drawing; false replaces them (existing value rows stay, and keep matching a definition that uses the same row).
    /// ONE undo step. Returns a JSON summary `{added, replaced, attributes: [names]}`.
    pub fn import_bpmn_attributes_xml(&mut self, bytes: &[u8], append: bool) -> Result<String, String> {
        let imported = AttributeSchema::from_xml(bytes)?;
        let imported_count = imported.attributes.len();
        let imported_names: Vec<String> = imported.attributes.iter().map(|def| def.name.clone()).collect();
        let mut meta = self.bpmn_meta();
        let mut schema = meta.schema();
        if append {
            for mut def in imported.attributes {
                if schema.attributes.iter().any(|known| known.name.eq_ignore_ascii_case(&def.name)) {
                    return Err(format!("an attribute named \"{}\" already exists; replace the definitions instead of appending", def.name));
                }
                if schema.attributes.iter().any(|known| known.id == def.id) || reserved_row(&def.row) || schema.attributes.iter().any(|known| known.row == def.row) {
                    let base_id = def.id.clone();
                    if schema.attributes.iter().any(|known| known.id == def.id) {
                        let mut id = base_id.clone();
                        let mut n = 2;
                        while schema.attributes.iter().any(|known| known.id == id) {
                            id = format!("{base_id}_{n}");
                            n += 1;
                        }
                        def.id = id;
                    }
                    def.row = schema.fresh_row_for(&def.id);
                }
                schema.attributes.push(def);
            }
        } else {
            schema = imported;
        }
        schema.validate()?;
        meta.version = 1;
        meta.attributes = schema.attributes;
        self.write_bpmn_meta(&meta, true)?;
        Ok(json!({"added": imported_count, "replaced": !append, "attributes": imported_names}).to_string())
    }
}

impl AttributeSchema {
    fn fresh_row_for(&self, id: &str) -> String {
        let base = format!("BPMN_Attr_{id}");
        if !reserved_row(&base) && !self.attributes.iter().any(|def| def.row == base) {
            return base;
        }
        for number in 2..100_000 {
            let row = format!("{base}_{number}");
            if !reserved_row(&row) && !self.attributes.iter().any(|def| def.row == row) {
                return row;
            }
        }
        base
    }
}

// -------------------------------------------------------------------------------------------------------------------------------
// Reading documentation and attributes from an imported model, and writing them into one being exported
// -------------------------------------------------------------------------------------------------------------------------------

/// The documentation rows an import puts on its drawn elements: `BPMN_Documentation` for every element that carries documentation
/// in the model, keyed by BPMN element id. Process documentation is stored in the metadata part instead (see `process_docs`).
pub(crate) fn documentation_rows(defs: &Definitions) -> HashMap<String, Vec<(&'static str, String)>> {
    let mut out: HashMap<String, Vec<(&'static str, String)>> = HashMap::new();
    fn put(common: &Common, id: &str, out: &mut HashMap<String, Vec<(&'static str, String)>>) {
        let docs = join_docs(common);
        if !docs.trim().is_empty() {
            out.entry(id.to_string()).or_default().push((DOC_ROW, docs));
        }
    }
    for collaboration in defs.collaborations() {
        put(&collaboration.common, &collaboration.id, &mut out);
        for participant in &collaboration.participants {
            put(&participant.common, &participant.id, &mut out);
        }
        for flow in &collaboration.message_flows {
            put(&flow.common, &flow.id, &mut out);
        }
        for artifact in &collaboration.artifacts {
            let (id, common) = match artifact {
                Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. } => (id, common),
            };
            put(common, id, &mut out);
        }
    }
    for process in defs.processes() {
        fn walk(content: &FlowContent, out: &mut HashMap<String, Vec<(&'static str, String)>>) {
            for set in &content.lane_sets {
                fn lanes(set: &LaneSet, out: &mut HashMap<String, Vec<(&'static str, String)>>) {
                    for lane in &set.lanes {
                        put(&lane.common, &lane.id, out);
                        if let Some(child) = &lane.child_lane_set {
                            lanes(child, out);
                        }
                    }
                }
                lanes(set, out);
            }
            for item in &content.items {
                match item {
                    FlowItem::Node(node) => {
                        put(&node.common, &node.id, out);
                        if let NodeKind::SubProcess(sub) = &node.kind {
                            walk(&sub.content, out);
                        }
                    }
                    FlowItem::Flow(flow) => put(&flow.common, &flow.id, out),
                    FlowItem::DataObject(object) => put(&object.common, &object.id, out),
                    FlowItem::DataObjectReference(reference) | FlowItem::DataStoreReference(reference) => put(&reference.common, &reference.id, out),
                    FlowItem::Artifact(artifact) => {
                        let (id, common) = match artifact {
                            Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. } => (id, common),
                        };
                        put(common, id, out);
                    }
                    FlowItem::Other(_) => {}
                }
            }
        }
        walk(&process.content, &mut out);
    }
    out
}

pub(crate) struct ImportedDocs {
    pub meta: BpmnMeta,
    /// Shape Data rows to draw on elements, by BPMN element id: attribute values from a `.bpmn` extension.
    pub rows: HashMap<String, Vec<(String, String)>>,
}

fn process_docs(defs: &Definitions) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for process in defs.processes() {
        let mut docs = join_docs(&process.common);
        if docs.trim().is_empty() {
            for collaboration in defs.collaborations() {
                if let Some(participant) = collaboration.participants.iter().find(|participant| participant.process_ref.as_deref() == Some(process.id.as_str())) {
                    docs = join_docs(&participant.common);
                    if !docs.trim().is_empty() {
                        break;
                    }
                }
            }
        }
        if !docs.trim().is_empty() {
            out.insert(process.id.clone(), docs);
        }
    }
    out
}

fn bizagi_selector(raw: &str) -> Option<&'static str> {
    let key = raw.trim();
    let mapped = match key {
        "AbstractTask" | "Task" => "anyTask",
        "AbstractActivity" | "Activity" => "anyActivity",
        "AbstractEvent" | "Event" => "anyEvent",
        "AbstractGateway" | "Gateway" => "anyGateway",
        "DataObject" | "DataStore" | "DataStoreReference" => "anyData",
        "Artifact" | "TextAnnotation" | "Group" => "anyArtifact",
        "Pool" | "Participant" => "pool",
        "Lane" => "lane",
        "SequenceFlow" => "sequenceFlow",
        "MessageFlow" => "messageFlow",
        "Association" => "association",
        "SubProcess" => "subProcess",
        "AdHocSubProcess" => "adHocSubProcess",
        "Transaction" => "transaction",
        "CallActivity" | "ReusableSubProcess" => "callActivity",
        "UserTask" => "userTask",
        "ServiceTask" => "serviceTask",
        "SendTask" => "sendTask",
        "ReceiveTask" => "receiveTask",
        "ManualTask" => "manualTask",
        "ScriptTask" => "scriptTask",
        "BusinessRuleTask" => "businessRuleTask",
        "StartEvent" => "startEvent",
        "EndEvent" => "endEvent",
        "IntermediateCatchEvent" => "intermediateCatchEvent",
        "IntermediateThrowEvent" => "intermediateThrowEvent",
        "BoundaryEvent" => "boundaryEvent",
        "ExclusiveGateway" => "exclusiveGateway",
        "InclusiveGateway" => "inclusiveGateway",
        "ParallelGateway" => "parallelGateway",
        "EventBasedGateway" => "eventBasedGateway",
        "ComplexGateway" => "complexGateway",
        _ => "",
    };
    if !mapped.is_empty() {
        return Some(mapped);
    }
    if valid_selector(key) {
        return Some(match key {
            "task" => "task",
            _ => CONCRETE_TYPES.iter().copied().find(|known| known.eq_ignore_ascii_case(key)).or(SELECTORS.iter().copied().find(|known| known.eq_ignore_ascii_case(key)))?,
        });
    }
    None
}

fn bizagi_attr_type(kind: &str) -> Result<AttrType, String> {
    let key = kind.trim().to_ascii_lowercase();
    match key.as_str() {
        "longtext" | "text" | "textarea" | "textbox" => {
            if key == "text" || key == "textbox" {
                Ok(AttrType::Text)
            } else {
                Ok(AttrType::LongText)
            }
        }
        "number" | "integer" | "int" | "double" | "float" | "decimal" | "currency" => Ok(AttrType::Number),
        "date" | "datetime" => Ok(AttrType::Date),
        "combo" | "radio" | "singleselection" => Ok(AttrType::Choice),
        "multipleselection" | "checkboxes" => Ok(AttrType::MultiChoice),
        "url" | "link" => Ok(AttrType::Url),
        "filelinked" | "fileembedded" => Ok(AttrType::File),
        "table" => Ok(AttrType::Table),
        "image" => Err("Image attributes are not imported (the type is not supported)".to_string()),
        other => Err(format!("the Bizagi attribute type \"{other}\" is not supported")),
    }
}

fn bizagi_columns(raw: &[layoutcraft_bpmn::bizagi::RawAttributeColumn], notes: &mut Vec<String>, name: &str) -> Vec<AttrColumn> {
    raw.iter()
        .filter_map(|column| {
            let kind = match ColumnType::parse(&column.kind) {
                Ok(kind) => kind,
                Err(error) => {
                    notes.push(format!("The table column \"{}\" of the attribute \"{name}\" uses text instead: {error}.", column.name));
                    ColumnType::Text
                }
            };
            Some(AttrColumn { name: column.name.trim().to_string(), kind, options: column.options.iter().map(|option| option.trim().to_string()).filter(|option| !option.is_empty()).collect() })
        })
        .collect()
}

fn raw_to_def(raw: &layoutcraft_bpmn::bizagi::RawAttributeDef, schema: &AttributeSchema, notes: &mut Vec<String>) -> Option<AttributeDef> {
    let kind = match bizagi_attr_type(&raw.kind) {
        Ok(kind) => kind,
        Err(error) => {
            notes.push(format!("The Bizagi attribute \"{}\" was not imported as an extended attribute: {error}. Its value rows stay as Shape Data.", raw.name));
            return None;
        }
    };
    let name = raw.name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let (id, row) = if layoutcraft_vsdx::writer::valid_data_name(&name) && !reserved_row(&name) && !schema.attributes.iter().any(|other| other.id == name || other.row == name) {
        (name.clone(), name.clone())
    } else {
        let mut id = String::new();
        for number in 1..100_000 {
            let candidate = format!("attr_{number}");
            if !schema.attributes.iter().any(|other| other.id == candidate) {
                id = candidate;
                break;
            }
        }
        let row = {
            let base = format!("BPMN_Attr_{id}");
            if !reserved_row(&base) && !schema.attributes.iter().any(|other| other.row == base) {
                base
            } else {
                format!("{base}_2")
            }
        };
        (id, row)
    };
    let mut applies_to: Vec<String> = Vec::new();
    for selector in &raw.applies_to {
        if let Some(mapped) = bizagi_selector(selector) {
            if !applies_to.iter().any(|known| known == mapped) {
                applies_to.push(mapped.to_string());
            }
        } else if !selector.trim().is_empty() {
            notes.push(format!("The element type \"{selector}\" of the Bizagi attribute \"{name}\" is not known; the attribute was shared with all elements there."));
        }
    }
    if applies_to.is_empty() {
        applies_to.push("all".to_string());
    }
    let mut def = AttributeDef {
        id,
        name: name.clone(),
        row,
        description: raw.description.trim().to_string(),
        kind,
        options: raw.options.iter().map(|option| option.trim().to_string()).filter(|option| !option.is_empty()).collect(),
        min: None,
        max: None,
        columns: if kind == AttrType::Table { bizagi_columns(&raw.columns, notes, &name) } else { Vec::new() },
        applies_to,
    };
    // Bizagi writes a table attribute as Table with its columns; a choice without options cannot be validated, so it becomes text
    if matches!(kind, AttrType::Choice | AttrType::MultiChoice) && def.options.is_empty() {
        notes.push(format!("The choice attribute \"{name}\" has no options in the file; it is imported as text."));
        def.kind = AttrType::Text;
    }
    if def.kind == AttrType::Table && def.columns.is_empty() {
        notes.push(format!("The table attribute \"{name}\" has no columns in the file; it is imported as long text."));
        def.kind = AttrType::LongText;
        def.columns.clear();
    }
    if let Err(error) = def.validate() {
        notes.push(format!("The Bizagi attribute \"{name}\" was not imported: {error}."));
        return None;
    }
    Some(def)
}

/// Attribute definitions of a `.bpm` file (from `Documentation/*.xml`), mapped to LayoutCraft's attribute types. Notes name what was
/// skipped or changed; the legacy value rows of the `.bpm` reader stay on the shapes.
pub(crate) fn meta_from_bpm(defs: &Definitions, raw: Vec<layoutcraft_bpmn::bizagi::RawAttributeDef>, notes: &mut Vec<String>) -> BpmnMeta {
    let mut meta = BpmnMeta { version: 1, processes: process_docs(defs), ..Default::default() };
    let mut schema = AttributeSchema::default();
    for item in &raw {
        if schema.attributes.iter().any(|known| known.name.eq_ignore_ascii_case(item.name.trim())) {
            notes.push(format!("The Bizagi attribute \"{}\" is defined more than once; the later definition was ignored.", item.name.trim()));
            continue;
        }
        if let Some(def) = raw_to_def(item, &schema, notes) {
            schema.attributes.push(def);
        }
    }
    meta.attributes = schema.attributes;
    meta
}

fn parse_our_definition(element: &Element) -> Option<AttributeDef> {
    let attr = |name: &str| element.attr(name).map(str::to_string);
    let name = attr("name")?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let id = attr("id").filter(|id| !id.is_empty()).unwrap_or_else(|| name.clone());
    let kind = AttrType::parse(attr("type").as_deref().unwrap_or("text")).ok()?;
    let mut def = AttributeDef {
        id: id.clone(),
        name,
        row: attr("row").unwrap_or_else(|| format!("BPMN_Attr_{id}")),
        description: String::new(),
        kind,
        options: Vec::new(),
        min: attr("min").and_then(|value| value.parse::<f64>().ok()),
        max: attr("max").and_then(|value| value.parse::<f64>().ok()),
        columns: Vec::new(),
        applies_to: Vec::new(),
    };
    for child in element.elements() {
        match child.name.local.as_str() {
            "description" => def.description = child.text().trim().to_string(),
            "options" => {
                for option in child.elements() {
                    let text = option.text().trim().to_string();
                    if !text.is_empty() {
                        def.options.push(text);
                    }
                }
            }
            "columns" => {
                for column in child.elements() {
                    let column_name = column.attr("name").unwrap_or("").trim().to_string();
                    let column_kind = ColumnType::parse(column.attr("type").unwrap_or("text")).unwrap_or(ColumnType::Text);
                    let mut options = Vec::new();
                    for part in column.elements().filter(|part| part.name.local == "options") {
                        for option in part.elements() {
                            let text = option.text().trim().to_string();
                            if !text.is_empty() {
                                options.push(text);
                            }
                        }
                    }
                    def.columns.push(AttrColumn { name: column_name, kind: column_kind, options });
                }
            }
            "appliesTo" => {
                for item in child.elements() {
                    let text = item.text().trim().to_string();
                    if !text.is_empty() && valid_selector(&text) {
                        def.applies_to.push(text);
                    }
                }
            }
            _ => {}
        }
    }
    if def.applies_to.is_empty() {
        def.applies_to.push("all".to_string());
    }
    def.validate().ok()?;
    Some(def)
}

fn parse_bizagi_definition(element: &Element) -> Option<layoutcraft_bpmn::bizagi::RawAttributeDef> {
    let name = element.elements().find(|child| child.name.local == "Name").map(|child| child.text().trim().to_string()).unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let kind = element.attr("Type").unwrap_or("").to_string();
    let description = element.elements().find(|child| child.name.local == "Description").map(|child| child.text().trim().to_string()).unwrap_or_default();
    let options: Vec<String> = element
        .elements()
        .find(|child| child.name.local == "Options")
        .map(|parent| {
            parent
                .elements()
                .filter_map(|option| {
                    let text = option.text().trim().to_string();
                    if !text.is_empty() {
                        Some(text)
                    } else {
                        option.attr("Value").or_else(|| option.attr("Name")).map(str::to_string)
                    }
                })
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let columns = element
        .elements()
        .find(|child| child.name.local == "TableColumns")
        .map(|parent| {
            parent
                .elements()
                .filter_map(|column| {
                    let name = column.attr("Name").map(str::to_string).or_else(|| column.elements().find(|x| x.name.local == "Name").map(|x| x.text().trim().to_string()))?;
                    let kind = column.attr("Type").map(str::to_string).or_else(|| column.elements().find(|x| x.name.local == "Type").map(|x| x.text().trim().to_string())).unwrap_or_default();
                    let options = column
                        .elements()
                        .find(|x| x.name.local == "Options")
                        .map(|parent| parent.elements().filter_map(|option| { let text = option.text().trim().to_string(); if !text.is_empty() { Some(text) } else { option.attr("Value").or_else(|| option.attr("Name")).map(str::to_string) } }).filter(|text| !text.is_empty()).collect())
                        .unwrap_or_default();
                    Some(layoutcraft_bpmn::bizagi::RawAttributeColumn { name, kind, options })
                })
                .collect()
        })
        .unwrap_or_default();
    let applies_to = element
        .elements()
        .find(|child| child.name.local == "ElementTypes")
        .map(|parent| parent.elements().filter_map(|item| item.attr("Type").map(str::to_string).or_else(|| { let text = item.text().trim().to_string(); (!text.is_empty()).then_some(text) })).collect())
        .unwrap_or_default();
    Some(layoutcraft_bpmn::bizagi::RawAttributeDef { name, kind, description, options, columns, applies_to })
}

fn strip_bizagi_attr_children(element: &mut Element) {
    element.children.retain(|node| match node {
        layoutcraft_bpmn::xml::Node::Element(child) => !matches!(child.name.local.as_str(), "BizagiExtendedAttributeDefinitions" | "BizagiExtendedAttributeValues" | "BizagiExtendedAttributeOrders"),
        _ => true,
    });
}

fn strip_our_attr_children(common: &mut Common) {
    common.extension.retain(|element| !matches!(element.name.local.as_str(), "AttributeDefinitions" | "AttributeValues"));
    for element in &mut common.extension {
        if element.name.local == "BizagiExtensions" {
            strip_bizagi_attr_children(element);
        }
    }
    common.extension.retain(|element| element.name.local != "BizagiExtensions" || element.elements().next().is_some());
}

fn value_text(value: &Element) -> String {
    let text = value.text();
    if !text.trim().is_empty() {
        return text.trim().to_string();
    }
    for local in ["value", "Content", "DisplayName"] {
        if let Some(child) = value.elements().find(|child| child.name.local == local) {
            let text = child.text().trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

/// Read our own and Bizagi's extension attributes and the documentation from a BPMN model, and strip those extension nodes so a
/// re-export writes the current metadata instead of the old copy.
pub(crate) fn extract_from_defs(defs: &mut Definitions, notes: &mut Vec<String>) -> ImportedDocs {
    let mut meta = BpmnMeta { version: 1, processes: process_docs(defs), ..Default::default() };
    let mut schema = AttributeSchema::default();
    let mut bizagi_rows: HashMap<String, (String, AttrType)> = HashMap::new();
    let mut rows: HashMap<String, Vec<(String, String)>> = HashMap::new();

    // our own definitions on definitions, and on the roots (Bizagi writes its definitions on the collaboration)
    let mut our_defs: Vec<AttributeDef> = Vec::new();
    let mut bizagi_defs: Vec<Element> = Vec::new();
    let mut scan = |extensions: &[Element]| {
        for element in extensions {
            match element.name.local.as_str() {
                "AttributeDefinitions" => our_defs.extend(element.elements().filter(|item| item.name.local == "Attribute").filter_map(parse_our_definition)),
                "BizagiExtensions" => {
                    if let Some(parent) = element.elements().find(|child| child.name.local == "BizagiExtendedAttributeDefinitions") {
                        bizagi_defs.extend(parent.elements().filter(|child| child.name.local == "BizagiExtendedAttributeDefinition").cloned());
                    }
                }
                _ => {}
            }
        }
    };
    scan(&defs.common.extension);
    for root in &defs.roots {
        match root {
            Root::Process(process) => scan(&process.common.extension),
            Root::Collaboration(collaboration) => scan(&collaboration.common.extension),
            Root::Simple(_, simple) => scan(&simple.common.extension),
            Root::Other(_) => {}
        }
    }
    for def in our_defs {
        if schema.attributes.iter().any(|known| known.id == def.id || known.name.eq_ignore_ascii_case(&def.name) || known.row == def.row) {
            notes.push(format!("A definition of the attribute \"{}\" in the file repeats an earlier one and was ignored.", def.name));
            continue;
        }
        schema.attributes.push(def);
    }
    for element in bizagi_defs {
        let Some(raw) = parse_bizagi_definition(&element) else { continue };
        let bizagi_id = element.attr("Id").unwrap_or("").to_string();
        if schema.attributes.iter().any(|known| known.name.eq_ignore_ascii_case(raw.name.trim())) {
            notes.push(format!("The Bizagi attribute \"{}\" is defined more than once; the later definition was ignored.", raw.name.trim()));
            continue;
        }
        if let Some(def) = raw_to_def(&raw, &schema, notes) {
            let row = def.row.clone();
            let kind = def.kind;
            schema.attributes.push(def);
            if !bizagi_id.is_empty() {
                bizagi_rows.insert(bizagi_id, (row, kind));
            }
        }
    }

    // collect our values and the Bizagi values attached to elements
    fn visit(common: &mut Common, id: &str, defs: &AttributeSchema, bizagi_rows: &HashMap<String, (String, AttrType)>, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) {
        for extension in &common.extension {
            if extension.name.local == "AttributeValues" {
                for value in extension.elements() {
                    let key = value.attr("id").or_else(|| value.attr("name")).unwrap_or("");
                    let Some(def) = defs.find(key) else {
                        notes.push(format!("A value of the unknown attribute \"{key}\" on {id} was ignored."));
                        continue;
                    };
                    let text = value_text(value);
                    if !text.is_empty() {
                        rows.entry(id.to_string()).or_default().push((def.row.clone(), text));
                    }
                }
            } else if extension.name.local == "BizagiExtensions" {
                if let Some(parent) = extension.elements().find(|child| child.name.local == "BizagiExtendedAttributeValues") {
                    for value in parent.elements().filter(|child| child.name.local == "BizagiExtendedAttributeValue") {
                        let bizagi_id = value.attr("Id").unwrap_or("");
                        let Some((row, kind)) = bizagi_rows.get(bizagi_id) else { continue };
                        let raw = value_text(value);
                        if raw.is_empty() {
                            continue;
                        }
                        let stored = if *kind == AttrType::LongText { documentation_storage_imported(&raw) } else { DocText::from_html(&raw).plain_text() };
                        rows.entry(id.to_string()).or_default().push((row.clone(), stored));
                    }
                }
            }
        }
        strip_our_attr_children(common);
    }
    visit(&mut defs.common, "", &schema, &bizagi_rows, &mut rows, notes);
    for collaboration in &mut defs.collaborations() {
        // roots are stored in `defs.roots`; this loop is replaced by the root walk below
        let _ = collaboration;
    }
    for root in &mut defs.roots {
        match root {
            Root::Process(process) => {
                fn walk(content: &mut FlowContent, defs: &AttributeSchema, bizagi_rows: &HashMap<String, (String, AttrType)>, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) {
                    for set in &mut content.lane_sets {
                        fn lanes(set: &mut LaneSet, defs: &AttributeSchema, bizagi_rows: &HashMap<String, (String, AttrType)>, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) {
                            for lane in &mut set.lanes {
                                let id = lane.id.clone();
                                visit(&mut lane.common, &id, defs, bizagi_rows, rows, notes);
                                if let Some(child) = &mut lane.child_lane_set {
                                    lanes(child, defs, bizagi_rows, rows, notes);
                                }
                            }
                        }
                        lanes(set, defs, bizagi_rows, rows, notes);
                    }
                    for item in &mut content.items {
                        match item {
                            FlowItem::Node(node) => {
                                let id = node.id.clone();
                                visit(&mut node.common, &id, defs, bizagi_rows, rows, notes);
                                if let NodeKind::SubProcess(sub) = &mut node.kind {
                                    walk(&mut sub.content, defs, bizagi_rows, rows, notes);
                                }
                            }
                            FlowItem::Flow(flow) => {
                                let id = flow.id.clone();
                                visit(&mut flow.common, &id, defs, bizagi_rows, rows, notes);
                            }
                            FlowItem::DataObject(object) => {
                                let id = object.id.clone();
                                visit(&mut object.common, &id, defs, bizagi_rows, rows, notes);
                            }
                            FlowItem::DataObjectReference(reference) | FlowItem::DataStoreReference(reference) => {
                                let id = reference.id.clone();
                                visit(&mut reference.common, &id, defs, bizagi_rows, rows, notes);
                            }
                            FlowItem::Artifact(artifact) => {
                                let (id, common) = match artifact {
                                    Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. } => (id.clone(), common),
                                };
                                visit(common, &id, defs, bizagi_rows, rows, notes);
                            }
                            FlowItem::Other(_) => {}
                        }
                    }
                }
                let id = process.id.clone();
                visit(&mut process.common, &id, &schema, &bizagi_rows, &mut rows, notes);
                walk(&mut process.content, &schema, &bizagi_rows, &mut rows, notes);
            }
            Root::Collaboration(collaboration) => {
                let id = collaboration.id.clone();
                visit(&mut collaboration.common, &id, &schema, &bizagi_rows, &mut rows, notes);
                for participant in &mut collaboration.participants {
                    let id = participant.id.clone();
                    visit(&mut participant.common, &id, &schema, &bizagi_rows, &mut rows, notes);
                }
                for flow in &mut collaboration.message_flows {
                    let id = flow.id.clone();
                    visit(&mut flow.common, &id, &schema, &bizagi_rows, &mut rows, notes);
                }
                for artifact in &mut collaboration.artifacts {
                    let (id, common) = match artifact {
                        Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. } => (id.clone(), common),
                    };
                    visit(common, &id, &schema, &bizagi_rows, &mut rows, notes);
                }
            }
            Root::Simple(_, simple) => {
                let id = simple.id.clone();
                visit(&mut simple.common, &id, &schema, &bizagi_rows, &mut rows, notes);
            }
            Root::Other(_) => {}
        }
    }
    meta.attributes = schema.attributes;
    crate::bpmn_performers_engine::extract_performers(defs, &mut meta, &mut rows, notes);
    // values collected for elements not in the page are harmless: the importer only draws what it finds
    ImportedDocs { meta, rows }
}

fn docs_from_stored(stored: &str) -> Vec<Documentation> {
    if stored.trim().is_empty() {
        Vec::new()
    } else {
        vec![Documentation { id: None, text_format: None, text: stored.to_string() }]
    }
}

fn our_el(local: &str) -> Element {
    let mut element = Element::new(META_NS, local);
    element.name.prefix = Some(META_PREFIX.to_string());
    element
}

fn push_attr(parent: &mut Element, local: &str, value: &str) {
    parent.set_attr(local, value);
}

fn definitions_element(defs: &[AttributeDef]) -> Element {
    let mut root = our_el("AttributeDefinitions");
    for def in defs {
        let mut element = our_el("Attribute");
        push_attr(&mut element, "id", &def.id);
        push_attr(&mut element, "name", def.name.trim());
        push_attr(&mut element, "type", def.kind.as_str());
        push_attr(&mut element, "row", &def.row);
        if let Some(min) = def.min {
            push_attr(&mut element, "min", &number_text(min));
        }
        if let Some(max) = def.max {
            push_attr(&mut element, "max", &number_text(max));
        }
        if !def.description.is_empty() {
            element.children.push(layoutcraft_bpmn::xml::Node::Element(Element::with_text(META_NS, "description", &def.description)));
        }
        if !def.options.is_empty() {
            let mut options = our_el("options");
            for option in &def.options {
                options.children.push(layoutcraft_bpmn::xml::Node::Element(Element::with_text(META_NS, "option", option.trim())));
            }
            element.children.push(layoutcraft_bpmn::xml::Node::Element(options));
        }
        if !def.columns.is_empty() {
            let mut columns = our_el("columns");
            for column in &def.columns {
                let mut child = our_el("column");
                child.set_attr("name", column.name.trim());
                child.set_attr("type", column.kind.as_str());
                if !column.options.is_empty() {
                    let mut options = our_el("options");
                    for option in &column.options {
                        options.children.push(layoutcraft_bpmn::xml::Node::Element(Element::with_text(META_NS, "option", option.trim())));
                    }
                    child.children.push(layoutcraft_bpmn::xml::Node::Element(options));
                }
                columns.children.push(layoutcraft_bpmn::xml::Node::Element(child));
            }
            element.children.push(layoutcraft_bpmn::xml::Node::Element(columns));
        }
        let mut applies = our_el("appliesTo");
        for selector in &def.applies_to {
            applies.children.push(layoutcraft_bpmn::xml::Node::Element(Element::with_text(META_NS, "type", selector)));
        }
        element.children.push(layoutcraft_bpmn::xml::Node::Element(applies));
        root.children.push(layoutcraft_bpmn::xml::Node::Element(element));
    }
    root
}

fn values_element(defs: &[AttributeDef], kind: &str, rows: &HashMap<String, String>) -> Option<Element> {
    let mut values = Vec::new();
    for def in defs.iter().filter(|def| def.applies_to(kind)) {
        let Some(value) = rows.get(&def.row).filter(|value| !value.is_empty()) else { continue };
        let mut element = our_el("Attribute");
        element.set_attr("id", &def.id);
        element.set_attr("name", def.name.trim());
        element.set_attr("row", &def.row);
        let mut child = Element::with_text(META_NS, "value", value);
        child.name.prefix = Some(META_PREFIX.to_string());
        element.children.push(layoutcraft_bpmn::xml::Node::Element(child));
        values.push(element);
    }
    if values.is_empty() {
        return None;
    }
    let mut root = our_el("AttributeValues");
    root.children.extend(values.into_iter().map(layoutcraft_bpmn::xml::Node::Element));
    Some(root)
}

fn apply_element_docs_and_attributes(common: &mut Common, id: &str, kind: &str, meta: &BpmnMeta, all_rows: &HashMap<String, HashMap<String, String>>) {
    let shape_rows = all_rows.get(id);
    if let Some(value) = shape_rows.and_then(|rows| rows.get(DOC_ROW)) {
        common.documentation = docs_from_stored(value);
    }
    strip_our_attr_children(common);
    if !meta.attributes.is_empty() {
        if let Some(rows) = shape_rows {
            if let Some(element) = values_element(&meta.attributes, kind, rows) {
                // replace an existing AttributesValues of this export (there should be none after strip)
                common.extension.retain(|known| known.name.local != "AttributeValues");
                common.extension.push(element);
            }
        }
    }
}

/// Put the documentation and attributes of the drawing into the BPMN model being exported. Element documentation is the
/// `BPMN_Documentation` row; process documentation and definitions come from the metadata part. The extension nodes carry the
/// definitions (on definitions) and values (on elements) in our own namespace, which other BPMN tools ignore and keep.
pub(crate) fn apply_docs_and_attributes(defs: &mut Definitions, meta: &BpmnMeta, all_rows: &HashMap<String, HashMap<String, String>>) {
    // process documentation
    for root in &mut defs.roots {
        if let Root::Process(process) = root {
            if let Some(text) = meta.processes.get(&process.id) {
                process.common.documentation = docs_from_stored(text);
            }
        }
    }
    defs.common.extension.retain(|element| element.name.local != "AttributeDefinitions" && element.name.local != "AttributeValues");
    for element in &mut defs.common.extension {
        if element.name.local == "BizagiExtensions" {
            strip_bizagi_attr_children(element);
        }
    }
    strip_our_attr_children(&mut defs.common);
    if !meta.attributes.is_empty() {
        defs.common.extension.push(definitions_element(&meta.attributes));
    }
    for root in &mut defs.roots {
        match root {
            Root::Process(process) => {
                let process_id = process.id.clone();
                apply_element_docs_and_attributes(&mut process.common, &process_id, "process", meta, all_rows);
                fn walk(content: &mut FlowContent, meta: &BpmnMeta, all_rows: &HashMap<String, HashMap<String, String>>) {
                    for set in &mut content.lane_sets {
                        fn lanes(set: &mut LaneSet, meta: &BpmnMeta, all_rows: &HashMap<String, HashMap<String, String>>) {
                            for lane in &mut set.lanes {
                                let id = lane.id.clone();
                                apply_element_docs_and_attributes(&mut lane.common, &id, "lane", meta, all_rows);
                                if let Some(child) = &mut lane.child_lane_set {
                                    lanes(child, meta, all_rows);
                                }
                            }
                        }
                        lanes(set, meta, all_rows);
                    }
                    for item in &mut content.items {
                        match item {
                            FlowItem::Node(node) => {
                                let id = node.id.clone();
                                let kind = node_type(node);
                                apply_element_docs_and_attributes(&mut node.common, &id, &kind, meta, all_rows);
                                if let NodeKind::SubProcess(sub) = &mut node.kind {
                                    walk(&mut sub.content, meta, all_rows);
                                }
                            }
                            FlowItem::Flow(flow) => {
                                let id = flow.id.clone();
                                apply_element_docs_and_attributes(&mut flow.common, &id, "sequenceFlow", meta, all_rows);
                            }
                            FlowItem::DataObject(object) => {
                                let id = object.id.clone();
                                apply_element_docs_and_attributes(&mut object.common, &id, "dataObject", meta, all_rows);
                            }
                            FlowItem::DataObjectReference(reference) => {
                                let id = reference.id.clone();
                                apply_element_docs_and_attributes(&mut reference.common, &id, "dataObjectReference", meta, all_rows);
                            }
                            FlowItem::DataStoreReference(reference) => {
                                let id = reference.id.clone();
                                apply_element_docs_and_attributes(&mut reference.common, &id, "dataStoreReference", meta, all_rows);
                            }
                            FlowItem::Artifact(artifact) => {
                                let (id, kind, common) = match artifact {
                                    Artifact::TextAnnotation { id, common, .. } => (id.clone(), "textAnnotation", common),
                                    Artifact::Association { id, common, .. } => (id.clone(), "association", common),
                                    Artifact::Group { id, common, .. } => (id.clone(), "group", common),
                                };
                                apply_element_docs_and_attributes(common, &id, kind, meta, all_rows);
                            }
                            FlowItem::Other(_) => {}
                        }
                    }
                }
                walk(&mut process.content, meta, all_rows);
            }
            Root::Collaboration(collaboration) => {
                let id = collaboration.id.clone();
                apply_element_docs_and_attributes(&mut collaboration.common, &id, "collaboration", meta, all_rows);
                for participant in &mut collaboration.participants {
                    let id = participant.id.clone();
                    apply_element_docs_and_attributes(&mut participant.common, &id, "participant", meta, all_rows);
                }
                for flow in &mut collaboration.message_flows {
                    let id = flow.id.clone();
                    apply_element_docs_and_attributes(&mut flow.common, &id, "messageFlow", meta, all_rows);
                }
                for artifact in &mut collaboration.artifacts {
                    let (id, kind, common) = match artifact {
                        Artifact::TextAnnotation { id, common, .. } => (id.clone(), "textAnnotation", common),
                        Artifact::Association { id, common, .. } => (id.clone(), "association", common),
                        Artifact::Group { id, common, .. } => (id.clone(), "group", common),
                    };
                    apply_element_docs_and_attributes(common, &id, kind, meta, all_rows);
                }
            }
            Root::Simple(_, simple) => {
                let id = simple.id.clone();
                apply_element_docs_and_attributes(&mut simple.common, &id, "simple", meta, all_rows);
            }
            Root::Other(_) => {}
        }
    }
}
