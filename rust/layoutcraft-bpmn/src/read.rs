//! The reader: bytes of a `.bpmn` file to the model.
//!
//! It is lenient on purpose (the standard asks importers to tolerate incomplete models, and files from other tools often are): a missing
//! required id is made up, a reference to nothing is kept and reported, and anything not understood is kept as written. It is strict about
//! hostile input: size, depth and node limits, no DTD (see `xml.rs`).
use std::collections::HashSet;

use crate::model::*;
use crate::xml::{self, Attr, Element};
use crate::{Error, FindingKind, Report};

/// Reads a BPMN 2.0 file.
pub fn read(bytes: &[u8]) -> Result<(Definitions, Report), Error> {
    let (root, declarations) = xml::parse(bytes)?;
    from_element(&root, declarations)
}

/// Reads a BPMN 2.0 file given as text.
pub fn read_str(text: &str) -> Result<(Definitions, Report), Error> {
    read(text.as_bytes())
}

struct Ctx {
    report: Report,
    ids: HashSet<String>,
    next: u32,
}

impl Ctx {
    /// The id of `element` (made up and reported when it has none), remembered for the checks at the end.
    fn id(&mut self, element: &Element, what: &str) -> String {
        match self.optional_id(element) {
            Some(id) => id,
            None => {
                let id = self.fresh(what);
                self.report.add(FindingKind::Repaired, &id, format!("A {what} had no id; \"{id}\" was made up for it."));
                id
            }
        }
    }
    /// An optional id: remembered when present.
    fn optional_id(&mut self, element: &Element) -> Option<String> {
        element.attr("id").filter(|id| !id.is_empty()).map(|id| {
            if !self.ids.insert(id.to_string()) {
                self.report.add(FindingKind::Repaired, id, format!("Two elements have the id \"{id}\"; references to it are ambiguous."));
            }
            id.to_string()
        })
    }
    fn fresh(&mut self, what: &str) -> String {
        loop {
            self.next += 1;
            let id = format!("{what}_{}", self.next);
            if self.ids.insert(id.clone()) {
                return id;
            }
        }
    }
}

