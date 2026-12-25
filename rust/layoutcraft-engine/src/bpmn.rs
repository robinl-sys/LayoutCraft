//! BPMN 2.0 files drawn as pages (docs/72-bpmn.md). `import_bpmn` reads a `.bpmn` file with `layoutcraft-bpmn` and draws it with the masters of the
//! shipped BPMN stencil; every drawn element carries Shape Data rows (`BPMN_Id`, `BPMN_Type`) so that the page can be written back as a `.bpmn` file
//! (`export_bpmn`). What the reader repaired or did not understand, and what the drawing cannot show, is returned as `losses`, never dropped silently.
//!
//! Without a diagram in the file the elements are laid out in layers, left to right; with one, the bounds of the diagram shapes are used. The routes
//! of connectors are not taken from the file: a connector is glued to its two shapes and routed like any other connector of the editor.
use std::collections::{BTreeMap, HashMap, HashSet};

use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::notation::{self, DataKind, Spec};
use layoutcraft_bpmn::xml::{Attr, Element, Name};
use layoutcraft_bpmn::{FindingKind, Report};
use serde_json::{json, Value};

use crate::bpmn_docs::{attribute_html, attribute_plain_text, documentation_plain, render_documentation_html, AttributeDef};
use crate::bpmn_performers::{PerformerDef, PerformerKind};
use crate::Engine;

const PX: f64 = 96.0;
const MARGIN_IN: f64 = 0.6;

/// What an import made.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnImport {
    /// The first page the import made (always 0 for a new drawing).
    pub page: usize,
    /// How many pages were made (one for each diagram of the file, or one when it has none).
    pub pages: usize,
    pub shapes: usize,
    pub connectors: usize,
    /// What the reader repaired or did not understand and what the drawing cannot show: for the person.
    pub losses: Vec<String>,
}

impl BpmnImport {
    pub fn to_json(&self) -> Value {
        json!({"page": self.page, "pages": self.pages, "shapes": self.shapes, "connectors": self.connectors, "losses": self.losses})
    }
}

/// The model of the file a drawing was made from, and the ids of what was drawn of it. An export merges back what the page cannot say
/// (conditions, timer values, message references, extension content) and carries what was never drawn; what was drawn and then deleted from the
/// page stays deleted.
pub(crate) struct BpmnSource {
    defs: Definitions,
    /// The elements drawn on each page the file was imported onto; an export of one page treats the other pages' elements as
    /// not drawn on that page, so the source model keeps them (docs/85-bpmn-multipage.md).
    pages: Vec<HashSet<String>>,
}

