//! Plain XPDL 2.2 import and export (docs/87-xpdl.md, docs/89-xpdl-export.md, BP-62 slices).
//!
//! A plain `.xpdl` is one XML document whose root is `{http://www.wfmc.org/2009/XPDL2.2}Package`, unlike a Bizagi `.bpm` ZIP that
//! holds one XPDL `Package` per `.diag` entry. [`read_xpdl`] maps it into the same BPMN [`crate::model::Definitions`] the `.bpmn`
//! and `.bpm` readers build and returns a [`Report`] of what was repaired, not understood or not imported. [`write_xpdl`] does the
//! reverse for one page model: pools, lanes, processes, activities, events, gateways, sub-processes, transitions, message flows,
//! data objects/stores, artifacts, documents, extended attributes and diagram graphics. No XPDL conformance is claimed. The mapping
//! is the one described in `docs/74-bizagi-bpm.md`, `docs/87-xpdl.md` and `docs/89-xpdl-export.md`.
use std::collections::{HashMap, HashSet};

use crate::model::*;
use crate::xml::{self, Element, Node};
use crate::{bizagi, Error, Report};

/// The XPDL 2.2 namespace.
pub const XPDL_2_2: &str = bizagi::XPDL;

/// Whether `bytes` are a plain XPDL 2.2 file (by XML root and namespace, not by file extension).
pub fn looks_like_xpdl(bytes: &[u8]) -> bool {
    bizagi::looks_like_xpdl_plain(bytes)
}

/// Reads a plain XPDL 2.2 file into the BPMN model and its diagram interchange. Anything that is not an XPDL 2.2 `Package` is
/// refused with a plain sentence (BPMN 2.0 XML, a `.bpm` ZIP, older XPDL namespaces and unrelated XML); a file that opens is read
/// leniently and every repair, skipped part and unsupported XPDL part is in the report.
pub fn read_xpdl(bytes: &[u8]) -> Result<(Definitions, Report), Error> {
    bizagi::read_xpdl_plain(bytes)
}

fn el(local: &str) -> Element {
    Element::new(bizagi::XPDL, local)
}

fn text_el(local: &str, text: &str) -> Element {
    Element::with_text(bizagi::XPDL, local, text)
}

fn push(parent: &mut Element, child: Element) {
    parent.children.push(Node::Element(child));
}

fn set(element: &mut Element, name: &str, value: Option<&str>) {
    if let Some(value) = value {
        element.set_attr(name, value);
    }
}

fn number(value: f64) -> String {
    if !value.is_finite() || value == 0.0 {
        return "0".to_string();
    }
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_string() } else { text.to_string() }
}

/// XPDL object ids carry no `Id_` prefix: the reader adds it (`Id_<raw>`), so writing the raw part keeps ids on a round trip.
fn raw_id(id: &str) -> String {
    id.strip_prefix("Id_").unwrap_or(id).to_string()
}