fn model(element: &Element, local: &str) -> bool {
    element.name.is(MODEL, local)
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn flag(element: &Element, name: &str, ctx: &mut Ctx) -> Option<bool> {
    let value = element.attr(name)?;
    let parsed = parse_bool(value);
    if parsed.is_none() {
        let subject = element.attr("id").unwrap_or("").to_string();
        ctx.report.add(FindingKind::Repaired, &subject, format!("The value \"{value}\" of {name} is not true or false and was ignored."));
    }
    parsed
}

fn text(element: &Element, name: &str) -> Option<String> {
    element.attr(name).map(str::to_string)
}

/// A common part holding the attributes `element` has that are not among `known` (unqualified) names: other vocabularies and optional
/// attributes, kept as written.
fn new_common(element: &Element, known: &[&str]) -> Common {
    let attrs: Vec<Attr> = element.attrs.iter().filter(|attr| attr.name.ns.is_some() || !known.contains(&attr.name.local.as_str())).cloned().collect();
    Common { attrs, ..Common::default() }
}

/// Takes a child into `common` when it is documentation or extension elements.
fn base_child(child: &Element, common: &mut Common) -> bool {
    if model(child, "documentation") {
        common.documentation.push(Documentation { id: text(child, "id"), text_format: text(child, "textFormat"), text: child.text() });
        true
    } else if model(child, "extensionElements") {
        common.extension.extend(child.elements().cloned());
        true
    } else if child.name.ns.as_deref() == Some(MODEL) && matches!(child.name.local.as_str(), "auditing" | "monitoring" | "categoryValueRef") {
        common.lead.push(child.clone());
        true
    } else {
        false
    }
}

/// Reads an element whose children are only base children and things the model keeps as written.
fn read_plain(element: &Element, known: &[&str]) -> Common {
    let mut common = new_common(element, known);
    for child in element.elements() {
        if !base_child(child, &mut common) {
            common.children.push(child.clone());
        }
    }
    common
}

/// A child the typed reader did not take: kept in `common`, and reported when it is of the BPMN vocabulary.
fn keep(child: &Element, common: &mut Common, subject: &str, ctx: &mut Ctx) {
    if child.name.ns.as_deref() == Some(MODEL) {
        ctx.report.add(FindingKind::NotUnderstood, subject, format!("The element {} is not read; it is kept as written.", child.name.local));
    }
    common.children.push(child.clone());
}

fn from_element(root: &Element, declarations: Vec<(String, String)>) -> Result<(Definitions, Report), Error> {
    if !root.name.is(MODEL, "definitions") {
        let found = match &root.name.ns {
            Some(ns) => format!("{{{ns}}}{}", root.name.local),
            None => root.name.local.clone(),
        };
        return Err(Error::new(format!("This is not a BPMN 2.0 file: the root element is {found}, not definitions in {MODEL}.")));
    }
    let mut ctx = Ctx { report: Report::default(), ids: HashSet::new(), next: 0 };
    let mut defs = Definitions { namespaces: declarations, ..Definitions::default() };
    defs.id = ctx.optional_id(root);
    defs.name = text(root, "name");
    defs.target_namespace = match root.attr("targetNamespace") {
        Some(ns) => ns.to_string(),
        None => {
            ctx.report.add(FindingKind::Repaired, "", "The file has no targetNamespace; it is written empty.");
            String::new()
        }
    };
    defs.expression_language = text(root, "expressionLanguage");
    defs.type_language = text(root, "typeLanguage");
    defs.exporter = text(root, "exporter");
    defs.exporter_version = text(root, "exporterVersion");
    defs.common = new_common(root, &["id", "name", "targetNamespace", "expressionLanguage", "typeLanguage", "exporter", "exporterVersion"]);
    for child in root.elements() {
        if base_child(child, &mut defs.common) {
            continue;
        }
        if model(child, "import") {
            defs.imports.push(Import {
                import_type: child.attr("importType").unwrap_or("").to_string(),
                location: child.attr("location").unwrap_or("").to_string(),
                namespace: child.attr("namespace").unwrap_or("").to_string(),
            });
        } else if model(child, "extension") {
            defs.extensions.push(child.clone());
        } else if model(child, "relationship") {
            defs.relationships.push(child.clone());
        } else if child.name.is(BPMNDI, "BPMNDiagram") {
            defs.diagrams.push(read_diagram(child, &mut ctx));
        } else if model(child, "process") {
            defs.roots.push(Root::Process(read_process(child, &mut ctx)));
        } else if model(child, "collaboration") {
            defs.roots.push(Root::Collaboration(read_collaboration(child, &mut ctx)));
        } else if let Some(kind) = [SimpleKind::Message, SimpleKind::Signal, SimpleKind::Error, SimpleKind::Escalation, SimpleKind::DataStore].into_iter().find(|kind| model(child, kind.xml_name())) {
            defs.roots.push(Root::Simple(kind, read_simple(child, &mut ctx, kind.xml_name())));
        } else {
            defs.roots.push(Root::Other(child.clone()));
        }
    }
    note_extensions(root, &mut ctx);
    // every id written in the file counts as present for the reference check, including raw kept elements such as a process or
    // activity ioSpecification's data inputs/outputs, data associations and vendor content
    fn remember_ids(element: &Element, ids: &mut HashSet<String>) {
        if let Some(id) = element.attr("id").filter(|id| !id.is_empty()) {
            ids.insert(id.to_string());
        }
        for child in element.elements() {
            remember_ids(child, ids);
        }
    }
    remember_ids(root, &mut ctx.ids);
    check_references(&defs, &mut ctx);
    Ok((defs, ctx.report))
}

/// One finding per foreign vocabulary used in the file, so the person knows extension content was found and is kept.
fn note_extensions(root: &Element, ctx: &mut Ctx) {
    fn walk(element: &Element, seen: &mut Vec<String>) {
        for ns in std::iter::once(&element.name.ns).chain(element.attrs.iter().map(|attr| &attr.name.ns)).flatten() {
            if ![MODEL, BPMNDI, DC, DI, xml::XSI].contains(&ns.as_str()) && !seen.contains(ns) {
                seen.push(ns.clone());
            }
        }
        for child in element.elements() {
            walk(child, seen);
        }
    }
    let mut seen = Vec::new();
    walk(root, &mut seen);
    for ns in seen {
        ctx.report.add(FindingKind::Extension, "", format!("Content of the vocabulary {ns} is kept as written; it is not interpreted."));
    }
}

fn read_simple(element: &Element, ctx: &mut Ctx, what: &str) -> Simple {
    let id = ctx.id(element, what);
    Simple { id, name: text(element, "name"), common: read_plain(element, &["id", "name"]) }
}

fn read_process(element: &Element, ctx: &mut Ctx) -> Process {
    let id = ctx.id(element, "process");
    let mut common = new_common(element, &["id", "name", "isExecutable"]);
    let mut content = FlowContent::default();
    for child in element.elements() {
        let process_head = child.name.ns.as_deref() == Some(MODEL) && matches!(child.name.local.as_str(), "auditing" | "monitoring");
        if process_head {
            content.head.push(child.clone());
        } else if base_child(child, &mut common) {
        } else if !read_content_child(&mut content, child, ctx) {
            if child.name.ns.as_deref() == Some(MODEL) {
                ctx.report.add(FindingKind::NotUnderstood, &id, format!("The element {} is not read; it is kept as written.", child.name.local));
            }
            content.items.push(FlowItem::Other(child.clone()));
        }
    }
    Process { id, name: text(element, "name"), is_executable: flag(element, "isExecutable", ctx), content, common }
}

const TASKS: [TaskKind; 8] = [TaskKind::None, TaskKind::User, TaskKind::Service, TaskKind::Send, TaskKind::Receive, TaskKind::Manual, TaskKind::Script, TaskKind::BusinessRule];
const EVENTS: [EventPosition; 5] = [EventPosition::Start, EventPosition::IntermediateCatch, EventPosition::IntermediateThrow, EventPosition::End, EventPosition::Boundary];
const GATEWAYS: [GatewayKind; 5] = [GatewayKind::Exclusive, GatewayKind::Inclusive, GatewayKind::Parallel, GatewayKind::EventBased, GatewayKind::Complex];

/// Takes one child of a process or sub-process into `content`. False when the child is none of the things a flow container holds.
fn read_content_child(content: &mut FlowContent, child: &Element, ctx: &mut Ctx) -> bool {
    if child.name.ns.as_deref() != Some(MODEL) {
        return false;
    }
    match child.name.local.as_str() {
        "auditing" | "monitoring" | "property" | "supportedInterfaceRef" | "ioSpecification" | "ioBinding" => content.head.push(child.clone()),
        "resourceRole" | "performer" | "humanPerformer" | "potentialOwner" | "correlationSubscription" | "supports" => content.tail.push(child.clone()),
        "laneSet" => content.lane_sets.push(read_lane_set(child, ctx)),
        "sequenceFlow" => content.items.push(FlowItem::Flow(read_sequence_flow(child, ctx))),
        "dataObject" => content.items.push(FlowItem::DataObject(read_simple(child, ctx, "dataObject"))),
        "dataObjectReference" => content.items.push(FlowItem::DataObjectReference(read_data_reference(child, ctx, "dataObjectRef", "dataObjectReference"))),
        "dataStoreReference" => content.items.push(FlowItem::DataStoreReference(read_data_reference(child, ctx, "dataStoreRef", "dataStoreReference"))),
        "textAnnotation" | "association" | "group" => content.items.push(FlowItem::Artifact(read_artifact(child, ctx))),
        _ => match read_node(child, ctx) {
            Some(node) => content.items.push(FlowItem::Node(Box::new(node))),
            None => return false,
        },
    }
    true
}

fn read_node(element: &Element, ctx: &mut Ctx) -> Option<FlowNode> {
    if element.name.ns.as_deref() != Some(MODEL) {
        return None;
    }
    let name = element.name.local.as_str();
    let sub_kind = match name {
        "subProcess" => Some(SubProcessKind::Embedded),
        "adHocSubProcess" => Some(SubProcessKind::AdHoc),
        "transaction" => Some(SubProcessKind::Transaction),
        _ => None,
    };
    let task = TASKS.into_iter().find(|kind| kind.xml_name() == name);
    let event = EVENTS.into_iter().find(|position| position.xml_name() == name);
    let gateway = GATEWAYS.into_iter().find(|kind| kind.xml_name() == name);
    let call = name == "callActivity";
    if task.is_none() && sub_kind.is_none() && event.is_none() && gateway.is_none() && !call {
        return None;
    }
    let is_activity = task.is_some() || sub_kind.is_some() || call;
    let id = ctx.id(element, name);
    let mut known: Vec<&str> = vec!["id", "name"];
    if is_activity {
        known.push("default");
    }
    if gateway.is_some() {
        known.extend(["default", "instantiate", "eventGatewayType"]);
    }
    if sub_kind.is_some() {
        known.push("triggeredByEvent");
    }
    if call {
        known.push("calledElement");
    }
    if event.is_some() {
        known.extend(["attachedToRef", "cancelActivity", "isInterrupting", "parallelMultiple"]);
    }
    let mut common = new_common(element, &known);
    let (mut incoming, mut outgoing) = (Vec::new(), Vec::new());
    let mut activity = Activity { default_flow: if is_activity { text(element, "default") } else { None }, ..Activity::default() };
    let mut definitions = Vec::new();
    let mut io = Vec::new();
    let mut content = FlowContent::default();
    for child in element.elements() {
        if base_child(child, &mut common) {
            continue;
        }
        let is_model = child.name.ns.as_deref() == Some(MODEL);
        let local = child.name.local.as_str();
        if is_model && local == "incoming" {
            incoming.push(child.text().trim().to_string());
        } else if is_model && local == "outgoing" {
            outgoing.push(child.text().trim().to_string());
        } else if is_activity && is_model && matches!(local, "ioSpecification" | "property") {
            activity.io.push(child.clone());
        } else if is_activity && is_model && local == "dataInputAssociation" {
            activity.data_inputs.push(read_data_association(child, ctx));
        } else if is_activity && is_model && local == "dataOutputAssociation" {
            activity.data_outputs.push(read_data_association(child, ctx));
        } else if is_activity && is_model && matches!(local, "resourceRole" | "performer" | "humanPerformer" | "potentialOwner") {
            activity.resources.push(child.clone());
        } else if is_activity && is_model && matches!(local, "standardLoopCharacteristics" | "multiInstanceLoopCharacteristics") {
            let kind = if local == "standardLoopCharacteristics" {
                LoopKind::Standard
            } else if child.attr("isSequential").and_then(parse_bool) == Some(true) {
                LoopKind::MultiInstanceSequential
            } else {
                LoopKind::MultiInstanceParallel
            };
            activity.loop_characteristics = Some(Loop { kind, element: child.clone() });
        } else if event.is_some() && is_model && matches!(local, "property" | "dataInput" | "dataOutput" | "dataInputAssociation" | "dataOutputAssociation" | "inputSet" | "outputSet") {
            io.push(child.clone());
        } else if event.is_some() && is_model && local.ends_with("EventDefinition") {
            definitions.push(read_event_definition(child, ctx));
        } else if sub_kind.is_some() && read_content_child(&mut content, child, ctx) {
        } else {
            keep(child, &mut common, &id, ctx);
        }
    }
    let kind = if let Some(kind) = task {
        NodeKind::Task(kind, activity)
    } else if let Some(kind) = sub_kind {
        NodeKind::SubProcess(SubProcess { kind, triggered_by_event: flag(element, "triggeredByEvent", ctx).unwrap_or(false), activity, content })
    } else if call {
        NodeKind::CallActivity { called_element: text(element, "calledElement"), activity }
    } else if let Some(position) = event {
        NodeKind::Event(Event {
            position,
            definitions,
            attached_to: text(element, "attachedToRef"),
            cancel_activity: flag(element, "cancelActivity", ctx),
            is_interrupting: flag(element, "isInterrupting", ctx),
            parallel_multiple: flag(element, "parallelMultiple", ctx),
            io,
        })
    } else {
        NodeKind::Gateway(Gateway { kind: gateway.unwrap_or(GatewayKind::Exclusive), default_flow: text(element, "default"), instantiate: flag(element, "instantiate", ctx), event_gateway_type: text(element, "eventGatewayType") })
    };
    Some(FlowNode { id, name: text(element, "name"), kind, incoming, outgoing, common })
}

fn read_expression(element: &Element) -> Expression {
    let formal = element.attrs.iter().any(|attr| attr.name.is(xml::XSI, "type") && attr.value.rsplit('}').next() == Some("tFormalExpression"));
    Expression { text: element.text(), language: text(element, "language"), formal }
}

fn read_event_definition(element: &Element, ctx: &mut Ctx) -> EventDefinition {
    let name = element.name.local.as_str();
    let known_name = matches!(
        name,
        "messageEventDefinition" | "timerEventDefinition" | "errorEventDefinition" | "escalationEventDefinition" | "signalEventDefinition" | "conditionalEventDefinition" | "linkEventDefinition" | "terminateEventDefinition" | "cancelEventDefinition" | "compensateEventDefinition"
    );
    if !known_name {
        ctx.report.add(FindingKind::NotUnderstood, element.attr("id").unwrap_or(""), format!("The event definition {name} is not read; it is kept as written."));
        return EventDefinition { id: None, kind: EventDefinitionKind::Other(element.clone()), common: Common::default() };
    }
    let mut known: Vec<&str> = vec!["id"];
    known.extend(match name {
        "messageEventDefinition" => vec!["messageRef"],
        "errorEventDefinition" => vec!["errorRef"],
        "escalationEventDefinition" => vec!["escalationRef"],
        "signalEventDefinition" => vec!["signalRef"],
        "linkEventDefinition" => vec!["name"],
        "compensateEventDefinition" => vec!["activityRef", "waitForCompletion"],
        _ => vec![],
    });
    let mut common = new_common(element, &known);
    let (mut value, mut timer_kind, mut condition) = (None, None, None);
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if name == "timerEventDefinition" && matches!(child.name.local.as_str(), "timeDate" | "timeCycle" | "timeDuration") && child.name.ns.as_deref() == Some(MODEL) {
            timer_kind = Some(match child.name.local.as_str() {
                "timeDate" => TimerKind::Date,
                "timeCycle" => TimerKind::Cycle,
                _ => TimerKind::Duration,
            });
            value = Some(read_expression(child));
        } else if name == "conditionalEventDefinition" && model(child, "condition") {
            condition = Some(read_expression(child));
        } else {
            common.children.push(child.clone());
        }
    }
    let kind = match name {
        "messageEventDefinition" => EventDefinitionKind::Message { message_ref: text(element, "messageRef") },
        "timerEventDefinition" => EventDefinitionKind::Timer { kind: timer_kind, value },
        "errorEventDefinition" => EventDefinitionKind::Error { error_ref: text(element, "errorRef") },
        "escalationEventDefinition" => EventDefinitionKind::Escalation { escalation_ref: text(element, "escalationRef") },
        "signalEventDefinition" => EventDefinitionKind::Signal { signal_ref: text(element, "signalRef") },
        "conditionalEventDefinition" => EventDefinitionKind::Conditional { condition },
        "linkEventDefinition" => EventDefinitionKind::Link { name: text(element, "name") },
        "terminateEventDefinition" => EventDefinitionKind::Terminate,
        "cancelEventDefinition" => EventDefinitionKind::Cancel,
        _ => EventDefinitionKind::Compensate { activity_ref: text(element, "activityRef"), wait_for_completion: flag(element, "waitForCompletion", ctx) },
    };
    EventDefinition { id: ctx.optional_id(element), kind, common }
}

