//! The BPMN 2.0 semantic model and its diagram interchange (DI), in memory and without any I/O.
//!
//! Every typed element keeps what the model does not understand in its [`Common`] (other attributes, extension elements, unknown child
//! elements) so that a file written back says what the file read said. The element names follow the standard's XML names.
use crate::xml::{Attr, Element};

/// The BPMN 2.0 model namespace.
pub const MODEL: &str = "http://www.omg.org/spec/BPMN/20100524/MODEL";
/// The BPMN 2.0 diagram interchange namespace.
pub const BPMNDI: &str = "http://www.omg.org/spec/BPMN/20100524/DI";
/// The common diagram vocabulary (bounds, fonts).
pub const DC: &str = "http://www.omg.org/spec/DD/20100524/DC";
/// The diagram interchange vocabulary (waypoints).
pub const DI: &str = "http://www.omg.org/spec/DD/20100524/DI";

/// What every BPMN element can carry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Common {
    pub documentation: Vec<Documentation>,
    /// The children of `extensionElements`, as written.
    pub extension: Vec<Element>,
    /// `auditing`, `monitoring` and `categoryValueRef` of a flow element, as written (the schema puts them right after `extensionElements`).
    pub lead: Vec<Element>,
    /// Attributes the model does not read as a field (other vocabularies, optional attributes), as written.
    pub attrs: Vec<Attr>,
    /// Child elements the model does not read, as written.
    pub children: Vec<Element>,
    /// Shape Data rows an importer of another format carries beside the BPMN element (for example Bizagi's custom
    /// extended attributes and a plain-text description). They are not BPMN XML and are not written to a `.bpmn` file.
    pub properties: Vec<(String, String)>,
}

