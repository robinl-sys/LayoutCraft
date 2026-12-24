//! The process graph a simulation runs on, built from the BPMN 2.0 model (`layoutcraft-bpmn`) without changing it.
//!
//! The graph keeps the ids and names of the model and decides which constructs this first version simulates. A construct it does not simulate
//! is refused with a plain error naming the element (docs/79-simulation.md); nothing is silently dropped or guessed.
use std::collections::{HashMap, HashSet};

use layoutcraft_bpmn::model::{
    self as bpmn, Activity, EventPosition, FlowContent, FlowItem, FlowNode, GatewayKind, NodeKind as BpmnNodeKind, SequenceFlow, SubProcessKind,
};

use crate::{Error, Note};

/// What a node does to a token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// A start event: a token source at the top level, or an entry point inside an embedded sub-process. A token that reaches a start event
    /// leaves along every outgoing flow.
    Start,
    /// A task, sub-process, call activity or intermediate event: the token is counted and leaves along every outgoing flow. `entry` holds the
    /// internal start events of an embedded sub-process with content; empty for every other activity. `kind` is the BPMN element name.
    Activity { kind: &'static str, entry: Vec<usize> },
    /// An exclusive gateway: the token leaves along one outgoing flow, chosen by probability (index into `ProcessGraph::flows`).
    ExclusiveGateway { default_flow: Option<usize> },
    /// A parallel gateway: every arrival leaves along every outgoing flow; with several incoming flows it waits for one token on each.
    ParallelGateway,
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

/// A sequence flow of the process graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    pub id: String,
    pub name: Option<String>,
    pub source: usize,
    pub target: usize,
}

/// The process graph of one BPMN process, ready for simulation.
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
    /// Builds the graph of `process`. Returns an error for a model that cannot be simulated or uses a construct this version does not simulate.
    pub fn from_process(process: &bpmn::Process) -> Result<Self, Error> {
        let mut builder = Builder::default();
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
        Ok(ProcessGraph {
            process_id: process.id.clone(),
            process_name: process.name.clone(),
            nodes: builder.nodes,
            flows: builder.flows,
            starts: scope.starts,
            notes: builder.notes,
        })
    }
}

impl Builder {
    fn check_activity(&mut self, node: &FlowNode, activity: &Activity) -> Result<(), Error> {
        if activity.loop_characteristics.is_some() {
            return Err(Error::Unsupported {
                element: node.id.clone(),
                message: format!("A loop or multi-instance marker on {} is not simulated in the first version.", quoted(node)),
            });
        }
        if activity.default_flow.is_some() {
            return Err(Error::Unsupported {
                element: node.id.clone(),
                message: format!(
                    "A default flow on {} is not simulated in the first version; use an exclusive gateway to choose a way out.",
                    quoted(node)
                ),
            });
        }
        Ok(())
    }

    fn add_content(&mut self, content: &FlowContent, owner: Option<usize>) -> Result<Scope, Error> {
        let mut local: HashMap<String, usize> = HashMap::new();
        let mut scope = Scope::default();
        let mut pending_defaults: Vec<(usize, String)> = Vec::new();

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
                    self.check_activity(node, activity)?;
                    NodeKind::Activity { kind: task_kind.xml_name(), entry: Vec::new() }
                }
                BpmnNodeKind::SubProcess(sub) => {
                    if sub.triggered_by_event {
                        return Err(Error::Unsupported {
                            element: node.id.clone(),
                            message: format!("The event sub-process {} is not simulated in the first version.", quoted(node)),
                        });
                    }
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
                    self.check_activity(node, &sub.activity)?;
                    sub_process = Some(sub);
                    NodeKind::Activity { kind: "subProcess", entry: Vec::new() }
                }
                BpmnNodeKind::CallActivity { activity, .. } => {
                    self.check_activity(node, activity)?;
                    self.notes.push(Note {
                        element: node.id.clone(),
                        message: format!("The call activity {} is simulated as an activity; the called process is not simulated.", quoted(node)),
                    });
                    NodeKind::Activity { kind: "callActivity", entry: Vec::new() }
                }
                BpmnNodeKind::Event(event) => match event.position {
                    EventPosition::Start => NodeKind::Start,
                    EventPosition::IntermediateCatch => NodeKind::Activity { kind: "intermediateCatchEvent", entry: Vec::new() },
                    EventPosition::IntermediateThrow => NodeKind::Activity { kind: "intermediateThrowEvent", entry: Vec::new() },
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
                        return Err(Error::Unsupported {
                            element: node.id.clone(),
                            message: format!("The boundary event {} is not simulated in the first version.", quoted(node)),
                        });
                    }
                },
                BpmnNodeKind::Gateway(gateway) => match gateway.kind {
                    GatewayKind::Exclusive => {
                        if let Some(default_id) = &gateway.default_flow {
                            pending_defaults.push((index, default_id.clone()));
                        }
                        NodeKind::ExclusiveGateway { default_flow: None }
                    }
                    GatewayKind::Parallel => NodeKind::ParallelGateway,
                    other => {
                        return Err(Error::Unsupported {
                            element: node.id.clone(),
                            message: format!(
                                "The gateway {} is of type \"{}\"; only exclusive and parallel gateways are simulated in the first version.",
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
            if matches!(self.nodes[index].kind, NodeKind::Start) {
                scope.starts.push(index);
            }
            if matches!(self.nodes[index].kind, NodeKind::End { .. }) {
                scope.ends.push(index);
            }

            if let Some(sub) = sub_process {
                if sub.content.nodes().next().is_some() {
                    let inner = self.add_content(&sub.content, Some(index))?;
                    if inner.starts.is_empty() {
                        return Err(Error::InvalidModel {
                            element: node.id.clone(),
                            message: format!("The embedded sub-process {} has content but no start event.", quoted(node)),
                        });
                    }
                    if inner.ends.is_empty() {
                        return Err(Error::InvalidModel {
                            element: node.id.clone(),
                            message: format!("The embedded sub-process {} has content but no end event.", quoted(node)),
                        });
                    }
                    if let NodeKind::Activity { entry, .. } = &mut self.nodes[index].kind {
                        *entry = inner.starts;
                    }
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
            if flow.condition.is_some() && !matches!(self.nodes[source].kind, NodeKind::ExclusiveGateway { .. }) {
                return Err(Error::Unsupported {
                    element: flow.id.clone(),
                    message: format!(
                        "The conditional sequence flow \"{}\" is not simulated in the first version; only exclusive gateways route tokens by probability.",
                        flow.id
                    ),
                });
            }
            let flow_index = self.flows.len();
            self.flows.push(Flow { id: flow.id.clone(), name: flow.name.clone(), source, target });
            self.nodes[source].outgoing.push(flow_index);
            self.nodes[target].incoming.push(flow_index);
        }

        for (node_index, default_id) in pending_defaults {
            let found = self.nodes[node_index].outgoing.iter().copied().find(|&flow_index| self.flows[flow_index].id == default_id);
            let element = self.nodes[node_index].id.clone();
            match found {
                Some(flow_index) => {
                    if let NodeKind::ExclusiveGateway { default_flow } = &mut self.nodes[node_index].kind {
                        *default_flow = Some(flow_index);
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

        Ok(scope)
    }
}