fn read_sequence_flow(element: &Element, ctx: &mut Ctx) -> SequenceFlow {
    let id = ctx.id(element, "sequenceFlow");
    let mut common = new_common(element, &["id", "name", "sourceRef", "targetRef", "isImmediate"]);
    let mut condition = None;
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if model(child, "conditionExpression") {
            condition = Some(read_expression(child));
        } else {
            keep(child, &mut common, &id, ctx);
        }
    }
    let source_ref = text(element, "sourceRef").unwrap_or_default();
    let target_ref = text(element, "targetRef").unwrap_or_default();
    if source_ref.is_empty() || target_ref.is_empty() {
        ctx.report.add(FindingKind::Repaired, &id, "A sequence flow lacks its source or its target.");
    }
    SequenceFlow { id, name: text(element, "name"), source_ref, target_ref, is_immediate: flag(element, "isImmediate", ctx), condition, common }
}

fn read_data_reference(element: &Element, ctx: &mut Ctx, target: &str, what: &str) -> DataReference {
    let id = ctx.id(element, what);
    DataReference { id, name: text(element, "name"), target_ref: text(element, target), common: read_plain(element, &["id", "name", target]) }
}

fn read_data_association(element: &Element, ctx: &mut Ctx) -> DataAssociation {
    let mut common = new_common(element, &["id"]);
    let (mut sources, mut target) = (Vec::new(), None);
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if model(child, "sourceRef") {
            sources.push(child.text().trim().to_string());
        } else if model(child, "targetRef") {
            target = Some(child.text().trim().to_string());
        } else {
            common.children.push(child.clone());
        }
    }
    DataAssociation { id: ctx.optional_id(element), sources, target, common }
}

