//! BPMN connection rules (BP-78, docs/83-bpmn-connections.md): which elements a sequence flow, message flow, data association or
//! association may join. The rules are shared by Check Process (after the fact) and by the drawing advice while a connector is pulled.
//!
//! The message-flow table is the BPMN 2.0 one that the Bizagi manual reproduces: only Pools, Tasks, Sub-Processes, Call Activities
//! and Events can be endpoints; Lanes, Gateways, Data Objects/Stores, Groups and Text Annotations cannot. Message flows run between
//! different pools; sequence flows stay inside one pool (or in a drawing without pools).

use crate::notation::Spec;

/// What kind of BPMN element one end of a connection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointKind {
    Pool,
    Task,
    SubProcess,
    CallActivity,
    /// An intermediate catch or throw event.
    Event,
    StartEvent,
    BoundaryEvent,
    EndEvent,
    Gateway,
    Lane,
    Data,
    Artifact,
    /// A Message shape or another BPMN shape without a flow role.
    Other,
}

impl EndpointKind {
    /// The kind a stencil notation shows.
    pub fn from_spec(spec: Spec) -> Self {
        match spec {
            Spec::Pool { .. } => EndpointKind::Pool,
            Spec::Task { .. } => EndpointKind::Task,
            Spec::CallActivity { .. } => EndpointKind::CallActivity,
            Spec::Collapsed { kind: crate::notation::SubKind::CallActivity, .. } => EndpointKind::CallActivity,
            Spec::Collapsed { .. } | Spec::Expanded { .. } => EndpointKind::SubProcess,
            Spec::Event { position: crate::model::EventPosition::Start, .. } => EndpointKind::StartEvent,
            Spec::Event { position: crate::model::EventPosition::Boundary, .. } => EndpointKind::BoundaryEvent,
            Spec::Event { position: crate::model::EventPosition::End, .. } => EndpointKind::EndEvent,
            Spec::Event { .. } => EndpointKind::Event,
            Spec::Gateway { .. } => EndpointKind::Gateway,
            Spec::Lane { .. } => EndpointKind::Lane,
            Spec::Data { .. } | Spec::DataStore => EndpointKind::Data,
            Spec::TextAnnotation | Spec::Group => EndpointKind::Artifact,
            Spec::Message => EndpointKind::Other,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            EndpointKind::Pool => "pool",
            EndpointKind::Task => "task",
            EndpointKind::SubProcess => "sub-process",
            EndpointKind::CallActivity => "call activity",
            EndpointKind::Event => "event",
            EndpointKind::StartEvent => "start event",
            EndpointKind::BoundaryEvent => "boundary event",
            EndpointKind::EndEvent => "end event",
            EndpointKind::Gateway => "gateway",
            EndpointKind::Lane => "lane",
            EndpointKind::Data => "data object or store",
            EndpointKind::Artifact => "text annotation or group",
            EndpointKind::Other => "message shape",
        }
    }

    /// Whether a message flow may start or end here (BPMN 2.0 message-flow connection table).
    pub fn message_endpoint(self) -> bool {
        matches!(
            self,
            EndpointKind::Pool | EndpointKind::Task | EndpointKind::SubProcess | EndpointKind::CallActivity | EndpointKind::Event | EndpointKind::StartEvent | EndpointKind::BoundaryEvent | EndpointKind::EndEvent
        )
    }

    /// Whether a sequence flow may start or end here (direction is checked by `sequence_source` and `sequence_target`).
    pub fn sequence_endpoint(self) -> bool {
        matches!(
            self,
            EndpointKind::Task | EndpointKind::SubProcess | EndpointKind::CallActivity | EndpointKind::Event | EndpointKind::StartEvent | EndpointKind::BoundaryEvent | EndpointKind::EndEvent | EndpointKind::Gateway
        )
    }

    /// Whether a sequence flow may leave here: every flow node except an end event.
    pub fn sequence_source(self) -> bool {
        self.sequence_endpoint() && self != EndpointKind::EndEvent
    }

    /// Whether a sequence flow may enter here: every flow node except a start event and a boundary event.
    pub fn sequence_target(self) -> bool {
        self.sequence_endpoint() && !matches!(self, EndpointKind::StartEvent | EndpointKind::BoundaryEvent)
    }

    /// Whether a data association may join this end with data.
    pub fn data_endpoint(self) -> bool {
        matches!(self, EndpointKind::Task | EndpointKind::SubProcess | EndpointKind::CallActivity | EndpointKind::Event)
    }
}

/// The link a connection becomes in the exported model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowKind {
    Sequence,
    Message,
    Association,
    DataAssociation,
}

