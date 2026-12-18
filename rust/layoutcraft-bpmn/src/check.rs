//! Checks of a process model, in plain words (docs/72-bpmn.md). The rules are stated here by element name; each says what is wrong and which
//! element it is about, and none changes the model. They are what a reader of a diagram would object to; passing them does not mean a model is
//! complete or executable.
use std::collections::{HashMap, HashSet};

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
                        match event.attached_to.as_deref().map(|host| (host, all_nodes.get(host))) {
                            None => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to no activity.")),
                            Some((host, None)) => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to {host}, which does not exist.")),
                            Some((host, Some(found))) if found.kind.activity().is_none() => issue(issues, Severity::Error, "boundary-event-host", &node.id, format!("The boundary event {name} is attached to {host}, which is not an activity.")),
                            _ => {}
                        }
                        if event.definitions.is_empty() {
                            issue(issues, Severity::Error, "boundary-event-trigger", &node.id, format!("The boundary event {name} has no trigger (message, timer, error, ...): it would never fire."));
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

/// Check a model. Issues come errors first, then in the order of the file.
pub fn check(defs: &Definitions) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut all_nodes = HashMap::new();
    let mut process_of = HashMap::new();
    for process in defs.processes() {
        collect_nodes(&process.content, &mut all_nodes, &process.id, &mut process_of);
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
        let pool_of = |id: &str| -> Option<&str> {
            if collaboration.participants.iter().any(|p| p.id == id) {
                return collaboration.participants.iter().find(|p| p.id == id).map(|p| p.id.as_str());
            }
            process_of.get(id).and_then(|process| participant_of_process.get(process).copied())
        };
        for flow in &collaboration.message_flows {
            for (end, role) in [(&flow.source_ref, "starts"), (&flow.target_ref, "ends")] {
                if pool_of(end).is_none() && !all_nodes.contains_key(end.as_str()) {
                    issue(&mut issues, Severity::Error, "flow-end-missing", &flow.id, format!("The message flow {} {role} at {end}, which does not exist.", flow.id));
                }
            }
            if let (Some(from), Some(to)) = (pool_of(&flow.source_ref), pool_of(&flow.target_ref)) {
                if from == to {
                    issue(&mut issues, Severity::Error, "message-flow-same-pool", &flow.id, format!("The message flow {} joins two elements of the same pool; messages go between pools (use a sequence flow inside one).", flow.id));
                }
            }
        }
    }
    issues.sort_by_key(|i| i.severity);
    issues
}