fn read_artifact(element: &Element, ctx: &mut Ctx) -> Artifact {
    let name = element.name.local.as_str();
    let id = ctx.id(element, name);
    match name {
        "textAnnotation" => {
            let mut common = new_common(element, &["id", "textFormat"]);
            let mut body = String::new();
            for child in element.elements() {
                if base_child(child, &mut common) {
                } else if model(child, "text") {
                    body = child.text();
                } else {
                    common.children.push(child.clone());
                }
            }
            Artifact::TextAnnotation { id, text_format: text(element, "textFormat"), text: body, common }
        }
        "association" => {
            let direction = element.attr("associationDirection").and_then(|value| match value {
                "None" => Some(AssociationDirection::None),
                "One" => Some(AssociationDirection::One),
                "Both" => Some(AssociationDirection::Both),
                _ => None,
            });
            let common = read_plain(element, &["id", "sourceRef", "targetRef", "associationDirection"]);
            Artifact::Association { id, source_ref: text(element, "sourceRef").unwrap_or_default(), target_ref: text(element, "targetRef").unwrap_or_default(), direction, common }
        }
        _ => Artifact::Group { id, category_value_ref: text(element, "categoryValueRef"), common: read_plain(element, &["id", "categoryValueRef"]) },
    }
}

fn read_lane_set(element: &Element, ctx: &mut Ctx) -> LaneSet {
    let mut common = new_common(element, &["id", "name"]);
    let mut lanes = Vec::new();
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if model(child, "lane") {
            lanes.push(read_lane(child, ctx));
        } else {
            common.children.push(child.clone());
        }
    }
    LaneSet { id: ctx.optional_id(element), name: text(element, "name"), lanes, common }
}

