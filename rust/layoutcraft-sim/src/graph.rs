//! The process graph a simulation runs on, built from the BPMN 2.0 model (`layoutcraft-bpmn`) without changing it.
//!
//! The graph keeps the ids and names of the model and decides which constructs this first version simulates. A construct it does not simulate
//! is refused with a plain error naming the element (docs/79-simulation.md); nothing is silently dropped or guessed.
use std::collections::{HashMap, HashSet};

use layoutcraft_bpmn::model::{
    self as bpmn, Activity, EventDefinitionKind, EventPosition, FlowContent, FlowItem, FlowNode, GatewayKind, LoopKind, MessageFlow,
    NodeKind as BpmnNodeKind, SequenceFlow, SubProcessKind,
};


use crate::{Error, Note};

/// What an intermediate catch or throw event does beside being visited: message, signal and link events match by flow or key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventBehavior {
    None,
    MessageThrow { key: String },
    MessageCatch { key: String },
    SignalThrow { key: String },
    SignalCatch { key: String },
    LinkThrow { key: String, target: Option<usize> },
    LinkCatch { key: String },
}

/// Whether a flow is a sequence flow of one process or a message flow between two pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowKind {
    Sequence,
    Message,
}

/// What a node does to a token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// A start event: a token source at the top level, or an entry point inside a sub-process. A token that reaches a start event leaves along
    /// every outgoing flow. `event_subprocess` is true for the timer start event of an event sub-process (its `SIM_Duration` is the trigger
    /// wait; it is not a top-level token source).
    Start { event_subprocess: bool },
    /// A task, sub-process, call activity or intermediate event: the token is counted and leaves along every outgoing flow. `entry` holds the
    /// internal start events of an embedded sub-process with content; empty for every other activity. `kind` is the BPMN element name.
    /// `has_definition` says whether an intermediate event carries an event definition (event-based gateway targets need one);
    /// `standard_loop` says the activity has a standard loop marker (`SIM_LoopCount` repeats it); `event` holds message/signal/link matching.
    Activity { kind: &'static str, entry: Vec<usize>, has_definition: bool, standard_loop: bool, event: EventBehavior },
    /// A timer event sub-process at the top level: triggered after its start event's `SIM_Duration` wait from the run start; `entry` holds its
    /// internal start event. An interrupting event sub-process cancels the other active tokens of the run.
    EventSubProcess { entry: Vec<usize>, interrupting: bool },
    /// An exclusive gateway: the token leaves along one outgoing flow, chosen by probability (index into `ProcessGraph::flows`).
    ExclusiveGateway { default_flow: Option<usize> },
    /// An inclusive gateway: a split takes one or more outgoing flows by activation probability; a join waits for the selected branches of the
    /// same activation group and then splits again.
    InclusiveGateway { default_flow: Option<usize> },
    /// An event-based gateway: the first catching event after it wins. Level 1 chooses one way by probability; Level 2 chooses the target with
    /// the shortest sampled catching-event wait.
    EventBasedGateway,
    /// A parallel gateway: every arrival leaves along every outgoing flow; with several incoming flows it waits for one token on each.
    ParallelGateway,
    /// A timer boundary event attached to activity `host`. Simulated at Level 2 only; interrupting boundary events cancel the host completion.
    Boundary { host: usize, interrupting: bool },
    /// An end event. `owner` is `None` at the top level (the token finishes); inside an embedded sub-process it is the sub-process node, and
    /// the token leaves along that node's outgoing flows.
    End { owner: Option<usize> },
}

/// A flow node of the process graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub name: Option<String>,
    pub kind: NodeKind,
    /// Indices into `ProcessGraph::flows`, in model order.
    pub incoming: Vec<usize>,
    pub outgoing: Vec<usize>,
}

/// A sequence flow or message flow of the process graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    pub id: String,
    pub name: Option<String>,
    pub source: usize,
    pub target: usize,
    pub kind: FlowKind,
}