fn flag(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn description(common: &Common) -> Option<String> {
    let parts: Vec<&str> = common.documentation.iter().map(|doc| doc.text.trim()).filter(|text| !text.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn write_extended(parent: &mut Element, common: &Common) {
    let rows: Vec<(&str, &str)> = common
        .properties
        .iter()
        .map(|(name, value)| (name.trim(), value.as_str()))
        .filter(|(name, value)| !name.is_empty() && !value.is_empty() && !name.starts_with("BPMN_") && !name.eq_ignore_ascii_case("Description"))
        .collect();
    if rows.is_empty() {
        return;
    }
    let mut container = el("ExtendedAttributes");
    for (name, value) in rows {
        let mut attribute = el("ExtendedAttribute");
        attribute.set_attr("Name", name);
        attribute.set_attr("Value", value);
        push(&mut container, attribute);
    }
    push(parent, container);
}

struct Writer<'a> {
    shapes: HashMap<&'a str, &'a Shape>,
    edges: HashMap<&'a str, &'a Edge>,
    notes: Vec<String>,
    skipped_io: usize,
    skipped_data_references: usize,
    skipped_unknown_items: usize,
}

impl<'a> Writer<'a> {
    fn new(defs: &'a Definitions) -> Writer<'a> {
        let mut shapes = HashMap::new();
        let mut edges = HashMap::new();
        if let Some(diagram) = defs.diagrams.first() {
            for item in &diagram.plane.items {
                match item {
                    DiItem::Shape(shape) => {
                        if let Some(id) = shape.bpmn_element.as_deref().or(Some(shape.id.as_str())) {
                            shapes.insert(id, shape);
                        }
                    }
                    DiItem::Edge(edge) => {
                        if let Some(id) = edge.bpmn_element.as_deref().or(Some(edge.id.as_str())) {
                            edges.insert(id, edge);
                        }
                    }
                    DiItem::Other(_) => {}
                }
            }
        }
        Writer { shapes, edges, notes: Vec::new(), skipped_io: 0, skipped_data_references: 0, skipped_unknown_items: 0 }
    }

    fn geometry(&self, parent: &mut Element, bpmn_id: &str) {
        let shape = self.shapes.get(bpmn_id).copied();
        let mut infos = el("NodeGraphicsInfos");
        let mut info = el("NodeGraphicsInfo");
        info.set_attr("ToolId", "LayoutCraft");
        match shape {
            Some(shape) => {
                info.set_attr("Height", &number(shape.bounds.height));
                info.set_attr("Width", &number(shape.bounds.width));
                let mut coordinates = el("Coordinates");
                coordinates.set_attr("XCoordinate", &number(shape.bounds.x));
                coordinates.set_attr("YCoordinate", &number(shape.bounds.y));
                push(&mut info, coordinates);
            }
            None => {
                info.set_attr("Height", "0");
                info.set_attr("Width", "0");
                let mut coordinates = el("Coordinates");
                coordinates.set_attr("XCoordinate", "0");
                coordinates.set_attr("YCoordinate", "0");
                push(&mut info, coordinates);
            }
        }
        push(&mut infos, info);
        push(parent, infos);
    }

    fn waypoints(&self, parent: &mut Element, bpmn_id: &str) {
        let Some(edge) = self.edges.get(bpmn_id).copied() else { return };
        if edge.waypoints.is_empty() {
            return;
        }
        let mut infos = el("ConnectorGraphicsInfos");
        let mut info = el("ConnectorGraphicsInfo");
        info.set_attr("ToolId", "LayoutCraft");
        for point in &edge.waypoints {
            let mut coordinates = el("Coordinates");
            coordinates.set_attr("XCoordinate", &number(point.x));
            coordinates.set_attr("YCoordinate", &number(point.y));
            push(&mut info, coordinates);
        }
        push(&mut infos, info);
        push(parent, infos);
    }

    fn write_scope(&mut self, content: &FlowContent, activities: &mut Element, transitions: &mut Element, objects: &mut Element, store_refs: &mut Element, sets: &mut Element) {
        let mut defaults: HashSet<String> = HashSet::new();
        for node in content.nodes() {
            let default = match &node.kind {
                NodeKind::Gateway(gateway) => gateway.default_flow.as_ref(),
                NodeKind::Task(_, activity) | NodeKind::CallActivity { activity, .. } => activity.default_flow.as_ref(),
                NodeKind::SubProcess(sub) => sub.activity.default_flow.as_ref(),
                NodeKind::Event(_) => None,
            };
            if let Some(id) = default {
                defaults.insert(id.clone());
            }
        }
        for item in &content.items {
            match item {
                FlowItem::Node(node) => self.write_activity(node, activities, sets),
                FlowItem::Flow(flow) => self.write_transition(flow, defaults.contains(&flow.id), transitions),
                FlowItem::DataObject(object) => {
                    let mut element = el("DataObject");
                    element.set_attr("Id", &raw_id(&object.id));
                    set(&mut element, "Name", object.name.as_deref());
                    self.geometry(&mut element, &object.id);
                    write_extended(&mut element, &object.common);
                    push(objects, element);
                }
                FlowItem::DataStoreReference(reference) => {
                    let mut element = el("DataStoreReference");
                    element.set_attr("Id", &raw_id(&reference.id));
                    set(&mut element, "Name", reference.name.as_deref());
                    if let Some(target) = &reference.target_ref {
                        element.set_attr("DataStoreRef", &raw_id(target));
                    }
                    self.geometry(&mut element, &reference.id);
                    write_extended(&mut element, &reference.common);
                    push(store_refs, element);
                }
                FlowItem::DataObjectReference(_) => self.skipped_data_references += 1,
                FlowItem::Artifact(_) => {}
                FlowItem::Other(_) => self.skipped_unknown_items += 1,
            }
        }
    }

    fn write_loop(&self, activity: &mut Element, common: &Activity) {
        let Some(loop_info) = &common.loop_characteristics else { return };
        let mut element = el("Loop");
        element.set_attr(
            "LoopType",
            match loop_info.kind {
                LoopKind::Standard => "Standard",
                LoopKind::MultiInstanceParallel => "MultiInstance",
                LoopKind::MultiInstanceSequential => "MultiInstanceSequential",
            },
        );
        push(activity, element);
    }

    fn write_activity(&mut self, node: &FlowNode, activities: &mut Element, sets: &mut Element) {
        let mut element = el("Activity");
        element.set_attr("Id", &raw_id(&node.id));
        set(&mut element, "Name", node.name.as_deref());
        if let Some(text) = description(&node.common) {
            push(&mut element, text_el("Description", &text));
        }
        match &node.kind {
            NodeKind::SubProcess(sub) => {
                if sub.kind == SubProcessKind::Transaction {
                    element.set_attr("IsATransaction", "true");
                }
                if let Some(activity) = node.kind.activity() {
                    if !activity.io.is_empty() || !activity.data_inputs.is_empty() || !activity.data_outputs.is_empty() {
                        self.skipped_io += 1;
                    }
                }
                let set_id = format!("{}_set", raw_id(&node.id));
                let mut set_element = el("ActivitySet");
                set_element.set_attr("Id", &set_id);
                if sub.kind == SubProcessKind::AdHoc {
                    set_element.set_attr("AdHoc", "true");
                }
                if sub.triggered_by_event {
                    set_element.set_attr("TriggeredByEvent", "true");
                }
                let (mut child_activities, mut child_transitions, mut child_objects, mut child_refs) = (el("Activities"), el("Transitions"), el("DataObjects"), el("DataStoreReferences"));
                self.write_scope(&sub.content, &mut child_activities, &mut child_transitions, &mut child_objects, &mut child_refs, sets);
                if !child_activities.children.is_empty() {
                    push(&mut set_element, child_activities);
                }
                if !child_transitions.children.is_empty() {
                    push(&mut set_element, child_transitions);
                }
                if !child_objects.children.is_empty() {
                    push(&mut set_element, child_objects);
                }
                if !child_refs.children.is_empty() {
                    push(&mut set_element, child_refs);
                }
                push(sets, set_element);
                let mut block = el("BlockActivity");
                block.set_attr("ActivitySetId", &set_id);
                let expanded = self.shapes.get(node.id.as_str()).and_then(|shape| shape.is_expanded).unwrap_or(false);
                block.set_attr("View", if expanded { "EXPANDED" } else { "COLLAPSED" });
                push(&mut element, block);
                self.write_loop(&mut element, &sub.activity);
            }
            NodeKind::Event(event) => push(&mut element, self.write_event(event, &node.id)),
            NodeKind::Gateway(gateway) => {
                let mut route = el("Route");
                match gateway.kind {
                    GatewayKind::Exclusive => route.set_attr("GatewayType", "Exclusive"),
                    GatewayKind::Parallel => route.set_attr("GatewayType", "Parallel"),
                    GatewayKind::Inclusive => route.set_attr("GatewayType", "Inclusive"),
                    GatewayKind::Complex => route.set_attr("GatewayType", "Complex"),
                    GatewayKind::EventBased => {
                        route.set_attr("GatewayType", "Exclusive");
                        route.set_attr("ExclusiveType", "Event");
                    }
                }
                push(&mut element, route);
            }
            NodeKind::Task(kind, activity) => {
                let mut implementation = el("Implementation");
                let mut task = el("Task");
                let child = match kind {
                    TaskKind::None => None,
                    TaskKind::User => Some("TaskUser"),
                    TaskKind::Service => Some("TaskService"),
                    TaskKind::Send => Some("TaskSend"),
                    TaskKind::Receive => Some("TaskReceive"),
                    TaskKind::Manual => Some("TaskManual"),
                    TaskKind::Script => Some("TaskScript"),
                    TaskKind::BusinessRule => Some("TaskBusinessRule"),
                };
                if let Some(name) = child {
                    push(&mut task, el(name));
                }
                push(&mut implementation, task);
                push(&mut element, implementation);
                if !activity.io.is_empty() || !activity.data_inputs.is_empty() || !activity.data_outputs.is_empty() {
                    self.skipped_io += 1;
                }
                self.write_loop(&mut element, activity);
            }
            NodeKind::CallActivity { called_element, activity } => {
                let mut implementation = el("Implementation");
                let mut subflow = el("SubFlow");
                if let Some(called) = called_element {
                    subflow.set_attr("Ref", &raw_id(called));
                }
                push(&mut implementation, subflow);
                push(&mut element, implementation);
                if !activity.io.is_empty() || !activity.data_inputs.is_empty() || !activity.data_outputs.is_empty() {
                    self.skipped_io += 1;
                }
                self.write_loop(&mut element, activity);
            }
        }
        self.geometry(&mut element, &node.id);
        write_extended(&mut element, &node.common);
        push(activities, element);
    }

    fn event_trigger(&mut self, event: &Event) -> (String, Vec<Element>) {
        let mut names: Vec<&'static str> = Vec::new();
        let mut children: Vec<Element> = Vec::new();
        for definition in &event.definitions {
            let name = match &definition.kind {
                EventDefinitionKind::Message { .. } => {
                    children.push(el("TriggerResultMessage"));
                    "Message"
                }
                EventDefinitionKind::Signal { .. } => {
                    children.push(el("TriggerResultSignal"));
                    "Signal"
                }
                EventDefinitionKind::Timer { kind, value } => {
                    let mut trigger = el("TriggerTimer");
                    let tag = match kind.unwrap_or(TimerKind::Duration) {
                        TimerKind::Date => "TimeDate",
                        TimerKind::Cycle => "TimeCycle",
                        TimerKind::Duration => "TimeDuration",
                    };
                    push(&mut trigger, text_el(tag, value.as_ref().map(|value| value.text.as_str()).unwrap_or("")));
                    children.push(trigger);
                    "Timer"
                }
                EventDefinitionKind::Conditional { condition } => {
                    let mut trigger = el("TriggerConditional");
                    push(&mut trigger, text_el("Expression", condition.as_ref().map(|value| value.text.as_str()).unwrap_or("")));
                    children.push(trigger);
                    "Conditional"
                }
                EventDefinitionKind::Error { .. } => {
                    children.push(el("TriggerResultError"));
                    "Error"
                }
                EventDefinitionKind::Escalation { .. } => {
                    children.push(el("TriggerEscalation"));
                    "Escalation"
                }
                EventDefinitionKind::Link { name } => {
                    let mut trigger = el("TriggerResultLink");
                    set(&mut trigger, "Name", name.as_deref());
                    children.push(trigger);
                    "Link"
                }
                EventDefinitionKind::Terminate => {
                    children.push(el("ResultTerminate"));
                    "Terminate"
                }
                EventDefinitionKind::Cancel => {
                    children.push(el("ResultCancel"));
                    "Cancel"
                }
                EventDefinitionKind::Compensate { activity_ref, wait_for_completion } => {
                    let mut trigger = el("TriggerResultCompensation");
                    if let Some(activity) = activity_ref {
                        trigger.set_attr("ActivityRef", &raw_id(activity));
                    }
                    if let Some(wait) = wait_for_completion {
                        trigger.set_attr("WaitForCompletion", flag(*wait));
                    }
                    children.push(trigger);
                    "Compensation"
                }
                EventDefinitionKind::Other(_) => "None",
            };
            names.push(name);
        }
        let value = if names.len() > 1 || event.parallel_multiple == Some(true) {
            if event.parallel_multiple == Some(true) { "ParallelMultiple".to_string() } else { "Multiple".to_string() }
        } else {
            names.first().copied().unwrap_or("None").to_string()
        };
        (value, children)
    }

    fn write_event(&mut self, event: &Event, node_id: &str) -> Element {
        let mut wrapper = el("Event");
        let (inner_name, trigger_attr) = match event.position {
            EventPosition::Start => ("StartEvent", "Trigger"),
            EventPosition::End => ("EndEvent", "Result"),
            EventPosition::IntermediateCatch | EventPosition::IntermediateThrow | EventPosition::Boundary => ("IntermediateEvent", "Trigger"),
        };
        let mut inner = el(inner_name);
        let (value, mut children) = self.event_trigger(event);
        inner.set_attr(trigger_attr, &value);
        if event.position == EventPosition::Boundary {
            inner.set_attr("IsAttached", "true");
            if let Some(target) = &event.attached_to {
                inner.set_attr("Target", &raw_id(target));
            }
        }
        if event.position == EventPosition::IntermediateThrow {
            for child in &mut children {
                child.set_attr("CatchThrow", "THROW");
            }
        }
        for child in children {
            push(&mut inner, child);
        }
        let _ = node_id;
        push(&mut wrapper, inner);
        wrapper
    }

    fn write_transition(&mut self, flow: &SequenceFlow, is_default: bool, transitions: &mut Element) {
        let mut element = el("Transition");
        element.set_attr("Id", &raw_id(&flow.id));
        set(&mut element, "Name", flow.name.as_deref());
        element.set_attr("From", &raw_id(&flow.source_ref));
        element.set_attr("To", &raw_id(&flow.target_ref));
        if is_default {
            let mut condition = el("Condition");
            condition.set_attr("Type", "OTHERWISE");
            push(&mut element, condition);
        } else if let Some(condition) = &flow.condition {
            let mut condition_el = el("Condition");
            condition_el.set_attr("Type", "CONDITION");
            push(&mut condition_el, text_el("Expression", &condition.text));
            push(&mut element, condition_el);
        } else {
            push(&mut element, el("Condition"));
        }
        self.waypoints(&mut element, &flow.id);
        write_extended(&mut element, &flow.common);
        push(transitions, element);
    }
}

fn collect_artifacts<'a>(content: &'a FlowContent, out: &mut Vec<&'a Artifact>) {
    for item in &content.items {
        match item {
            FlowItem::Artifact(artifact) => out.push(artifact),
            FlowItem::Node(node) => {
                if let NodeKind::SubProcess(sub) = &node.kind {
                    collect_artifacts(&sub.content, out);
                }
            }
            _ => {}
        }
    }
}

fn write_lanes(pool: &mut Element, process: &Process, shapes: &HashMap<&str, &Shape>) {
    fn collect<'a>(sets: &'a [LaneSet], out: &mut Vec<&'a Lane>) {
        for set in sets {
            for lane in &set.lanes {
                out.push(lane);
                if let Some(child) = &lane.child_lane_set {
                    collect(std::slice::from_ref(child), out);
                }
            }
        }
    }
    let mut lanes = Vec::new();
    collect(&process.content.lane_sets, &mut lanes);
    if lanes.is_empty() {
        return;
    }
    let mut container = el("Lanes");
    for lane in lanes {
        let mut element = el("Lane");
        element.set_attr("Id", &raw_id(&lane.id));
        set(&mut element, "Name", lane.name.as_deref());
        match shapes.get(lane.id.as_str()).copied() {
            Some(shape) => {
                let mut infos = el("NodeGraphicsInfos");
                let mut info = el("NodeGraphicsInfo");
                info.set_attr("ToolId", "LayoutCraft");
                info.set_attr("Height", &number(shape.bounds.height));
                info.set_attr("Width", &number(shape.bounds.width));
                let mut coordinates = el("Coordinates");
                coordinates.set_attr("XCoordinate", &number(shape.bounds.x));
                coordinates.set_attr("YCoordinate", &number(shape.bounds.y));
                push(&mut info, coordinates);
                push(&mut infos, info);
                push(&mut element, infos);
            }
            None => {}
        }
        write_extended(&mut element, &lane.common);
        push(&mut container, element);
    }
    push(pool, container);
}

/// Writes one page model as a plain XPDL 2.2 `Package`. Returns the XML text and plain notes about what the XPDL mapping could
/// not carry (activity data inputs/outputs and data associations, data object references, unknown flow items, non-data-store root
/// definitions). `defs` should be the model of one page (as built by the engine's page export). Changes nothing.
pub fn write_xpdl(defs: &Definitions) -> Result<(String, Vec<String>), Error> {
    let processes: Vec<&Process> = defs.processes().collect();
    if processes.is_empty() {
        return Err(Error::new("the model has no process to write as XPDL"));
    }
    let collaboration = defs.collaborations().next();
    let diagram = defs.diagrams.first();
    let mut writer = Writer::new(defs);
    let package_name = defs.name.clone().filter(|name| !name.trim().is_empty()).or_else(|| diagram.and_then(|d| d.name.clone())).unwrap_or_else(|| "XPDL".to_string());
    let package_id = defs.id.as_deref().map(|id| id.strip_prefix("Definitions_").map(str::to_string).unwrap_or_else(|| raw_id(id))).filter(|id| !id.is_empty()).unwrap_or_else(|| "Package_1".to_string());
    let mut package = el("Package");
    package.set_attr("Id", &package_id);
    package.set_attr("Name", &package_name);

    let mut header = el("PackageHeader");
    push(&mut header, text_el("XPDLVersion", "2.2"));
    push(&mut header, text_el("Vendor", "LayoutCraft"));
    if let Some(text) = description(&defs.common) {
        push(&mut header, text_el("Description", &text));
    }
    push(&mut package, header);

    // Pools and their lanes
    let mut pools = el("Pools");
    let mut pooled_processes: HashSet<&str> = HashSet::new();
    if let Some(collaboration) = collaboration {
        for participant in &collaboration.participants {
            let mut pool = el("Pool");
            pool.set_attr("Id", &raw_id(&participant.id));
            set(&mut pool, "Name", participant.name.as_deref());
            let process_id = participant.process_ref.as_deref();
            if let Some(process_id) = process_id {
                pool.set_attr("Process", &raw_id(process_id));
                pooled_processes.insert(process_id);
            }
            let visible = writer.shapes.contains_key(participant.id.as_str());
            pool.set_attr("BoundaryVisible", flag(visible));
            if let Some(process) = process_id.and_then(|id| processes.iter().find(|process| process.id == id)) {
                write_lanes(&mut pool, process, &writer.shapes);
            }
            // pool geometry (zero size when hidden)
            if let Some(shape) = writer.shapes.get(participant.id.as_str()).copied() {
                let mut infos = el("NodeGraphicsInfos");
                let mut info = el("NodeGraphicsInfo");
                info.set_attr("ToolId", "LayoutCraft");
                info.set_attr("Height", &number(shape.bounds.height));
                info.set_attr("Width", &number(shape.bounds.width));
                let mut coordinates = el("Coordinates");
                coordinates.set_attr("XCoordinate", &number(shape.bounds.x));
                coordinates.set_attr("YCoordinate", &number(shape.bounds.y));
                push(&mut info, coordinates);
                push(&mut infos, info);
                push(&mut pool, infos);
            } else {
                let mut infos = el("NodeGraphicsInfos");
                let mut info = el("NodeGraphicsInfo");
                info.set_attr("ToolId", "LayoutCraft");
                info.set_attr("Height", "0");
                info.set_attr("Width", "0");
                let mut coordinates = el("Coordinates");
                coordinates.set_attr("XCoordinate", "0");
                coordinates.set_attr("YCoordinate", "0");
                push(&mut info, coordinates);
                push(&mut infos, info);
                push(&mut pool, infos);
            }
            write_extended(&mut pool, &participant.common);
            push(&mut pools, pool);
        }
    }
    // A process with lanes but no pool participant gets a pool around the lane shapes so the lanes survive XPDL.
    for process in &processes {
        if pooled_processes.contains(process.id.as_str()) || process.content.lane_sets.is_empty() {
            continue;
        }
        let mut lane_ids: Vec<&str> = Vec::new();
        fn lane_ids_of<'a>(sets: &'a [LaneSet], out: &mut Vec<&'a str>) {
            for set in sets {
                for lane in &set.lanes {
                    out.push(lane.id.as_str());
                    if let Some(child) = &lane.child_lane_set {
                        lane_ids_of(std::slice::from_ref(child), out);
                    }
                }
            }
        }
        lane_ids_of(&process.content.lane_sets, &mut lane_ids);
        let mut bounds: Option<Bounds> = None;
        for id in &lane_ids {
            if let Some(shape) = writer.shapes.get(*id).copied() {
                bounds = Some(match bounds {
                    None => shape.bounds,
                    Some(current) => {
                        let x0 = current.x.min(shape.bounds.x);
                        let y0 = current.y.min(shape.bounds.y);
                        let x1 = (current.x + current.width).max(shape.bounds.x + shape.bounds.width);
                        let y1 = (current.y + current.height).max(shape.bounds.y + shape.bounds.height);
                        Bounds { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
                    }
                });
            }
        }
        let mut pool = el("Pool");
        pool.set_attr("Id", &format!("Pool_{}", raw_id(&process.id)));
        set(&mut pool, "Name", process.name.as_deref());
        pool.set_attr("Process", &raw_id(&process.id));
        pool.set_attr("BoundaryVisible", flag(bounds.is_some()));
        write_lanes(&mut pool, process, &writer.shapes);
        let b = bounds.unwrap_or_default();
        let mut infos = el("NodeGraphicsInfos");
        let mut info = el("NodeGraphicsInfo");
        info.set_attr("ToolId", "LayoutCraft");
        info.set_attr("Height", &number(b.height));
        info.set_attr("Width", &number(b.width));
        let mut coordinates = el("Coordinates");
        coordinates.set_attr("XCoordinate", &number(b.x));
        coordinates.set_attr("YCoordinate", &number(b.y));
        push(&mut info, coordinates);
        push(&mut infos, info);
        push(&mut pool, infos);
        push(&mut pools, pool);
    }
    if !pools.children.is_empty() {
        push(&mut package, pools);
    }

    // Processes
    let mut workflows = el("WorkflowProcesses");
    for process in &processes {
        let mut workflow = el("WorkflowProcess");
        workflow.set_attr("Id", &raw_id(&process.id));
        set(&mut workflow, "Name", process.name.as_deref());
        if let Some(text) = description(&process.common) {
            let mut header = el("ProcessHeader");
            push(&mut header, text_el("Description", &text));
            push(&mut workflow, header);
        }
        let mut sets = el("ActivitySets");
        let mut activities = el("Activities");
        let mut transitions = el("Transitions");
        let mut objects = el("DataObjects");
        let mut store_refs = el("DataStoreReferences");
        writer.write_scope(&process.content, &mut activities, &mut transitions, &mut objects, &mut store_refs, &mut sets);
        if !sets.children.is_empty() {
            push(&mut workflow, sets);
        }
        if !activities.children.is_empty() {
            push(&mut workflow, activities);
        }
        if !transitions.children.is_empty() {
            push(&mut workflow, transitions);
        }
        if !objects.children.is_empty() {
            push(&mut workflow, objects);
        }
        if !store_refs.children.is_empty() {
            push(&mut workflow, store_refs);
        }
        write_extended(&mut workflow, &process.common);
        push(&mut workflows, workflow);
    }
    push(&mut package, workflows);

    // Message flows
    if let Some(collaboration) = collaboration {
        if !collaboration.message_flows.is_empty() {
            let mut flows = el("MessageFlows");
            for flow in &collaboration.message_flows {
                let mut element = el("MessageFlow");
                element.set_attr("Id", &raw_id(&flow.id));
                set(&mut element, "Name", flow.name.as_deref());
                element.set_attr("Source", &raw_id(&flow.source_ref));
                element.set_attr("Target", &raw_id(&flow.target_ref));
                writer.waypoints(&mut element, &flow.id);
                write_extended(&mut element, &flow.common);
                push(&mut flows, element);
            }
            push(&mut package, flows);
        }
    }

    // Package-level artifacts and associations
    let mut artifacts: Vec<&Artifact> = Vec::new();
    for process in &processes {
        collect_artifacts(&process.content, &mut artifacts);
    }
    if let Some(collaboration) = collaboration {
        for artifact in &collaboration.artifacts {
            artifacts.push(artifact);
        }
    }
    let mut artifact_el = el("Artifacts");
    let mut association_el = el("Associations");
    for artifact in artifacts {
        match artifact {
            Artifact::TextAnnotation { id, text, common, .. } => {
                let mut element = el("Artifact");
                element.set_attr("Id", &raw_id(id));
                element.set_attr("ArtifactType", "Annotation");
                element.set_attr("TextAnnotation", text);
                writer.geometry(&mut element, id);
                write_extended(&mut element, common);
                push(&mut artifact_el, element);
            }
            Artifact::Group { id, common, .. } => {
                let mut element = el("Artifact");
                element.set_attr("Id", &raw_id(id));
                element.set_attr("ArtifactType", "Group");
                let mut group = el("Group");
                if let Some(name) = common.attr("name") {
                    group.set_attr("Name", name);
                }
                push(&mut element, group);
                writer.geometry(&mut element, id);
                write_extended(&mut element, common);
                push(&mut artifact_el, element);
            }
            Artifact::Association { id, source_ref, target_ref, common, .. } => {
                let mut element = el("Association");
                element.set_attr("Id", &raw_id(id));
                element.set_attr("Source", &raw_id(source_ref));
                element.set_attr("Target", &raw_id(target_ref));
                writer.waypoints(&mut element, id);
                write_extended(&mut element, common);
                push(&mut association_el, element);
            }
        }
    }
    if !artifact_el.children.is_empty() {
        push(&mut package, artifact_el);
    }
    if !association_el.children.is_empty() {
        push(&mut package, association_el);
    }

    // Data stores (roots)
    let mut stores = el("DataStores");
    let mut other_roots = 0usize;
    for root in &defs.roots {
        match root {
            Root::Simple(SimpleKind::DataStore, store) => {
                let mut element = el("DataStore");
                element.set_attr("Id", &raw_id(&store.id));
                set(&mut element, "Name", store.name.as_deref());
                write_extended(&mut element, &store.common);
                push(&mut stores, element);
            }
            Root::Simple(_, _) => other_roots += 1,
            _ => {}
        }
    }
    if !stores.children.is_empty() {
        push(&mut package, stores);
    }
    write_extended(&mut package, &defs.common);

    let mut notes = writer.notes;
    if writer.skipped_io > 0 {
        notes.push(format!("{} activity data input/output and data association block(s) are not written to XPDL.", writer.skipped_io));
    }
    if writer.skipped_data_references > 0 {
        notes.push(format!("{} data object reference(s) are not written to XPDL.", writer.skipped_data_references));
    }
    if writer.skipped_unknown_items > 0 {
        notes.push(format!("{} flow item(s) outside the XPDL mapping are not written.", writer.skipped_unknown_items));
    }
    if other_roots > 0 {
        notes.push(format!("{other_roots} non-data-store root definition(s) (messages, signals, errors, escalations) are not written to XPDL; event triggers are written by kind."));
    }
    Ok((xml::write_document(&package, &[("".to_string(), bizagi::XPDL.to_string())]), notes))
}