fn read_lane(element: &Element, ctx: &mut Ctx) -> Lane {
    let id = ctx.id(element, "lane");
    let mut common = new_common(element, &["id", "name"]);
    let (mut refs, mut child_set) = (Vec::new(), None);
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if model(child, "flowNodeRef") {
            refs.push(child.text().trim().to_string());
        } else if model(child, "childLaneSet") {
            child_set = Some(read_lane_set(child, ctx));
        } else {
            common.children.push(child.clone());
        }
    }
    Lane { id, name: text(element, "name"), flow_node_refs: refs, child_lane_set: child_set, common }
}

fn read_collaboration(element: &Element, ctx: &mut Ctx) -> Collaboration {
    let id = ctx.id(element, "collaboration");
    let mut common = new_common(element, &["id", "name"]);
    let (mut participants, mut message_flows, mut artifacts, mut rest) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for child in element.elements() {
        if base_child(child, &mut common) {
        } else if model(child, "participant") {
            let pid = ctx.id(child, "participant");
            participants.push(Participant { id: pid, name: text(child, "name"), process_ref: text(child, "processRef"), common: read_plain(child, &["id", "name", "processRef"]) });
        } else if model(child, "messageFlow") {
            let mid = ctx.id(child, "messageFlow");
            message_flows.push(MessageFlow {
                id: mid,
                name: text(child, "name"),
                source_ref: text(child, "sourceRef").unwrap_or_default(),
                target_ref: text(child, "targetRef").unwrap_or_default(),
                message_ref: text(child, "messageRef"),
                common: read_plain(child, &["id", "name", "sourceRef", "targetRef", "messageRef"]),
            });
        } else if ["textAnnotation", "association", "group"].iter().any(|n| model(child, n)) {
            artifacts.push(read_artifact(child, ctx));
        } else {
            rest.push(child.clone());
        }
    }
    Collaboration { id, name: text(element, "name"), participants, message_flows, artifacts, rest, common }
}