impl FlowKind {
    /// The `BPMN_Type` Shape Data value the drawing uses for this kind of connection.
    pub fn bpmn_type(self) -> &'static str {
        match self {
            FlowKind::Sequence => "sequenceFlow",
            FlowKind::Message => "messageFlow",
            FlowKind::Association => "association",
            FlowKind::DataAssociation => "dataAssociation",
        }
    }
}

/// Where the two ends stand to each other in pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolRelation {
    /// Both in one pool (a pool shape and an element inside it count as the same pool).
    Same,
    /// Each in a different pool.
    Different,
    /// Neither end is in a pool (a process drawn without pools).
    Neither,
    /// One end is in a pool and the other is not.
    Partial,
}

/// Whether a connection is legal, what it becomes, and in words why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub allowed: bool,
    pub kind: Option<FlowKind>,
    pub reason: Option<String>,
}

impl Verdict {
    fn ok(kind: FlowKind) -> Self {
        Verdict { allowed: true, kind: Some(kind), reason: None }
    }
    fn no(reason: impl Into<String>) -> Self {
        Verdict { allowed: false, kind: None, reason: Some(reason.into()) }
    }
}

/// The connection rule for two BPMN element kinds and where they stand in pools.
pub fn connection(from: EndpointKind, to: EndpointKind, pools: PoolRelation) -> Verdict {
    if from == EndpointKind::Lane || to == EndpointKind::Lane {
        return Verdict::no("A lane is not an endpoint of a connection; connect the flow nodes inside it.");
    }
    if from == EndpointKind::Other || to == EndpointKind::Other {
        return Verdict::no("This BPMN shape is not a flow element or a pool; it cannot be an endpoint of a connection.");
    }
    if from == EndpointKind::Artifact || to == EndpointKind::Artifact {
        let other = if from == EndpointKind::Artifact { to } else { from };
        return if matches!(other, EndpointKind::Task | EndpointKind::SubProcess | EndpointKind::CallActivity | EndpointKind::Event | EndpointKind::Gateway | EndpointKind::Data | EndpointKind::Artifact) {
            Verdict::ok(FlowKind::Association)
        } else {
            Verdict::no("An association joins an annotation or group with a flow element or data.")
        };
    }
    if from == EndpointKind::Data || to == EndpointKind::Data {
        if matches!(pools, PoolRelation::Different | PoolRelation::Partial) {
            return Verdict::no("A data association cannot cross a pool boundary; use a message flow between pools.");
        }
        let other = if from == EndpointKind::Data { to } else { from };
        return if other.data_endpoint() {
            Verdict::ok(FlowKind::DataAssociation)
        } else {
            Verdict::no("A data association joins a data object or store with an activity or event.")
        };
    }
    if from == EndpointKind::Pool || to == EndpointKind::Pool {
        return match (from == EndpointKind::Pool, to == EndpointKind::Pool) {
            (true, true) => match pools {
                PoolRelation::Different => Verdict::ok(FlowKind::Message),
                PoolRelation::Same => Verdict::no("A message flow joins two different pools; draw the pools apart."),
                _ => Verdict::no("A message flow joins two different pools."),
            },
            (true, false) | (false, true) => {
                let other = if from == EndpointKind::Pool { to } else { from };
                match pools {
                    PoolRelation::Different if other.message_endpoint() => Verdict::ok(FlowKind::Message),
                    PoolRelation::Different => Verdict::no(format!("A message flow cannot connect a pool with a {}; only pools, activities and events can be message-flow endpoints.", other.word())),
                    PoolRelation::Same => Verdict::no("A pool and an element inside it are in the same pool; use a sequence flow between the elements inside the pool."),
                    _ => Verdict::no("A message flow needs a pool at each end; this connection is not between two pools."),
                }
            }
            _ => unreachable!(),
        };
    }
    // both ends are flow nodes: tasks, sub-processes, call activities, events and gateways
    if from.sequence_endpoint() && to.sequence_endpoint() {
        return match pools {
            PoolRelation::Same | PoolRelation::Neither => {
                if !from.sequence_source() {
                    Verdict::no("An end event has no outgoing sequence flow.")
                } else if !to.sequence_target() {
                    Verdict::no(match to {
                        EndpointKind::StartEvent => "A start event has no incoming sequence flow; a sequence flow leaves it.",
                        EndpointKind::BoundaryEvent => "A boundary event is entered from its activity only; a sequence flow leaves it.",
                        _ => "A sequence flow cannot enter this event.",
                    })
                } else {
                    Verdict::ok(FlowKind::Sequence)
                }
            }
            PoolRelation::Different => {
                if from.message_endpoint() && to.message_endpoint() {
                    Verdict::ok(FlowKind::Message)
                } else {
                    Verdict::no("A message flow cannot connect a gateway; only pools, activities and events can be message-flow endpoints.")
                }
            }
            PoolRelation::Partial => Verdict::no("A sequence flow cannot cross a pool boundary, and a message flow needs both ends in different pools; one end is outside every pool."),
        };
    }
    Verdict::no("These two BPMN elements cannot be connected.")
}