/// One thing to draw: a shape in pixels, y down, absolute on the page.
struct Item {
    id: String,
    type_name: String,
    spec: Spec,
    rect: (f64, f64, f64, f64),
    name: String,
    /// The label sits in its own text shape (events, gateways, data) at this place when the file gives one.
    label_rect: Option<(f64, f64, f64, f64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkKind {
    Sequence,
    Message,
    Association,
    DataAssociation,
}

struct Link {
    id: String,
    kind: LinkKind,
    /// The id of the element at each end (a shape's `BPMN` id).
    from: String,
    to: String,
    name: String,
}

/// Where the elements and diagrams of an import landed: element id to (page, shape), shown element id to (page, page name).
#[derive(Default)]
struct Landed {
    shapes: HashMap<String, (usize, String)>,
    pages: HashMap<String, (usize, String)>,
}

/// (element, what it leads to) for every sub-process (its own content) and call activity (the process it calls).
fn drill_targets(content: &FlowContent, leads: &mut Vec<(String, String)>) {
    for node in content.nodes() {
        match &node.kind {
            NodeKind::SubProcess(sub) => {
                leads.push((node.id.clone(), node.id.clone()));
                drill_targets(&sub.content, leads);
            }
            NodeKind::CallActivity { called_element: Some(called), .. } => leads.push((node.id.clone(), called.clone())),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Plan {
    /// The element the diagram page shows (`BPMNPlane` `bpmnElement`).
    shows: Option<String>,
    items: Vec<Item>,
    links: Vec<Link>,
    notes: Vec<String>,
    /// Shape Data rows (beyond the id and type) of an element or connection, by BPMN id: what a person can read and edit on the page.
    details: HashMap<String, Vec<(&'static str, String)>>,
    /// Shape Data rows carried beside the BPMN model by an importer of another format (Bizagi custom attributes, descriptions).
    shape_data: HashMap<String, Vec<(String, String)>>,
}

/// The Shape Data rows an importer put beside the elements of `defs` (`Common::properties`).
fn properties_of(defs: &Definitions) -> HashMap<String, Vec<(String, String)>> {
    fn add(common: &Common, id: &str, out: &mut HashMap<String, Vec<(String, String)>>) {
        if !common.properties.is_empty() {
            out.entry(id.to_string()).or_default().extend(common.properties.iter().cloned());
        }
    }
    fn lane_set(set: &LaneSet, out: &mut HashMap<String, Vec<(String, String)>>) {
        for lane in &set.lanes {
            add(&lane.common, &lane.id, out);
            if let Some(child) = &lane.child_lane_set {
                lane_set(child, out);
            }
        }
    }
    fn walk(content: &FlowContent, out: &mut HashMap<String, Vec<(String, String)>>) {
        for set in &content.lane_sets {
            lane_set(set, out);
        }
        for item in &content.items {
            match item {
                FlowItem::Node(node) => {
                    add(&node.common, &node.id, out);
                    if let NodeKind::SubProcess(sub) = &node.kind {
                        walk(&sub.content, out);
                    }
                }
                FlowItem::Flow(flow) => add(&flow.common, &flow.id, out),
                FlowItem::DataObject(object) => add(&object.common, &object.id, out),
                FlowItem::DataObjectReference(reference) | FlowItem::DataStoreReference(reference) => add(&reference.common, &reference.id, out),
                FlowItem::Artifact(Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. }) => add(common, id, out),
                FlowItem::Other(_) => {}
            }
        }
    }
    let mut out = HashMap::new();
    for process in defs.processes() {
        walk(&process.content, &mut out);
    }
    for collaboration in defs.collaborations() {
        for participant in &collaboration.participants {
            add(&participant.common, &participant.id, &mut out);
        }
        for flow in &collaboration.message_flows {
            add(&flow.common, &flow.id, &mut out);
        }
        for artifact in &collaboration.artifacts {
            match artifact {
                Artifact::TextAnnotation { id, common, .. } | Artifact::Association { id, common, .. } | Artifact::Group { id, common, .. } => add(common, id, &mut out),
            }
        }
    }
    out
}

/// The details of the elements of `defs` that go into Shape Data rows (docs/72-bpmn.md): conditions, default flows, event triggers.
fn details_of(defs: &Definitions) -> HashMap<String, Vec<(&'static str, String)>> {
    fn walk(content: &FlowContent, out: &mut HashMap<String, Vec<(&'static str, String)>>, defaults: &mut Vec<String>) {
        for item in &content.items {
            match item {
                FlowItem::Flow(flow) => {
                    if let Some(condition) = &flow.condition {
                        out.entry(flow.id.clone()).or_default().push(("BPMN_Condition", condition.text.trim().to_string()));
                    }
                }
                FlowItem::Node(node) => {
                    let rows = out.entry(node.id.clone()).or_default();
                    match &node.kind {
                        NodeKind::Event(event) => {
                            if let Some(definition) = event.definitions.first().filter(|_| event.definitions.len() == 1) {
                                match &definition.kind {
                                    EventDefinitionKind::Message { message_ref: Some(r) } | EventDefinitionKind::Error { error_ref: Some(r) } | EventDefinitionKind::Escalation { escalation_ref: Some(r) } | EventDefinitionKind::Signal { signal_ref: Some(r) } => rows.push(("BPMN_Ref", r.clone())),
                                    EventDefinitionKind::Timer { kind, value } => {
                                        if let Some(kind) = kind {
                                            rows.push(("BPMN_TimerKind", kind.xml_name().to_string()));
                                        }
                                        if let Some(value) = value {
                                            rows.push(("BPMN_Timer", value.text.trim().to_string()));
                                        }
                                    }
                                    EventDefinitionKind::Conditional { condition: Some(c) } => rows.push(("BPMN_Condition", c.text.trim().to_string())),
                                    _ => {}
                                }
                            }
                        }
                        NodeKind::CallActivity { called_element: Some(called), .. } => rows.push(("BPMN_Calls", called.clone())),
                        _ => {}
                    }
                    match &node.kind {
                        NodeKind::Gateway(Gateway { default_flow: Some(f), .. }) => defaults.push(f.clone()),
                        other => defaults.extend(other.activity().and_then(|a| a.default_flow.clone())),
                    }
                    if let NodeKind::SubProcess(sub) = &node.kind {
                        walk(&sub.content, out, defaults);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = HashMap::new();
    let mut defaults = Vec::new();
    for process in defs.processes() {
        walk(&process.content, &mut out, &mut defaults);
    }
    for flow in defaults {
        out.entry(flow).or_default().push(("BPMN_Default", "true".to_string()));
    }
    out.retain(|_, rows| !rows.is_empty());
    out
}

fn expression(text: &str) -> Option<Expression> {
    let text = text.trim();
    (!text.is_empty()).then(|| Expression { text: text.to_string(), language: None, formal: true })
}

/// A person may type the NAME of a message, signal, error or escalation in the `BPMN_Ref` row: the reference must be the id of a root
/// element, so it becomes the one with that name, or a new one. A qualified name (with ':', of another file) stays as typed.
fn name_references(defs: &mut Definitions, rows: &HashMap<String, HashMap<String, String>>, notes: &mut Vec<String>) {
    fn walk(content: &mut FlowContent, rows: &HashMap<String, HashMap<String, String>>, roots: &mut Vec<Root>, taken: &mut HashSet<String>, notes: &mut Vec<String>) {
        for item in &mut content.items {
            let FlowItem::Node(node) = item else { continue };
            match &mut node.kind {
                NodeKind::SubProcess(sub) => walk(&mut sub.content, rows, roots, taken, notes),
                NodeKind::Event(event) if event.definitions.len() == 1 && rows.get(&node.id).is_some_and(|r| r.contains_key("BPMN_Ref")) => {
                    let (kind, target) = match &mut event.definitions[0].kind {
                        EventDefinitionKind::Message { message_ref } => (SimpleKind::Message, message_ref),
                        EventDefinitionKind::Error { error_ref } => (SimpleKind::Error, error_ref),
                        EventDefinitionKind::Escalation { escalation_ref } => (SimpleKind::Escalation, escalation_ref),
                        EventDefinitionKind::Signal { signal_ref } => (SimpleKind::Signal, signal_ref),
                        _ => continue,
                    };
                    let Some(typed) = target.clone().filter(|typed| !typed.contains(':')) else { continue };
                    let of_kind = |root: &Root| match root {
                        Root::Simple(k, simple) if *k == kind => Some(simple.clone()),
                        _ => None,
                    };
                    if roots.iter().filter_map(of_kind).any(|simple| simple.id == typed) {
                        continue;
                    }
                    if let Some(named) = roots.iter().filter_map(of_kind).find(|simple| simple.name.as_deref() == Some(typed.as_str())) {
                        *target = Some(named.id);
                        continue;
                    }
                    let mut number = 1;
                    let id = loop {
                        let id = format!("{}_{number}", kind.xml_name());
                        if taken.insert(id.clone()) {
                            break id;
                        }
                        number += 1;
                    };
                    notes.push(format!("A {} named \"{typed}\" was added for the reference typed on the page.", kind.xml_name()));
                    roots.push(Root::Simple(kind, Simple { id: id.clone(), name: Some(typed), common: Common::default() }));
                    *target = Some(id);
                }
                _ => {}
            }
        }
    }
    let mut taken: HashSet<String> = defs
        .roots
        .iter()
        .filter_map(|root| match root {
            Root::Simple(_, simple) => Some(simple.id.clone()),
            Root::Other(element) => element.attr("id").map(str::to_string),
            _ => None,
        })
        .collect();
    let mut roots = std::mem::take(&mut defs.roots);
    let mut added = Vec::new();
    for root in &roots {
        if matches!(root, Root::Simple(..)) {
            added.push(root.clone());
        }
    }
    let known = added.len();
    for root in &mut roots {
        if let Root::Process(process) = root {
            walk(&mut process.content, rows, &mut added, &mut taken, notes);
        }
    }
    roots.extend(added.into_iter().skip(known));
    defs.roots = roots;
}

/// Put what a person typed in the Shape Data rows into the model (`rows`: BPMN id to row name to value, only the `BPMN_` rows of the page).
fn apply_details(defs: &mut Definitions, rows: &HashMap<String, HashMap<String, String>>) {
    fn flows_of(content: &FlowContent, out: &mut Vec<(String, String)>) {
        for item in &content.items {
            match item {
                FlowItem::Flow(f) => out.push((f.id.clone(), f.source_ref.clone())),
                FlowItem::Node(n) => {
                    if let NodeKind::SubProcess(sub) = &n.kind {
                        flows_of(&sub.content, out);
                    }
                }
                _ => {}
            }
        }
    }
    fn walk(content: &mut FlowContent, rows: &HashMap<String, HashMap<String, String>>, defaults: &HashMap<String, String>) {
        for item in &mut content.items {
            match item {
                FlowItem::Flow(flow) => {
                    if let Some(text) = rows.get(&flow.id).and_then(|r| r.get("BPMN_Condition")) {
                        flow.condition = expression(text).map(|mut e| {
                            e.language = flow.condition.as_ref().and_then(|old| old.language.clone());
                            e
                        });
                    }
                }
                FlowItem::Node(node) => {
                    let own = rows.get(&node.id);
                    let default = defaults.get(&node.id).cloned();
                    match &mut node.kind {
                        NodeKind::Event(event) => {
                            if let (Some(own), true) = (own, event.definitions.len() == 1) {
                                let value = |name: &str| own.get(name).map(|v| v.trim().to_string());
                                match &mut event.definitions[0].kind {
                                    EventDefinitionKind::Message { message_ref } => set_ref(message_ref, value("BPMN_Ref")),
                                    EventDefinitionKind::Error { error_ref } => set_ref(error_ref, value("BPMN_Ref")),
                                    EventDefinitionKind::Escalation { escalation_ref } => set_ref(escalation_ref, value("BPMN_Ref")),
                                    EventDefinitionKind::Signal { signal_ref } => set_ref(signal_ref, value("BPMN_Ref")),
                                    EventDefinitionKind::Timer { kind, value: timer } => {
                                        if let Some(text) = value("BPMN_Timer") {
                                            *timer = expression(&text);
                                        }
                                        match value("BPMN_TimerKind").as_deref() {
                                            Some("timeDate") => *kind = Some(TimerKind::Date),
                                            Some("timeCycle") => *kind = Some(TimerKind::Cycle),
                                            Some("timeDuration") => *kind = Some(TimerKind::Duration),
                                            _ => {}
                                        }
                                    }
                                    EventDefinitionKind::Conditional { condition } => {
                                        if let Some(text) = value("BPMN_Condition") {
                                            *condition = expression(&text).or_else(|| Some(Expression { text: String::new(), language: None, formal: true }));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        NodeKind::CallActivity { called_element, .. } => {
                            if let Some(text) = own.and_then(|o| o.get("BPMN_Calls")) {
                                set_ref(called_element, Some(text.trim().to_string()));
                            }
                        }
                        NodeKind::Gateway(gateway) if !matches!(gateway.kind, GatewayKind::Parallel | GatewayKind::EventBased) => gateway.default_flow = default,
                        NodeKind::Task(_, activity) => activity.default_flow = default,
                        NodeKind::SubProcess(sub) => {
                            sub.activity.default_flow = default;
                            walk(&mut sub.content, rows, defaults);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    fn set_ref(target: &mut Option<String>, value: Option<String>) {
        if let Some(value) = value {
            *target = (!value.is_empty()).then_some(value);
        }
    }
    // a flow marked as the default of its source says so on the source (a flow whose row says "false" no longer does)
    let mut all = Vec::new();
    for process in defs.processes() {
        flows_of(&process.content, &mut all);
    }
    let mut defaults: HashMap<String, String> = HashMap::new();
    let mut explicit_off: HashSet<String> = HashSet::new();
    for (flow, source) in &all {
        match rows.get(flow).and_then(|r| r.get("BPMN_Default")).map(|v| v.trim().eq_ignore_ascii_case("true")) {
            Some(true) => {
                defaults.insert(source.clone(), flow.clone());
            }
            Some(false) => {
                explicit_off.insert(flow.clone());
            }
            None => {}
        }
    }
    // a default the file has and the page does not contradict stays
    for root in &defs.roots {
        if let Root::Process(process) = root {
            fn keep(content: &FlowContent, off: &HashSet<String>, defaults: &mut HashMap<String, String>) {
                for node in content.nodes() {
                    let existing = match &node.kind {
                        NodeKind::Gateway(g) => g.default_flow.clone(),
                        other => other.activity().and_then(|a| a.default_flow.clone()),
                    };
                    if let Some(flow) = existing.filter(|f| !off.contains(f)) {
                        defaults.entry(node.id.clone()).or_insert(flow);
                    }
                    if let NodeKind::SubProcess(sub) = &node.kind {
                        keep(&sub.content, off, defaults);
                    }
                }
            }
            keep(&process.content, &explicit_off, &mut defaults);
        }
    }
    for root in &mut defs.roots {
        if let Root::Process(process) = root {
            walk(&mut process.content, rows, &defaults);
        }
    }
}

pub(crate) fn node_type(node: &FlowNode) -> String {
    match &node.kind {
        NodeKind::Task(kind, _) => kind.xml_name().to_string(),
        NodeKind::SubProcess(sub) => match sub.kind {
            SubProcessKind::Embedded => "subProcess",
            SubProcessKind::AdHoc => "adHocSubProcess",
            SubProcessKind::Transaction => "transaction",
        }
        .to_string(),
        NodeKind::CallActivity { .. } => "callActivity".to_string(),
        NodeKind::Event(event) => event.position.xml_name().to_string(),
        NodeKind::Gateway(gateway) => gateway.kind.xml_name().to_string(),
    }
}

/// Everything the drawing can hold, by the id of the BPMN element, in the order of the file.
#[derive(Default)]
struct Index<'a> {
    nodes: HashMap<&'a str, &'a FlowNode>,
    participants: HashMap<&'a str, &'a Participant>,
    lanes: HashMap<&'a str, &'a Lane>,
    data: HashMap<&'a str, (&'a str, Option<&'a str>, DataKind, bool)>,
    stores: HashMap<&'a str, Option<&'a str>>,
    /// Process, activity and event data inputs/outputs (their names, kind and isCollection), by id.
    io_data: HashMap<&'a str, (String, DataKind, bool)>,
    artifacts: HashMap<&'a str, &'a Artifact>,
    flows: Vec<(&'a str, &'a SequenceFlow)>,
}

fn collect_io<'a>(element: &'a Element, index: &mut Index<'a>) {
    match element.name.local.as_str() {
        "ioSpecification" => {
            for child in element.elements() {
                collect_io(child, index);
            }
        }
        "dataInput" | "dataOutput" => {
            if let Some(id) = element.attr("id") {
                let kind = if element.name.local == "dataInput" { DataKind::Input } else { DataKind::Output };
                let collection = element.attr("isCollection") == Some("true");
                let name = element.attr("name").map(str::to_string).unwrap_or_else(|| id.to_string());
                index.io_data.insert(id, (name, kind, collection));
            }
        }
        _ => {}
    }
}

fn collect_content<'a>(content: &'a FlowContent, index: &mut Index<'a>, process_of: &mut HashMap<&'a str, &'a str>, owner: &'a str) {
    for head in &content.head {
        collect_io(head, index);
    }
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                index.nodes.insert(&node.id, node);
                process_of.insert(&node.id, owner);
                if let Some(activity) = node.kind.activity() {
                    for element in &activity.io {
                        collect_io(element, index);
                    }
                }
                if let NodeKind::Event(event) = &node.kind {
                    for element in &event.io {
                        collect_io(element, index);
                    }
                }
                if let NodeKind::SubProcess(sub) = &node.kind {
                    collect_content(&sub.content, index, process_of, owner);
                }
            }
            FlowItem::Flow(flow) => index.flows.push((owner, flow)),
            FlowItem::DataObjectReference(reference) => {
                index.data.insert(&reference.id, (&reference.id, reference.name.as_deref(), DataKind::Object, false));
            }
            FlowItem::DataObject(object) => {
                let collection = object.common.attr("isCollection") == Some("true");
                index.data.insert(&object.id, (&object.id, object.name.as_deref(), DataKind::Object, collection));
            }
            FlowItem::DataStoreReference(reference) => {
                index.stores.insert(&reference.id, reference.name.as_deref());
            }
            FlowItem::Artifact(artifact) => {
                let id = match artifact {
                    Artifact::TextAnnotation { id, .. } | Artifact::Association { id, .. } | Artifact::Group { id, .. } => id.as_str(),
                };
                index.artifacts.insert(id, artifact);
            }
            FlowItem::Other(_) => {}
        }
    }
    fn lanes<'a>(set: &'a LaneSet, index: &mut Index<'a>) {
        for lane in &set.lanes {
            index.lanes.insert(&lane.id, lane);
            if let Some(child) = &lane.child_lane_set {
                lanes(child, index);
            }
        }
    }
    for set in &content.lane_sets {
        lanes(set, index);
    }
}

fn spec_name(spec: &Spec) -> String {
    notation::master_name(spec)
}

/// The drawing of a file with a diagram: the shapes in the order of the diagram, each at its bounds.
fn plan_from_diagram(defs: &Definitions, index: &Index, process_of: &HashMap<&str, &str>, diagram: &Diagram) -> Plan {
    let mut plan = Plan { shows: diagram.plane.bpmn_element.clone(), ..Plan::default() };
    let mut drawn: HashSet<String> = HashSet::new();
    for item in &diagram.plane.items {
        let DiItem::Shape(shape) = item else { continue };
        let Some(target) = shape.bpmn_element.as_deref() else {
            plan.notes.push(format!("The diagram shape {} points at no element and is not drawn.", shape.id));
            continue;
        };
        let rect = (shape.bounds.x, shape.bounds.y, shape.bounds.width.max(1.0), shape.bounds.height.max(1.0));
        let label_rect = shape.label.as_ref().and_then(|label| label.bounds).filter(|b| b.width > 0.0 && b.height > 0.0).map(|b| (b.x, b.y, b.width, b.height));
        let made = if let Some(node) = index.nodes.get(target) {
            let (spec, notes) = notation::spec_of(node, shape.is_expanded, shape.is_marker_visible);
            plan.notes.extend(notes);
            Some((spec, node.name.clone().unwrap_or_default(), node_type(node)))
        } else if let Some(participant) = index.participants.get(target) {
            let horizontal = shape.is_horizontal != Some(false);
            Some((Spec::Pool { horizontal }, participant.name.clone().unwrap_or_default(), "participant".to_string()))
        } else if let Some(lane) = index.lanes.get(target) {
            let horizontal = shape.is_horizontal != Some(false);
            Some((Spec::Lane { horizontal }, lane.name.clone().unwrap_or_default(), "lane".to_string()))
        } else if let Some((_, name, kind, collection)) = index.data.get(target) {
            Some((Spec::Data { kind: *kind, collection: *collection }, name.unwrap_or_default().to_string(), "dataObject".to_string()))
        } else if let Some(name) = index.stores.get(target) {
            Some((Spec::DataStore, name.unwrap_or_default().to_string(), "dataStoreReference".to_string()))
        } else if let Some((name, kind, collection)) = index.io_data.get(target) {
            let type_name = if *kind == DataKind::Input { "dataInput" } else { "dataOutput" };
            Some((Spec::Data { kind: *kind, collection: *collection }, name.clone(), type_name.to_string()))
        } else if let Some(artifact) = index.artifacts.get(target) {
            match artifact {
                Artifact::TextAnnotation { text, .. } => Some((Spec::TextAnnotation, text.clone(), "textAnnotation".to_string())),
                Artifact::Group { .. } => Some((Spec::Group, String::new(), "group".to_string())),
                Artifact::Association { .. } => None,
            }
        } else {
            plan.notes.push(format!("The diagram shape {} shows \"{target}\", which this drawing has no notation for; it is not drawn.", shape.id));
            continue;
        };
        if let Some((spec, name, type_name)) = made {
            drawn.insert(target.to_string());
            plan.items.push(Item { id: target.to_string(), type_name, spec, rect, name, label_rect });
        }
    }
    // what the diagram does not show is not drawn: say which (only the processes of this diagram: a collaboration's participants,
    // or the process the diagram plane names; a single-process diagram must not report another process's elements as hidden)
    let shown = diagram.plane.bpmn_element.as_deref();
    let mut diagram_processes: HashSet<&str> = HashSet::new();
    if let Some(shown) = shown {
        if defs.collaborations().any(|collaboration| collaboration.id == shown) {
            for collaboration in defs.collaborations().filter(|collaboration| collaboration.id == shown) {
                for participant in &collaboration.participants {
                    if let Some(process_ref) = participant.process_ref.as_deref() {
                        diagram_processes.insert(process_ref);
                    }
                }
            }
        } else if defs.processes().any(|process| process.id == shown) {
            diagram_processes.insert(shown);
        } else if let Some(owner) = process_of.get(shown) {
            // a diagram of a sub-process belongs to its process; the hidden nodes listed are those of that process
            diagram_processes.insert(owner);
        }
    }
    let mut hidden: Vec<&str> = index
        .nodes
        .keys()
        .copied()
        .filter(|id| diagram_processes.is_empty() || process_of.get(*id).is_some_and(|owner| diagram_processes.contains(owner)))
        .filter(|id| !drawn.contains(*id))
        .collect();
    hidden.sort_unstable();
    if !hidden.is_empty() {
        let shown: Vec<&str> = hidden.iter().copied().take(8).collect();
        plan.notes.push(format!("The diagram does not show {} element(s) of the process ({}{}); they are not drawn.", hidden.len(), shown.join(", "), if hidden.len() > shown.len() { ", ..." } else { "" }));
    }
    // links: the edges of the diagram, between the elements their ends point at
    let shape_element: HashMap<&str, &str> = diagram
        .plane
        .items
        .iter()
        .filter_map(|item| if let DiItem::Shape(shape) = item { shape.bpmn_element.as_deref().map(|element| (shape.id.as_str(), element)) } else { None })
        .collect();
    // a data association's ends are declared on its activity; the diagram edge usually does not repeat them
    let mut data_ends: HashMap<&str, (String, String)> = HashMap::new();
    for (&node_id, node) in &index.nodes {
        if let Some(activity) = node.kind.activity() {
            for input in &activity.data_inputs {
                if let (Some(id), Some(source)) = (input.id.as_deref(), input.sources.first()) {
                    data_ends.insert(id, (source.to_string(), node_id.to_string()));
                }
            }
            for output in &activity.data_outputs {
                if let (Some(id), Some(target)) = (output.id.as_deref(), output.target.as_deref()) {
                    data_ends.insert(id, (node_id.to_string(), target.to_string()));
                }
            }
        }
        // data associations of events are raw io elements: a data input comes from the data element and enters the event, an
        // output leaves the event and goes to the data element
        if let NodeKind::Event(event) = &node.kind {
            for element in &event.io {
                let is_input = element.name.local == "dataInputAssociation";
                let is_output = element.name.local == "dataOutputAssociation";
                if !is_input && !is_output {
                    continue;
                }
                let Some(id) = element.attr("id") else { continue };
                let mut sources = Vec::new();
                let mut targets = Vec::new();
                for child in element.elements() {
                    match child.name.local.as_str() {
                        "sourceRef" => sources.push(child.text().trim().to_string()),
                        "targetRef" => targets.push(child.text().trim().to_string()),
                        _ => {}
                    }
                }
                if is_input {
                    for source in sources.iter().filter(|source| !source.is_empty()) {
                        data_ends.insert(id, (source.clone(), node_id.to_string()));
                    }
                } else {
                    for target in targets.iter().filter(|target| !target.is_empty()) {
                        data_ends.insert(id, (node_id.to_string(), target.clone()));
                    }
                }
            }
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for item in &diagram.plane.items {
        let DiItem::Edge(edge) = item else { continue };
        let Some(target) = edge.bpmn_element.as_deref() else { continue };
        let ends = |from: &str, to: &str| -> (String, String) { (from.to_string(), to.to_string()) };
        let found = if let Some((_, flow)) = index.flows.iter().find(|(_, flow)| flow.id == target) {
            Some((LinkKind::Sequence, ends(&flow.source_ref, &flow.target_ref), flow.name.clone().unwrap_or_default()))
        } else if let Some(flow) = defs.collaborations().flat_map(|c| c.message_flows.iter()).find(|flow| flow.id == target) {
            Some((LinkKind::Message, ends(&flow.source_ref, &flow.target_ref), flow.name.clone().unwrap_or_default()))
        } else if let Some(Artifact::Association { source_ref, target_ref, .. }) = index.artifacts.get(target) {
            Some((LinkKind::Association, ends(source_ref, target_ref), String::new()))
        } else if let Some((from, to)) = data_ends.get(target) {
            Some((LinkKind::DataAssociation, ends(from, to), String::new()))
        } else {
            // a data association of an event (or a conversation or choreography link): its ends are the diagram shapes the edge names
            let from = edge.source_element.as_deref().and_then(|id| shape_element.get(id)).copied();
            let to = edge.target_element.as_deref().and_then(|id| shape_element.get(id)).copied();
            match (from, to) {
                (Some(from), Some(to)) => Some((LinkKind::DataAssociation, ends(from, to), String::new())),
                _ => None,
            }
        };
        match found {
            Some((kind, (from, to), name)) if drawn.contains(&from) && drawn.contains(&to) && seen.insert(target) => plan.links.push(Link { id: target.to_string(), kind, from, to, name }),
            Some(_) => plan.notes.push(format!("The connection {target} joins something that is not drawn and is left out.")),
            None => plan.notes.push(format!("The diagram edge {} shows \"{target}\", which this drawing has no notation for; it is not drawn.", edge.id)),
        }
    }
    plan
}

/// The activity a boundary event is attached to.
fn host_of(node: &FlowNode) -> Option<&str> {
    if let NodeKind::Event(event) = &node.kind { event.attached_to.as_deref() } else { None }
}

/// Layered placement for a file without a diagram: every process is a row of columns, left to right.
/// A flow laid out without a diagram: columns by the longest path, a sub-process with content as big as what it holds.
struct Laid<'a> {
    content: &'a FlowContent,
    placed: Vec<Placed<'a>>,
    width: f64,
    height: f64,
    columns: usize,
}

struct Placed<'a> {
    node: &'a FlowNode,
    spec: Spec,
    /// Relative to the origin of the flow.
    rect: (f64, f64, f64, f64),
    inner: Option<Laid<'a>>,
}

const GAP_X: f64 = 50.0;
const GAP_Y: f64 = 30.0;
const INNER_PAD: (f64, f64) = (20.0, 40.0);

fn lay_out<'a>(content: &'a FlowContent, notes: &mut Vec<String>) -> Laid<'a> {
    let top_nodes: Vec<&FlowNode> = content.nodes().collect();
    // boundary events sit on their host: only the other nodes take part in the layers
    let main: Vec<&FlowNode> = top_nodes.iter().copied().filter(|node| host_of(node).is_none()).collect();
    let at: HashMap<&str, usize> = main.iter().enumerate().map(|(k, node)| (node.id.as_str(), k)).collect();
    let resolve = |id: &str| -> Option<usize> { at.get(id).copied().or_else(|| top_nodes.iter().find(|node| node.id == id).and_then(|node| host_of(node)).and_then(|host| at.get(host).copied())) };
    let edges: Vec<(usize, usize)> = content.flows().filter_map(|flow| Some((resolve(&flow.source_ref)?, resolve(&flow.target_ref)?))).filter(|(a, b)| a != b).collect();
    let layer = layers(main.len(), &edges);
    let depth = layer.iter().copied().max().map_or(0, |m| m + 1);
    // sizes first: what a sub-process holds decides how big it is
    let mut sized: Vec<(Spec, (f64, f64), Option<Laid<'a>>)> = Vec::new();
    for node in &main {
        let holds = matches!(&node.kind, NodeKind::SubProcess(sub) if sub.content.nodes().next().is_some());
        let (spec, extra) = notation::spec_of(node, Some(holds), None);
        notes.extend(extra);
        let (mut w, mut h) = notation::size(&spec);
        let inner = match &node.kind {
            NodeKind::SubProcess(sub) if holds => {
                let inner = lay_out(&sub.content, notes);
                w = w.max(inner.width + 2.0 * INNER_PAD.0);
                h = h.max(inner.height + INNER_PAD.1 + INNER_PAD.0);
                Some(inner)
            }
            _ => None,
        };
        sized.push((spec, (w, h), inner));
    }
    let mut column_width = vec![0.0f64; depth];
    let mut column_height = vec![0.0f64; depth];
    let mut count = vec![0usize; depth];
    for (k, (_, (w, h), _)) in sized.iter().enumerate() {
        column_width[layer[k]] = column_width[layer[k]].max(*w);
        column_height[layer[k]] += h + if count[layer[k]] > 0 { GAP_Y } else { 0.0 };
        count[layer[k]] += 1;
    }
    let total_height = column_height.iter().copied().fold(0.0, f64::max);
    let mut column_x = vec![0.0f64; depth];
    for c in 1..depth {
        column_x[c] = column_x[c - 1] + column_width[c - 1] + GAP_X;
    }
    let mut cursor: Vec<f64> = (0..depth).map(|c| (total_height - column_height[c]) / 2.0).collect();
    let mut rects: HashMap<&str, (f64, f64, f64, f64)> = HashMap::new();
    let mut placed: Vec<Placed<'a>> = Vec::new();
    for (k, (node, (spec, (w, h), inner))) in main.iter().zip(sized).enumerate() {
        let c = layer[k];
        let rect = (column_x[c] + (column_width[c] - w) / 2.0, cursor[c], w, h);
        cursor[c] += h + GAP_Y;
        rects.insert(&node.id, rect);
        placed.push(Placed { node, spec, rect, inner });
    }
    for node in &top_nodes {
        let Some(host) = host_of(node) else { continue };
        let Some(host_rect) = rects.get(host).copied() else {
            notes.push(format!("The boundary event {} is attached to something that is not drawn.", node.id));
            continue;
        };
        let (spec, extra) = notation::spec_of(node, None, None);
        notes.extend(extra);
        let (w, h) = notation::size(&spec);
        placed.push(Placed { node, spec, rect: (host_rect.0 + host_rect.2 * 0.7 - w / 2.0, host_rect.1 + host_rect.3 - h / 2.0, w, h), inner: None });
    }
    let width = placed.iter().map(|p| p.rect.0 + p.rect.2).fold(0.0, f64::max);
    let height = placed.iter().map(|p| p.rect.1 + p.rect.3).fold(0.0, f64::max);
    Laid { content, placed, width, height, columns: depth }
}

fn emit_laid(laid: &Laid, ox: f64, oy: f64, plan: &mut Plan, drawn: &mut HashSet<String>, placed: &mut HashMap<String, (f64, f64, f64, f64)>) {
    for item in &laid.placed {
        let rect = (ox + item.rect.0, oy + item.rect.1, item.rect.2, item.rect.3);
        drawn.insert(item.node.id.clone());
        placed.insert(item.node.id.clone(), rect);
        plan.items.push(Item { id: item.node.id.clone(), type_name: node_type(item.node), spec: item.spec, rect, name: item.node.name.clone().unwrap_or_default(), label_rect: None });
        if let Some(inner) = &item.inner {
            emit_laid(inner, rect.0 + INNER_PAD.0, rect.1 + INNER_PAD.1, plan, drawn, placed);
        }
    }
    for flow in laid.content.flows() {
        if drawn.contains(&flow.source_ref) && drawn.contains(&flow.target_ref) {
            plan.links.push(Link { id: flow.id.clone(), kind: LinkKind::Sequence, from: flow.source_ref.clone(), to: flow.target_ref.clone(), name: flow.name.clone().unwrap_or_default() });
        }
    }
}

fn plan_without_diagram(defs: &Definitions) -> Plan {
    let mut plan = Plan::default();
    plan.notes.push("The file has no diagram; the elements were laid out automatically.".to_string());
    let mut row_top = 40.0;
    let mut drawn: HashSet<String> = HashSet::new();
    let pools: Vec<(&Participant, Option<&Process>)> = defs
        .collaborations()
        .flat_map(|c| c.participants.iter())
        .map(|participant| (participant, defs.processes().find(|process| Some(process.id.as_str()) == participant.process_ref.as_deref())))
        .collect();
    let mut rows: Vec<(Option<&Participant>, &Process)> = pools.iter().filter_map(|(participant, process)| process.map(|process| (Some(*participant), process))).collect();
    for process in defs.processes() {
        if !rows.iter().any(|(_, row)| row.id == process.id) {
            rows.push((None, process));
        }
    }
    for (participant, process) in rows {
        let left = if participant.is_some() { 70.0 } else { 40.0 };
        let laid = lay_out(&process.content, &mut plan.notes);
        let mut placed: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
        emit_laid(&laid, left, row_top + 20.0, &mut plan, &mut drawn, &mut placed);
        let depth = laid.columns;
        let tallest = laid.height + 20.0;
        let pool_height = (tallest + 60.0).max(120.0);
        if let Some(participant) = participant {
            let width = (laid.width.max(depth as f64 * 20.0)) + left + 20.0;
            plan.items.push(Item {
                id: participant.id.clone(),
                type_name: "participant".into(),
                spec: Spec::Pool { horizontal: true },
                rect: (20.0, row_top, width, pool_height),
                name: participant.name.clone().unwrap_or_default(),
                label_rect: None,
            });
            drawn.insert(participant.id.clone());
        }
        // data and annotations: a strip under the row, or next to what they are tied to
        let mut strip = left;
        for item in &process.content.items {
            match item {
                FlowItem::DataObjectReference(reference) => {
                    plan.items.push(Item {
                        id: reference.id.clone(),
                        type_name: "dataObjectReference".into(),
                        spec: Spec::Data { kind: DataKind::Object, collection: false },
                        rect: (strip, row_top + pool_height + 10.0, 36.0, 50.0),
                        name: reference.name.clone().unwrap_or_default(),
                        label_rect: None,
                    });
                    drawn.insert(reference.id.clone());
                    strip += 90.0;
                }
                FlowItem::DataStoreReference(reference) => {
                    plan.items.push(Item {
                        id: reference.id.clone(),
                        type_name: "dataStoreReference".into(),
                        spec: Spec::DataStore,
                        rect: (strip, row_top + pool_height + 10.0, 50.0, 50.0),
                        name: reference.name.clone().unwrap_or_default(),
                        label_rect: None,
                    });
                    drawn.insert(reference.id.clone());
                    strip += 90.0;
                }
                FlowItem::Artifact(Artifact::TextAnnotation { id, text, .. }) => {
                    let near = process.content.items.iter().find_map(|other| match other {
                        FlowItem::Artifact(Artifact::Association { source_ref, target_ref, .. }) if source_ref == id => placed.get(target_ref.as_str()),
                        FlowItem::Artifact(Artifact::Association { source_ref, target_ref, .. }) if target_ref == id => placed.get(source_ref.as_str()),
                        _ => None,
                    });
                    let rect = near.map_or((strip, row_top + pool_height + 10.0, 100.0, 30.0), |r| (r.0 + r.2 + 30.0, r.1 - 40.0, 100.0, 30.0));
                    plan.items.push(Item { id: id.clone(), type_name: "textAnnotation".into(), spec: Spec::TextAnnotation, rect, name: text.clone(), label_rect: None });
                    drawn.insert(id.clone());
                    strip += 130.0;
                }
                _ => {}
            }
        }
        for item in &process.content.items {
            if let FlowItem::Artifact(Artifact::Association { id, source_ref, target_ref, .. }) = item {
                if drawn.contains(source_ref) && drawn.contains(target_ref) {
                    plan.links.push(Link { id: id.clone(), kind: LinkKind::Association, from: source_ref.clone(), to: target_ref.clone(), name: String::new() });
                }
            }
        }
        row_top += pool_height + if strip > left { 80.0 } else { 20.0 } + 30.0;
    }
    // a pool that shows no process (a black box) is a band of its own, so that message flows can end on it
    let widest = plan.items.iter().filter(|item| item.type_name == "participant").map(|item| item.rect.2).fold(400.0, f64::max);
    for (participant, _) in pools.iter().filter(|(_, process)| process.is_none()) {
        plan.items.push(Item { id: participant.id.clone(), type_name: "participant".into(), spec: Spec::Pool { horizontal: true }, rect: (20.0, row_top, widest, 60.0), name: participant.name.clone().unwrap_or_default(), label_rect: None });
        drawn.insert(participant.id.clone());
        row_top += 110.0;
    }
    for flow in defs.collaborations().flat_map(|c| c.message_flows.iter()) {
        if drawn.contains(&flow.source_ref) && drawn.contains(&flow.target_ref) {
            plan.links.push(Link { id: flow.id.clone(), kind: LinkKind::Message, from: flow.source_ref.clone(), to: flow.target_ref.clone(), name: flow.name.clone().unwrap_or_default() });
        }
    }
    plan
}

/// The column of each node: the longest path to it, links back to an earlier node ignored.
fn layers(count: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    // drop the edges that close a cycle, found by a walk that follows the edges in the order given
    let mut state = vec![0u8; count]; // 0 new, 1 on the path, 2 done
    let mut forward: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for &(a, b) in edges {
        out[a].push(b);
    }
    let has_incoming: HashSet<usize> = edges.iter().map(|&(_, b)| b).collect();
    let mut order: Vec<usize> = (0..count).filter(|k| !has_incoming.contains(k)).collect();
    order.extend((0..count).filter(|k| has_incoming.contains(k)));
    for start in order {
        if state[start] != 0 {
            continue;
        }
        let mut stack = vec![(start, 0usize)];
        state[start] = 1;
        while let Some((node, at)) = stack.pop() {
            if at < out[node].len() {
                stack.push((node, at + 1));
                let next = out[node][at];
                match state[next] {
                    0 => {
                        forward.push((node, next));
                        state[next] = 1;
                        stack.push((next, 0));
                    }
                    2 => forward.push((node, next)),
                    _ => {} // a link back
                }
            } else {
                state[node] = 2;
            }
        }
    }
    let mut layer = vec![0usize; count];
    for _ in 0..count {
        let mut changed = false;
        for &(a, b) in &forward {
            if layer[b] < layer[a] + 1 {
                layer[b] = layer[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    layer
}

fn read_xpdl_import(bytes: &[u8]) -> Result<(Definitions, Report, crate::bpmn_docs::BpmnMeta, HashMap<String, Vec<(String, String)>>, Vec<String>), String> {
    let (mut defs, report) = layoutcraft_bpmn::xpdl::read_xpdl(bytes).map_err(|error| error.to_string())?;
    let mut notes = Vec::new();
    let imported = crate::bpmn_docs_engine::extract_from_defs(&mut defs, &mut notes);
    Ok((defs, report, imported.meta, imported.rows, notes))
}

impl Engine {
    /// Draw the BPMN 2.0 file `bytes` as a NEW drawing (a page called `name`) and say what was repaired, not understood or not drawn.
    /// A Bizagi `.bpm` file is recognised by its content (a ZIP with ModelInfo.xml and a `.diag` archive) and read with the read-only
    /// `.bpm` reader into the same model, so it is drawn and exported as `.bpmn` like any BPMN file; no `.bpm` is ever written.
    pub fn import_bpmn(&mut self, bytes: &[u8], name: &str) -> Result<BpmnImport, String> {
        self.import_bpmn_with(bytes, name, None, None)
    }

    /// `import_bpmn` for a file that imports others (`definitions` `import`): `load` reads one of them by its location relative
    /// to the folder of the opened file, only ever beside or below it, and their content is drawn and kept with the rest.
    pub fn import_bpmn_linked(&mut self, bytes: &[u8], name: &str, load: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>) -> Result<BpmnImport, String> {
        self.import_bpmn_with(bytes, name, None, Some(load))
    }

    /// Draw our own BPMN starter (a built-in template) on the blank page 0 the template already made, with that page's own size and units:
    /// the same reader, notation and Shape Data rows as `import_bpmn`, only the page is kept instead of being made to fit the file.
    pub(crate) fn import_bpmn_template(&mut self, bytes: &[u8], name: &str, width: f64, height: f64) -> Result<BpmnImport, String> {
        self.import_bpmn_with(bytes, name, Some((width, height)), None)
    }

    fn import_bpmn_with(&mut self, bytes: &[u8], name: &str, template_page: Option<(f64, f64)>, load: Option<&mut dyn FnMut(&str) -> Result<Vec<u8>, String>>) -> Result<BpmnImport, String> {
        let (mut defs, report, docs_meta, extra_rows, docs_notes) = if layoutcraft_bpmn::bizagi::looks_like_zip(bytes) {
            let (defs, report, raw, bpsim_parts) = layoutcraft_bpmn::bizagi::read_bpm_with_parts(bytes).map_err(|e| e.to_string())?;
            let mut notes = Vec::new();
            let mut meta = crate::bpmn_docs_engine::meta_from_bpm(&defs, raw, &mut notes);
            let mut extra_rows: HashMap<String, Vec<(String, String)>> = HashMap::new();
            if !bpsim_parts.is_empty() {
                let known = crate::bpsim::definitions_element_ids(&defs);
                let imported = crate::bpsim::bpsim_parts_import(&bpsim_parts, &known, &mut notes);
                for (element, rows) in imported.base_rows {
                    extra_rows.entry(element).or_default().extend(rows);
                }
                meta.scenarios.extend(imported.scenarios);
                if !imported.resources.is_empty() {
                    crate::bpsim::apply_bpsim_resources_to_meta(&mut meta, &imported.resources, &mut notes);
                }
                if !imported.calendars.is_empty() {
                    crate::bpsim::apply_bpsim_calendars_to_meta(&mut meta, &imported.calendars, &mut notes);
                }
            }
            (defs, report, meta, extra_rows, notes)
        } else if layoutcraft_bpmn::xpdl::looks_like_xpdl(bytes) {
            read_xpdl_import(bytes)?
        } else {
            let (mut defs, report) = layoutcraft_bpmn::read(bytes).map_err(|e| e.to_string())?;
            let mut notes = Vec::new();
            let imported = crate::bpmn_docs_engine::extract_from_defs(&mut defs, &mut notes);
            (defs, report, imported.meta, imported.rows, notes)
        };
        let mut import_notes = match load {
            Some(load) => layoutcraft_bpmn::imports::resolve(&mut defs, load),
            None => defs.imports.iter().map(|import| format!("The imported file \"{}\" was not read.", import.location)).collect(),
        };
        self.import_parsed_bpmn(defs, report, docs_meta, extra_rows, docs_notes, name, template_page, import_notes)
    }

    /// Draw a plain XPDL 2.2 file as a NEW drawing (a page called `name`) with the BPMN stencil and report what was repaired, not
    /// understood or not imported. Read-only: the model is read in memory and can be saved in LayoutCraft's own formats or as `.bpmn`;
    /// nothing writes XPDL. Files that are not XPDL 2.2 (BPMN 2.0 XML, a `.bpm` ZIP, older XPDL namespaces, other XML) are refused.
    pub fn import_xpdl(&mut self, bytes: &[u8], name: &str) -> Result<BpmnImport, String> {
        let (defs, report, docs_meta, extra_rows, docs_notes) = read_xpdl_import(bytes)?;
        let import_notes = defs.imports.iter().map(|import| format!("The imported file \"{}\" was not read.", import.location)).collect();
        self.import_parsed_bpmn(defs, report, docs_meta, extra_rows, docs_notes, name, None, import_notes)
    }

    fn import_parsed_bpmn(
        &mut self,
        mut defs: Definitions,
        report: Report,
        docs_meta: crate::bpmn_docs::BpmnMeta,
        extra_rows: HashMap<String, Vec<(String, String)>>,
        mut docs_notes: Vec<String>,
        name: &str,
        template_page: Option<(f64, f64)>,
        mut import_notes: Vec<String>,
    ) -> Result<BpmnImport, String> {
        let mut index = Index::default();
        let mut process_of: HashMap<&str, &str> = HashMap::new();
        for process in defs.processes() {
            collect_content(&process.content, &mut index, &mut process_of, &process.id);
        }
        for collaboration in defs.collaborations() {
            for participant in &collaboration.participants {
                index.participants.insert(&participant.id, participant);
            }
        }
        let mut details = details_of(&defs);
        for (id, rows) in crate::bpmn_docs_engine::documentation_rows(&defs) {
            details.entry(id).or_default().extend(rows);
        }
        let mut shape_data = properties_of(&defs);
        for (id, rows) in extra_rows {
            shape_data.entry(id).or_default().extend(rows);
        }
        let mut base_losses = report_lines(&report);
        base_losses.append(&mut import_notes);
        base_losses.extend(docs_notes);
        let multiple = defs.diagrams.len() > 1;
        let plans: Vec<(String, Plan)> = if defs.diagrams.is_empty() {
            let mut plan = plan_without_diagram(&defs);
            plan.details = details;
            plan.shape_data = shape_data;
            vec![(name.to_string(), plan)]
        } else {
            let mut plans = Vec::new();
            for (number, diagram) in defs.diagrams.iter().enumerate() {
                let mut plan = plan_from_diagram(&defs, &index, &process_of, diagram);
                if plan.items.is_empty() {
                    let page_name = diagram.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Diagram {}", number + 1));
                    base_losses.push(format!("The diagram page \"{page_name}\" has nothing to draw; no page was made for it."));
                    continue;
                }
                let page_name = if multiple {
                    diagram.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("{name} {}", number + 1))
                } else {
                    name.to_string()
                };
                plan.details = details.clone();
                plan.shape_data = shape_data.clone();
                plans.push((page_name, plan));
            }
            plans
        };
        if plans.is_empty() || plans.iter().any(|(_, plan)| plan.items.is_empty()) {
            for (_, plan) in &plans {
                base_losses.extend(plan.notes.iter().cloned());
            }
            return Err(format!("The file has nothing to draw.{}", if base_losses.is_empty() { String::new() } else { format!(" ({})", base_losses.join(" ")) }));
        }
        let mut drawn_pages: Vec<HashSet<String>> = Vec::new();
        let mut shapes = 0usize;
        let mut connectors = 0usize;
        let mut made_pages = 0usize;
        let mut losses = Vec::new();
        let mut placed = Landed::default();
        for (page_index, (page_name, plan)) in plans.iter().enumerate() {
            let mut drawn: HashSet<String> = plan.items.iter().map(|item| item.id.clone()).collect();
            drawn.extend(plan.links.iter().map(|link| link.id.clone()));
            drawn_pages.push(drawn);
            let mut page_losses = if page_index == 0 { std::mem::take(&mut base_losses) } else { Vec::new() };
            let page_name = if made_pages == 0 { page_name.clone() } else { self.unique_page_name(page_name) };
            let page_notes: Vec<String> = if multiple { plan.notes.iter().map(|note| format!("Page \"{page_name}\": {note}")).collect() } else { plan.notes.clone() };
            page_losses.extend(page_notes);
            let (_, page_shapes, page_connectors) = self.draw_plan(plan, &page_name, &mut page_losses, made_pages == 0, if page_index == 0 { template_page } else { None }, &mut placed)?;
            shapes += page_shapes;
            connectors += page_connectors;
            losses.extend(page_losses);
            made_pages += 1;
        }
        self.link_drill_down(&defs, &placed, &mut losses)?;
        // remember the process id on the drawing so a later export (after saving and reopening) keeps it, and with it the process documentation
        let mut wrote_process_id: HashSet<(usize, String)> = HashSet::new();
        for collaboration in defs.collaborations() {
            for participant in &collaboration.participants {
                if let (Some(process_ref), Some((page, shape))) = (&participant.process_ref, placed.shapes.get(&participant.id)) {
                    if wrote_process_id.insert((*page, shape.clone())) {
                        self.data_row(*page, shape, "BPMN_ProcessId", process_ref)?;
                    }
                }
            }
        }
        for process in defs.processes() {
            fn first_id(content: &FlowContent) -> Option<String> {
                for item in &content.items {
                    match item {
                        FlowItem::Node(node) => {
                            if let NodeKind::SubProcess(sub) = &node.kind {
                                if let Some(id) = first_id(&sub.content) {
                                    return Some(id);
                                }
                            }
                            return Some(node.id.clone());
                        }
                        FlowItem::Flow(flow) => return Some(flow.id.clone()),
                        FlowItem::DataObject(object) => return Some(object.id.clone()),
                        FlowItem::DataObjectReference(reference) | FlowItem::DataStoreReference(reference) => return Some(reference.id.clone()),
                        FlowItem::Artifact(artifact) => return Some(artifact.id().to_string()),
                        FlowItem::Other(_) => {}
                    }
                }
                None
            }
            if let Some(id) = first_id(&process.content) {
                if let Some((page, shape)) = placed.shapes.get(&id) {
                    if wrote_process_id.insert((*page, shape.clone())) {
                        self.data_row(*page, shape, "BPMN_ProcessId", &process.id)?;
                    }
                }
            }
        }
        if made_pages > 1 {
            losses.push(format!("The file has {made_pages} diagram pages; each was drawn on its own page."));
        }
        if !docs_meta.is_empty() {
            self.write_bpmn_meta(&docs_meta, false)?;
        }
        self.bpmn_source = Some(BpmnSource { defs, pages: drawn_pages });
        Ok(BpmnImport { page: 0, pages: made_pages, shapes, connectors, losses })
    }

    /// A sub-process or call activity whose content has a diagram page of its own gets a page link to it (drill-down).
    fn link_drill_down(&mut self, defs: &Definitions, placed: &Landed, losses: &mut Vec<String>) -> Result<(), String> {
        let mut leads: Vec<(String, String)> = Vec::new();
        for process in defs.processes() {
            drill_targets(&process.content, &mut leads);
        }
        for (element, target) in leads {
            let Some((page, shape)) = placed.shapes.get(&element) else { continue };
            // the page of the element itself, or of the pool diagram that shows the process
            let shown = placed.pages.get(&target).or_else(|| {
                let collaboration = defs.collaborations().find(|c| c.participants.iter().any(|p| p.process_ref.as_deref() == Some(target.as_str())))?;
                placed.pages.get(&collaboration.id)
            });
            let Some((to, name)) = shown else { continue };
            if to == page {
                continue;
            }
            let link = serde_json::json!([{ "subAddress": name, "default": true }]);
            if let Err(error) = self.page_op(19, *page, 0, &format!("{shape}|{link}")) {
                losses.push(format!("The page link of \"{element}\" could not be set: {error}"));
            }
        }
        Ok(())
    }

    fn unique_page_name(&self, base: &str) -> String {
        let existing: Vec<String> = self
            .page_names_json()
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let base = if base.trim().is_empty() { "BPMN" } else { base.trim() };
        let taken = |candidate: &str| existing.iter().any(|name| name.eq_ignore_ascii_case(candidate));
        if !taken(base) {
            return base.to_string();
        }
        for n in 2..10_000 {
            let candidate = format!("{base} ({n})");
            if !taken(&candidate) {
                return candidate;
            }
        }
        base.to_string()
    }

    fn draw_plan(&mut self, plan: &Plan, name: &str, losses: &mut Vec<String>, first_page: bool, template_page: Option<(f64, f64)>, placed: &mut Landed) -> Result<(usize, usize, usize), String> {
        let (mut right, mut bottom) = (0.0f64, 0.0f64);
        let (mut left, mut top) = (f64::MAX, f64::MAX);
        for item in &plan.items {
            left = left.min(item.rect.0);
            top = top.min(item.rect.1);
            right = right.max(item.rect.0 + item.rect.2);
            bottom = bottom.max(item.rect.1 + item.rect.3 + if item.label_rect.is_some() { 0.0 } else { 24.0 });
        }
        let fit_w = ((right - left) / PX + 2.0 * MARGIN_IN).max(4.0);
        let fit_h = ((bottom - top) / PX + 2.0 * MARGIN_IN).max(3.0);
        let (fit_w, fit_h) = ((fit_w * 4.0).ceil() / 4.0, (fit_h * 4.0).ceil() / 4.0);
        // a file's drawing is placed a margin from the top left of a page made to fit it; our own template is centred on the page it starts,
        // which keeps the page size and units (metric or US) the template chose
        let (shift_x, shift_y, page, page_h) = if let Some((width, height)) = template_page {
            ((width * PX - (right - left)) / 2.0 - left, (height * PX - (bottom - top)) / 2.0 - top, 0, height)
        } else {
            let page = if first_page {
                self.new_blank(fit_w, fit_h, false, name)?;
                0
            } else {
                let after = self.page_count().ok_or("no document")?.checked_sub(1).ok_or("no page to add one after")?;
                let page: usize = self.page_op(1, after, 0, name)?.parse().map_err(|_| "the new page number is not a number".to_string())?;
                let size: Value = self.page_size_json(page).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
                let same_size = (size["w"].as_f64().unwrap_or(0.0) - fit_w).abs() < 0.01 && (size["h"].as_f64().unwrap_or(0.0) - fit_h).abs() < 0.01;
                if !same_size {
                    self.page_op(6, page, 0, &format!("{fit_w},{fit_h}"))?;
                }
                page
            };
            (MARGIN_IN * PX - left, MARGIN_IN * PX - top, page, fit_h)
        };
        let stencil: Value = serde_json::from_str(&self.stencil_bundled("BPMN")?).map_err(|e| e.to_string())?;
        let stencil_index = stencil["index"].as_u64().ok_or("no stencil index")? as usize;
        let master_ids: HashMap<String, String> = stencil["masters"]
            .as_array()
            .map(|list| list.iter().filter_map(|m| Some((m["name"].as_str()?.to_string(), m["id"].as_str()?.to_string()))).collect())
            .unwrap_or_default();
        let to_inches = |x: f64, y: f64| (x / PX, page_h - y / PX);
        let mut drawn: HashMap<String, String> = HashMap::new();
        let mut shapes = 0usize;
        for item in &plan.items {
            let master = spec_name(&item.spec);
            let Some(master_id) = master_ids.get(&master) else {
                losses.push(format!("The master \"{master}\" is not in the BPMN stencil; {} is not drawn.", item.id));
                continue;
            };
            let (x, y, w, h) = (item.rect.0 + shift_x, item.rect.1 + shift_y, item.rect.2, item.rect.3);
            let (cx, cy) = to_inches(x + w / 2.0, y + h / 2.0);
            let shape = self.stencil_drop(page, stencil_index, master_id, cx, cy)?;
            // the master's own frame is a little smaller than its drawing box (the strokes): resize from what was dropped, about the centre
            let dropped = self.document().and_then(|doc| doc.pages.get(page)?.shapes.iter().find(|s| s.visio_id.as_deref() == Some(shape.as_str())).map(|s| (s.w, s.h)));
            if let Some((dropped_w, dropped_h)) = dropped {
                if (dropped_w - w).abs() > 0.5 || (dropped_h - h).abs() > 0.5 {
                    self.edit(page, 3, &shape, w / PX, h / PX, 0.5, 0.5, 0)?;
                }
            }
            self.data_row(page, &shape, "BPMN_Id", &item.id)?;
            self.data_row(page, &shape, "BPMN_Type", &item.type_name)?;
            for (name, value) in plan.details.get(&item.id).into_iter().flatten() {
                self.data_row(page, &shape, name, value)?;
            }
            for (name, value) in plan.shape_data.get(&item.id).into_iter().flatten() {
                if !name.trim().is_empty() {
                    self.data_row(page, &shape, name, value)?;
                }
            }
            let inside = matches!(item.spec, Spec::Task { .. } | Spec::Collapsed { .. } | Spec::CallActivity { .. } | Spec::TextAnnotation | Spec::Expanded { .. });
            if !item.name.is_empty() {
                if let Spec::Pool { horizontal } | Spec::Lane { horizontal } = item.spec {
                    // the title sits in the band at the edge of the pool, turned to read along it
                    let band = 32.0 * if horizontal { w / notation::size(&item.spec).0 } else { h / notation::size(&item.spec).1 };
                    let (box_w, box_h, centre) = if horizontal { (h, 26.0, (x + band / 2.0, y + h / 2.0)) } else { (w, 26.0, (x + w / 2.0, y + band / 2.0)) };
                    let (x0, y1) = to_inches(centre.0 - box_w / 2.0, centre.1 - box_h / 2.0);
                    let (x1, y0) = to_inches(centre.0 + box_w / 2.0, centre.1 + box_h / 2.0);
                    let label = self.draw(page, 5, x0, y0, x1, y1)?;
                    self.edit(page, 10, &format!("{label}\n{}", json!({"fill": "none", "line": "none", "fontPt": 9.0, "bold": true})), 0.0, 0.0, 0.0, 0.0, 0)?;
                    self.edit(page, 8, &format!("{label}\n{}", item.name), 0.0, 0.0, 0.0, 0.0, 0)?;
                    if horizontal {
                        self.edit(page, 7, &label, std::f64::consts::FRAC_PI_2, 0.0, 0.0, 0.0, 0)?;
                    }
                    self.data_row(page, &label, "BPMN_LabelOf", &item.id)?;
                    shapes += 1;
                } else if inside {
                    self.edit(page, 8, &format!("{shape}\n{}", item.name), 0.0, 0.0, 0.0, 0.0, 0)?;
                } else {
                    // the label is a text shape of its own: under the shape, or where the diagram puts it
                    let (lx, ly, lw, lh) = match item.label_rect {
                        Some((lx, ly, lw, lh)) => {
                            // a label box from a file is often just wide enough for its text in another font: widen it about its centre
                            let wide = lw.max(80.0);
                            (lx + shift_x - (wide - lw) / 2.0, ly + shift_y, wide, lh.max(16.0))
                        }
                        None => {
                            let lw = (w + 60.0).max(90.0);
                            (x + w / 2.0 - lw / 2.0, y + h + 2.0, lw, 28.0)
                        }
                    };
                    let (x0, y1) = to_inches(lx, ly);
                    let (x1, y0) = to_inches(lx + lw, ly + lh);
                    let label = self.draw(page, 5, x0, y0, x1, y1)?;
                    self.edit(page, 10, &format!("{label}\n{}", json!({"fill": "none", "line": "none", "fontPt": 8.0})), 0.0, 0.0, 0.0, 0.0, 0)?;
                    self.edit(page, 8, &format!("{label}\n{}", item.name), 0.0, 0.0, 0.0, 0.0, 0)?;
                    self.data_row(page, &label, "BPMN_LabelOf", &item.id)?;
                    shapes += 1;
                }
            }
            drawn.insert(item.id.clone(), shape);
            shapes += 1;
        }
        let mut connectors = 0usize;
        for link in &plan.links {
            let (Some(from), Some(to)) = (drawn.get(&link.from), drawn.get(&link.to)) else { continue };
            let id = match self.add_connector(page, from, None, to, None) {
                Ok(id) => id,
                Err(error) => {
                    losses.push(format!("The connection {} could not be drawn: {error}", link.id));
                    continue;
                }
            };
            let style = match link.kind {
                LinkKind::Sequence => {
                    // the default flow carries the slash at its start, one with a condition the hollow diamond (BP-77)
                    let details = plan.details.get(&link.id).map(Vec::as_slice).unwrap_or(&[]);
                    let is_default = details.iter().any(|(name, value)| *name == "BPMN_Default" && value.trim().eq_ignore_ascii_case("true"));
                    let has_condition = details.iter().any(|(name, value)| *name == "BPMN_Condition" && !value.trim().is_empty());
                    let begin = match notation::flow_marker(is_default, has_condition) {
                        notation::FlowMarker::None => 0,
                        notation::FlowMarker::DefaultSlash => 9,
                        notation::FlowMarker::ConditionalDiamond => 22,
                    };
                    json!({"endArrow": 4, "beginArrow": begin})
                }
                LinkKind::Message => json!({"pattern": 2, "beginArrow": 20, "endArrow": 14}),
                LinkKind::Association => json!({"pattern": 3, "endArrow": 0}),
                LinkKind::DataAssociation => json!({"pattern": 3, "endArrow": 1}),
            };
            self.edit(page, 10, &format!("{id}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0)?;
            self.data_row(page, &id, "BPMN_Id", &link.id)?;
            self.data_row(page, &id, "BPMN_Type", match link.kind {
                LinkKind::Sequence => "sequenceFlow",
                LinkKind::Message => "messageFlow",
                LinkKind::Association => "association",
                LinkKind::DataAssociation => "dataAssociation",
            })?;
            for (name, value) in plan.details.get(&link.id).into_iter().flatten() {
                self.data_row(page, &id, name, value)?;
            }
            for (name, value) in plan.shape_data.get(&link.id).into_iter().flatten() {
                if !name.trim().is_empty() {
                    self.data_row(page, &id, name, value)?;
                }
            }
            if !link.name.is_empty() {
                self.edit(page, 8, &format!("{id}\n{}", link.name), 0.0, 0.0, 0.0, 0.0, 0)?;
            }
            connectors += 1;
        }
        if connectors > 0 {
            losses.push("The routes of the connections are not taken from the file: each connection is routed again.".to_string());
        }
        if let Some(shows) = &plan.shows {
            let shown = self.page_names_json().ok().and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok()).and_then(|names| names.get(page).cloned());
            placed.pages.entry(shows.clone()).or_insert((page, shown.unwrap_or_else(|| name.to_string())));
        }
        placed.shapes.extend(drawn.iter().map(|(element, shape)| (element.clone(), (page, shape.clone()))));
        Ok((page, shapes, connectors))
    }

    /// The Shape Data rows of a shape (a connector's are not in the model): name to value, read from its sheet.
    pub(crate) fn shape_data(&self, page: usize, shape: &str) -> HashMap<String, String> {
        let mut rows = HashMap::new();
        let Ok(sheet) = self.shape_sheet_json(page, shape) else { return rows };
        let Ok(sheet) = serde_json::from_str::<Value>(&sheet) else { return rows };
        for section in sheet["sections"].as_array().into_iter().flatten().filter(|s| s["name"] == "Property") {
            for row in section["rows"].as_array().into_iter().flatten() {
                let value = row["cells"].as_array().and_then(|cells| cells.iter().find(|c| c["name"] == "Value")).and_then(|c| c["value"].as_str());
                if let (Some(name), Some(value)) = (row["name"].as_str(), value) {
                    rows.insert(name.to_string(), value.to_string());
                }
            }
        }
        rows
    }

    fn data_row(&mut self, page: usize, shape: &str, name: &str, value: &str) -> Result<(), String> {
        let row = json!({"name": name, "label": name, "value": value, "type": 0, "invisible": true});
        self.edit(page, 17, &format!("{shape}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)
    }
}

// ---- the page as a BPMN file ----------------------------------------------------------------------------------------------------------------

/// What an export made.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnExport {
    pub text: String,
    /// What the file does not say about the drawing, or says differently.
    pub notes: Vec<String>,
}

/// What a process documentation export made (docs/72-bpmn.md, BP-60 slice): a standalone HTML page.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnDocumentation {
    pub html: String,
    /// The elements table as CSV.
    pub csv: String,
    /// The elements table as an Excel workbook.
    pub xlsx: Vec<u8>,
    /// The page's name, and the table's rows, for `bpmn_documentation_docx` and the model-wide document.
    pub(crate) title: String,
    pub(crate) rows: Vec<ElementRow>,
    pub(crate) processes: Vec<String>,
    /// What the page cannot say as BPMN, carried over from the export.
    pub notes: Vec<String>,
    /// The attribute definitions the elements table has columns for, in definition order.
    pub(crate) attributes: Vec<AttributeDef>,
}

/// One finding of `check_bpmn`.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnIssue {
    /// "error", "warning" or "note".
    pub severity: &'static str,
    pub rule: &'static str,
    pub message: String,
    /// The shape or connector on the page the finding is about, when there is one.
    pub shape: Option<String>,
}

impl BpmnIssue {
    pub fn to_json(&self) -> Value {
        json!({"severity": self.severity, "rule": self.rule, "message": self.message, "shape": self.shape})
    }
}

/// The findings of `check_bpmn` as CSV text (a report to keep or send): columns Page, Severity, Rule, Shape, Message. `page` is the page's name.
/// A field with a comma, a quote or a line break is quoted, quotes doubled; lines end with CRLF (what spreadsheets expect).
pub fn issues_to_csv(issues: &[BpmnIssue], page: &str) -> String {
    fn field(value: &str) -> String {
        if value.contains(['"', ',', '\r', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }
    let mut rows: Vec<[String; 5]> = vec![["Page", "Severity", "Rule", "Shape", "Message"].map(str::to_string)];
    for i in issues {
        rows.push([page.to_string(), i.severity.to_string(), i.rule.to_string(), i.shape.clone().unwrap_or_default(), i.message.clone()]);
    }
    rows.iter().map(|r| r.iter().map(|f| field(f)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("\r\n") + "\r\n"
}

pub(crate) fn csv_field(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    if value.contains(['"', ',', '\r', '\n']) {
        format!("\"{guard}{}\"", value.replace('"', "\"\""))
    } else {
        format!("{guard}{value}")
    }
}

pub(crate) fn column_letters(mut index: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            return out;
        }
        index = index / 26 - 1;
    }
}

/// The elements table of the process documentation as CSV (RFC 4180), for a spreadsheet: one row per flow node and sequence flow,
/// with plain-text names, documentation joined by line breaks. A cell that a spreadsheet would read as a formula gets a leading `'`.
fn performer_label(def: &PerformerDef) -> String {
    let kind = match def.kind {
        PerformerKind::Role => "Role",
        PerformerKind::Entity => "Entity",
    };
    format!("{} ({kind})", def.name.trim())
}

fn performer_labels(ids: &[String], definitions: &HashMap<&str, &PerformerDef>) -> Vec<String> {
    ids.iter().filter_map(|id| definitions.get(id.as_str())).map(|def| performer_label(def)).collect()
}

fn elements_to_csv(rows: &[ElementRow], defs: &[AttributeDef]) -> String {
    let any_performers = rows.iter().any(|row| !row.performers.is_empty());
    let mut head: Vec<String> = ["Name", "Type", "Pool / lane", "Documentation"].iter().map(|name| name.to_string()).collect();
    if any_performers {
        head.push("Performers".to_string());
    }
    head.extend(defs.iter().map(|def| csv_field(def.name.trim())));
    let mut lines = vec![head.join(",")];
    for row in rows {
        let mut cells = vec![row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
        if any_performers {
            cells.push(row.performers.join(", "));
        }
        cells.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
        lines.push(cells.iter().map(|value| csv_field(value)).collect::<Vec<_>>().join(","));
    }
    lines.join("\r\n") + "\r\n"
}

/// The elements table as an Excel workbook (`.xlsx`, one sheet "Elements", text cells only, so nothing in it is a formula).
fn elements_to_xlsx(rows: &[ElementRow], defs: &[AttributeDef]) -> Result<Vec<u8>, String> {
    // a cell holds at most 32767 characters
    let escape = |text: &str| escape_html(&xml_text(text).chars().take(32_767).collect::<String>());
    let any_performers = rows.iter().any(|row| !row.performers.is_empty());
    let mut head: Vec<String> = ["Name", "Type", "Pool / lane", "Documentation"].iter().map(|name| name.to_string()).collect();
    if any_performers {
        head.push("Performers".to_string());
    }
    head.extend(defs.iter().map(|def| def.name.trim().to_string()));
    let mut table = vec![head];
    for row in rows {
        let mut cells = vec![row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
        if any_performers {
            cells.push(row.performers.join(", "));
        }
        cells.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
        table.push(cells);
    }
    let width = |column: usize| -> usize {
        match column {
            0 => 32,
            1 | 2 => 24,
            3 => 60,
            _ => 32,
        }
    };
    let mut sheet = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><cols>");
    for column in 0..table[0].len() {
        sheet.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>", column + 1, column + 1, width(column)));
    }
    sheet.push_str("</cols><sheetData>");
    for (r, cells) in table.iter().enumerate() {
        sheet.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, text) in cells.iter().enumerate() {
            sheet.push_str(&format!("<c r=\"{}{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", column_letters(c), r + 1, escape(text)));
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        ("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>")),
        ("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml", format!("{HEAD}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{RELS}\"><sheets><sheet name=\"Elements\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>")),
        ("xl/_rels/workbook.xml.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>")),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    zip_parts(parts.iter().map(|(name, text)| (*name, text.as_bytes())))
}

/// The terms both process documents explain.
pub(crate) const GLOSSARY: [(&str, &str); 8] = [
    ("Pool (participant)", "A participant of a collaboration: the container of a process; a black box pool has no process shown."),
    ("Lane", "A division inside a pool grouping the work of one role or area."),
    ("Event", "Something that happens during a process: start, intermediate, end or boundary."),
    ("Activity", "Work a process does: a task, a sub-process or a call activity."),
    ("Gateway", "A point where the path branches, merges or waits for an event."),
    ("Sequence flow", "The order in which activities run inside one pool."),
    ("Message flow", "A message sent between two pools."),
    ("Data object, data store", "Information the process uses."),
];

/// The collaborations, pools and processes of `defs` as plain lines for the Word document.
fn process_lines(defs: &layoutcraft_bpmn::model::Definitions, performers: &HashMap<String, Vec<String>>) -> Vec<String> {
    let named = |name: &Option<String>, id: &str| name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| id.to_string());
    let with = |line: String, common: &layoutcraft_bpmn::model::Common| {
        let docs: Vec<String> = common.documentation.iter().map(|d| documentation_plain(d.text.trim())).filter(|t| !t.trim().is_empty()).collect();
        if docs.is_empty() { line } else { format!("{line} - {}", docs.join("\n")) }
    };
    let mut lines = Vec::new();
    for collaboration in defs.collaborations() {
        lines.push(with(format!("{} (collaboration)", format_collaboration(collaboration)), &collaboration.common));
        for participant in &collaboration.participants {
            let kind = if participant.process_ref.is_some() { "pool" } else { "pool, black box: no process shown" };
            lines.push(with(format!("{} ({kind})", named(&participant.name, &participant.id)), &participant.common));
        }
    }
    for process in defs.processes() {
        let mut line = with(format!("{} (process)", named(&process.name, &process.id)), &process.common);
        if let Some(names) = performers.get(&process.id).filter(|names| !names.is_empty()) {
            line.push_str(&format!(" - Performers: {}", names.join(", ")));
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push("No process is shown on this page.".to_string());
    }
    lines
}

/// `text` without the control characters XML 1.0 cannot hold.
pub(crate) fn xml_text(text: &str) -> String {
    text.chars().filter(|c| matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))).collect()
}

/// A ZIP package (an Office file) of the named parts.
pub(crate) fn zip_parts<'a>(parts: impl Iterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in parts {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// The process documentation as a Word document (`.docx`): title, processes, the picture of the page, elements table, notes, glossary.
/// `picture` is a PNG with its size in pixels.
fn documentation_to_docx(title: &str, picture: (&[u8], u32, u32), processes: &[String], rows: &[ElementRow], notes: &[String], attrs: &[AttributeDef]) -> Result<Vec<u8>, String> {
    // lines of a text become line breaks inside one run
    let run = |text: &str, bold: bool| {
        let body = xml_text(text).split('\n').map(|line| format!("<w:t xml:space=\"preserve\">{}</w:t>", escape_html(line))).collect::<Vec<_>>().join("<w:br/>");
        format!("<w:r>{}{body}</w:r>", if bold { "<w:rPr><w:b/></w:rPr>" } else { "" })
    };
    let paragraph = |style: &str, text: &str| {
        let style = if style.is_empty() { String::new() } else { format!("<w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>") };
        format!("<w:p>{style}{}</w:p>", run(text, false))
    };
    let mut body = paragraph("Title", title);
    body.push_str(&paragraph("", "Process documentation made by LayoutCraft from the drawing, based on BPMN 2.0. It describes the diagram; it is not an executable process and not a conformance claim."));
    body.push_str(&paragraph("Heading1", "Processes"));
    for line in processes {
        body.push_str(&paragraph("", line));
    }
    body.push_str(&paragraph("Heading1", "Diagram"));
    // at most 6.5 by 8 inches, at 96 pixels per inch, in EMU
    let (width, height) = (f64::from(picture.1) / 96.0, f64::from(picture.2) / 96.0);
    let shrink = (6.5 / width).min(8.0 / height).min(1.0);
    let (cx, cy) = ((width * shrink * 914_400.0).round() as i64, (height * shrink * 914_400.0).round() as i64);
    body.push_str(&format!("<w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"1\" name=\"Diagram\" descr=\"The process diagram; its elements are listed in the table below\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"1\" name=\"diagram.png\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rId2\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"));
    body.push_str(&paragraph("Heading1", "Elements"));
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"].iter().map(|side| format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:color=\"808080\"/>")).collect();
    let any_performers = rows.iter().any(|row| !row.performers.is_empty());
    let widths: Vec<u32> = {
        let mut widths = vec![1800, 1300, 1300, 1800];
        if any_performers {
            widths.push(1400);
        }
        if !attrs.is_empty() {
            let used: u32 = widths.iter().sum();
            let each = (9360u32.saturating_sub(used) / attrs.len() as u32).max(600);
            widths.extend(std::iter::repeat_n(each, attrs.len()));
        }
        widths
    };
    let grid: String = widths.iter().map(|width| format!("<w:gridCol w:w=\"{width}\"/>")).collect();
    body.push_str(&format!("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>{borders}</w:tblBorders></w:tblPr><w:tblGrid>{grid}</w:tblGrid>"));
    let cells = |texts: &[String], head: bool| {
        let cells: String = texts.iter().map(|text| format!("<w:tc><w:p>{}</w:p></w:tc>", run(text, head))).collect();
        format!("<w:tr>{}{cells}</w:tr>", if head { "<w:trPr><w:tblHeader/></w:trPr>" } else { "" })
    };
    let mut head = vec!["Name".to_string(), "Type".to_string(), "Pool / lane".to_string(), "Documentation".to_string()];
    if any_performers {
        head.push("Performers".to_string());
    }
    head.extend(attrs.iter().map(|def| def.name.trim().to_string()));
    body.push_str(&cells(&head, true));
    for row in rows {
        let mut line = vec![row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
        if any_performers {
            line.push(row.performers.join(", "));
        }
        line.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
        body.push_str(&cells(&line, false));
    }
    body.push_str("</w:tbl>");
    if !notes.is_empty() {
        body.push_str(&paragraph("Heading1", "Notes about this drawing"));
        for note in notes {
            body.push_str(&paragraph("", note));
        }
    }
    body.push_str(&paragraph("Heading1", "Glossary"));
    for (term, meaning) in GLOSSARY {
        body.push_str(&format!("<w:p>{}{}</w:p>", run(&format!("{term}: "), true), run(meaning, false)));
    }
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let style = |id: &str, name: &str, size: u32| format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr></w:style>");
    let parts = [
        ("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>").into_bytes()),
        ("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/officeDocument\" Target=\"word/document.xml\"/></Relationships>").into_bytes()),
        ("word/_rels/document.xml.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rId2\" Type=\"{RELS}/image\" Target=\"media/diagram.png\"/></Relationships>").into_bytes()),
        ("word/styles.xml", format!("{HEAD}<w:styles xmlns:w=\"{W}\">{}{}</w:styles>", style("Title", "Title", 40), style("Heading1", "heading 1", 28)).into_bytes()),
        ("word/document.xml", format!("{HEAD}<w:document xmlns:w=\"{W}\" xmlns:r=\"{RELS}\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>").into_bytes()),
        ("word/media/diagram.png", picture.0.to_vec()),
    ];
    zip_parts(parts.iter().map(|(name, bytes)| (*name, bytes.as_slice())))
}

/// One row of the elements table: a flow node or a sequence flow, in plain text (not escaped) and safe HTML.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ElementRow {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) place: String,
    /// Plain-text documentation, one entry per documentation element.
    pub(crate) documentation: Vec<String>,
    /// Safe HTML of the documentation, ready for the page.
    pub(crate) documentation_html: String,
    /// Performer names with their kind, in assignment order; empty when the element has none.
    pub(crate) performers: Vec<String>,
    /// One (name, plain text, safe HTML) per attribute definition, in definition order; empty when there are no attributes.
    pub(crate) attributes: Vec<(String, String, String)>,
}

fn element_attributes(id: &str, defs: &[AttributeDef], values: &HashMap<String, BTreeMap<String, String>>) -> Vec<(String, String, String)> {
    let Some(own) = values.get(id) else {
        return defs.iter().map(|def| (def.name.clone(), String::new(), String::new())).collect();
    };
    defs.iter()
        .map(|def| {
            let stored = own.get(&def.id).map(String::as_str).unwrap_or("");
            (def.name.clone(), attribute_plain_text(def, stored), attribute_html(def, stored))
        })
        .collect()
}

fn html_documentation(common: &layoutcraft_bpmn::model::Common) -> String {
    common
        .documentation
        .iter()
        .map(|doc| render_documentation_html(doc.text.trim()))
        .filter(|text| !text.trim().is_empty() && text.trim() != "<p></p>")
        .collect::<Vec<_>>()
        .join("<br>")
}

/// A shape of the page that shows a BPMN element.
struct Drawn {
    visio: String,
    id: String,
    spec: Spec,
    rect: (f64, f64, f64, f64),
    name: String,
    label_rect: Option<(f64, f64, f64, f64)>,
    z: f64,
}

impl Drawn {
    fn centre(&self) -> (f64, f64) {
        (self.rect.0 + self.rect.2 / 2.0, self.rect.1 + self.rect.3 / 2.0)
    }
    fn contains(&self, point: (f64, f64)) -> bool {
        point.0 >= self.rect.0 && point.0 <= self.rect.0 + self.rect.2 && point.1 >= self.rect.1 && point.1 <= self.rect.1 + self.rect.3
    }
    fn area(&self) -> f64 {
        self.rect.2 * self.rect.3
    }
}

// ---- what the page cannot say: merged back from the model of the file ------------------------------------------------------------------------

/// What a model holds, found by id.
#[derive(Default)]
struct SourceIndex<'a> {
    nodes: HashMap<&'a str, &'a FlowNode>,
    flows: HashMap<&'a str, &'a SequenceFlow>,
    items: HashMap<&'a str, &'a FlowItem>,
    lane_sets: Vec<&'a LaneSet>,
}

fn index_source<'a>(content: &'a FlowContent, index: &mut SourceIndex<'a>) {
    index.lane_sets.extend(content.lane_sets.iter());
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                index.nodes.insert(&node.id, node);
                if let NodeKind::SubProcess(sub) = &node.kind {
                    index_source(&sub.content, index);
                }
            }
            FlowItem::Flow(flow) => {
                index.flows.insert(&flow.id, flow);
            }
            FlowItem::DataObjectReference(r) | FlowItem::DataStoreReference(r) => {
                index.items.insert(&r.id, item);
            }
            FlowItem::Artifact(a) => {
                index.items.insert(a.id(), item);
            }
            FlowItem::DataObject(o) => {
                index.items.insert(&o.id, item);
            }
            FlowItem::Other(_) => {}
        }
    }
}

fn kinds_of(definitions: &[EventDefinition]) -> Vec<std::mem::Discriminant<EventDefinitionKind>> {
    definitions.iter().map(|d| std::mem::discriminant(&d.kind)).collect()
}

/// The page says which data associations an activity has, the file knows their details. Those the page never drew as a connector
/// stay; one that was drawn and is no longer on the page is gone.
fn merge_data(now: &mut Vec<DataAssociation>, old: &[DataAssociation], drawn: &HashSet<String>) {
    for association in now.iter_mut() {
        if let Some(known) = old.iter().find(|known| known.id == association.id) {
            *association = known.clone();
        }
    }
    let kept: Vec<DataAssociation> = old.iter().filter(|known| !known.id.as_ref().is_some_and(|id| drawn.contains(id)) && !now.iter().any(|a| a.id == known.id)).cloned().collect();
    now.extend(kept);
}

fn merge_activity(activity: &mut Activity, from: &Activity, drawn: &HashSet<String>) {
    activity.default_flow = from.default_flow.clone();
    merge_data(&mut activity.data_inputs, &from.data_inputs, drawn);
    merge_data(&mut activity.data_outputs, &from.data_outputs, drawn);
    // the file's own properties, and any the page's new inputs need
    let added: Vec<Element> = activity.io.iter().filter(|p| activity.data_inputs.iter().any(|a| a.target.as_deref().is_some_and(|t| p.attr("id") == Some(t)))).cloned().collect();
    activity.io = from.io.clone();
    for property in added {
        if !activity.io.iter().any(|known| known.attr("id") == property.attr("id")) {
            activity.io.push(property);
        }
    }
    activity.resources = from.resources.clone();
    // the page shows the kind of repetition; the file knows its details (cardinality, completion condition)
    if let (Some(new), Some(old)) = (&activity.loop_characteristics, &from.loop_characteristics) {
        if new.kind == old.kind {
            activity.loop_characteristics = Some(old.clone());
        }
    }
}

/// The page's compensation shape sets the attribute; a shape without the sign removes it, unless the sign could not have been
/// drawn (the activity repeats or is a sub-process with content, which the file keeps).
fn merge_compensation(node: &mut FlowNode, from: &FlowNode, on_page: bool) {
    let undrawable = from.kind.activity().is_some_and(|a| a.loop_characteristics.is_some()) || matches!(&from.kind, NodeKind::SubProcess(sub) if sub.content.nodes().next().is_some());
    let keep = on_page || (undrawable && notation::for_compensation(from));
    node.common.attrs.retain(|attr| attr.name.ns.is_some() || attr.name.local != "isForCompensation");
    if keep {
        set_compensation(node);
    }
}

fn set_compensation(node: &mut FlowNode) {
    node.common.attrs.push(Attr { name: Name::new("", "isForCompensation"), value: "true".to_string() });
}

fn merge_node(node: &mut FlowNode, from: &FlowNode, drawn: &HashSet<String>) {
    let on_page = notation::for_compensation(node);
    node.common = from.common.clone();
    merge_compensation(node, from, on_page);
    match (&mut node.kind, &from.kind) {
        (NodeKind::Task(_, activity), NodeKind::Task(_, old)) => merge_activity(activity, old, drawn),
        (NodeKind::SubProcess(sub), NodeKind::SubProcess(old)) => merge_activity(&mut sub.activity, &old.activity, drawn),
        (NodeKind::CallActivity { called_element, activity }, NodeKind::CallActivity { called_element: old_called, activity: old }) => {
            *called_element = old_called.clone();
            merge_activity(activity, old, drawn);
        }
        (NodeKind::Event(event), NodeKind::Event(old)) => {
            event.io = old.io.clone();
            // the page draws the sign of the definition; several definitions are one "multiple" sign
            if kinds_of(&event.definitions) == kinds_of(&old.definitions) || (event.definitions.is_empty() && old.definitions.len() > 1) {
                event.definitions = old.definitions.clone();
            }
            if event.parallel_multiple.is_none() && event.definitions.len() > 1 {
                event.parallel_multiple = old.parallel_multiple;
            }
        }
        (NodeKind::Gateway(gateway), NodeKind::Gateway(old)) if gateway.kind == old.kind => {
            gateway.default_flow = old.default_flow.clone();
            gateway.instantiate = old.instantiate;
        }
        _ => {}
    }
}

fn merge_content(content: &mut FlowContent, from: Option<&FlowContent>, index: &SourceIndex, drawn: &HashSet<String>) {
    if let Some(from) = from {
        content.head = from.head.clone();
        content.tail = from.tail.clone();
    }
    for item in &mut content.items {
        match item {
            FlowItem::Node(node) => {
                let old = index.nodes.get(node.id.as_str()).copied();
                if let Some(old) = old {
                    merge_node(node, old, drawn);
                }
                if let NodeKind::SubProcess(sub) = &mut node.kind {
                    let old_content = old.and_then(|o| if let NodeKind::SubProcess(s) = &o.kind { Some(&s.content) } else { None });
                    merge_content(&mut sub.content, old_content, index, drawn);
                }
            }
            FlowItem::Flow(flow) => {
                if let Some(old) = index.flows.get(flow.id.as_str()) {
                    flow.condition = old.condition.clone();
                    flow.is_immediate = old.is_immediate;
                    flow.common = old.common.clone();
                }
            }
            FlowItem::DataObjectReference(r) | FlowItem::DataStoreReference(r) => {
                if let Some(FlowItem::DataObjectReference(old) | FlowItem::DataStoreReference(old)) = index.items.get(r.id.as_str()).copied() {
                    r.target_ref = old.target_ref.clone();
                    r.common = old.common.clone();
                }
            }
            FlowItem::Artifact(artifact) => {
                if let Some(FlowItem::Artifact(old)) = index.items.get(artifact.id()).copied() {
                    match (artifact, old) {
                        (Artifact::TextAnnotation { common, text_format, .. }, Artifact::TextAnnotation { common: old_common, text_format: old_format, .. }) => {
                            *common = old_common.clone();
                            *text_format = old_format.clone();
                        }
                        (Artifact::Group { common, category_value_ref, .. }, Artifact::Group { common: old_common, category_value_ref: old_ref, .. }) => {
                            *common = old_common.clone();
                            *category_value_ref = old_ref.clone();
                        }
                        (Artifact::Association { common, .. }, Artifact::Association { common: old_common, .. }) => *common = old_common.clone(),
                        _ => {}
                    }
                }
            }
            FlowItem::DataObject(_) | FlowItem::Other(_) => {}
        }
    }
    // a data object of the file is drawn like a reference to it on the page: keep it as the data object it was
    let mut as_object: Vec<(String, Simple)> = Vec::new();
    for item in &content.items {
        if let FlowItem::DataObjectReference(r) = item {
            if let Some(FlowItem::DataObject(old)) = index.items.get(r.id.as_str()).copied() {
                as_object.push((r.id.clone(), old.clone()));
            }
        }
    }
    for item in &mut content.items {
        if let FlowItem::DataObjectReference(r) = item {
            if let Some((_, old)) = as_object.iter().find(|(id, _)| id == &r.id) {
                *item = FlowItem::DataObject(old.clone());
            }
        }
    }
    // what the file has and the page never showed comes along (what was drawn and is gone now was deleted by hand)
    let Some(from) = from else { return };
    let present: HashSet<String> = content
        .items
        .iter()
        .filter_map(|item| match item {
            FlowItem::Node(n) => Some(n.id.clone()),
            FlowItem::Flow(f) => Some(f.id.clone()),
            FlowItem::DataObjectReference(r) | FlowItem::DataStoreReference(r) => Some(r.id.clone()),
            FlowItem::Artifact(a) => Some(a.id().to_string()),
            FlowItem::DataObject(o) => Some(o.id.clone()),
            FlowItem::Other(_) => None,
        })
        .collect();
    let referenced: HashSet<String> = content
        .items
        .iter()
        .filter_map(|item| if let FlowItem::DataObjectReference(r) | FlowItem::DataStoreReference(r) = item { r.target_ref.clone() } else { None })
        .collect();
    // an object made for a reference whose target is the file's own is not needed
    content.items.retain(|item| !matches!(item, FlowItem::DataObject(o) if o.id.starts_with("DataObject_") && !referenced.contains(&o.id)));
    for item in &from.items {
        match item {
            FlowItem::Node(n) if !drawn.contains(&n.id) && !present.contains(&n.id) => {
                content.items.push(item.clone());
            }
            FlowItem::DataObject(o) if !present.contains(&o.id) && !content.items.iter().any(|i| matches!(i, FlowItem::DataObject(x) if x.id == o.id)) => content.items.push(item.clone()),
            FlowItem::Artifact(a) if !drawn.contains(a.id()) && !present.contains(a.id()) => content.items.push(item.clone()),
            FlowItem::Other(_) => content.items.push(item.clone()),
            _ => {}
        }
    }
    let node_ids: HashSet<String> = content.nodes().map(|n| n.id.clone()).collect();
    for item in &from.items {
        if let FlowItem::Flow(f) = item {
            let source_ok = f.source_ref.is_empty() || node_ids.contains(&f.source_ref);
            let target_ok = f.target_ref.is_empty() || node_ids.contains(&f.target_ref);
            if !drawn.contains(&f.id) && !present.contains(&f.id) && source_ok && target_ok {
                content.items.push(item.clone());
                for entry in &mut content.items {
                    if let FlowItem::Node(n) = entry {
                        if n.id == f.source_ref && !n.outgoing.contains(&f.id) {
                            n.outgoing.push(f.id.clone());
                        }
                        if n.id == f.target_ref && !n.incoming.contains(&f.id) {
                            n.incoming.push(f.id.clone());
                        }
                    }
                }
            }
        }
    }
    // lanes and lane sets keep what the file says of them
    for set in &mut content.lane_sets {
        if let Some(old) = from.lane_sets.first() {
            set.id = old.id.clone().or(set.id.take());
            set.common = old.common.clone();
        }
        for lane in &mut set.lanes {
            if let Some(old) = from.lane_sets.iter().flat_map(|s| &s.lanes).find(|l| l.id == lane.id) {
                lane.common = old.common.clone();
            }
        }
    }
}

fn clear_dangling_defaults(content: &mut FlowContent, flows: &HashSet<String>) {
    for item in &mut content.items {
        if let FlowItem::Node(node) = item {
            match &mut node.kind {
                NodeKind::Task(_, a) | NodeKind::CallActivity { activity: a, .. } => a.default_flow = a.default_flow.take().filter(|f| flows.contains(f)),
                NodeKind::SubProcess(sub) => {
                    sub.activity.default_flow = sub.activity.default_flow.take().filter(|f| flows.contains(f));
                    clear_dangling_defaults(&mut sub.content, flows);
                }
                NodeKind::Gateway(g) => g.default_flow = g.default_flow.take().filter(|f| flows.contains(f)),
                NodeKind::Event(_) => {}
            }
        }
    }
}

fn all_flow_ids(content: &FlowContent, ids: &mut HashSet<String>) {
    for item in &content.items {
        match item {
            FlowItem::Flow(f) => {
                ids.insert(f.id.clone());
            }
            FlowItem::Node(n) => {
                if let NodeKind::SubProcess(sub) = &n.kind {
                    all_flow_ids(&sub.content, ids);
                }
            }
            _ => {}
        }
    }
}

/// Put what the opened file said and the page does not back into `defs`.
fn merge_source(defs: &mut Definitions, src: &Definitions, drawn: &HashSet<String>, notes: &mut Vec<String>) {
    defs.id = src.id.clone().or(defs.id.take());
    defs.name = src.name.clone();
    if !src.target_namespace.is_empty() {
        defs.target_namespace = src.target_namespace.clone();
    }
    defs.expression_language = src.expression_language.clone();
    defs.type_language = src.type_language.clone();
    defs.imports = src.imports.clone();
    defs.extensions = src.extensions.clone();
    defs.relationships = src.relationships.clone();
    defs.common = src.common.clone();
    for (prefix, address) in &src.namespaces {
        if !defs.namespaces.iter().any(|(known, _)| known == prefix) {
            defs.namespaces.push((prefix.clone(), address.clone()));
        }
    }
    let mut index = SourceIndex::default();
    for process in src.processes() {
        index_source(&process.content, &mut index);
    }
    let old_processes: HashMap<&str, &Process> = src.processes().map(|p| (p.id.as_str(), p)).collect();
    for root in &mut defs.roots {
        match root {
            Root::Process(process) => {
                let old = old_processes.get(process.id.as_str()).copied();
                if let Some(old) = old {
                    process.common = old.common.clone();
                    process.is_executable = old.is_executable;
                    if process.name.is_none() {
                        process.name = old.name.clone();
                    }
                }
                merge_content(&mut process.content, old.map(|o| &o.content), &index, drawn);
            }
            Root::Collaboration(collaboration) => {
                // a drawing made from one diagram page of a multi-page file matches the collaboration that holds its participants
                let old = src
                    .collaborations()
                    .find(|old| old.participants.iter().any(|p| collaboration.participants.iter().any(|now| now.id == p.id)))
                    .or_else(|| src.collaborations().next());
                if let Some(old) = old {
                    collaboration.id = old.id.clone();
                    collaboration.name = old.name.clone();
                    collaboration.common = old.common.clone();
                    collaboration.rest = old.rest.clone();
                    for participant in &mut collaboration.participants {
                        if let Some(known) = old.participants.iter().find(|p| p.id == participant.id) {
                            participant.common = known.common.clone();
                        }
                    }
                    for flow in &mut collaboration.message_flows {
                        if let Some(known) = old.message_flows.iter().find(|f| f.id == flow.id) {
                            flow.message_ref = known.message_ref.clone();
                            flow.common = known.common.clone();
                        }
                    }
                    for participant in &old.participants {
                        if !drawn.contains(&participant.id) && !collaboration.participants.iter().any(|p| p.id == participant.id) {
                            collaboration.participants.push(participant.clone());
                        }
                    }
                }
            }
            Root::Simple(..) | Root::Other(_) => {}
        }
    }
    // processes of undrawn participants, and the roots the page has no notation for (messages, errors, signals, item definitions, ...)
    let have: HashSet<String> = defs.processes().map(|p| p.id.clone()).collect();
    let wanted: Vec<String> = defs.collaborations().flat_map(|c| c.participants.iter().filter_map(|p| p.process_ref.clone())).collect();
    fn node_ids(content: &FlowContent, out: &mut Vec<String>) {
        for node in content.nodes() {
            out.push(node.id.clone());
            if let NodeKind::SubProcess(sub) = &node.kind {
                node_ids(&sub.content, out);
            }
        }
    }
    let drawn_pools: HashSet<&str> = src.collaborations().flat_map(|c| &c.participants).filter(|p| drawn.contains(&p.id)).filter_map(|p| p.process_ref.as_deref()).collect();
    for process in src.processes() {
        if have.contains(&process.id) {
            continue;
        }
        let mut ids = Vec::new();
        node_ids(&process.content, &mut ids);
        // a process the page never showed comes along (its pool, when it has one, is carried with it); one whose pool or elements were drawn and deleted stays gone
        let was_drawn = ids.iter().any(|id| drawn.contains(id)) || drawn_pools.contains(process.id.as_str());
        if wanted.contains(&process.id) || !was_drawn {
            defs.roots.push(Root::Process(process.clone()));
        }
    }
    let have_simple: HashSet<(String, String)> = defs.roots.iter().filter_map(|r| if let Root::Simple(k, s) = r { Some((k.xml_name().to_string(), s.id.clone())) } else { None }).collect();
    let used_stores: HashSet<String> = defs
        .processes()
        .flat_map(|p| p.content.items.iter())
        .filter_map(|i| if let FlowItem::DataStoreReference(r) = i { r.target_ref.clone() } else { None })
        .collect();
    defs.roots.retain(|r| !matches!(r, Root::Simple(SimpleKind::DataStore, s) if s.id.starts_with("DataStore_") && !used_stores.contains(&s.id)));
    for root in &src.roots {
        match root {
            Root::Simple(kind, simple) if !have_simple.contains(&(kind.xml_name().to_string(), simple.id.clone())) => defs.roots.insert(0, root.clone()),
            Root::Other(_) => defs.roots.insert(0, root.clone()),
            _ => {}
        }
    }
    let mut flows = HashSet::new();
    for process in defs.processes() {
        all_flow_ids(&process.content, &mut flows);
    }
    for root in &mut defs.roots {
        if let Root::Process(process) = root {
            clear_dangling_defaults(&mut process.content, &flows);
        }
    }
    notes.push("The file's own details (conditions, timer values, message references, extension content, elements the page does not show) were kept from the file the drawing was opened from.".to_string());
}

fn data_value<'a>(shape: &'a layoutcraft_model::Shape, name: &str) -> Option<&'a str> {
    shape.data.iter().find(|row| row.name == name).map(|row| row.value.as_str())
}

fn event_definition(sign: notation::Sign) -> Option<EventDefinitionKind> {
    use notation::Sign;
    Some(match sign {
        Sign::None | Sign::Multiple | Sign::ParallelMultiple => return None,
        Sign::Message => EventDefinitionKind::Message { message_ref: None },
        Sign::Timer => EventDefinitionKind::Timer { kind: None, value: None },
        Sign::Error => EventDefinitionKind::Error { error_ref: None },
        Sign::Escalation => EventDefinitionKind::Escalation { escalation_ref: None },
        Sign::Signal => EventDefinitionKind::Signal { signal_ref: None },
        // the schema asks for a condition element; an empty one says "not stated yet"
        Sign::Conditional => EventDefinitionKind::Conditional { condition: Some(Expression { text: String::new(), language: None, formal: true }) },
        Sign::Link => EventDefinitionKind::Link { name: None },
        Sign::Terminate => EventDefinitionKind::Terminate,
        Sign::Cancel => EventDefinitionKind::Cancel,
        Sign::Compensation => EventDefinitionKind::Compensate { activity_ref: None, wait_for_completion: None },
    })
}

fn loop_element(repeat: notation::Repeat) -> Option<Loop> {
    use layoutcraft_bpmn::xml::Element;
    let (kind, local, sequential) = match repeat {
        notation::Repeat::None | notation::Repeat::Compensation => return None,
        notation::Repeat::Loop => (LoopKind::Standard, "standardLoopCharacteristics", false),
        notation::Repeat::Parallel => (LoopKind::MultiInstanceParallel, "multiInstanceLoopCharacteristics", false),
        notation::Repeat::Sequential => (LoopKind::MultiInstanceSequential, "multiInstanceLoopCharacteristics", true),
    };
    let mut element = Element::new(MODEL, local);
    if sequential {
        element.set_attr("isSequential", "true");
    }
    Some(Loop { kind, element })
}

fn is_activity(spec: &Spec) -> bool {
    matches!(spec, Spec::Task { .. } | Spec::Collapsed { .. } | Spec::CallActivity { .. } | Spec::Expanded { .. })
}

fn flow_node_of(drawn: &Drawn, attached_to: Option<String>, notes: &mut Vec<String>) -> Option<FlowNode> {
    let name = (!drawn.name.is_empty()).then(|| drawn.name.clone());
    let kind = match drawn.spec {
        Spec::Event { position, interrupting, sign } => {
            let definitions: Vec<EventDefinition> = event_definition(sign).map(|kind| EventDefinition { id: None, kind, common: Common::default() }).into_iter().collect();
            if matches!(sign, notation::Sign::Multiple | notation::Sign::ParallelMultiple) {
                notes.push(format!("The event {} shows several definitions; the page does not say which, so none is written.", drawn.id));
            }
            NodeKind::Event(Event {
                position,
                definitions,
                attached_to,
                cancel_activity: (position == EventPosition::Boundary && !interrupting).then_some(false),
                is_interrupting: (position == EventPosition::Start && !interrupting).then_some(false),
                parallel_multiple: (sign == notation::Sign::ParallelMultiple).then_some(true),
                io: Vec::new(),
            })
        }
        Spec::Gateway { kind, parallel_event, .. } => NodeKind::Gateway(Gateway {
            kind,
            default_flow: None,
            instantiate: None,
            event_gateway_type: (kind == GatewayKind::EventBased && parallel_event).then(|| "Parallel".to_string()),
        }),
        Spec::Task { kind, repeat } => NodeKind::Task(kind, Activity { loop_characteristics: loop_element(repeat), ..Activity::default() }),
        Spec::CallActivity { repeat } => NodeKind::CallActivity { called_element: None, activity: Activity { loop_characteristics: loop_element(repeat), ..Activity::default() } },
        Spec::Collapsed { kind, repeat } => {
            let activity = Activity { loop_characteristics: loop_element(repeat), ..Activity::default() };
            if kind == notation::SubKind::CallActivity {
                NodeKind::CallActivity { called_element: None, activity }
            } else {
                NodeKind::SubProcess(sub_process(kind, activity))
            }
        }
        Spec::Expanded { kind } => NodeKind::SubProcess(sub_process(kind, Activity::default())),
        _ => return None,
    };
    Some(FlowNode { id: drawn.id.clone(), name, kind, incoming: Vec::new(), outgoing: Vec::new(), common: Common::default() })
}

fn sub_process(kind: notation::SubKind, activity: Activity) -> SubProcess {
    SubProcess {
        kind: match kind {
            notation::SubKind::AdHoc => SubProcessKind::AdHoc,
            notation::SubKind::Transaction => SubProcessKind::Transaction,
            _ => SubProcessKind::Embedded,
        },
        triggered_by_event: kind == notation::SubKind::Event,
        activity,
        content: FlowContent::default(),
    }
}

impl Engine {
    /// Process documentation of `page` as a standalone HTML document: the processes and pools, the diagram as inline SVG, a table of
    /// the flow nodes and sequence flows (name, type, pool/lane, documentation), the export's notes about what the page cannot say as
    /// BPMN, and a small glossary. Built from `export_bpmn`, so it says what the page says and nothing invented.
    pub fn bpmn_documentation(&self, page: usize) -> Result<BpmnDocumentation, String> {
        let exported = self.export_bpmn(page)?;
        let (defs, _report) = layoutcraft_bpmn::read(exported.text.as_bytes()).map_err(|e| e.to_string())?;
        let docs_page = self.bpmn_docs_page(page)?;
        let attr_defs = &docs_page.attributes;
        let attr_values: HashMap<String, BTreeMap<String, String>> = docs_page.elements.iter().map(|element| (element.id.clone(), element.attributes.clone())).collect();
        let performers_page = self.bpmn_performers_page(page)?;
        let performer_defs: HashMap<&str, &PerformerDef> = performers_page.definitions.iter().map(|def| (def.id.as_str(), def)).collect();
        let process_performers: HashMap<String, Vec<String>> = performers_page
            .processes
            .iter()
            .map(|process| (process.id.clone(), performer_labels(&process.performers, &performer_defs)))
            .filter(|(_, names)| !names.is_empty())
            .collect();
        let element_performers: HashMap<String, Vec<String>> = performers_page
            .elements
            .iter()
            .map(|element| (element.id.clone(), performer_labels(&element.performers, &performer_defs)))
            .filter(|(_, names)| !names.is_empty())
            .collect();
        let title = self.document().and_then(|doc| doc.pages.get(page)).map(|p| p.name.clone()).unwrap_or_else(|| "Process".to_string());
        let svg = match self.svg(page, false) {
            Some(Ok(svg)) => {
                let start = svg.find("<svg").unwrap_or(0);
                svg[start..].to_string()
            }
            Some(Err(error)) => return Err(error),
            None => return Err(format!("no page {page}")),
        };
        let mut html = String::new();
        html.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>");
        html.push_str(&escape_html(&title));
        html.push_str(" - process documentation</title>\n<style>body{font-family:system-ui,sans-serif;line-height:1.45;max-width:70rem;margin:2rem auto;padding:0 1rem;color:#111;background:#fff}h1,h2{line-height:1.2}table{border-collapse:collapse;width:100%}th,td{border:1px solid #bbb;padding:.35rem .5rem;text-align:left;vertical-align:top}th{background:#f2f2f2}.diagram{overflow:auto;border:1px solid #bbb;padding:.5rem}.note{color:#444}@page{margin:15mm}@media print{body{max-width:none;margin:0;padding:0}h1,h2{break-after:avoid}tr{break-inside:avoid}thead{display:table-header-group}th{-webkit-print-color-adjust:exact;print-color-adjust:exact}.diagram{overflow:visible;border:0;padding:0;break-inside:avoid}.diagram svg{max-width:100%;max-height:23cm;width:auto;height:auto}}</style>\n</head>\n<body>\n");
        html.push_str(&format!("<h1>{}</h1>\n<p class=\"note\">Process documentation made by LayoutCraft from the drawing, based on BPMN 2.0. It describes the diagram; it is not an executable process and not a conformance claim.</p>\n", escape_html(&title)));

        let pool_of = pool_names(&defs);
        html.push_str("<h2>Processes</h2>\n<ul>\n");
        for collaboration in defs.collaborations() {
            let name = format_collaboration(collaboration);
            html.push_str(&format!("<li><strong>{}</strong> (collaboration)", escape_html(&name)));
            let doc = html_documentation(&collaboration.common);
            if !doc.is_empty() {
                html.push_str(&format!(" - {doc}"));
            }
            html.push_str("</li>\n");
            for participant in &collaboration.participants {
                let name = participant.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| participant.id.clone());
                match participant.process_ref.as_deref() {
                    Some(process_ref) => html.push_str(&format!("<li><strong>{}</strong> (pool) refers to process <code>{}</code>", escape_html(&name), escape_html(process_ref))),
                    None => html.push_str(&format!("<li><strong>{}</strong> (pool, black box: no process shown)", escape_html(&name))),
                }
                let doc = html_documentation(&participant.common);
                if !doc.is_empty() {
                    html.push_str(&format!(" - {doc}"));
                }
                html.push_str("</li>\n");
            }
        }
        if defs.processes().next().is_none() && defs.collaborations().next().is_none() {
            html.push_str("<li>No process is shown on this page.</li>\n");
        }
        for process in defs.processes() {
            let name = process.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| process.id.clone());
            let pool = pool_of.get(process.id.as_str()).map(|p| format!(" in pool {}", escape_html(p))).unwrap_or_default();
            html.push_str(&format!("<li><strong>{}</strong> (process{}, id <code>{}</code>)", escape_html(&name), pool, escape_html(&process.id)));
            let doc = html_documentation(&process.common);
            if !doc.is_empty() {
                html.push_str(&format!(" - {doc}"));
            }
            if let Some(names) = process_performers.get(&process.id).filter(|names| !names.is_empty()) {
                html.push_str(&format!(" - Performers: {}", escape_html(&names.join(", "))));
            }
            html.push_str("</li>\n");
        }
        html.push_str("</ul>\n");

        html.push_str("<h2>Diagram</h2>\n<div class=\"diagram\">\n");
        html.push_str(&svg);
        html.push_str("\n</div>\n");

        let rows = element_rows(&defs, &pool_of, attr_defs, &attr_values, &element_performers);
        let any_performers = rows.iter().any(|row| !row.performers.is_empty());
        html.push_str("<h2>Elements</h2>\n<table>\n<thead><tr><th>Name</th><th>Type</th><th>Pool / lane</th><th>Documentation</th>");
        if any_performers {
            html.push_str("<th>Performers</th>");
        }
        for def in attr_defs {
            html.push_str(&format!("<th>{}</th>", escape_html(def.name.trim())));
        }
        html.push_str("</tr></thead>\n<tbody>\n");
        for row in &rows {
            html.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td>", escape_html(&row.name), escape_html(&row.kind), escape_html(&row.place), row.documentation_html));
            if any_performers {
                html.push_str(&format!("<td>{}</td>", escape_html(&row.performers.join(", "))));
            }
            for (_, _, attr_html) in &row.attributes {
                html.push_str(&format!("<td>{attr_html}</td>"));
            }
            html.push_str("</tr>\n");
        }
        if rows.is_empty() {
            html.push_str(&format!("<tr><td colspan=\"{}\">No flow nodes or sequence flows are shown on this page.</td></tr>\n", 4 + usize::from(any_performers) + attr_defs.len()));
        }
        html.push_str("</tbody>\n</table>\n");

        if !exported.notes.is_empty() {
            html.push_str("<h2>Notes about this drawing</h2>\n<ul>\n");
            for note in &exported.notes {
                html.push_str(&format!("<li>{}</li>\n", escape_html(note)));
            }
            html.push_str("</ul>\n");
        }

        html.push_str("<h2>Glossary</h2>\n<dl>\n");
        for (term, meaning) in GLOSSARY {
            html.push_str(&format!("<dt><strong>{}</strong></dt><dd>{}</dd>\n", escape_html(term), escape_html(meaning)));
        }
        html.push_str("</dl>\n</body>\n</html>\n");
        Ok(BpmnDocumentation { html, csv: elements_to_csv(&rows, attr_defs), xlsx: elements_to_xlsx(&rows, attr_defs)?, notes: exported.notes, title, rows, processes: process_lines(&defs, &process_performers), attributes: attr_defs.clone() })
    }

    /// The process documentation of `page` as a Word document (`.docx`): the sections of
    /// `bpmn_documentation` (processes, diagram, elements, notes, glossary), with the diagram as a picture.
    pub fn bpmn_documentation_docx(&self, page: usize) -> Result<Vec<u8>, String> {
        let made = self.bpmn_documentation(page)?;
        let png = self.png_with_options(page, 2.0, false).ok_or_else(|| format!("no page {page}"))??;
        // the size stands at a fixed place in a PNG; the picture is twice the page's pixels
        let side = |at: usize| png.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).ok_or("the page picture has no size");
        documentation_to_docx(&made.title, (&png, side(16)? / 2, side(20)? / 2), &made.processes, &made.rows, &made.notes, &made.attributes)
    }

    /// Check the process `page` shows (what `export_bpmn` would write) and say what is wrong, in words, with the shape each finding is about.
    pub fn check_bpmn(&self, page: usize) -> Result<Vec<BpmnIssue>, String> {
        let exported = self.export_bpmn(page)?;
        let (defs, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).map_err(|e| e.to_string())?;
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let connector_ids: Vec<String> = page_data.connectors.iter().filter_map(|c| c.visio_id.clone()).collect();
        let connector_by_bpmn: HashMap<String, String> = connector_ids.iter().filter_map(|id| Some((self.shape_data(page, id).remove("BPMN_Id")?, id.clone()))).collect();
        let shape_of = |element: &str| -> Option<String> {
            if let Some(shape) = page_data.shapes.iter().find(|s| data_value(s, "BPMN_Id") == Some(element) && data_value(s, "BPMN_LabelOf").is_none()) {
                return shape.visio_id.clone();
            }
            if let Some(id) = connector_by_bpmn.get(element) {
                return Some(id.clone());
            }
            let visio = element.strip_prefix("Shape_").or_else(|| element.strip_prefix("Flow_"))?;
            (page_data.shapes.iter().any(|s| s.visio_id.as_deref() == Some(visio)) || connector_ids.iter().any(|c| c == visio)).then(|| visio.to_string())
        };
        Ok(layoutcraft_bpmn::check::check(&defs)
            .into_iter()
            .map(|issue| BpmnIssue { severity: issue.severity.word(), rule: issue.rule, shape: shape_of(&issue.element), message: issue.message })
            .collect())
    }

    /// The drawing on `page` as a BPMN 2.0 file: what the page shows (shapes of the BPMN stencil, glued connectors) written as the elements and
    /// the diagram they stand for. What a drawing cannot say (the message a flow carries, a condition) is not invented.
    pub fn export_bpmn(&self, page: usize) -> Result<BpmnExport, String> {
        let (defs, notes) = self.export_bpmn_model(page)?;
        Ok(BpmnExport { text: layoutcraft_bpmn::write(&defs), notes })
    }

    /// The drawing on `page` as a plain XPDL 2.2 file (`Package` in `http://www.wfmc.org/2009/XPDL2.2`): the same page model as
    /// `export_bpmn` written as pools, lanes, processes, activities, events, gateways, sub-processes, transitions, message flows,
    /// data, artifacts, documentation and diagram graphics. What the XPDL mapping cannot say is returned in `notes`; changes nothing.
    pub fn export_xpdl(&self, page: usize) -> Result<BpmnExport, String> {
        let (defs, mut notes) = self.export_bpmn_model(page)?;
        let (text, mut xpdl_notes) = layoutcraft_bpmn::xpdl::write_xpdl(&defs).map_err(|error| error.to_string())?;
        notes.append(&mut xpdl_notes);
        Ok(BpmnExport { text, notes })
    }

    fn export_bpmn_model(&self, page: usize) -> Result<(Definitions, Vec<String>), String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let size: Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
        let page_height = size["h"].as_f64().ok_or("the page has no height")? * PX;
        let mut notes: Vec<String> = Vec::new();
        // which master each shape was made from
        let masters: Vec<Value> = serde_json::from_str(&self.page_masters_json(page)?).map_err(|e| e.to_string())?;
        let mut spec_of_shape: HashMap<String, Spec> = HashMap::new();
        for master in &masters {
            let (Some(id), Some(name)) = (master["id"].as_str(), master["name"].as_str()) else { continue };
            let Some(spec) = notation::spec_of_name(name) else { continue };
            for shape in self.shapes_by(page, Some(id), None)? {
                spec_of_shape.insert(shape, spec);
            }
        }
        // text shapes that are the label of another shape
        let mut label_of: HashMap<String, &layoutcraft_model::Shape> = HashMap::new();
        for shape in &page_data.shapes {
            if let Some(owner) = data_value(shape, "BPMN_LabelOf") {
                label_of.insert(owner.to_string(), shape);
            }
        }
        let mut drawn: Vec<Drawn> = Vec::new();
        let mut detail_rows: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut all_rows: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut used: HashSet<String> = HashSet::new();
        for shape in &page_data.shapes {
            let Some(visio) = shape.visio_id.as_deref() else { continue };
            let Some(spec) = spec_of_shape.get(visio).copied() else { continue };
            let mut id = data_value(shape, "BPMN_Id").map(str::to_string).filter(|id| !id.is_empty()).unwrap_or_else(|| format!("Shape_{visio}"));
            if !used.insert(id.clone()) {
                id = format!("{id}_{visio}");
                used.insert(id.clone());
            }
            all_rows.insert(id.clone(), shape.data.iter().map(|r| (r.name.clone(), r.value.clone())).collect());
            let extra: HashMap<String, String> = shape.data.iter().filter(|r| r.name.starts_with("BPMN_") && !matches!(r.name.as_str(), "BPMN_Id" | "BPMN_Type" | "BPMN_LabelOf")).map(|r| (r.name.clone(), r.value.clone())).collect();
            if !extra.is_empty() {
                detail_rows.insert(id.clone(), extra);
            }
            let label = label_of.get(&id).or_else(|| label_of.get(data_value(shape, "BPMN_Id").unwrap_or("")));
            let name = label.map(|l| l.label.clone()).filter(|text| !text.is_empty()).unwrap_or_else(|| shape.label.clone());
            let label_rect = label.filter(|_| !matches!(spec, Spec::Pool { .. } | Spec::Lane { .. })).map(|l| (l.x, l.y, l.w, l.h));
            drawn.push(Drawn { visio: visio.to_string(), id, spec, rect: (shape.x, shape.y, shape.w, shape.h), name: name.trim().to_string(), label_rect, z: shape.z.unwrap_or(0.0) });
        }
        if drawn.is_empty() {
            return Err("The page has no shapes of the BPMN stencil to write.".to_string());
        }
        drawn.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
        let by_id: HashMap<&str, usize> = drawn.iter().enumerate().map(|(k, d)| (d.id.as_str(), k)).collect();

        // pools, and the process each element belongs to (the smallest pool that holds its centre)
        let pools: Vec<usize> = drawn.iter().enumerate().filter(|(_, d)| matches!(d.spec, Spec::Pool { .. })).map(|(k, _)| k).collect();
        let lanes: Vec<usize> = drawn.iter().enumerate().filter(|(_, d)| matches!(d.spec, Spec::Lane { .. })).map(|(k, _)| k).collect();
        let pool_of = |k: usize| -> Option<usize> { pools.iter().copied().filter(|&p| p != k && drawn[p].contains(drawn[k].centre())).min_by(|&a, &b| drawn[a].area().partial_cmp(&drawn[b].area()).unwrap_or(std::cmp::Ordering::Equal)) };
        let source = self.bpmn_source.as_ref();
        // the process id a previous import wrote on the drawing, by the exported element id of the shape that carries it
        let process_id_rows: HashMap<String, String> = drawn
            .iter()
            .filter_map(|d| self.shape_data(page, &d.visio).get("BPMN_ProcessId").filter(|id| !id.is_empty()).map(|id| (d.id.clone(), id.clone())))
            .collect();
        let process_id = |pool: Option<usize>| -> String {
            match pool {
                Some(p) => source
                    .and_then(|s| s.defs.collaborations().flat_map(|c| &c.participants).find(|part| part.id == drawn[p].id))
                    .and_then(|part| part.process_ref.clone())
                    .or_else(|| process_id_rows.get(&drawn[p].id).cloned())
                    .unwrap_or_else(|| format!("Process_{}", drawn[p].id)),
                None => drawn
                    .iter()
                    .enumerate()
                    .find_map(|(k, d)| {
                        if pools.iter().any(|&p| p == k || drawn[p].contains(d.centre())) {
                            return None;
                        }
                        process_id_rows.get(&d.id).cloned()
                    })
                    .or_else(|| {
                        source.and_then(|s| {
                            let used: HashSet<&str> = s.defs.collaborations().flat_map(|c| &c.participants).filter_map(|part| part.process_ref.as_deref()).collect();
                            s.defs.processes().find(|process| !used.contains(process.id.as_str())).map(|process| process.id.clone())
                        })
                    })
                    .unwrap_or_else(|| "Process_1".to_string()),
            }
        };
        // an expanded sub-process holds what lies inside it (the innermost one)
        let expanded: Vec<usize> = drawn.iter().enumerate().filter(|(_, d)| matches!(d.spec, Spec::Expanded { .. })).map(|(k, _)| k).collect();
        let parent_sub = |k: usize| -> Option<usize> { expanded.iter().copied().filter(|&e| e != k && drawn[e].contains(drawn[k].centre()) && drawn[e].area() > drawn[k].area()).min_by(|&a, &b| drawn[a].area().partial_cmp(&drawn[b].area()).unwrap_or(std::cmp::Ordering::Equal)) };
        // a boundary event is attached to the activity whose border its centre is on
        let host_of = |k: usize| -> Option<usize> {
            let (cx, cy) = drawn[k].centre();
            drawn
                .iter()
                .enumerate()
                .filter(|(h, d)| *h != k && is_activity(&d.spec))
                .map(|(h, d)| {
                    let (x, y, w, hgt) = d.rect;
                    let inside_x = cx >= x - 12.0 && cx <= x + w + 12.0;
                    let inside_y = cy >= y - 12.0 && cy <= y + hgt + 12.0;
                    let border = [(cx - x).abs(), (cx - (x + w)).abs(), (cy - y).abs(), (cy - (y + hgt)).abs()].into_iter().fold(f64::MAX, f64::min);
                    (h, if inside_x && inside_y { border } else { f64::MAX })
                })
                .filter(|(_, distance)| *distance <= 14.0)
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(h, _)| h)
        };

        let mut defs = Definitions { target_namespace: "https://layoutcraft.invalid/bpmn".into(), exporter: Some("LayoutCraft".into()), exporter_version: Some(env!("CARGO_PKG_VERSION").into()), ..Definitions::default() };
        defs.id = Some("Definitions_1".into());
        // processes in the order of the page: pools first, a process for what is in no pool last
        let mut processes: Vec<(String, Option<usize>, FlowContent, Vec<LaneSet>)> = Vec::new();
        let ensure = |processes: &mut Vec<(String, Option<usize>, FlowContent, Vec<LaneSet>)>, pool: Option<usize>| -> usize {
            let id = process_id(pool);
            if let Some(at) = processes.iter().position(|(known, ..)| *known == id) {
                return at;
            }
            processes.push((id, pool, FlowContent::default(), Vec::new()));
            processes.len() - 1
        };
        for &p in &pools {
            ensure(&mut processes, Some(p));
        }
        // nodes and artifacts, each in its process or in the sub-process that holds it
        let mut node_process: HashMap<usize, usize> = HashMap::new();
        let mut flow_nodes: HashMap<usize, FlowNode> = HashMap::new();
        for k in 0..drawn.len() {
            let spec = drawn[k].spec;
            if matches!(spec, Spec::Pool { .. } | Spec::Lane { .. } | Spec::Message) {
                continue;
            }
            let at = ensure(&mut processes, pool_of(k));
            node_process.insert(k, at);
            let attached = if matches!(spec, Spec::Event { position: EventPosition::Boundary, .. }) { host_of(k).map(|h| drawn[h].id.clone()) } else { None };
            if matches!(spec, Spec::Event { position: EventPosition::Boundary, .. }) && attached.is_none() {
                notes.push(format!("The boundary event {} is not on the border of an activity; it is written as an intermediate catch event.", drawn[k].id));
            }
            if let Some(mut node) = flow_node_of(&drawn[k], attached.clone(), &mut notes) {
                use notation::Repeat::Compensation;
                if matches!(drawn[k].spec, Spec::Task { repeat: Compensation, .. } | Spec::Collapsed { repeat: Compensation, .. } | Spec::CallActivity { repeat: Compensation }) {
                    set_compensation(&mut node);
                }
                let node = if let (NodeKind::Event(event), None) = (&node.kind, &attached) {
                    if event.position == EventPosition::Boundary {
                        let mut event = event.clone();
                        event.position = EventPosition::IntermediateCatch;
                        FlowNode { kind: NodeKind::Event(event), ..node }
                    } else {
                        node
                    }
                } else {
                    node
                };
                flow_nodes.insert(k, node);
            }
        }
        // connectors
        let connectors: Vec<Value> = serde_json::from_str(&self.connectors_json(page)?).map_err(|e| e.to_string())?;
        let index_of_visio: HashMap<&str, usize> = drawn.iter().enumerate().map(|(k, d)| (d.visio.as_str(), k)).collect();
        struct Out {
            id: String,
            kind: LinkKind,
            from: usize,
            to: usize,
            name: String,
            route: Vec<(f64, f64)>,
        }
        let mut outs: Vec<Out> = Vec::new();
        for connector in &connectors {
            let Some(visio) = connector["id"].as_str() else { continue };
            let glued = |end: &str| connector[end]["glue"]["sheet"].as_str().and_then(|sheet| index_of_visio.get(sheet).copied());
            let (Some(from), Some(to)) = (glued("begin"), glued("end")) else {
                notes.push(format!("A connector (shape {visio}) is not glued to two BPMN shapes and is not written."));
                continue;
            };
            let rows = self.shape_data(page, visio);
            let declared = rows.get("BPMN_Type").map(String::as_str).unwrap_or("");
            let label = page_data.connectors.iter().find(|c| c.visio_id.as_deref() == Some(visio)).map(|c| c.label.trim().to_string()).unwrap_or_default();
            let (from_spec, to_spec) = (drawn[from].spec, drawn[to].spec);
            let is_artifact = |spec: Spec| matches!(spec, Spec::TextAnnotation | Spec::Group);
            let is_data = |spec: Spec| matches!(spec, Spec::Data { .. } | Spec::DataStore);
            let kind = match declared {
                "sequenceFlow" => LinkKind::Sequence,
                "messageFlow" => LinkKind::Message,
                "association" => LinkKind::Association,
                "dataAssociation" => LinkKind::DataAssociation,
                _ if is_artifact(from_spec) || is_artifact(to_spec) => LinkKind::Association,
                _ if is_data(from_spec) || is_data(to_spec) => LinkKind::DataAssociation,
                _ if pool_of(from) != pool_of(to) && pool_of(from).is_some() && pool_of(to).is_some() => LinkKind::Message,
                _ => LinkKind::Sequence,
            };
            let route: Vec<(f64, f64)> = connector["route"].as_array().map(|points| points.iter().filter_map(|p| Some((p[0].as_f64()? * PX, page_height - p[1].as_f64()? * PX))).collect()).unwrap_or_default();
            let id = rows.get("BPMN_Id").cloned().filter(|id| !id.is_empty()).unwrap_or_else(|| format!("Flow_{visio}"));
            let id = if used.insert(id.clone()) { id } else { format!("{id}_{visio}") };
            let extra: HashMap<String, String> = rows.iter().filter(|(k, _)| k.starts_with("BPMN_") && !matches!(k.as_str(), "BPMN_Id" | "BPMN_Type")).map(|(k, v)| (k.clone(), v.clone())).collect();
            if !extra.is_empty() {
                detail_rows.insert(id.clone(), extra);
            }
            all_rows.insert(id.clone(), rows);
            outs.push(Out { id, kind, from, to, name: label, route });
        }
        // lanes
        for &lane in &lanes {
            // a lane lies in the smallest pool that holds it; lanes of a process without a pool belong to the process of no pool
            let pool = drawn.iter().enumerate().filter(|(p, d)| pools.contains(p) && d.contains(drawn[lane].centre())).min_by(|a, b| a.1.area().partial_cmp(&b.1.area()).unwrap_or(std::cmp::Ordering::Equal)).map(|(p, _)| p);
            let at = ensure(&mut processes, pool);
            let members: Vec<String> = flow_nodes.keys().copied().filter(|k| node_process.get(k) == Some(&at) && drawn[lane].contains(drawn[*k].centre())).map(|k| drawn[k].id.clone()).collect();
            let mut members = members;
            members.sort_by_key(|id| by_id.get(id.as_str()).copied().unwrap_or(0));
            let entry = Lane { id: drawn[lane].id.clone(), name: (!drawn[lane].name.is_empty()).then(|| drawn[lane].name.clone()), flow_node_refs: members, child_lane_set: None, common: Common::default() };
            if processes[at].3.is_empty() {
                processes[at].3.push(LaneSet { id: Some(format!("LaneSet_{}", pool.map_or("1", |p| drawn[p].id.as_str()))), name: None, lanes: Vec::new(), common: Common::default() });
            }
            processes[at].3[0].lanes.push(entry);
        }
        let mut sequence_ids: Vec<usize> = Vec::new();
        for (n, out) in outs.iter().enumerate() {
            if out.kind == LinkKind::Sequence && flow_nodes.contains_key(&out.from) && flow_nodes.contains_key(&out.to) {
                sequence_ids.push(n);
            }
        }
        // place nodes, flows and artifacts into their containers (a sub-process holds what lies inside it)
        let mut sub_content: HashMap<usize, FlowContent> = HashMap::new();
        let add_item = |k: usize, item: FlowItem, processes: &mut Vec<(String, Option<usize>, FlowContent, Vec<LaneSet>)>, sub_content: &mut HashMap<usize, FlowContent>| {
            match parent_sub(k) {
                Some(sub) => sub_content.entry(sub).or_default().items.push(item),
                _ => processes[node_process[&k]].2.items.push(item),
            }
        };
        // incoming/outgoing
        for &n in &sequence_ids {
            let out = &outs[n];
            if let Some(node) = flow_nodes.get_mut(&out.from) {
                node.outgoing.push(out.id.clone());
            }
            if let Some(node) = flow_nodes.get_mut(&out.to) {
                node.incoming.push(out.id.clone());
            }
        }
        // a connector between data and an activity is that activity's input or output, by its direction; a connector to an
        // event's data association is kept through the event's own io elements (merged from the opened file)
        let source_event_assocs: HashSet<String> = self
            .bpmn_source
            .as_ref()
            .map(|source| {
                fn walk(content: &FlowContent, out: &mut HashSet<String>) {
                    for node in content.nodes() {
                        if let NodeKind::Event(event) = &node.kind {
                            for element in &event.io {
                                if matches!(element.name.local.as_str(), "dataInputAssociation" | "dataOutputAssociation") {
                                    if let Some(id) = element.attr("id") {
                                        out.insert(id.to_string());
                                    }
                                }
                            }
                        }
                        if let NodeKind::SubProcess(sub) = &node.kind {
                            walk(&sub.content, out);
                        }
                    }
                }
                let mut out = HashSet::new();
                for process in source.defs.processes() {
                    walk(&process.content, &mut out);
                }
                out
            })
            .unwrap_or_default();
        let mut on_activity: HashSet<usize> = HashSet::new();
        for (n, out) in outs.iter().enumerate() {
            if out.kind != LinkKind::DataAssociation {
                continue;
            }
            let is_data = |k: usize| matches!(drawn[k].spec, Spec::Data { .. } | Spec::DataStore);
            let input = is_data(out.from);
            let (data, other) = if input { (out.from, out.to) } else { (out.to, out.from) };
            if !is_data(data) || is_data(other) {
                continue;
            }
            let data_id = drawn[data].id.clone();
            let Some(node) = flow_nodes.get_mut(&other) else { continue };
            if matches!(node.kind, NodeKind::Event(_)) {
                if source_event_assocs.contains(&out.id) {
                    on_activity.insert(n);
                }
                continue;
            }
            let activity = match &mut node.kind {
                NodeKind::Task(_, activity) | NodeKind::CallActivity { activity, .. } => activity,
                NodeKind::SubProcess(sub) => &mut sub.activity,
                _ => continue,
            };
            let mut association = DataAssociation { id: Some(out.id.clone()), sources: Vec::new(), target: None, common: Common::default() };
            if input {
                // an input needs something on the activity to point at; a property that stands for it
                let property = format!("Property_{}", out.id);
                let mut element = Element::new("http://www.omg.org/spec/BPMN/20100524/MODEL", "property");
                element.set_attr("id", &property);
                element.set_attr("name", "__targetRef_placeholder");
                activity.io.push(element);
                association.sources.push(data_id);
                association.target = Some(property);
                activity.data_inputs.push(association);
            } else {
                association.target = Some(data_id);
                activity.data_outputs.push(association);
            }
            on_activity.insert(n);
        }
        let mut keyed: Vec<(usize, FlowItem)> = Vec::new();
        for (k, d) in drawn.iter().enumerate() {
            if !node_process.contains_key(&k) {
                continue;
            }
            let item = match d.spec {
                // data inputs/outputs of a process or activity are drawn from their ioSpecification and kept there as written;
                // they are not flow elements of their own
                Spec::Data { kind: DataKind::Input, .. } | Spec::Data { kind: DataKind::Output, .. } => continue,
                Spec::Data { collection, .. } => {
                    let mut common = Common::default();
                    if collection {
                        common.set_attr("isCollection", "true");
                    }
                    let object = Simple { id: format!("DataObject_{}", drawn[k].id), name: (!drawn[k].name.is_empty()).then(|| drawn[k].name.clone()), common };
                    keyed.push((k, FlowItem::DataObject(object.clone())));
                    FlowItem::DataObjectReference(DataReference { id: drawn[k].id.clone(), name: object.name.clone(), target_ref: Some(object.id), common: Common::default() })
                }
                Spec::DataStore => {
                    let store = Simple { id: format!("DataStore_{}", drawn[k].id), name: (!drawn[k].name.is_empty()).then(|| drawn[k].name.clone()), common: Common::default() };
                    defs.roots.push(Root::Simple(SimpleKind::DataStore, store.clone()));
                    FlowItem::DataStoreReference(DataReference { id: drawn[k].id.clone(), name: store.name.clone(), target_ref: Some(store.id), common: Common::default() })
                }
                Spec::TextAnnotation => FlowItem::Artifact(Artifact::TextAnnotation { id: drawn[k].id.clone(), text_format: None, text: drawn[k].name.clone(), common: Common::default() }),
                Spec::Group => FlowItem::Artifact(Artifact::Group { id: drawn[k].id.clone(), category_value_ref: None, common: Common::default() }),
                _ => match flow_nodes.remove(&k) {
                    Some(node) => FlowItem::Node(Box::new(node)),
                    None => continue,
                },
            };
            keyed.push((k, item));
        }
        for (k, item) in keyed {
            add_item(k, item, &mut processes, &mut sub_content);
        }
        // the flows
        for &n in &sequence_ids {
            let out = &outs[n];
            let flow = SequenceFlow { id: out.id.clone(), name: (!out.name.is_empty()).then(|| out.name.clone()), source_ref: drawn[out.from].id.clone(), target_ref: drawn[out.to].id.clone(), is_immediate: None, condition: None, common: Common::default() };
            add_item(out.from, FlowItem::Flow(flow), &mut processes, &mut sub_content);
        }
        let mut collaboration = Collaboration { id: "Collaboration_1".into(), name: None, participants: Vec::new(), message_flows: Vec::new(), artifacts: Vec::new(), rest: Vec::new(), common: Common::default() };
        for (n, out) in outs.iter().enumerate() {
            if on_activity.contains(&n) {
                continue;
            }
            match out.kind {
                LinkKind::Message => collaboration.message_flows.push(MessageFlow { id: out.id.clone(), name: (!out.name.is_empty()).then(|| out.name.clone()), source_ref: drawn[out.from].id.clone(), target_ref: drawn[out.to].id.clone(), message_ref: None, common: Common::default() }),
                LinkKind::Association | LinkKind::DataAssociation => {
                    if out.kind == LinkKind::DataAssociation {
                        notes.push(format!("The data association {} is written as an association: it does not join data to a task, sub-process or call activity.", out.id));
                    }
                    let artifact = Artifact::Association { id: out.id.clone(), source_ref: drawn[out.from].id.clone(), target_ref: drawn[out.to].id.clone(), direction: Some(if out.kind == LinkKind::DataAssociation { AssociationDirection::One } else { AssociationDirection::None }), common: Common::default() };
                    match node_process.get(&out.from) {
                        Some(&at) => processes[at].2.items.push(FlowItem::Artifact(artifact)),
                        None => collaboration.artifacts.push(artifact),
                    }
                }
                LinkKind::Sequence if !sequence_ids.iter().any(|&n| outs[n].id == out.id) => {
                    notes.push(format!("The connection {} joins something that is not a flow node and is left out.", out.id));
                }
                LinkKind::Sequence => {}
            }
        }
        // put the sub-process content in and the processes into the definitions
        fn nest(items: &mut [FlowItem], sub_content: &mut HashMap<String, FlowContent>) {
            for item in items.iter_mut() {
                if let FlowItem::Node(node) = item {
                    if let NodeKind::SubProcess(sub) = &mut node.kind {
                        if let Some(mut content) = sub_content.remove(&node.id) {
                            nest(&mut content.items, sub_content);
                            sub.content = content;
                        }
                    }
                }
            }
        }
        let mut sub_by_id: HashMap<String, FlowContent> = sub_content.into_iter().map(|(k, content)| (drawn[k].id.clone(), content)).collect();
        for (id, pool, mut content, lane_sets) in processes {
            nest(&mut content.items, &mut sub_by_id);
            content.lane_sets = lane_sets;
            let name = pool.map(|p| drawn[p].name.clone()).filter(|name| !name.is_empty());
            if let Some(p) = pool {
                collaboration.participants.push(Participant { id: drawn[p].id.clone(), name: name.clone(), process_ref: Some(id.clone()), common: Common::default() });
            }
            if content.items.is_empty() && pool.is_none() {
                continue;
            }
            defs.roots.push(Root::Process(Process { id, name, is_executable: Some(false), content, common: Common::default() }));
        }
        if !collaboration.participants.is_empty() {
            defs.roots.insert(0, Root::Collaboration(collaboration));
        }
        if let Some(source) = &self.bpmn_source {
            let drawn_on_page: HashSet<String> = source.pages.get(page).cloned().unwrap_or_default();
            merge_source(&mut defs, &source.defs, &drawn_on_page, &mut notes);
        }
        apply_details(&mut defs, &detail_rows);
        name_references(&mut defs, &detail_rows, &mut notes);
        let meta = self.bpmn_meta();
        crate::bpmn_docs_engine::apply_docs_and_attributes(&mut defs, &meta, &all_rows);
        crate::bpmn_performers_engine::apply_performers(&mut defs, &meta, &all_rows);
        // the diagram: shapes in the order of the page, then the edges
        let mut items: Vec<DiItem> = Vec::new();
        for d in &drawn {
            let horizontal = !matches!(d.spec, Spec::Pool { horizontal: false } | Spec::Lane { horizontal: false });
            items.push(DiItem::Shape(Shape {
                id: format!("Shape_{}", d.id),
                bpmn_element: Some(d.id.clone()),
                bounds: Bounds { x: d.rect.0, y: d.rect.1, width: d.rect.2, height: d.rect.3 },
                label: d.label_rect.map(|(x, y, w, h)| Label { label_style: None, bounds: Some(Bounds { x, y, width: w, height: h }), common: Common::default() }),
                is_horizontal: matches!(d.spec, Spec::Pool { .. } | Spec::Lane { .. }).then_some(horizontal),
                is_expanded: match d.spec {
                    Spec::Expanded { .. } => Some(true),
                    Spec::Collapsed { .. } => Some(false),
                    _ => None,
                },
                is_marker_visible: match d.spec {
                    Spec::Gateway { kind: GatewayKind::Exclusive, sign_shown, .. } => Some(sign_shown),
                    _ => None,
                },
                common: Common::default(),
            }));
        }
        for out in &outs {
            let written = match out.kind {
                LinkKind::Sequence => sequence_ids.iter().any(|&n| outs[n].id == out.id),
                _ => true,
            };
            if !written {
                continue;
            }
            items.push(DiItem::Edge(Edge {
                id: format!("Edge_{}", out.id),
                bpmn_element: Some(out.id.clone()),
                source_element: Some(format!("Shape_{}", drawn[out.from].id)),
                target_element: Some(format!("Shape_{}", drawn[out.to].id)),
                waypoints: out.route.iter().map(|&(x, y)| Point { x, y }).collect(),
                label: None,
                common: Common::default(),
            }));
        }
        let root_element = defs.collaborations().next().map(|c| c.id.clone()).or_else(|| defs.processes().next().map(|p| p.id.clone()));
        defs.diagrams.push(Diagram { id: Some("Diagram_1".into()), name: None, plane: Plane { id: Some("Plane_1".into()), bpmn_element: root_element, items, common: Common::default() }, label_styles: Vec::new(), common: Common::default() });
        Ok((defs, notes))
    }
}

/// The reader's findings as plain sentences.
pub(crate) fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn format_collaboration(collaboration: &layoutcraft_bpmn::model::Collaboration) -> String {
    collaboration.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| collaboration.id.clone())
}