// ---- diagram interchange -----------------------------------------------------------------------------------------------------------

/// The largest position or size read from the diagram, in its own units (96 to the inch when drawn): over 10,000 inches, far past
/// any real diagram, and small enough that the page made to fit the drawing stays a number a renderer can work with.
const MAX_COORDINATE: f64 = 1_000_000.0;

fn number(element: &Element, name: &str, ctx: &mut Ctx) -> f64 {
    match element.attr(name).map(|value| value.trim().parse::<f64>()) {
        Some(Ok(value)) if value.is_finite() && value.abs() <= MAX_COORDINATE => value,
        Some(Ok(value)) if value.is_finite() => {
            ctx.report.add(FindingKind::Repaired, "", format!("The value of {name} in a diagram element is beyond {MAX_COORDINATE} units; 0 was used."));
            0.0
        }
        Some(_) => {
            ctx.report.add(FindingKind::Repaired, "", format!("The value of {name} in a diagram element is not a number; 0 was used."));
            0.0
        }
        None => 0.0,
    }
}

fn read_bounds(element: &Element, ctx: &mut Ctx) -> Bounds {
    Bounds { x: number(element, "x", ctx), y: number(element, "y", ctx), width: number(element, "width", ctx), height: number(element, "height", ctx) }
}

fn read_label(element: &Element, ctx: &mut Ctx) -> Label {
    let mut common = new_common(element, &["labelStyle"]);
    let mut bounds = None;
    for child in element.elements() {
        if child.name.is(DC, "Bounds") && bounds.is_none() {
            bounds = Some(read_bounds(child, ctx));
        } else {
            common.children.push(child.clone());
        }
    }
    Label { label_style: text(element, "labelStyle"), bounds, common }
}