/// The rule for a connection that already has a BPMN kind (a connector being rerouted keeps its `BPMN_Type`).
pub fn forced_connection(from: EndpointKind, to: EndpointKind, pools: PoolRelation, kind: FlowKind) -> Verdict {
    match kind {
        FlowKind::Message => {
            if from.message_endpoint() && to.message_endpoint() {
                if pools == PoolRelation::Different {
                    Verdict::ok(FlowKind::Message)
                } else {
                    Verdict::no("A message flow must join elements in different pools.")
                }
            } else {
                Verdict::no("A message flow cannot connect this kind of element; only pools, activities and events can be message-flow endpoints.")
            }
        }
        FlowKind::Sequence => {
            if from.sequence_endpoint() && to.sequence_endpoint() {
                if !matches!(pools, PoolRelation::Same | PoolRelation::Neither) {
                    Verdict::no("A sequence flow cannot cross a pool boundary; use a message flow between pools.")
                } else if !from.sequence_source() {
                    Verdict::no("An end event has no outgoing sequence flow.")
                } else if !to.sequence_target() {
                    Verdict::no(match to {
                        EndpointKind::StartEvent => "A start event has no incoming sequence flow; a sequence flow leaves it.",
                        EndpointKind::BoundaryEvent => "A boundary event is entered from its activity only; a sequence flow leaves it.",
                        _ => "A sequence flow cannot enter this event.",
                    })
                } else {
                    Verdict::ok(FlowKind::Sequence)
                }
            } else {
                Verdict::no("A sequence flow joins flow nodes (activities, events and gateways) inside one pool.")
            }
        }
        FlowKind::DataAssociation => {
            if matches!(pools, PoolRelation::Different | PoolRelation::Partial) {
                Verdict::no("A data association cannot cross a pool boundary; use a message flow between pools.")
            } else {
                let other = if from == EndpointKind::Data { to } else { from };
                if (from == EndpointKind::Data || to == EndpointKind::Data) && other.data_endpoint() {
                    Verdict::ok(FlowKind::DataAssociation)
                } else {
                    Verdict::no("A data association joins a data object or store with an activity or event.")
                }
            }
        }
        FlowKind::Association => {
            let other = if from == EndpointKind::Artifact {
                to
            } else if to == EndpointKind::Artifact {
                from
            } else {
                return Verdict::no("An association joins an annotation or group with a flow element or data.");
            };
            if matches!(other, EndpointKind::Task | EndpointKind::SubProcess | EndpointKind::CallActivity | EndpointKind::Event | EndpointKind::Gateway | EndpointKind::Data | EndpointKind::Artifact) {
                Verdict::ok(FlowKind::Association)
            } else {
                Verdict::no("An association joins an annotation or group with a flow element or data.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_flows_stay_inside_one_pool_and_join_flow_nodes() {
        let task = EndpointKind::Task;
        let gateway = EndpointKind::Gateway;
        let event = EndpointKind::Event;
        assert_eq!(connection(task, gateway, PoolRelation::Same).kind, Some(FlowKind::Sequence));
        assert_eq!(connection(task, event, PoolRelation::Neither).kind, Some(FlowKind::Sequence));
        let across = connection(task, gateway, PoolRelation::Different);
        assert!(!across.allowed, "a sequence flow cannot cross a pool boundary; a gateway cannot be a message end");
        assert!(across.reason.unwrap().contains("gateway"));
        let pool = connection(EndpointKind::Pool, task, PoolRelation::Same);
        assert!(!pool.allowed && pool.reason.unwrap().contains("same pool"));
        let partial = connection(task, event, PoolRelation::Partial);
        assert!(!partial.allowed);
    }

    #[test]
    fn message_flows_only_join_pools_activities_and_events_in_different_pools() {
        for (from, to) in [
            (EndpointKind::Pool, EndpointKind::Pool),
            (EndpointKind::Pool, EndpointKind::Task),
            (EndpointKind::Task, EndpointKind::Pool),
            (EndpointKind::Task, EndpointKind::Event),
            (EndpointKind::SubProcess, EndpointKind::CallActivity),
            (EndpointKind::Event, EndpointKind::Event),
        ] {
            let verdict = connection(from, to, PoolRelation::Different);
            assert!(verdict.allowed && verdict.kind == Some(FlowKind::Message), "{from:?} -> {to:?}: {verdict:?}");
        }
        for bad in [EndpointKind::Gateway, EndpointKind::Data, EndpointKind::Artifact] {
            let verdict = connection(EndpointKind::Task, bad, PoolRelation::Different);
            assert_ne!(verdict.kind, Some(FlowKind::Message), "{bad:?} cannot be a message-flow endpoint: {verdict:?}");
        }
        let same = connection(EndpointKind::Task, EndpointKind::Event, PoolRelation::Same);
        assert!(same.allowed && same.kind == Some(FlowKind::Sequence), "inside one pool a flow node pair is a sequence flow");
        let no_pools = connection(EndpointKind::Task, EndpointKind::Event, PoolRelation::Neither);
        assert!(no_pools.allowed && no_pools.kind == Some(FlowKind::Sequence));
        assert!(!connection(EndpointKind::Task, EndpointKind::Event, PoolRelation::Partial).allowed);
        for kind in [EndpointKind::Pool, EndpointKind::Task, EndpointKind::SubProcess, EndpointKind::CallActivity, EndpointKind::Event, EndpointKind::StartEvent, EndpointKind::BoundaryEvent, EndpointKind::EndEvent] {
            assert!(kind.message_endpoint(), "{kind:?}");
        }
        for kind in [EndpointKind::Gateway, EndpointKind::Lane, EndpointKind::Data, EndpointKind::Artifact, EndpointKind::Other] {
            assert!(!kind.message_endpoint(), "{kind:?}");
        }
    }

    #[test]
    fn data_and_artifact_connections_follow_their_own_endpoints() {
        let verdict = connection(EndpointKind::Data, EndpointKind::Task, PoolRelation::Same);
        assert!(verdict.allowed && verdict.kind == Some(FlowKind::DataAssociation));
        assert!(!connection(EndpointKind::Data, EndpointKind::Task, PoolRelation::Different).allowed, "a data association stays inside a pool");
        assert!(connection(EndpointKind::Event, EndpointKind::Data, PoolRelation::Same).allowed);
        assert!(!connection(EndpointKind::Data, EndpointKind::Gateway, PoolRelation::Same).allowed);
        assert!(!connection(EndpointKind::Data, EndpointKind::Data, PoolRelation::Same).allowed);
        let annotation = connection(EndpointKind::Artifact, EndpointKind::Task, PoolRelation::Same);
        assert!(annotation.allowed && annotation.kind == Some(FlowKind::Association));
        assert!(connection(EndpointKind::Data, EndpointKind::Artifact, PoolRelation::Same).allowed);
        assert!(!connection(EndpointKind::Artifact, EndpointKind::Pool, PoolRelation::Different).allowed);
        assert!(!connection(EndpointKind::Lane, EndpointKind::Task, PoolRelation::Same).allowed);
        assert!(!connection(EndpointKind::Other, EndpointKind::Task, PoolRelation::Same).allowed);
        assert!(!connection(EndpointKind::Task, EndpointKind::BoundaryEvent, PoolRelation::Same).allowed, "a boundary event is entered from its activity only");
        assert!(!connection(EndpointKind::Task, EndpointKind::StartEvent, PoolRelation::Same).allowed, "a start event has no incoming sequence flow");
        assert!(!connection(EndpointKind::EndEvent, EndpointKind::Task, PoolRelation::Same).allowed, "an end event has no outgoing sequence flow");
        assert!(connection(EndpointKind::BoundaryEvent, EndpointKind::Task, PoolRelation::Same).allowed);
        assert!(connection(EndpointKind::StartEvent, EndpointKind::Task, PoolRelation::Same).allowed);
        assert!(connection(EndpointKind::Task, EndpointKind::EndEvent, PoolRelation::Same).allowed);
    }

    #[test]
    fn a_connector_that_already_has_a_kind_keeps_it_while_its_end_moves() {
        assert!(forced_connection(EndpointKind::Task, EndpointKind::Event, PoolRelation::Different, FlowKind::Message).allowed);
        assert!(!forced_connection(EndpointKind::Task, EndpointKind::Event, PoolRelation::Same, FlowKind::Message).allowed);
        assert!(!forced_connection(EndpointKind::Task, EndpointKind::Gateway, PoolRelation::Different, FlowKind::Message).allowed);
        assert!(forced_connection(EndpointKind::Task, EndpointKind::Gateway, PoolRelation::Same, FlowKind::Sequence).allowed);
        assert!(!forced_connection(EndpointKind::Task, EndpointKind::Gateway, PoolRelation::Different, FlowKind::Sequence).allowed);
        assert!(forced_connection(EndpointKind::Data, EndpointKind::Task, PoolRelation::Same, FlowKind::DataAssociation).allowed);
        assert!(!forced_connection(EndpointKind::Data, EndpointKind::Task, PoolRelation::Different, FlowKind::DataAssociation).allowed);
        assert!(forced_connection(EndpointKind::Artifact, EndpointKind::Task, PoolRelation::Same, FlowKind::Association).allowed);
    }
}
