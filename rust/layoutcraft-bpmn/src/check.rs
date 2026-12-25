//! Checks of a process model, in plain words (docs/72-bpmn.md). The rules are stated here by element name; each says what is wrong and which
//! element it is about, and none changes the model. They are what a reader of a diagram would object to; passing them does not mean a model is
//! complete or executable.
use std::collections::{HashMap, HashSet};

use crate::connections::EndpointKind;
use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "note",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    /// A short stable name of the rule.
    pub rule: &'static str,
    /// The id of the element it is about.
    pub element: String,
    pub message: String,
}

fn issue(issues: &mut Vec<Issue>, severity: Severity, rule: &'static str, element: &str, message: String) {
    issues.push(Issue { severity, rule, element: element.to_string(), message });
}

fn label(node: &FlowNode) -> String {
    match &node.name {
        Some(name) if !name.trim().is_empty() => format!("\"{}\"", name.trim()),
        _ => node.id.clone(),
    }
}

fn is_catching_target(node: &FlowNode) -> bool {
    match &node.kind {
        NodeKind::Event(event) => event.position == EventPosition::IntermediateCatch,
        NodeKind::Task(TaskKind::Receive, _) => true,
        _ => false,
    }
}

fn check_content(content: &FlowContent, owner: &str, process: bool, ad_hoc: bool, issues: &mut Vec<Issue>, all_nodes: &HashMap<&str, &FlowNode>) {
    let nodes: Vec<&FlowNode> = content.nodes().collect();
    let flows: Vec<&SequenceFlow> = content.flows().collect();
    let ids: HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    for flow in &flows {
        for (end, role) in [(&flow.source_ref, "starts"), (&flow.target_ref, "ends")] {
            if !ids.contains(end.as_str()) {
                let rule = if all_nodes.contains_key(end.as_str()) { "flow-crosses-container" } else { "flow-end-missing" };
                let what = if rule == "flow-crosses-container" { "in another process or sub-process: a sequence flow cannot cross its boundary (use a message flow between pools)" } else { "which does not exist" };
                issue(issues, Severity::Error, rule, &flow.id, format!("The sequence flow {} {role} at {end}, {what}.", flow.id));
            }
        }
    }
    if process && !nodes.is_empty() && !ad_hoc {
        let has = |position: EventPosition| nodes.iter().any(|n| matches!(&n.kind, NodeKind::Event(e) if e.position == position));
        if !has(EventPosition::Start) {
            issue(issues, Severity::Warning, "no-start-event", owner, format!("{owner} has no start event."));
        }
        if !has(EventPosition::End) {
            issue(issues, Severity::Warning, "no-end-event", owner, format!("{owner} has no end event."));
        }
    }
    for node in &nodes {
        let incoming: Vec<&&SequenceFlow> = flows.iter().filter(|f| f.target_ref == node.id).collect();
        let outgoing: Vec<&&SequenceFlow> = flows.iter().filter(|f| f.source_ref == node.id).collect();
        let name = label(node);
        match &node.kind {
            NodeKind::Event(event) => {
                match event.position {
                    EventPosition::Start if !incoming.is_empty() => issue(issues, Severity::Error, "start-event-incoming", &node.id, format!("The start event {name} has an incoming sequence flow; a start event begins the flow.")),
                    EventPosition::End if !outgoing.is_empty() => issue(issues, Severity::Error, "end-event-outgoing", &node.id, format!("The end event {name} has an outgoing sequence flow; an end event ends the flow.")),
                    EventPosition::Boundary => {
                        if !incoming.is_empty() {
                            issue(issues, Severity::Error, "boundary-event-incoming", &node.id, format!("The boundary event {name} has an incoming sequence flow; it is entered from its activity only."));
                        }
                        match event.attached_to.as_deref() {
                            None => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to no activity.")),
                            Some(host) => {
                                let in_scope = nodes.iter().any(|found| found.id == host);
                                match all_nodes.get(host) {
                                    None => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to {host}, which does not exist.")),
                                    Some(found) if found.kind.activity().is_none() => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to {host}, which is not an activity.")),
                                    Some(_) if !in_scope => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to {host}, which is in another process or sub-process; a boundary event must be attached to an activity in the same one.")),
                                    Some(_) => {}
                                }
                            }
                        }
                        if event.definitions.is_empty() {
                            issue(issues, Severity::Error, "boundary-event-trigger", &node.id, format!("The boundary event {name} has no trigger (message, timer, error, ...): it would never fire."));
                        }
                        // error, cancel and compensation boundary events always interrupt: the notation has no non-interrupting master for them
                        let always_interrupting = event.definitions.iter().any(|definition| matches!(definition.kind, EventDefinitionKind::Error { .. } | EventDefinitionKind::Cancel | EventDefinitionKind::Compensate { .. }));
                        if always_interrupting && event.cancel_activity == Some(false) {
                            issue(issues, Severity::Error, "boundary-event-interrupting", &node.id, format!("The boundary event {name} has an error, cancel or compensation trigger, which always interrupts its activity; it cannot be non-interrupting."));
                        }
                        let cancels = event.definitions.iter().any(|definition| matches!(definition.kind, EventDefinitionKind::Cancel));
                        if cancels {
                            if let Some(host) = event.attached_to.as_deref().and_then(|host| nodes.iter().find(|found| found.id == host)) {
                                let transaction = matches!(&host.kind, NodeKind::SubProcess(sub) if sub.kind == SubProcessKind::Transaction && !sub.triggered_by_event);
                                if !transaction {
                                    issue(issues, Severity::Error, "boundary-event-cancel-host", &node.id, format!("The cancel boundary event {name} must be attached to a transaction sub-process."));
                                }
                            }
                        }
                        if outgoing.is_empty() {
                            issue(issues, Severity::Warning, "no-outgoing", &node.id, format!("The boundary event {name} leads nowhere."));
                        }
                    }
                    _ => {}
                }
                let is_link = event.definitions.iter().any(|d| matches!(d.kind, EventDefinitionKind::Link { .. }));
                if !matches!(event.position, EventPosition::Start | EventPosition::Boundary) && incoming.is_empty() && !is_link && !ad_hoc {
                    issue(issues, Severity::Warning, "no-incoming", &node.id, format!("{name} has no incoming sequence flow: nothing leads to it."));
                }
                if event.position != EventPosition::End && event.position != EventPosition::Boundary && outgoing.is_empty() && !is_link {
                    issue(issues, Severity::Warning, "no-outgoing", &node.id, format!("{name} has no outgoing sequence flow: the flow stops here."));
                }
            }
            NodeKind::Gateway(gateway) => {
                if incoming.len() == 1 && outgoing.len() == 1 {
                    issue(issues, Severity::Info, "gateway-does-nothing", &node.id, format!("The gateway {name} has one way in and one way out; it decides or joins nothing."));
                } else if incoming.is_empty() || outgoing.is_empty() {
                    issue(issues, Severity::Warning, if incoming.is_empty() { "no-incoming" } else { "no-outgoing" }, &node.id, format!("The gateway {name} has {} sequence flow.", if incoming.is_empty() { "no incoming" } else { "no outgoing" }));
                }
                let default = gateway.default_flow.as_deref();
                if let Some(default) = default {
                    if !outgoing.iter().any(|f| f.id == default) {
                        issue(issues, Severity::Error, "default-flow", &node.id, format!("The default flow {default} of the gateway {name} is not one of its outgoing flows."));
                    }
                }
                match gateway.kind {
                    GatewayKind::Exclusive | GatewayKind::Inclusive | GatewayKind::Complex if outgoing.len() > 1 => {
                        for flow in outgoing.iter().filter(|f| f.condition.is_none() && Some(f.id.as_str()) != default) {
                            issue(issues, Severity::Warning, "gateway-condition", &flow.id, format!("The flow {} leaves the gateway {name} with no condition and is not its default: it is unclear when it is taken.", flow.id));
                        }
                    }
                    GatewayKind::Parallel => {
                        for flow in outgoing.iter().filter(|f| f.condition.is_some()) {
                            issue(issues, Severity::Warning, "parallel-condition", &flow.id, format!("The flow {} leaves the parallel gateway {name} with a condition; a parallel gateway takes every way out.", flow.id));
                        }
                    }
                    GatewayKind::EventBased => {
                        // the manual's exclusive/parallel event-based gateways instantiate processes and must have no incoming transitions
                        let starts_process = gateway.instantiate == Some(true) || gateway.event_gateway_type.as_deref() == Some("Parallel");
                        if starts_process && !incoming.is_empty() {
                            issue(issues, Severity::Error, "event-gateway-incoming", &node.id, format!("The event-based gateway {name} starts a process, so it must have no incoming sequence flow."));
                        }
                        for flow in &outgoing {
                            if let Some(target) = nodes.iter().find(|n| n.id == flow.target_ref) {
                                if !is_catching_target(target) {
                                    issue(issues, Severity::Error, "event-gateway-target", &flow.id, format!("The event-based gateway {name} leads to {}, which is neither an intermediate catch event nor a receive task.", label(target)));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            NodeKind::Task(..) | NodeKind::CallActivity { .. } | NodeKind::SubProcess(_) => {
                if !ad_hoc && incoming.is_empty() {
                    issue(issues, Severity::Warning, "no-incoming", &node.id, format!("{name} has no incoming sequence flow: nothing leads to it."));
                }
                if outgoing.is_empty() && !ad_hoc {
                    issue(issues, Severity::Warning, "no-outgoing", &node.id, format!("{name} has no outgoing sequence flow: the flow stops here."));
                }
                if let Some(default) = node.kind.activity().and_then(|a| a.default_flow.as_deref()) {
                    if !outgoing.iter().any(|f| f.id == default) {
                        issue(issues, Severity::Error, "default-flow", &node.id, format!("The default flow {default} of {name} is not one of its outgoing flows."));
                    }
                }
                if let NodeKind::SubProcess(sub) = &node.kind {
                    check_content(&sub.content, &name, false, sub.kind == SubProcessKind::AdHoc, issues, all_nodes);
                }
            }
        }
    }
}

fn collect_nodes<'a>(content: &'a FlowContent, out: &mut HashMap<&'a str, &'a FlowNode>, owner: &'a str, owner_of: &mut HashMap<&'a str, &'a str>) {
    for node in content.nodes() {
        out.insert(&node.id, node);
        owner_of.insert(&node.id, owner);
        if let NodeKind::SubProcess(sub) = &node.kind {
            collect_nodes(&sub.content, out, owner, owner_of);
        }
    }
}

fn endpoint_kind_of_node(node: &FlowNode) -> EndpointKind {
    match &node.kind {
        NodeKind::Task(..) => EndpointKind::Task,
        NodeKind::SubProcess(_) => EndpointKind::SubProcess,
        NodeKind::CallActivity { .. } => EndpointKind::CallActivity,
        NodeKind::Event(event) => match event.position {
            EventPosition::Start => EndpointKind::StartEvent,
            EventPosition::Boundary => EndpointKind::BoundaryEvent,
            EventPosition::End => EndpointKind::EndEvent,
            EventPosition::IntermediateCatch | EventPosition::IntermediateThrow => EndpointKind::Event,
        },
        NodeKind::Gateway(_) => EndpointKind::Gateway,
    }
}

/// The names of the elements that are not flow nodes or pools, for message-flow endpoint findings.
fn collect_other_endpoints<'a>(content: &'a FlowContent, out: &mut HashMap<&'a str, &'static str>) {
    fn lanes<'a>(set: &'a LaneSet, out: &mut HashMap<&'a str, &'static str>) {
        for lane in &set.lanes {
            out.insert(&lane.id, "lane");
            if let Some(child) = &lane.child_lane_set {
                lanes(child, out);
            }
        }
    }
    for set in &content.lane_sets {
        lanes(set, out);
    }
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                if let NodeKind::SubProcess(sub) = &node.kind {
                    collect_other_endpoints(&sub.content, out);
                }
            }
            FlowItem::Flow(flow) => {
                out.insert(&flow.id, "sequence flow");
            }
            FlowItem::DataObject(object) => {
                out.insert(&object.id, "data object");
            }
            FlowItem::DataObjectReference(reference) => {
                out.insert(&reference.id, "data object");
            }
            FlowItem::DataStoreReference(reference) => {
                out.insert(&reference.id, "data store");
            }
            FlowItem::Artifact(artifact) => match artifact {
                Artifact::TextAnnotation { id, .. } => {
                    out.insert(id, "text annotation");
                }
                Artifact::Group { id, .. } => {
                    out.insert(id, "group");
                }
                Artifact::Association { id, .. } => {
                    out.insert(id, "association");
                }
            },
            FlowItem::Other(_) => {}
        }
    }
}