fn read_font(element: &Element) -> Font {
    Font {
        name: text(element, "name"),
        size: element.attr("size").and_then(|value| value.trim().parse().ok()),
        is_bold: element.attr("isBold").and_then(parse_bool),
        is_italic: element.attr("isItalic").and_then(parse_bool),
        is_underline: element.attr("isUnderline").and_then(parse_bool),
        is_strike_through: element.attr("isStrikeThrough").and_then(parse_bool),
    }
}

fn read_diagram(element: &Element, ctx: &mut Ctx) -> Diagram {
    let mut common = new_common(element, &["id", "name"]);
    let mut plane = None;
    let mut label_styles = Vec::new();
    for child in element.elements() {
        if child.name.is(BPMNDI, "BPMNPlane") && plane.is_none() {
            plane = Some(read_plane(child, ctx));
        } else if child.name.is(BPMNDI, "BPMNLabelStyle") {
            let id = ctx.id(child, "labelStyle");
            let mut style_common = new_common(child, &["id"]);
            let mut font = None;
            for grandchild in child.elements() {
                if grandchild.name.is(DC, "Font") && font.is_none() {
                    font = Some(read_font(grandchild));
                } else {
                    style_common.children.push(grandchild.clone());
                }
            }
            label_styles.push(LabelStyle { id, font, common: style_common });
        } else {
            common.children.push(child.clone());
        }
    }
    let plane = plane.unwrap_or_else(|| {
        ctx.report.add(FindingKind::Repaired, element.attr("id").unwrap_or(""), "A diagram has no plane; an empty one was added.");
        Plane { id: None, bpmn_element: None, items: Vec::new(), common: Common::default() }
    });
    Diagram { id: ctx.optional_id(element), name: text(element, "name"), plane, label_styles, common }
}

fn read_plane(element: &Element, ctx: &mut Ctx) -> Plane {
    let mut items = Vec::new();
    for child in element.elements() {
        if child.name.is(BPMNDI, "BPMNShape") {
            items.push(DiItem::Shape(read_shape(child, ctx)));
        } else if child.name.is(BPMNDI, "BPMNEdge") {
            items.push(DiItem::Edge(read_edge(child, ctx)));
        } else {
            items.push(DiItem::Other(child.clone()));
        }
    }
    Plane { id: ctx.optional_id(element), bpmn_element: text(element, "bpmnElement"), items, common: new_common(element, &["id", "bpmnElement"]) }
}

fn read_shape(element: &Element, ctx: &mut Ctx) -> Shape {
    let id = ctx.id(element, "shape");
    let mut common = new_common(element, &["id", "bpmnElement", "isHorizontal", "isExpanded", "isMarkerVisible"]);
    let (mut bounds, mut label) = (None, None);
    for child in element.elements() {
        if child.name.is(DC, "Bounds") && bounds.is_none() {
            bounds = Some(read_bounds(child, ctx));
        } else if child.name.is(BPMNDI, "BPMNLabel") && label.is_none() {
            label = Some(read_label(child, ctx));
        } else {
            common.children.push(child.clone());
        }
    }
    if bounds.is_none() {
        ctx.report.add(FindingKind::Repaired, &id, "A shape has no bounds; an empty box at the corner was used.");
    }
    Shape {
        id,
        bpmn_element: text(element, "bpmnElement"),
        bounds: bounds.unwrap_or_default(),
        label,
        is_horizontal: flag(element, "isHorizontal", ctx),
        is_expanded: flag(element, "isExpanded", ctx),
        is_marker_visible: flag(element, "isMarkerVisible", ctx),
        common,
    }
}