/// The process graph of one or more BPMN processes, ready for simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessGraph {
    pub process_id: String,
    pub process_name: Option<String>,
    pub nodes: Vec<Node>,
    pub flows: Vec<Flow>,
    /// The top-level start events, in model order. Their trigger counts generate the tokens.
    pub starts: Vec<usize>,
    /// Things the graph did that the person should know (for example a call activity treated as an activity).
    pub notes: Vec<Note>,
}

fn quoted(node: &FlowNode) -> String {
    match node.name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("\"{name}\""),
        None => format!("\"{}\"", node.id),
    }
}

fn event_key(node: &FlowNode, reference: Option<&String>) -> String {
    reference
        .map(String::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .or_else(|| node.name.as_deref().map(str::trim).filter(|name| !name.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| node.id.clone())
}

fn event_behavior(node: &FlowNode, event: &bpmn::Event) -> EventBehavior {
    let catch = event.position == EventPosition::IntermediateCatch;
    let throw = event.position == EventPosition::IntermediateThrow;
    if !catch && !throw {
        return EventBehavior::None;
    }
    for definition in &event.definitions {
        match &definition.kind {
            EventDefinitionKind::Message { message_ref } => {
                let key = event_key(node, message_ref.as_ref());
                return if catch { EventBehavior::MessageCatch { key } } else { EventBehavior::MessageThrow { key } };
            }
            EventDefinitionKind::Signal { signal_ref } => {
                let key = event_key(node, signal_ref.as_ref());
                return if catch { EventBehavior::SignalCatch { key } } else { EventBehavior::SignalThrow { key } };
            }
            EventDefinitionKind::Link { name } => {
                let key = event_key(node, name.as_ref());
                return if catch { EventBehavior::LinkCatch { key } } else { EventBehavior::LinkThrow { key, target: None } };
            }
            _ => {}
        }
    }
    EventBehavior::None
}

#[derive(Default)]
struct Scope {
    starts: Vec<usize>,
    ends: Vec<usize>,
}

#[derive(Default)]
struct Builder {
    nodes: Vec<Node>,
    flows: Vec<Flow>,
    notes: Vec<Note>,
    ids: HashMap<String, usize>,
    flow_ids: HashSet<String>,
}

impl ProcessGraph {
    /// Builds the graph of `process` without message flows. Returns an error for a model that cannot be simulated or uses a construct this
    /// version does not simulate.
    pub fn from_process(process: &bpmn::Process) -> Result<Self, Error> {
        Self::from_processes(&[process], &[])
    }

    /// Builds the graph of one or more processes connected by `message_flows`. Every process with content needs its own start and end event;
    /// message flows map message throw events to message catch events across processes.
    pub fn from_processes(processes: &[&bpmn::Process], message_flows: &[&MessageFlow]) -> Result<Self, Error> {
        let Some(first) = processes.first() else {
            return Err(Error::InvalidModel { element: String::new(), message: "There is no process to simulate.".to_string() });
        };
        let mut builder = Builder::default();
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for process in processes {
            let scope = builder.add_content(&process.content, None)?;
            if scope.starts.is_empty() {
                return Err(Error::InvalidModel {
                    element: process.id.clone(),
                    message: format!("The process \"{}\" has no start event, so no tokens can be generated.", process.id),
                });
            }
            if scope.ends.is_empty() {
                return Err(Error::InvalidModel {
                    element: process.id.clone(),
                    message: format!("The process \"{}\" has no end event, so tokens cannot finish.", process.id),
                });
            }
            starts.extend(scope.starts);
            ends.extend(scope.ends);
        }
        builder.add_message_flows(message_flows)?;
        builder.validate_events()?;
        check_nested_inclusive_splits(&builder.nodes, &builder.flows)?;
        Ok(ProcessGraph {
            process_id: first.id.clone(),
            process_name: first.name.clone(),
            nodes: builder.nodes,
            flows: builder.flows,
            starts,
            notes: builder.notes,
        })
    }
}

/// Refuses an inclusive split that can be reached from another inclusive split before a synchronising inclusive join consumes the group.
/// A single active inclusive activation group per token keeps the join rule small and deterministic; nested groups are refused, not guessed.
fn check_nested_inclusive_splits(nodes: &[Node], flows: &[Flow]) -> Result<(), Error> {
    let mut stack: Vec<usize> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for (index, node) in nodes.iter().enumerate() {
        if !matches!(node.kind, NodeKind::InclusiveGateway { .. }) || node.outgoing.len() <= 1 {
            continue;
        }
        stack.clear();
        seen.clear();
        for &flow_index in &node.outgoing {
            stack.push(flows[flow_index].target);
        }
        while let Some(at) = stack.pop() {
            if at == index || !seen.insert(at) {
                continue;
            }
            let next = &nodes[at];
            match &next.kind {
                NodeKind::InclusiveGateway { .. } => {
                    if next.incoming.len() > 1 {
                        // An inclusive join consumes the activation group; a split after it starts a new group.
                        continue;
                    }
                    if next.outgoing.len() > 1 {
                        return Err(Error::Unsupported {
                            element: next.id.clone(),
                            message: format!(
                                "The inclusive gateway {} splits inside another inclusive split; nested inclusive splits are not simulated yet.",
                                quoted_node(next)
                            ),
                        });
                    }
                }
                NodeKind::End { owner: Some(owner) } => {
                    for &flow_index in &nodes[*owner].outgoing {
                        stack.push(flows[flow_index].target);
                    }
                    continue;
                }
                NodeKind::End { owner: None } => continue,
                _ => {}
            }
            for &flow_index in &next.outgoing {
                stack.push(flows[flow_index].target);
            }
        }
    }
    Ok(())
}

fn quoted_node(node: &Node) -> String {
    match node.name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("\"{name}\""),
        None => format!("\"{}\"", node.id),
    }
}

impl Builder {
    fn check_activity(&mut self, node: &FlowNode, activity: &Activity) -> Result<bool, Error> {
        let mut standard_loop = false;
        if let Some(loop_marker) = &activity.loop_characteristics {
            match loop_marker.kind {
                LoopKind::Standard => standard_loop = true,
                LoopKind::MultiInstanceParallel | LoopKind::MultiInstanceSequential => {
                    return Err(Error::Unsupported {
                        element: node.id.clone(),
                        message: format!("A multi-instance marker on {} is not simulated.", quoted(node)),
                    });
                }
            }
        }
        if activity.default_flow.is_some() {
            return Err(Error::Unsupported {
                element: node.id.clone(),
                message: format!(
                    "A default flow on {} is not simulated in the first version; use an exclusive or inclusive gateway to choose a way out.",
                    quoted(node)
                ),
            });
        }
        Ok(standard_loop)
    }

    fn add_content(&mut self, content: &FlowContent, owner: Option<usize>) -> Result<Scope, Error> {
        let mut local: HashMap<String, usize> = HashMap::new();
        let mut scope = Scope::default();
        let mut pending_defaults: Vec<(usize, String)> = Vec::new();
        let mut pending_event_gateways: Vec<usize> = Vec::new();
        let mut pending_boundaries: Vec<(usize, String, bool, String)> = Vec::new();

        for item in &content.items {
            let node = match item {
                FlowItem::Node(node) => node,
                FlowItem::Other(element) => {
                    let id = element.attr("id").unwrap_or("").to_string();
                    return Err(Error::Unsupported {
                        element: id,
                        message: format!("A flow element of type \"{}\" is not simulated in the first version.", element.name.local),
                    });
                }
                _ => continue,
            };
            if self.ids.contains_key(&node.id) {
                return Err(Error::InvalidModel {
                    element: node.id.clone(),
                    message: format!("Two elements have the id \"{}\"; references to it are ambiguous.", node.id),
                });
            }
            let index = self.nodes.len();
            let mut sub_process: Option<&bpmn::SubProcess> = None;
            let kind = match &node.kind {
                BpmnNodeKind::Task(task_kind, activity) => {
                    let standard_loop = self.check_activity(node, activity)?;
                    NodeKind::Activity { kind: task_kind.xml_name(), entry: Vec::new(), has_definition: false, standard_loop, event: EventBehavior::None }
                }
                BpmnNodeKind::SubProcess(sub) => {
                    if sub.triggered_by_event {
                        if owner.is_some() {
                            return Err(Error::Unsupported {
                                element: node.id.clone(),
                                message: format!(
                                    "The event sub-process {} is inside another sub-process; only top-level timer event sub-processes are simulated.",
                                    quoted(node)
                                ),
                            });
                        }
                        let mut start_events: Vec<&bpmn::Event> = Vec::new();
                        for item in &sub.content.items {
                            if let FlowItem::Node(inner) = item {
                                if let BpmnNodeKind::Event(event) = &inner.kind {
                                    if event.position == EventPosition::Start {
                                        start_events.push(event);
                                    }
                                }
                            }
                        }
                        if start_events.len() != 1 {
                            return Err(Error::InvalidModel {
                                element: node.id.clone(),
                                message: format!(
                                    "The event sub-process {} needs exactly one start event to trigger it.",
                                    quoted(node)
                                ),
                            });
                        }
                        let start_event = start_events[0];
                        let timer = start_event.definitions.iter().any(|definition| matches!(definition.kind, EventDefinitionKind::Timer { .. }));
                        if !timer {
                            return Err(Error::Unsupported {
                                element: node.id.clone(),
                                message: format!(
                                    "Only timer event sub-processes are simulated; the event sub-process {} must start with a timer start event.",
                                    quoted(node)
                                ),
                            });
                        }
                        let interrupting = start_event.is_interrupting.unwrap_or(true);
                        sub_process = Some(sub);
                        NodeKind::EventSubProcess { entry: Vec::new(), interrupting }
                    } else {
                        match sub.kind {
                            SubProcessKind::Embedded => {}
                            SubProcessKind::AdHoc => {
                                return Err(Error::Unsupported {
                                    element: node.id.clone(),
                                    message: format!(
                                        "The ad-hoc sub-process {} is not simulated in the first version; only embedded sub-processes are.",
                                        quoted(node)
                                    ),
                                });
                            }
                            SubProcessKind::Transaction => {
                                return Err(Error::Unsupported {
                                    element: node.id.clone(),
                                    message: format!(
                                        "The transaction sub-process {} is not simulated in the first version; only embedded sub-processes are.",
                                        quoted(node)
                                    ),
                                });
                            }
                        }
                        let standard_loop = self.check_activity(node, &sub.activity)?;
                        sub_process = Some(sub);
                        NodeKind::Activity { kind: "subProcess", entry: Vec::new(), has_definition: false, standard_loop, event: EventBehavior::None }
                    }
                }
                BpmnNodeKind::CallActivity { activity, .. } => {
                    let standard_loop = self.check_activity(node, activity)?;
                    self.notes.push(Note {
                        element: node.id.clone(),
                        message: format!("The call activity {} is simulated as an activity; the called process is not simulated.", quoted(node)),
                    });
                    NodeKind::Activity { kind: "callActivity", entry: Vec::new(), has_definition: false, standard_loop, event: EventBehavior::None }
                }
                BpmnNodeKind::Event(event) => match event.position {
                    EventPosition::Start => {
                        let event_subprocess = owner.is_some_and(|owner| matches!(self.nodes[owner].kind, NodeKind::EventSubProcess { .. }));
                        NodeKind::Start { event_subprocess }
                    }
                    EventPosition::IntermediateCatch => NodeKind::Activity {
                        kind: "intermediateCatchEvent",
                        entry: Vec::new(),
                        has_definition: !event.definitions.is_empty(),
                        standard_loop: false,
                        event: event_behavior(node, event),
                    },
                    EventPosition::IntermediateThrow => NodeKind::Activity {
                        kind: "intermediateThrowEvent",
                        entry: Vec::new(),
                        has_definition: !event.definitions.is_empty(),
                        standard_loop: false,
                        event: event_behavior(node, event),
                    },
                    EventPosition::End => {
                        if !event.definitions.is_empty() {
                            self.notes.push(Note {
                                element: node.id.clone(),
                                message: format!(
                                    "The end event {} has an event definition; it is simulated as a plain end event in Level 1.",
                                    quoted(node)
                                ),
                            });
                        }
                        NodeKind::End { owner }
                    }
                    EventPosition::Boundary => {
                        let timer = event.definitions.iter().any(|definition| matches!(definition.kind, EventDefinitionKind::Timer { .. }));
                        if !timer {
                            return Err(Error::Unsupported {
                                element: node.id.clone(),
                                message: format!(
                                    "Only timer boundary events are simulated; the boundary event {} has another or no event definition.",
                                    quoted(node)
                                ),
                            });
                        }
                        let attached = event.attached_to.clone().ok_or_else(|| Error::InvalidModel {
                            element: node.id.clone(),
                            message: format!("The boundary event {} has no attached activity.", quoted(node)),
                        })?;
                        let interrupting = event.cancel_activity.unwrap_or(true);
                        pending_boundaries.push((index, attached, interrupting, node.id.clone()));
                        NodeKind::Boundary { host: usize::MAX, interrupting }
                    }
                },
                BpmnNodeKind::Gateway(gateway) => match gateway.kind {
                    GatewayKind::Exclusive => {
                        if let Some(default_id) = &gateway.default_flow {
                            pending_defaults.push((index, default_id.clone()));
                        }
                        NodeKind::ExclusiveGateway { default_flow: None }
                    }
                    GatewayKind::Inclusive => {
                        if let Some(default_id) = &gateway.default_flow {
                            pending_defaults.push((index, default_id.clone()));
                        }
                        NodeKind::InclusiveGateway { default_flow: None }
                    }
                    GatewayKind::EventBased => {
                        if gateway.event_gateway_type.as_deref() == Some("Parallel") {
                            return Err(Error::Unsupported {
                                element: node.id.clone(),
                                message: format!(
                                    "The parallel event-based gateway {} is not simulated; only an exclusive event-based gateway with catching-event targets is.",
                                    quoted(node)
                                ),
                            });
                        }
                        pending_event_gateways.push(index);
                        NodeKind::EventBasedGateway
                    }
                    GatewayKind::Parallel => NodeKind::ParallelGateway,
                    other => {
                        return Err(Error::Unsupported {
                            element: node.id.clone(),
                            message: format!(
                                "The gateway {} is of type \"{}\"; only exclusive, inclusive and parallel gateways are simulated.",
                                quoted(node),
                                other.xml_name()
                            ),
                        });
                    }
                },
            };

            self.nodes.push(Node { id: node.id.clone(), name: node.name.clone(), kind, incoming: Vec::new(), outgoing: Vec::new() });
            self.ids.insert(node.id.clone(), index);
            local.insert(node.id.clone(), index);
            if matches!(self.nodes[index].kind, NodeKind::Start { .. }) {
                scope.starts.push(index);
            }
            if matches!(self.nodes[index].kind, NodeKind::End { .. }) {
                scope.ends.push(index);
            }

            if let Some(sub) = sub_process {
                if sub.content.nodes().next().is_some() {
                    let inner = self.add_content(&sub.content, Some(index))?;
                    let what = if matches!(self.nodes[index].kind, NodeKind::EventSubProcess { .. }) { "event sub-process" } else { "embedded sub-process" };
                    if inner.starts.is_empty() {
                        return Err(Error::InvalidModel {
                            element: node.id.clone(),
                            message: format!("The {what} {} has content but no start event.", quoted(node)),
                        });
                    }
                    if inner.ends.is_empty() {
                        return Err(Error::InvalidModel {
                            element: node.id.clone(),
                            message: format!("The {what} {} has content but no end event.", quoted(node)),
                        });
                    }
                    match &mut self.nodes[index].kind {
                        NodeKind::Activity { entry, .. } | NodeKind::EventSubProcess { entry, .. } => *entry = inner.starts,
                        _ => {}
                    }
                    if let NodeKind::Activity { standard_loop: true, entry, .. } = &self.nodes[index].kind {
                        if !entry.is_empty() {
                            return Err(Error::Unsupported {
                                element: node.id.clone(),
                                message: format!(
                                    "A standard loop on the sub-process {} with content is not simulated yet; only tasks, call activities and empty sub-processes loop.",
                                    quoted(node)
                                ),
                            });
                        }
                    }
                }
            }
        }

        for (boundary_index, attached_id, interrupting, boundary_id) in pending_boundaries {
            let Some(&host) = local.get(&attached_id) else {
                return Err(Error::InvalidModel {
                    element: boundary_id.clone(),
                    message: format!(
                        "The boundary event \"{boundary_id}\" is attached to \"{attached_id}\", which is not an element of the same process or sub-process."
                    ),
                });
            };
            match &self.nodes[host].kind {
                NodeKind::Activity { kind, entry, .. }
                    if entry.is_empty() && !matches!(*kind, "intermediateCatchEvent" | "intermediateThrowEvent") =>
                {
                    self.nodes[boundary_index].kind = NodeKind::Boundary { host, interrupting };
                }
                NodeKind::Activity { entry, .. } if !entry.is_empty() => {
                    return Err(Error::Unsupported {
                        element: boundary_id.clone(),
                        message: format!(
                            "The boundary event \"{boundary_id}\" is attached to the sub-process \"{attached_id}\" with content; boundary events on expanded sub-processes are not simulated yet."
                        ),
                    });
                }
                _ => {
                    return Err(Error::InvalidModel {
                        element: boundary_id.clone(),
                        message: format!(
                            "The boundary event \"{boundary_id}\" is attached to \"{attached_id}\", which is not an activity of the process."
                        ),
                    });
                }
            }
        }

        for item in &content.items {
            let FlowItem::Flow(flow) = item else {
                continue;
            };
            let flow = flow as &SequenceFlow;
            if !self.flow_ids.insert(flow.id.clone()) {
                return Err(Error::InvalidModel {
                    element: flow.id.clone(),
                    message: format!("Two sequence flows have the id \"{}\"; references to it are ambiguous.", flow.id),
                });
            }
            let source = *local.get(&flow.source_ref).ok_or_else(|| Error::InvalidModel {
                element: flow.id.clone(),
                message: format!(
                    "The sequence flow \"{}\" starts at \"{}\", which is not an element of the same process or sub-process.",
                    flow.id, flow.source_ref
                ),
            })?;
            let target = *local.get(&flow.target_ref).ok_or_else(|| Error::InvalidModel {
                element: flow.id.clone(),
                message: format!(
                    "The sequence flow \"{}\" ends at \"{}\", which is not an element of the same process or sub-process.",
                    flow.id, flow.target_ref
                ),
            })?;
            if matches!(self.nodes[source].kind, NodeKind::EventSubProcess { .. }) || matches!(self.nodes[target].kind, NodeKind::EventSubProcess { .. }) {
                return Err(Error::InvalidModel {
                    element: flow.id.clone(),
                    message: format!(
                        "The sequence flow \"{}\" touches an event sub-process; an event sub-process has no incoming or outgoing sequence flows.",
                        flow.id
                    ),
                });
            }
            if flow.condition.is_some() && !matches!(self.nodes[source].kind, NodeKind::ExclusiveGateway { .. } | NodeKind::InclusiveGateway { .. }) {
                return Err(Error::Unsupported {
                    element: flow.id.clone(),
                    message: format!(
                        "The conditional sequence flow \"{}\" is not simulated; only exclusive and inclusive gateways route tokens by probability.",
                        flow.id
                    ),
                });
            }
            let flow_index = self.flows.len();
            self.flows.push(Flow { id: flow.id.clone(), name: flow.name.clone(), source, target, kind: FlowKind::Sequence });
            self.nodes[source].outgoing.push(flow_index);
            self.nodes[target].incoming.push(flow_index);
        }

        for (node_index, default_id) in pending_defaults {
            let found = self.nodes[node_index].outgoing.iter().copied().find(|&flow_index| self.flows[flow_index].id == default_id);
            let element = self.nodes[node_index].id.clone();
            match found {
                Some(flow_index) => {
                    match &mut self.nodes[node_index].kind {
                        NodeKind::ExclusiveGateway { default_flow } | NodeKind::InclusiveGateway { default_flow } => *default_flow = Some(flow_index),
                        _ => {}
                    }
                }
                None => {
                    return Err(Error::InvalidModel {
                        element: element.clone(),
                        message: format!("The default flow \"{default_id}\" is not an outgoing sequence flow of the gateway \"{element}\"."),
                    });
                }
            }
        }

        for gateway_index in pending_event_gateways {
            let gateway = self.nodes[gateway_index].id.clone();
            let outgoing = self.nodes[gateway_index].outgoing.clone();
            if outgoing.is_empty() {
                return Err(Error::InvalidModel {
                    element: gateway.clone(),
                    message: format!("The event-based gateway \"{gateway}\" has no outgoing catching event."),
                });
            }
            for flow_index in outgoing {
                let target = self.flows[flow_index].target;
                let catching = matches!(
                    self.nodes[target].kind,
                    NodeKind::Activity { kind: "intermediateCatchEvent", has_definition: true, .. }
                );
                if !catching {
                    let target_id = self.nodes[target].id.clone();
                    return Err(Error::Unsupported {
                        element: gateway.clone(),
                        message: format!(
                            "The event-based gateway \"{gateway}\" can only be followed by catching events with an event definition (not none events or tasks); \"{target_id}\" is not one."
                        ),
                    });
                }
            }
        }

        Ok(scope)
    }
}

impl Builder {
    fn add_message_flows(&mut self, message_flows: &[&MessageFlow]) -> Result<(), Error> {
        for message_flow in message_flows {
            if !self.flow_ids.insert(message_flow.id.clone()) {
                return Err(Error::InvalidModel {
                    element: message_flow.id.clone(),
                    message: format!("Two flows have the id \"{}\"; references to it are ambiguous.", message_flow.id),
                });
            }
            let source = *self.ids.get(&message_flow.source_ref).ok_or_else(|| Error::InvalidModel {
                element: message_flow.id.clone(),
                message: format!(
                    "The message flow \"{}\" starts at \"{}\", which is not an element of the simulated processes.",
                    message_flow.id, message_flow.source_ref
                ),
            })?;
            let target = *self.ids.get(&message_flow.target_ref).ok_or_else(|| Error::InvalidModel {
                element: message_flow.id.clone(),
                message: format!(
                    "The message flow \"{}\" ends at \"{}\", which is not an element of the simulated processes.",
                    message_flow.id, message_flow.target_ref
                ),
            })?;
            let source_ok = matches!(self.nodes[source].kind, NodeKind::Activity { event: EventBehavior::MessageThrow { .. }, .. });
            let target_ok = matches!(self.nodes[target].kind, NodeKind::Activity { event: EventBehavior::MessageCatch { .. }, .. });
            if !source_ok || !target_ok {
                return Err(Error::Unsupported {
                    element: message_flow.id.clone(),
                    message: format!(
                        "The message flow \"{}\" must connect a message throw event to a message catch event.",
                        message_flow.id
                    ),
                });
            }
            self.flows.push(Flow {
                id: message_flow.id.clone(),
                name: message_flow.name.clone(),
                source,
                target,
                kind: FlowKind::Message,
            });
        }
        Ok(())
    }

    fn validate_events(&mut self) -> Result<(), Error> {
        let mut message_throws: Vec<(usize, String)> = Vec::new();
        let mut message_catches: Vec<(usize, String)> = Vec::new();
        let mut signal_throws: Vec<(usize, String)> = Vec::new();
        let mut signal_catches: Vec<(usize, String)> = Vec::new();
        let mut link_throws: Vec<(usize, String)> = Vec::new();
        let mut link_catches: Vec<(usize, String)> = Vec::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if let NodeKind::Activity { event, .. } = &node.kind {
                match event {
                    EventBehavior::MessageThrow { key } => message_throws.push((index, key.clone())),
                    EventBehavior::MessageCatch { key } => message_catches.push((index, key.clone())),
                    EventBehavior::SignalThrow { key } => signal_throws.push((index, key.clone())),
                    EventBehavior::SignalCatch { key } => signal_catches.push((index, key.clone())),
                    EventBehavior::LinkThrow { key, .. } => link_throws.push((index, key.clone())),
                    EventBehavior::LinkCatch { key } => link_catches.push((index, key.clone())),
                    EventBehavior::None => {}
                }
            }
        }

        let message_flow_sources: HashSet<usize> = self.flows.iter().filter(|flow| flow.kind == FlowKind::Message).map(|flow| flow.source).collect();
        let message_flow_targets: HashSet<usize> = self.flows.iter().filter(|flow| flow.kind == FlowKind::Message).map(|flow| flow.target).collect();
        for (index, key) in &message_throws {
            if !message_flow_sources.contains(index) && !message_catches.iter().any(|(_, other)| other == key) {
                let id = self.nodes[*index].id.clone();
                return Err(Error::InvalidModel {
                    element: id.clone(),
                    message: format!(
                        "The message throw event \"{id}\" has no outgoing message flow or catching message event named \"{key}\"."
                    ),
                });
            }
        }
        for (index, key) in &message_catches {
            if !message_flow_targets.contains(index) && !message_throws.iter().any(|(_, other)| other == key) {
                let id = self.nodes[*index].id.clone();
                return Err(Error::InvalidModel {
                    element: id.clone(),
                    message: format!(
                        "The message catch event \"{id}\" has no matching message throw event or incoming message flow for \"{key}\"."
                    ),
                });
            }
        }
        for (index, key) in &signal_throws {
            if !signal_catches.iter().any(|(_, other)| other == key) {
                let id = self.nodes[*index].id.clone();
                return Err(Error::InvalidModel {
                    element: id.clone(),
                    message: format!("The signal throw event \"{id}\" has no matching signal catch event named \"{key}\"."),
                });
            }
        }
        for (index, key) in &signal_catches {
            if !signal_throws.iter().any(|(_, other)| other == key) {
                let id = self.nodes[*index].id.clone();
                return Err(Error::InvalidModel {
                    element: id.clone(),
                    message: format!("The signal catch event \"{id}\" has no matching signal throw event named \"{key}\"."),
                });
            }
        }
        let mut link_targets: Vec<(usize, usize)> = Vec::new();
        for (index, key) in &link_throws {
            let id = self.nodes[*index].id.clone();
            if !self.nodes[*index].outgoing.is_empty() {
                return Err(Error::Unsupported {
                    element: id.clone(),
                    message: format!("The link throw event \"{id}\" has outgoing sequence flows; a link throw event jumps to its matching link catch event."),
                });
            }
            let matches: Vec<usize> = link_catches.iter().filter(|(_, other)| other == key).map(|(catch, _)| *catch).collect();
            match matches.as_slice() {
                [] => {
                    return Err(Error::InvalidModel {
                        element: id.clone(),
                        message: format!("The link throw event \"{id}\" has no matching link catch event named \"{key}\"."),
                    });
                }
                [catch] => link_targets.push((*index, *catch)),
                _ => {
                    return Err(Error::InvalidModel {
                        element: id.clone(),
                        message: format!("More than one link catch event is named \"{key}\"; the link throw event \"{id}\" cannot choose one."),
                    });
                }
            }
        }
        for (index, key) in &link_catches {
            let id = self.nodes[*index].id.clone();
            if !self.nodes[*index].incoming.is_empty() {
                return Err(Error::Unsupported {
                    element: id.clone(),
                    message: format!("The link catch event \"{id}\" has incoming sequence flows; a link catch event receives only the matching link throw event."),
                });
            }
            if !link_throws.iter().any(|(_, other)| other == key) {
                return Err(Error::InvalidModel {
                    element: id.clone(),
                    message: format!("The link catch event \"{id}\" has no matching link throw event named \"{key}\"."),
                });
            }
        }
        for (throw_index, catch_index) in link_targets {
            if let NodeKind::Activity { event: EventBehavior::LinkThrow { target, .. }, .. } = &mut self.nodes[throw_index].kind {
                *target = Some(catch_index);
            }
        }
        Ok(())
    }
}