fn collect_lanes(set: &layoutcraft_bpmn::model::LaneSet, prefix: Option<&str>, map: &mut HashMap<String, String>) {
    for lane in &set.lanes {
        let own = lane.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| lane.id.clone());
        let name = match prefix {
            Some(parent) => format!("{parent} / {own}"),
            None => own,
        };
        for node in &lane.flow_node_refs {
            map.insert(node.clone(), name.clone());
        }
        if let Some(child) = &lane.child_lane_set {
            collect_lanes(child, Some(&name), map);
        }
    }
}

fn place_name(pool: Option<&str>, lane: Option<&str>) -> String {
    match (pool, lane) {
        (Some(pool), Some(lane)) => format!("{pool} / {lane}"),
        (Some(pool), None) => pool.to_string(),
        (None, Some(lane)) => lane.to_string(),
        (None, None) => String::new(),
    }
}

/// The pool name of each process a named participant refers to.
fn pool_names(defs: &layoutcraft_bpmn::model::Definitions) -> HashMap<&str, &str> {
    let mut pool_of = HashMap::new();
    for collaboration in defs.collaborations() {
        for participant in &collaboration.participants {
            if let (Some(process_ref), Some(name)) = (participant.process_ref.as_deref(), participant.name.as_deref().filter(|n| !n.trim().is_empty())) {
                pool_of.insert(process_ref, name);
            }
        }
    }
    pool_of
}