impl Common {
    /// The value of an attribute kept in `attrs` that is in no namespace.
    pub fn attr(&self, local: &str) -> Option<&str> {
        self.attrs.iter().find(|attr| attr.name.ns.is_none() && attr.name.local == local).map(|attr| attr.value.as_str())
    }
    /// Sets (or adds) an attribute kept in `attrs` that is in no namespace.
    pub fn set_attr(&mut self, local: &str, value: &str) {
        match self.attrs.iter_mut().find(|attr| attr.name.ns.is_none() && attr.name.local == local) {
            Some(attr) => attr.value = value.to_string(),
            None => self.attrs.push(Attr { name: crate::xml::Name::new("", local), value: value.to_string() }),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Documentation {
    pub id: Option<String>,
    pub text_format: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub import_type: String,
    pub location: String,
    pub namespace: String,
}

/// A file: `definitions`.
#[derive(Clone, Debug, PartialEq)]
pub struct Definitions {
    pub id: Option<String>,
    pub name: Option<String>,
    pub target_namespace: String,
    pub expression_language: Option<String>,
    pub type_language: Option<String>,
    pub exporter: Option<String>,
    pub exporter_version: Option<String>,
    /// The namespace declarations of the root element (prefix, address) the file is written with; "" is the default namespace.
    pub namespaces: Vec<(String, String)>,
    pub imports: Vec<Import>,
    /// The `extension` declarations, as written.
    pub extensions: Vec<Element>,
    pub roots: Vec<Root>,
    pub diagrams: Vec<Diagram>,
    /// The `relationship` elements, as written.
    pub relationships: Vec<Element>,
    pub common: Common,
}

impl Default for Definitions {
    fn default() -> Self {
        Self {
            id: None,
            name: None,
            target_namespace: String::new(),
            expression_language: None,
            type_language: None,
            exporter: None,
            exporter_version: None,
            namespaces: vec![("bpmn".into(), MODEL.into()), ("bpmndi".into(), BPMNDI.into()), ("dc".into(), DC.into()), ("di".into(), DI.into())],
            imports: Vec::new(),
            extensions: Vec::new(),
            roots: Vec::new(),
            diagrams: Vec::new(),
            relationships: Vec::new(),
            common: Common::default(),
        }
    }
}

impl Definitions {
    /// The processes of the file.
    pub fn processes(&self) -> impl Iterator<Item = &Process> {
        self.roots.iter().filter_map(|root| if let Root::Process(process) = root { Some(process) } else { None })
    }
    /// The collaborations of the file.
    pub fn collaborations(&self) -> impl Iterator<Item = &Collaboration> {
        self.roots.iter().filter_map(|root| if let Root::Collaboration(collaboration) = root { Some(collaboration) } else { None })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimpleKind {
    Message,
    Signal,
    Error,
    Escalation,
    DataStore,
}

impl SimpleKind {
    /// The XML name of the element.
    pub fn xml_name(self) -> &'static str {
        match self {
            SimpleKind::Message => "message",
            SimpleKind::Signal => "signal",
            SimpleKind::Error => "error",
            SimpleKind::Escalation => "escalation",
            SimpleKind::DataStore => "dataStore",
        }
    }
}

/// A root element that has an id and a name and nothing the model reads further (message, signal, error, escalation, data store).
#[derive(Clone, Debug, PartialEq)]
pub struct Simple {
    pub id: String,
    pub name: Option<String>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Root {
    Process(Process),
    Collaboration(Collaboration),
    Simple(SimpleKind, Simple),
    /// A root element the model does not read (item definitions, categories, global tasks, choreographies, ...), as written.
    Other(Element),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub id: String,
    pub name: Option<String>,
    pub is_executable: Option<bool>,
    pub content: FlowContent,
    pub common: Common,
}

/// What a process or a sub-process holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlowContent {
    /// `auditing`, `monitoring` and `property` elements (they come first in the schema), as written.
    pub head: Vec<Element>,
    pub lane_sets: Vec<LaneSet>,
    /// Flow elements and artifacts in file order.
    pub items: Vec<FlowItem>,
    /// `resourceRole`, `correlationSubscription` and `supports` elements, as written.
    pub tail: Vec<Element>,
}

impl FlowContent {
    /// The flow nodes (tasks, events, gateways, sub-processes, call activities), not the nested ones.
    pub fn nodes(&self) -> impl Iterator<Item = &FlowNode> {
        self.items.iter().filter_map(|item| if let FlowItem::Node(node) = item { Some(&**node) } else { None })
    }
    /// The sequence flows.
    pub fn flows(&self) -> impl Iterator<Item = &SequenceFlow> {
        self.items.iter().filter_map(|item| if let FlowItem::Flow(flow) = item { Some(flow) } else { None })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FlowItem {
    Node(Box<FlowNode>),
    Flow(SequenceFlow),
    DataObject(Simple),
    DataObjectReference(DataReference),
    DataStoreReference(DataReference),
    Artifact(Artifact),
    /// A flow element the model does not read, as written.
    Other(Element),
}

/// `dataObjectReference` or `dataStoreReference`.
#[derive(Clone, Debug, PartialEq)]
pub struct DataReference {
    pub id: String,
    pub name: Option<String>,
    /// `dataObjectRef` or `dataStoreRef`.
    pub target_ref: Option<String>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaneSet {
    pub id: Option<String>,
    pub name: Option<String>,
    pub lanes: Vec<Lane>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: String,
    pub name: Option<String>,
    pub flow_node_refs: Vec<String>,
    pub child_lane_set: Option<LaneSet>,
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssociationDirection {
    None,
    One,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Artifact {
    TextAnnotation { id: String, text_format: Option<String>, text: String, common: Common },
    Association { id: String, source_ref: String, target_ref: String, direction: Option<AssociationDirection>, common: Common },
    Group { id: String, category_value_ref: Option<String>, common: Common },
}

impl Artifact {
    pub fn id(&self) -> &str {
        match self {
            Artifact::TextAnnotation { id, .. } | Artifact::Association { id, .. } | Artifact::Group { id, .. } => id,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub text: String,
    pub language: Option<String>,
    /// Written with `xsi:type="tFormalExpression"`.
    pub formal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SequenceFlow {
    pub id: String,
    pub name: Option<String>,
    pub source_ref: String,
    pub target_ref: String,
    pub is_immediate: Option<bool>,
    pub condition: Option<Expression>,
    pub common: Common,
}

/// A task, event, gateway, sub-process or call activity.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowNode {
    pub id: String,
    pub name: Option<String>,
    pub kind: NodeKind,
    pub incoming: Vec<String>,
    pub outgoing: Vec<String>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeKind {
    Task(TaskKind, Activity),
    SubProcess(SubProcess),
    CallActivity { called_element: Option<String>, activity: Activity },
    Event(Event),
    Gateway(Gateway),
}

impl NodeKind {
    /// The activity part of a task, sub-process or call activity.
    pub fn activity(&self) -> Option<&Activity> {
        match self {
            NodeKind::Task(_, activity) | NodeKind::CallActivity { activity, .. } => Some(activity),
            NodeKind::SubProcess(sub) => Some(&sub.activity),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    None,
    User,
    Service,
    Send,
    Receive,
    Manual,
    Script,
    BusinessRule,
}

impl TaskKind {
    pub fn xml_name(self) -> &'static str {
        match self {
            TaskKind::None => "task",
            TaskKind::User => "userTask",
            TaskKind::Service => "serviceTask",
            TaskKind::Send => "sendTask",
            TaskKind::Receive => "receiveTask",
            TaskKind::Manual => "manualTask",
            TaskKind::Script => "scriptTask",
            TaskKind::BusinessRule => "businessRuleTask",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubProcessKind {
    Embedded,
    AdHoc,
    Transaction,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubProcess {
    pub kind: SubProcessKind,
    pub triggered_by_event: bool,
    pub activity: Activity,
    pub content: FlowContent,
}

/// What tasks, sub-processes and call activities share.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Activity {
    pub default_flow: Option<String>,
    /// `ioSpecification` and `property` elements, as written.
    pub io: Vec<Element>,
    pub data_inputs: Vec<DataAssociation>,
    pub data_outputs: Vec<DataAssociation>,
    /// `resourceRole` and its kinds, as written.
    pub resources: Vec<Element>,
    pub loop_characteristics: Option<Loop>,
}

/// `dataInputAssociation` or `dataOutputAssociation`.
#[derive(Clone, Debug, PartialEq)]
pub struct DataAssociation {
    pub id: Option<String>,
    pub sources: Vec<String>,
    pub target: Option<String>,
    pub common: Common,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopKind {
    Standard,
    MultiInstanceParallel,
    MultiInstanceSequential,
}

/// A loop marker. `element` is the whole element as written (its conditions and counts are kept); `kind` is read from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub kind: LoopKind,
    pub element: Element,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventPosition {
    Start,
    IntermediateCatch,
    IntermediateThrow,
    End,
    Boundary,
}

impl EventPosition {
    pub fn xml_name(self) -> &'static str {
        match self {
            EventPosition::Start => "startEvent",
            EventPosition::IntermediateCatch => "intermediateCatchEvent",
            EventPosition::IntermediateThrow => "intermediateThrowEvent",
            EventPosition::End => "endEvent",
            EventPosition::Boundary => "boundaryEvent",
        }
    }
    /// Whether the event waits for something (start, catch and boundary events).
    pub fn catches(self) -> bool {
        matches!(self, EventPosition::Start | EventPosition::IntermediateCatch | EventPosition::Boundary)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub position: EventPosition,
    pub definitions: Vec<EventDefinition>,
    /// Boundary events: the activity the event is attached to.
    pub attached_to: Option<String>,
    /// Boundary events: `cancelActivity` (true when absent).
    pub cancel_activity: Option<bool>,
    /// Start events: `isInterrupting` (true when absent).
    pub is_interrupting: Option<bool>,
    pub parallel_multiple: Option<bool>,
    /// `dataInput`, `dataOutput`, their associations and sets, as written.
    pub io: Vec<Element>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventDefinition {
    pub id: Option<String>,
    pub kind: EventDefinitionKind,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventDefinitionKind {
    Message { message_ref: Option<String> },
    Timer { kind: Option<TimerKind>, value: Option<Expression> },
    Error { error_ref: Option<String> },
    Escalation { escalation_ref: Option<String> },
    Signal { signal_ref: Option<String> },
    Conditional { condition: Option<Expression> },
    Link { name: Option<String> },
    Terminate,
    Cancel,
    Compensate { activity_ref: Option<String>, wait_for_completion: Option<bool> },
    /// An event definition the model does not read, as written (the owning definition's `common` and `id` are not used).
    Other(Element),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    Date,
    Cycle,
    Duration,
}

impl TimerKind {
    pub fn xml_name(self) -> &'static str {
        match self {
            TimerKind::Date => "timeDate",
            TimerKind::Cycle => "timeCycle",
            TimerKind::Duration => "timeDuration",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatewayKind {
    Exclusive,
    Inclusive,
    Parallel,
    EventBased,
    Complex,
}

impl GatewayKind {
    pub fn xml_name(self) -> &'static str {
        match self {
            GatewayKind::Exclusive => "exclusiveGateway",
            GatewayKind::Inclusive => "inclusiveGateway",
            GatewayKind::Parallel => "parallelGateway",
            GatewayKind::EventBased => "eventBasedGateway",
            GatewayKind::Complex => "complexGateway",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gateway {
    pub kind: GatewayKind,
    /// Exclusive, inclusive and complex gateways: the sequence flow taken when no condition holds.
    pub default_flow: Option<String>,
    /// Event-based gateways: `instantiate`.
    pub instantiate: Option<bool>,
    /// Event-based gateways: `eventGatewayType` (Exclusive or Parallel).
    pub event_gateway_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collaboration {
    pub id: String,
    pub name: Option<String>,
    pub participants: Vec<Participant>,
    pub message_flows: Vec<MessageFlow>,
    pub artifacts: Vec<Artifact>,
    /// Conversations, correlation keys and other children the model does not read, as written.
    pub rest: Vec<Element>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Participant {
    pub id: String,
    pub name: Option<String>,
    pub process_ref: Option<String>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MessageFlow {
    pub id: String,
    pub name: Option<String>,
    pub source_ref: String,
    pub target_ref: String,
    pub message_ref: Option<String>,
    pub common: Common,
}

// ---- diagram interchange -----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagram {
    pub id: Option<String>,
    pub name: Option<String>,
    pub plane: Plane,
    pub label_styles: Vec<LabelStyle>,
    pub common: Common,
}

/// The plane: shapes and edges in file order, which is the drawing order (later items are drawn on top).
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub id: Option<String>,
    pub bpmn_element: Option<String>,
    pub items: Vec<DiItem>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DiItem {
    Shape(Shape),
    Edge(Edge),
    /// An element of the plane the model does not read, as written.
    Other(Element),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: String,
    pub bpmn_element: Option<String>,
    pub bounds: Bounds,
    pub label: Option<Label>,
    pub is_horizontal: Option<bool>,
    pub is_expanded: Option<bool>,
    pub is_marker_visible: Option<bool>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub id: String,
    pub bpmn_element: Option<String>,
    pub source_element: Option<String>,
    pub target_element: Option<String>,
    pub waypoints: Vec<Point>,
    pub label: Option<Label>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub label_style: Option<String>,
    pub bounds: Option<Bounds>,
    pub common: Common,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LabelStyle {
    pub id: String,
    pub font: Option<Font>,
    pub common: Common,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Font {
    pub name: Option<String>,
    pub size: Option<f64>,
    pub is_bold: Option<bool>,
    pub is_italic: Option<bool>,
    pub is_underline: Option<bool>,
    pub is_strike_through: Option<bool>,
}