fn read_edge(element: &Element, ctx: &mut Ctx) -> Edge {
    let id = ctx.id(element, "edge");
    let mut common = new_common(element, &["id", "bpmnElement", "sourceElement", "targetElement"]);
    let (mut waypoints, mut label) = (Vec::new(), None);
    for child in element.elements() {
        if child.name.is(DI, "waypoint") {
            waypoints.push(Point { x: number(child, "x", ctx), y: number(child, "y", ctx) });
        } else if child.name.is(BPMNDI, "BPMNLabel") && label.is_none() {
            label = Some(read_label(child, ctx));
        } else {
            common.children.push(child.clone());
        }
    }
    Edge { id, bpmn_element: text(element, "bpmnElement"), source_element: text(element, "sourceElement"), target_element: text(element, "targetElement"), waypoints, label, common }
}

// ---- checks at the end -------------------------------------------------------------------------------------------------------------

type Check<'a> = dyn FnMut(&str, &str, &str) + 'a;

fn content_references(content: &FlowContent, check: &mut Check) {
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                if let Some(default) = node.kind.activity().and_then(|activity| activity.default_flow.as_deref()) {
                    check(&node.id, "default flow", default);
                }
                match &node.kind {
                    NodeKind::SubProcess(sub) => content_references(&sub.content, check),
                    NodeKind::Event(event) => {
                        if let Some(target) = &event.attached_to {
                            check(&node.id, "attached activity", target);
                        }
                    }
                    NodeKind::Gateway(gateway) => {
                        if let Some(default) = &gateway.default_flow {
                            check(&node.id, "default flow", default);
                        }
                    }
                    _ => {}
                }
            }
            FlowItem::Flow(flow) => {
                check(&flow.id, "source", &flow.source_ref);
                check(&flow.id, "target", &flow.target_ref);
            }
            FlowItem::Artifact(Artifact::Association { id, source_ref, target_ref, .. }) => {
                check(id, "source", source_ref);
                check(id, "target", target_ref);
            }
            _ => {}
        }
    }
    fn lanes(set: &LaneSet, check: &mut Check) {
        for lane in &set.lanes {
            for node in &lane.flow_node_refs {
                check(&lane.id, "flow node reference", node);
            }
            if let Some(child) = &lane.child_lane_set {
                lanes(child, check);
            }
        }
    }
    for set in &content.lane_sets {
        lanes(set, check);
    }
}

fn check_references(defs: &Definitions, ctx: &mut Ctx) {
    let mut dangling: Vec<(String, String)> = Vec::new();
    {
        let ids = &ctx.ids;
        let mut check = |owner: &str, what: &str, value: &str| {
            // a reference with a prefix points into another file or namespace: not checked here
            if !value.is_empty() && !value.contains(':') && !ids.contains(value) {
                dangling.push((owner.to_string(), format!("The {what} of {owner} points at \"{value}\", which is not in the file; it is kept as written.")));
            }
        };
        for root in &defs.roots {
            match root {
                Root::Process(process) => content_references(&process.content, &mut check),
                Root::Collaboration(collaboration) => {
                    for flow in &collaboration.message_flows {
                        check(&flow.id, "source", &flow.source_ref);
                        check(&flow.id, "target", &flow.target_ref);
                    }
                    for participant in &collaboration.participants {
                        if let Some(process) = &participant.process_ref {
                            check(&participant.id, "process", process);
                        }
                    }
                }
                _ => {}
            }
        }
        for diagram in &defs.diagrams {
            for item in &diagram.plane.items {
                match item {
                    DiItem::Shape(Shape { id, bpmn_element: Some(target), .. }) | DiItem::Edge(Edge { id, bpmn_element: Some(target), .. }) => check(id, "element", target),
                    _ => {}
                }
            }
        }
    }
    for (subject, message) in dangling {
        ctx.report.add(FindingKind::Dangling, &subject, message);
    }
}