/// The elements table of every process of `defs`.
fn element_rows(defs: &layoutcraft_bpmn::model::Definitions, pool_of: &HashMap<&str, &str>, attr_defs: &[AttributeDef], values: &HashMap<String, BTreeMap<String, String>>, performers: &HashMap<String, Vec<String>>) -> Vec<ElementRow> {
    let mut rows = Vec::new();
    for process in defs.processes() {
        let mut lanes = HashMap::new();
        for set in &process.content.lane_sets {
            collect_lanes(set, None, &mut lanes);
        }
        collect_elements(&process.content, pool_of.get(process.id.as_str()).copied(), None, &lanes, attr_defs, values, performers, &mut rows);
    }
    rows
}

/// The rows of the elements table for `content`: its flow nodes and sequence flows, and those inside its sub-processes, under the
/// lane that holds the sub-process.
fn collect_elements(content: &FlowContent, pool: Option<&str>, inherited: Option<&str>, lanes: &HashMap<String, String>, attr_defs: &[AttributeDef], values: &HashMap<String, BTreeMap<String, String>>, performers: &HashMap<String, Vec<String>>, rows: &mut Vec<ElementRow>) {
    let text = |common: &layoutcraft_bpmn::model::Common| common.documentation.iter().map(|d| documentation_plain(d.text.trim())).filter(|t| !t.trim().is_empty()).collect();
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                let lane = lanes.get(&node.id).map(String::as_str).or(inherited);
                let name = node.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_default();
                rows.push(ElementRow {
                    id: node.id.clone(),
                    name,
                    kind: type_label(&node_type(node)).to_string(),
                    place: place_name(pool, lane),
                    documentation: text(&node.common),
                    documentation_html: html_documentation(&node.common),
                    performers: performers.get(&node.id).cloned().unwrap_or_default(),
                    attributes: element_attributes(&node.id, attr_defs, values),
                });
                if let NodeKind::SubProcess(sub) = &node.kind {
                    collect_elements(&sub.content, pool, lane, lanes, attr_defs, values, performers, rows);
                }
            }
            FlowItem::Flow(flow) => {
                let name = flow.name.clone().unwrap_or_default();
                rows.push(ElementRow {
                    id: flow.id.clone(),
                    name,
                    kind: "Sequence flow".to_string(),
                    place: place_name(pool, inherited),
                    documentation: text(&flow.common),
                    documentation_html: html_documentation(&flow.common),
                    performers: Vec::new(),
                    attributes: element_attributes(&flow.id, attr_defs, values),
                });
            }
            _ => {}
        }
    }
}