/// Check a model. Issues come errors first, then in the order of the file.
pub fn check(defs: &Definitions) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut all_nodes = HashMap::new();
    let mut process_of = HashMap::new();
    for process in defs.processes() {
        collect_nodes(&process.content, &mut all_nodes, &process.id, &mut process_of);
    }
    let mut other_endpoints: HashMap<&str, &'static str> = HashMap::new();
    for process in defs.processes() {
        collect_other_endpoints(&process.content, &mut other_endpoints);
    }
    for collaboration in defs.collaborations() {
        for flow in &collaboration.message_flows {
            other_endpoints.entry(&flow.id).or_insert("message flow");
        }
        for artifact in &collaboration.artifacts {
            match artifact {
                Artifact::TextAnnotation { id, .. } => {
                    other_endpoints.insert(id, "text annotation");
                }
                Artifact::Group { id, .. } => {
                    other_endpoints.insert(id, "group");
                }
                Artifact::Association { id, .. } => {
                    other_endpoints.insert(id, "association");
                }
            }
        }
    }
    for process in defs.processes() {
        let name = process.name.clone().filter(|n| !n.is_empty()).map_or_else(|| format!("The process {}", process.id), |n| format!("The process \"{n}\""));
        check_content(&process.content, &name, true, false, &mut issues, &all_nodes);
    }
    // ids are unique in a file
    let mut seen: HashMap<String, usize> = HashMap::new();
    for process in defs.processes() {
        *seen.entry(process.id.clone()).or_default() += 1;
    }
    for node in all_nodes.keys() {
        *seen.entry((*node).to_string()).or_default() += 1;
    }
    for process in defs.processes() {
        fn flow_ids(content: &FlowContent, seen: &mut HashMap<String, usize>) {
            for item in &content.items {
                match item {
                    FlowItem::Flow(f) => *seen.entry(f.id.clone()).or_default() += 1,
                    FlowItem::Node(n) => {
                        if let NodeKind::SubProcess(s) = &n.kind {
                            flow_ids(&s.content, seen);
                        }
                    }
                    _ => {}
                }
            }
        }
        flow_ids(&process.content, &mut seen);
    }
    let mut duplicated: Vec<&String> = seen.iter().filter(|(_, n)| **n > 1).map(|(id, _)| id).collect();
    duplicated.sort();
    for id in duplicated {
        issue(&mut issues, Severity::Error, "duplicate-id", id, format!("The id {id} is used by more than one element."));
    }
    // pools and message flows
    for collaboration in defs.collaborations() {
        let process_ids: HashSet<&str> = defs.processes().map(|p| p.id.as_str()).collect();
        let participant_of_process: HashMap<&str, &str> = collaboration.participants.iter().filter_map(|p| Some((p.process_ref.as_deref()?, p.id.as_str()))).collect();
        for participant in &collaboration.participants {
            if let Some(reference) = participant.process_ref.as_deref() {
                if !process_ids.contains(reference) {
                    issue(&mut issues, Severity::Error, "participant-process", &participant.id, format!("The pool {} points at the process {reference}, which does not exist.", participant.id));
                }
            }
        }
        let participant = |id: &str| collaboration.participants.iter().any(|p| p.id == id);
        let known = |id: &str| participant(id) || all_nodes.contains_key(id) || other_endpoints.contains_key(id);
        let endpoint_kind = |id: &str| -> Option<EndpointKind> {
            if participant(id) {
                Some(EndpointKind::Pool)
            } else {
                all_nodes.get(id).map(|node| endpoint_kind_of_node(node))
            }
        };
        let owned_by = |id: &str| -> Option<&str> {
            if participant(id) {
                return collaboration.participants.iter().find(|p| p.id == id).map(|p| p.id.as_str());
            }
            process_of.get(id).and_then(|process| participant_of_process.get(process).copied())
        };
        for flow in &collaboration.message_flows {
            let mut valid = [true, true];
            for (index, (end, role)) in [(&flow.source_ref, "starts"), (&flow.target_ref, "ends")].into_iter().enumerate() {
                if !known(end) {
                    issue(&mut issues, Severity::Error, "flow-end-missing", &flow.id, format!("The message flow {} {role} at {end}, which does not exist.", flow.id));
                    valid[index] = false;
                    continue;
                }
                match endpoint_kind(end) {
                    Some(kind) if !kind.message_endpoint() => {
                        issue(&mut issues, Severity::Error, "message-flow-endpoint", &flow.id, format!("The message flow {} {role} at {end}, a {}, which cannot be an endpoint of a message flow; only pools, activities and events can.", flow.id, kind.word()));
                        valid[index] = false;
                    }
                    None => {
                        let word = other_endpoints.get(end.as_str()).copied().unwrap_or("element");
                        issue(&mut issues, Severity::Error, "message-flow-endpoint", &flow.id, format!("The message flow {} {role} at {end}, a {word}, which cannot be an endpoint of a message flow; only pools, activities and events can.", flow.id));
                        valid[index] = false;
                    }
                    Some(_) => {}
                }
            }
            if valid == [true, true] {
                match (owned_by(&flow.source_ref), owned_by(&flow.target_ref)) {
                    (Some(from), Some(to)) if from == to => {
                        issue(&mut issues, Severity::Error, "message-flow-same-pool", &flow.id, format!("The message flow {} joins two elements of the same pool or process; messages go between pools (use a sequence flow inside one).", flow.id));
                    }
                    (Some(_), Some(_)) => {}
                    _ => {
                        issue(&mut issues, Severity::Error, "message-flow-no-pool", &flow.id, format!("The message flow {} joins elements that are not in pools; message flows run between pools.", flow.id));
                    }
                }
            }
        }
    }
    issues.sort_by_key(|i| i.severity);
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(xml: &str) -> Vec<Issue> {
        let (defs, _report) = crate::read_str(xml).expect("the test model reads");
        check(&defs)
    }

    fn count(issues: &[Issue], rule: &str) -> usize {
        issues.iter().filter(|issue| issue.rule == rule).count()
    }

    #[test]
    fn message_flows_check_endpoint_kinds_and_pools() {
        let issues = rules(r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="D" targetNamespace="https://layoutcraft.invalid/tests/connections">
  <bpmn:collaboration id="Collab">
    <bpmn:participant id="Pool_A" name="A" processRef="Proc_A"/>
    <bpmn:participant id="Pool_B" name="B" processRef="Proc_B"/>
    <bpmn:messageFlow id="MF_Valid_Pool_Task" sourceRef="Pool_A" targetRef="Task_B"/>
    <bpmn:messageFlow id="MF_Valid_Task_Event" sourceRef="Task_A" targetRef="Start_B"/>
    <bpmn:messageFlow id="MF_Gateway" sourceRef="Task_A" targetRef="Gateway_B"/>
    <bpmn:messageFlow id="MF_Data" sourceRef="Task_A" targetRef="Data_B"/>
    <bpmn:messageFlow id="MF_Annotation" sourceRef="Task_A" targetRef="Note_B"/>
    <bpmn:messageFlow id="MF_SamePool" sourceRef="Task_A" targetRef="Task_A2"/>
    <bpmn:messageFlow id="MF_Lane" sourceRef="Task_A" targetRef="Lane_A"/>
    <bpmn:messageFlow id="MF_NoPool" sourceRef="Task_A" targetRef="Task_C"/>
    <bpmn:messageFlow id="MF_Missing" sourceRef="Task_A" targetRef="Ghost"/>
  </bpmn:collaboration>
  <bpmn:process id="Proc_A">
    <bpmn:laneSet id="LaneSet_A"><bpmn:lane id="Lane_A" name="Sales"><bpmn:flowNodeRef>Task_A</bpmn:flowNodeRef><bpmn:flowNodeRef>Task_A2</bpmn:flowNodeRef></bpmn:lane></bpmn:laneSet>
    <bpmn:task id="Task_A"/><bpmn:task id="Task_A2"/>
  </bpmn:process>
  <bpmn:process id="Proc_B">
    <bpmn:startEvent id="Start_B"/>
    <bpmn:task id="Task_B"/>
    <bpmn:exclusiveGateway id="Gateway_B"/>
    <bpmn:dataObject id="Data_B"/>
    <bpmn:textAnnotation id="Note_B"><bpmn:text>note</bpmn:text></bpmn:textAnnotation>
  </bpmn:process>
  <bpmn:process id="Proc_NoPool"><bpmn:task id="Task_C"/></bpmn:process>
</bpmn:definitions>"#);
        assert_eq!(count(&issues, "message-flow-endpoint"), 4, "gateway, data, annotation and lane are not message-flow endpoints: {issues:?}");
        assert_eq!(count(&issues, "message-flow-same-pool"), 1, "{issues:?}");
        assert_eq!(count(&issues, "message-flow-no-pool"), 1, "Task_C is not in a pool: {issues:?}");
        assert_eq!(count(&issues, "flow-end-missing"), 1, "Ghost does not exist: {issues:?}");
        for flow in ["MF_Gateway", "MF_Data", "MF_Annotation", "MF_Lane", "MF_SamePool", "MF_NoPool", "MF_Missing"] {
            assert!(issues.iter().any(|issue| issue.element == flow), "{flow} is reported: {issues:?}");
        }
        for flow in ["MF_Valid_Pool_Task", "MF_Valid_Task_Event"] {
            assert!(!issues.iter().any(|issue| issue.element == flow), "{flow} is a legal message flow: {issues:?}");
        }
    }

    #[test]
    fn boundary_hosts_and_event_based_start_gateways_are_checked() {
        let issues = rules(r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="D" targetNamespace="https://layoutcraft.invalid/tests/boundary">
  <bpmn:process id="P">
    <bpmn:task id="Task_A"/>
    <bpmn:transaction id="Tx"/>
    <bpmn:boundaryEvent id="Boundary_Error_Non" attachedToRef="Task_A" cancelActivity="false"><bpmn:errorEventDefinition/></bpmn:boundaryEvent>
    <bpmn:boundaryEvent id="Boundary_Cancel_Task" attachedToRef="Task_A"><bpmn:cancelEventDefinition/></bpmn:boundaryEvent>
    <bpmn:boundaryEvent id="Boundary_Cancel_Tx" attachedToRef="Tx"><bpmn:cancelEventDefinition/></bpmn:boundaryEvent>
    <bpmn:boundaryEvent id="Boundary_Comp_Non" attachedToRef="Task_A" cancelActivity="false"><bpmn:compensateEventDefinition/></bpmn:boundaryEvent>
    <bpmn:boundaryEvent id="Boundary_Other_Scope" attachedToRef="Task_C"><bpmn:timerEventDefinition><bpmn:timeDuration>PT1H</bpmn:timeDuration></bpmn:timerEventDefinition></bpmn:boundaryEvent>
    <bpmn:eventBasedGateway id="EB_Parallel" instantiate="true" eventGatewayType="Parallel"/>
    <bpmn:task id="Task_X"/>
    <bpmn:sequenceFlow id="Flow_Into_EB" sourceRef="Task_X" targetRef="EB_Parallel"/>
    <bpmn:eventBasedGateway id="EB_Plain"/>
    <bpmn:task id="Task_Y"/>
    <bpmn:sequenceFlow id="Flow_Into_EB_Plain" sourceRef="Task_Y" targetRef="EB_Plain"/>
    <bpmn:intermediateCatchEvent id="Catch_1"><bpmn:messageEventDefinition/></bpmn:intermediateCatchEvent>
    <bpmn:sequenceFlow id="Flow_Out_1" sourceRef="EB_Parallel" targetRef="Catch_1"/>
  </bpmn:process>
  <bpmn:process id="P2"><bpmn:task id="Task_C"/></bpmn:process>
</bpmn:definitions>"#);
        let about = |rule: &str, element: &str| issues.iter().any(|issue| issue.rule == rule && issue.element == element);
        assert!(about("boundary-event-interrupting", "Boundary_Error_Non"), "an error boundary event always interrupts: {issues:?}");
        assert!(about("boundary-event-interrupting", "Boundary_Comp_Non"), "a compensation boundary event always interrupts in this notation: {issues:?}");
        assert!(about("boundary-event-cancel-host", "Boundary_Cancel_Task"), "cancel belongs to a transaction sub-process: {issues:?}");
        assert!(!about("boundary-event-cancel-host", "Boundary_Cancel_Tx"), "cancel on a transaction sub-process is legal: {issues:?}");
        assert!(about("event-gateway-incoming", "EB_Parallel"), "a process-starting event-based gateway has no incoming flow: {issues:?}");
        assert!(!about("event-gateway-incoming", "EB_Plain"), "a plain event-based gateway may have an incoming flow: {issues:?}");
        assert!(about("boundary-event-host", "Boundary_Other_Scope"), "a boundary event host in another process is refused: {issues:?}");
        assert!(issues.iter().any(|issue| issue.rule == "boundary-event-host" && issue.element == "Boundary_Other_Scope" && issue.message.contains("another process")), "{issues:?}");
    }
}