/// A type name in words for the documentation table.
fn type_label(xml: &str) -> &'static str {
    match xml {
        "task" => "Task",
        "userTask" => "User task",
        "serviceTask" => "Service task",
        "sendTask" => "Send task",
        "receiveTask" => "Receive task",
        "manualTask" => "Manual task",
        "scriptTask" => "Script task",
        "businessRuleTask" => "Business rule task",
        "subProcess" => "Sub-process",
        "adHocSubProcess" => "Ad-hoc sub-process",
        "transaction" => "Transaction",
        "callActivity" => "Call activity",
        "startEvent" => "Start event",
        "endEvent" => "End event",
        "intermediateCatchEvent" => "Intermediate catch event",
        "intermediateThrowEvent" => "Intermediate throw event",
        "boundaryEvent" => "Boundary event",
        "exclusiveGateway" => "Exclusive gateway",
        "inclusiveGateway" => "Inclusive gateway",
        "parallelGateway" => "Parallel gateway",
        "eventBasedGateway" => "Event-based gateway",
        "complexGateway" => "Complex gateway",
        _ => "Flow node",
    }
}

fn report_lines(report: &Report) -> Vec<String> {
    report
        .findings
        .iter()
        .map(|finding| match finding.kind {
            FindingKind::Repaired | FindingKind::Dangling | FindingKind::NotUnderstood | FindingKind::Extension | FindingKind::Note => finding.message.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_follow_the_longest_path_and_ignore_a_link_back() {
        assert_eq!(layers(3, &[(0, 1), (1, 2), (0, 2), (2, 0)]), [0, 1, 2]);
        assert_eq!(layers(4, &[(0, 1), (0, 2), (1, 3), (2, 3)]), [0, 1, 1, 2]);
        assert_eq!(layers(2, &[(0, 1), (1, 0)]), [0, 1], "a cycle still ends");
    }

    #[test]
    fn findings_are_saved_as_csv_with_the_severity_in_words_and_quoted_fields() {
        let issues = vec![BpmnIssue { severity: "error", rule: "duplicate-id", shape: Some("5".into()), message: "The id \"A, B\" is used by more than one element.".into() }];
        let csv = issues_to_csv(&issues, "Orders");
        assert_eq!(csv, "Page,Severity,Rule,Shape,Message\r\nOrders,error,duplicate-id,5,\"The id \"\"A, B\"\" is used by more than one element.\"\r\n");
    }
}
