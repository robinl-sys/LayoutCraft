//! The notation: which master of the BPMN stencil (`stencils/src/bpmn`, written by `tools/make-bpmn-stencil-sources.py`) shows which element, and
//! back. The master names are the contract: `master_name` and the generator must agree, and the test `every_master_of_the_catalogue_round_trips`
//! checks that a name made here is read back as the same [`Spec`].
//!
//! A [`Spec`] is only what the notation can show. Whatever it cannot show (a start event with a terminate definition, a compensation sign on a
//! task) is returned as a note by [`spec_of`], so the caller can tell the person.
use crate::model::*;

/// The sign inside an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    None,
    Message,
    Timer,
    Error,
    Escalation,
    Signal,
    Conditional,
    Link,
    Terminate,
    Cancel,
    Compensation,
    Multiple,
    ParallelMultiple,
}

impl Sign {
    fn suffix(self) -> &'static str {
        match self {
            Sign::None => "",
            Sign::Message => " message",
            Sign::Timer => " timer",
            Sign::Error => " error",
            Sign::Escalation => " escalation",
            Sign::Signal => " signal",
            Sign::Conditional => " conditional",
            Sign::Link => " link",
            Sign::Terminate => " terminate",
            Sign::Cancel => " cancel",
            Sign::Compensation => " compensation",
            Sign::Multiple => " multiple",
            Sign::ParallelMultiple => " parallel multiple",
        }
    }
    fn of(kind: &EventDefinitionKind) -> Sign {
        match kind {
            EventDefinitionKind::Message { .. } => Sign::Message,
            EventDefinitionKind::Timer { .. } => Sign::Timer,
            EventDefinitionKind::Error { .. } => Sign::Error,
            EventDefinitionKind::Escalation { .. } => Sign::Escalation,
            EventDefinitionKind::Signal { .. } => Sign::Signal,
            EventDefinitionKind::Conditional { .. } => Sign::Conditional,
            EventDefinitionKind::Link { .. } => Sign::Link,
            EventDefinitionKind::Terminate => Sign::Terminate,
            EventDefinitionKind::Cancel => Sign::Cancel,
            EventDefinitionKind::Compensate { .. } => Sign::Compensation,
            EventDefinitionKind::Other(_) => Sign::None,
        }
    }
}

/// The mark at the foot of an activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    None,
    Loop,
    Parallel,
    Sequential,
    /// Not a repetition: the compensation sign (`isForCompensation`), which takes the same place. Only shown when nothing repeats.
    Compensation,
}

impl Repeat {
    const ALL: [Repeat; 5] = [Repeat::None, Repeat::Loop, Repeat::Parallel, Repeat::Sequential, Repeat::Compensation];
    fn suffix(self) -> &'static str {
        match self {
            Repeat::None => "",
            Repeat::Loop => ", loop",
            Repeat::Parallel => ", parallel multi-instance",
            Repeat::Sequential => ", sequential multi-instance",
            Repeat::Compensation => ", compensation",
        }
    }
    fn of(activity: &Activity) -> Repeat {
        match activity.loop_characteristics.as_ref().map(|marker| marker.kind) {
            Some(LoopKind::Standard) => Repeat::Loop,
            Some(LoopKind::MultiInstanceParallel) => Repeat::Parallel,
            Some(LoopKind::MultiInstanceSequential) => Repeat::Sequential,
            None => Repeat::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubKind {
    Plain,
    Event,
    Transaction,
    CallActivity,
    AdHoc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataKind {
    Object,
    Input,
    Output,
}

/// One master of the stencil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spec {
    Event { position: EventPosition, interrupting: bool, sign: Sign },
    Gateway { kind: GatewayKind, sign_shown: bool, parallel_event: bool },
    Task { kind: TaskKind, repeat: Repeat },
    /// A sub-process drawn small, with a plus sign.
    Collapsed { kind: SubKind, repeat: Repeat },
    /// A call activity that calls a global task: no plus sign.
    CallActivity { repeat: Repeat },
    /// A sub-process drawn large, with its content inside it.
    Expanded { kind: SubKind },
    Data { kind: DataKind, collection: bool },
    DataStore,
    TextAnnotation,
    Group,
    Pool { horizontal: bool },
    Lane { horizontal: bool },
    Message,
}

fn task_title(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::None => "Task",
        TaskKind::User => "User task",
        TaskKind::Service => "Service task",
        TaskKind::Send => "Send task",
        TaskKind::Receive => "Receive task",
        TaskKind::Manual => "Manual task",
        TaskKind::Script => "Script task",
        TaskKind::BusinessRule => "Business rule task",
    }
}

fn sub_title(kind: SubKind) -> &'static str {
    match kind {
        SubKind::Plain => "sub-process",
        SubKind::Event => "event sub-process",
        SubKind::Transaction => "transaction",
        SubKind::CallActivity => "call activity",
        SubKind::AdHoc => "ad-hoc sub-process",
    }
}

/// The name of the master that shows `spec`.
pub fn master_name(spec: &Spec) -> String {
    match *spec {
        Spec::Event { position, interrupting, sign } => {
            let base = match (position, interrupting) {
                (EventPosition::Start, true) => "Start event",
                (EventPosition::Start, false) => "Start event (non-interrupting)",
                (EventPosition::IntermediateCatch, _) => "Intermediate catch event",
                (EventPosition::IntermediateThrow, _) => "Intermediate throw event",
                (EventPosition::End, _) => "End event",
                (EventPosition::Boundary, true) => "Boundary event",
                (EventPosition::Boundary, false) => "Boundary event (non-interrupting)",
            };
            format!("{base}{}", sign.suffix())
        }
        Spec::Gateway { kind, sign_shown, parallel_event } => match kind {
            GatewayKind::Exclusive if sign_shown => "Exclusive gateway".into(),
            GatewayKind::Exclusive => "Exclusive gateway (no sign)".into(),
            GatewayKind::Inclusive => "Inclusive gateway".into(),
            GatewayKind::Parallel => "Parallel gateway".into(),
            GatewayKind::Complex => "Complex gateway".into(),
            GatewayKind::EventBased if parallel_event => "Parallel event-based gateway".into(),
            GatewayKind::EventBased => "Event-based gateway".into(),
        },
        Spec::Task { kind, repeat } => format!("{}{}", task_title(kind), repeat.suffix()),
        Spec::Collapsed { kind, repeat } => format!("Collapsed {}{}", sub_title(kind), repeat.suffix()),
        Spec::CallActivity { repeat } => format!("Call activity{}", repeat.suffix()),
        Spec::Expanded { kind } => format!("Expanded {}", sub_title(kind)),
        Spec::Data { kind, collection } => {
            let base = match kind {
                DataKind::Object => "Data object",
                DataKind::Input => "Data input",
                DataKind::Output => "Data output",
            };
            if collection { format!("{base} collection") } else { base.to_string() }
        }
        Spec::DataStore => "Data store".into(),
        Spec::TextAnnotation => "Text annotation".into(),
        Spec::Group => "Group".into(),
        Spec::Pool { horizontal: true } => "Horizontal pool".into(),
        Spec::Pool { horizontal: false } => "Vertical pool".into(),
        Spec::Lane { horizontal: true } => "Horizontal lane".into(),
        Spec::Lane { horizontal: false } => "Vertical lane".into(),
        Spec::Message => "Message".into(),
    }
}

/// The size of the master in pixels (96 to the inch), as drawn in the stencil.
pub fn size(spec: &Spec) -> (f64, f64) {
    match *spec {
        Spec::Event { .. } => (36.0, 36.0),
        Spec::Gateway { .. } => (50.0, 50.0),
        Spec::Task { .. } | Spec::Collapsed { .. } | Spec::CallActivity { .. } => (100.0, 80.0),
        Spec::Expanded { .. } => (300.0, 180.0),
        Spec::Data { .. } => (36.0, 50.0),
        Spec::DataStore => (50.0, 50.0),
        Spec::TextAnnotation => (100.0, 30.0),
        Spec::Group => (200.0, 140.0),
        Spec::Pool { horizontal: true } => (600.0, 200.0),
        Spec::Pool { horizontal: false } => (300.0, 400.0),
        Spec::Lane { horizontal: true } => (570.0, 100.0),
        Spec::Lane { horizontal: false } => (150.0, 370.0),
        Spec::Message => (40.0, 28.0),
    }
}

/// Every master of the stencil, in no particular order.
pub fn catalogue() -> Vec<Spec> {
    let mut all = Vec::new();
    let signs = |list: &[Sign]| list.to_vec();
    let events: [(EventPosition, bool, Vec<Sign>); 7] = [
        (EventPosition::Start, true, signs(&[Sign::None, Sign::Message, Sign::Timer, Sign::Conditional, Sign::Signal, Sign::Multiple, Sign::ParallelMultiple, Sign::Error, Sign::Escalation, Sign::Compensation])),
        (EventPosition::Start, false, signs(&[Sign::Message, Sign::Timer, Sign::Conditional, Sign::Signal, Sign::Escalation, Sign::Multiple, Sign::ParallelMultiple])),
        (EventPosition::IntermediateCatch, true, signs(&[Sign::None, Sign::Message, Sign::Timer, Sign::Conditional, Sign::Link, Sign::Signal, Sign::Multiple, Sign::ParallelMultiple])),
        (EventPosition::IntermediateThrow, true, signs(&[Sign::None, Sign::Message, Sign::Escalation, Sign::Link, Sign::Compensation, Sign::Signal, Sign::Multiple])),
        (EventPosition::End, true, signs(&[Sign::None, Sign::Message, Sign::Escalation, Sign::Error, Sign::Cancel, Sign::Compensation, Sign::Signal, Sign::Terminate, Sign::Multiple])),
        (EventPosition::Boundary, true, signs(&[Sign::Message, Sign::Timer, Sign::Escalation, Sign::Error, Sign::Cancel, Sign::Compensation, Sign::Conditional, Sign::Signal, Sign::Multiple, Sign::ParallelMultiple])),
        (EventPosition::Boundary, false, signs(&[Sign::Message, Sign::Timer, Sign::Escalation, Sign::Conditional, Sign::Signal, Sign::Multiple, Sign::ParallelMultiple])),
    ];
    for (position, interrupting, list) in events {
        for sign in list {
            all.push(Spec::Event { position, interrupting, sign });
        }
    }
    for (kind, parallel_event, sign_shown) in [
        (GatewayKind::Exclusive, false, true),
        (GatewayKind::Exclusive, false, false),
        (GatewayKind::Inclusive, false, true),
        (GatewayKind::Parallel, false, true),
        (GatewayKind::Complex, false, true),
        (GatewayKind::EventBased, false, true),
        (GatewayKind::EventBased, true, true),
    ] {
        all.push(Spec::Gateway { kind, sign_shown, parallel_event });
    }
    for kind in [TaskKind::None, TaskKind::User, TaskKind::Service, TaskKind::Send, TaskKind::Receive, TaskKind::Manual, TaskKind::Script, TaskKind::BusinessRule] {
        for repeat in Repeat::ALL {
            all.push(Spec::Task { kind, repeat });
        }
    }
    for kind in [SubKind::Plain, SubKind::Event, SubKind::Transaction, SubKind::CallActivity, SubKind::AdHoc] {
        for repeat in Repeat::ALL {
            all.push(Spec::Collapsed { kind, repeat });
        }
    }
    for repeat in Repeat::ALL {
        all.push(Spec::CallActivity { repeat });
    }
    for kind in [SubKind::Plain, SubKind::Event, SubKind::Transaction, SubKind::AdHoc] {
        all.push(Spec::Expanded { kind });
    }
    for kind in [DataKind::Object, DataKind::Input, DataKind::Output] {
        for collection in [false, true] {
            all.push(Spec::Data { kind, collection });
        }
    }
    all.extend([Spec::DataStore, Spec::TextAnnotation, Spec::Group, Spec::Message]);
    for horizontal in [true, false] {
        all.push(Spec::Pool { horizontal });
        all.push(Spec::Lane { horizontal });
    }
    all
}

/// What a master name shows, or None for a name that is not one of the stencil's.
pub fn spec_of_name(name: &str) -> Option<Spec> {
    catalogue().into_iter().find(|spec| master_name(spec) == name)
}


/// The marker drawn at the start of a sequence flow: a slash for the default flow, a small diamond for one with a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowMarker {
    None,
    DefaultSlash,
    ConditionalDiamond,
}

/// Which marker a sequence flow shows, from its default and condition state. A flow that is the default of its source shows the slash even
/// when a condition row is also present: the source takes it when none of the conditions hold.
pub fn flow_marker(is_default: bool, has_condition: bool) -> FlowMarker {
    if is_default {
        FlowMarker::DefaultSlash
    } else if has_condition {
        FlowMarker::ConditionalDiamond
    } else {
        FlowMarker::None
    }
}

pub fn task_kind_name(kind: TaskKind) -> &'static str {
    kind.xml_name()
}

pub fn parse_task_kind(text: &str) -> Option<TaskKind> {
    Some(match text.trim() {
        "task" => TaskKind::None,
        "userTask" => TaskKind::User,
        "serviceTask" => TaskKind::Service,
        "sendTask" => TaskKind::Send,
        "receiveTask" => TaskKind::Receive,
        "manualTask" => TaskKind::Manual,
        "scriptTask" => TaskKind::Script,
        "businessRuleTask" => TaskKind::BusinessRule,
        _ => return None,
    })
}

pub fn sign_name(sign: Sign) -> &'static str {
    match sign {
        Sign::None => "none",
        Sign::Message => "message",
        Sign::Timer => "timer",
        Sign::Error => "error",
        Sign::Escalation => "escalation",
        Sign::Signal => "signal",
        Sign::Conditional => "conditional",
        Sign::Link => "link",
        Sign::Terminate => "terminate",
        Sign::Cancel => "cancel",
        Sign::Compensation => "compensation",
        Sign::Multiple => "multiple",
        Sign::ParallelMultiple => "parallelMultiple",
    }
}

pub fn parse_sign(text: &str) -> Option<Sign> {
    Some(match text.trim() {
        "none" => Sign::None,
        "message" => Sign::Message,
        "timer" => Sign::Timer,
        "error" => Sign::Error,
        "escalation" => Sign::Escalation,
        "signal" => Sign::Signal,
        "conditional" => Sign::Conditional,
        "link" => Sign::Link,
        "terminate" => Sign::Terminate,
        "cancel" => Sign::Cancel,
        "compensation" => Sign::Compensation,
        "multiple" => Sign::Multiple,
        "parallelMultiple" => Sign::ParallelMultiple,
        _ => return None,
    })
}

pub fn repeat_name(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::None => "none",
        Repeat::Loop => "standard",
        Repeat::Parallel => "parallel",
        Repeat::Sequential => "sequential",
        Repeat::Compensation => "compensation",
    }
}

pub fn parse_repeat(text: &str) -> Option<Repeat> {
    Some(match text.trim() {
        "none" => Repeat::None,
        "standard" | "loop" => Repeat::Loop,
        "parallel" => Repeat::Parallel,
        "sequential" => Repeat::Sequential,
        "compensation" => Repeat::Compensation,
        _ => return None,
    })
}

pub fn repeat_of(activity: &Activity) -> Repeat {
    Repeat::of(activity)
}

pub fn position_name(position: EventPosition) -> &'static str {
    match position {
        EventPosition::Start => "start",
        EventPosition::IntermediateCatch => "intermediateCatch",
        EventPosition::IntermediateThrow => "intermediateThrow",
        EventPosition::End => "end",
        EventPosition::Boundary => "boundary",
    }
}

pub fn parse_position(text: &str) -> Option<EventPosition> {
    Some(match text.trim() {
        "start" => EventPosition::Start,
        "intermediateCatch" => EventPosition::IntermediateCatch,
        "intermediateThrow" => EventPosition::IntermediateThrow,
        "end" => EventPosition::End,
        "boundary" => EventPosition::Boundary,
        _ => return None,
    })
}

pub fn sub_kind_name(kind: SubKind) -> &'static str {
    match kind {
        SubKind::Plain => "embedded",
        SubKind::Event => "event",
        SubKind::Transaction => "transaction",
        SubKind::CallActivity => "callActivity",
        SubKind::AdHoc => "adHoc",
    }
}

pub fn parse_sub_kind(text: &str) -> Option<SubKind> {
    Some(match text.trim() {
        "embedded" => SubKind::Plain,
        "event" => SubKind::Event,
        "transaction" => SubKind::Transaction,
        "adHoc" => SubKind::AdHoc,
        _ => return None,
    })
}

pub fn gateway_kind_name(kind: GatewayKind) -> &'static str {
    match kind {
        GatewayKind::Exclusive => "exclusive",
        GatewayKind::Inclusive => "inclusive",
        GatewayKind::Parallel => "parallel",
        GatewayKind::EventBased => "eventBased",
        GatewayKind::Complex => "complex",
    }
}

pub fn parse_gateway_kind(text: &str) -> Option<GatewayKind> {
    Some(match text.trim() {
        "exclusive" => GatewayKind::Exclusive,
        "inclusive" => GatewayKind::Inclusive,
        "parallel" => GatewayKind::Parallel,
        "eventBased" => GatewayKind::EventBased,
        "complex" => GatewayKind::Complex,
        _ => return None,
    })
}

/// The trigger signs the stencil can show on an event at `position` with this interrupting setting.
pub fn available_signs(position: EventPosition, interrupting: bool) -> Vec<Sign> {
    catalogue()
        .into_iter()
        .filter_map(|spec| match spec {
            Spec::Event { position: p, interrupting: i, sign } if p == position && i == interrupting => Some(sign),
            _ => None,
        })
        .collect()
}

fn event_sign_for(position: EventPosition, interrupting: bool, wanted: Sign) -> Sign {
    let available = available_signs(position, interrupting);
    if available.contains(&wanted) {
        return wanted;
    }
    if available.contains(&Sign::None) {
        return Sign::None;
    }
    available.first().copied().unwrap_or(Sign::Message)
}

/// Change what a BPMN element is without touching the drawing: the notation-level part of the BPMN-aware transform commands.
/// `spec` is what the shape shows now; `action` names the transform; `value` is its choice. An unknown value or a transform that does
/// not apply to that kind of element is refused with a sentence, never approximated. The returned spec is always a master of the stencil.
pub fn transform_spec(spec: Spec, action: &str, value: &str) -> Result<Spec, String> {
    let value = value.trim();
    match action {
        "toTask" => match spec {
            Spec::Task { .. } => Ok(spec),
            Spec::CallActivity { repeat } => Ok(Spec::Task { kind: TaskKind::None, repeat }),
            Spec::Collapsed { kind: SubKind::CallActivity, repeat } => Ok(Spec::Task { kind: TaskKind::None, repeat }),
            Spec::Collapsed { repeat, .. } => Ok(Spec::Task { kind: TaskKind::None, repeat }),
            Spec::Expanded { .. } => Err("An expanded sub-process cannot be transformed to a task while it is open; it holds shapes.".to_string()),
            _ => Err("Only an activity (task, sub-process or call activity) can be transformed to a task.".to_string()),
        },
        "toSubProcess" => match spec {
            Spec::Task { repeat, .. } | Spec::CallActivity { repeat } | Spec::Collapsed { kind: SubKind::CallActivity, repeat } => Ok(Spec::Collapsed { kind: SubKind::Plain, repeat }),
            Spec::Collapsed { .. } | Spec::Expanded { .. } => Ok(spec),
            _ => Err("Only an activity (task or call activity) can be transformed to a sub-process.".to_string()),
        },
        "toCallActivity" => match spec {
            Spec::CallActivity { .. } => Ok(spec),
            Spec::Task { repeat, .. } | Spec::Collapsed { repeat, .. } => Ok(Spec::CallActivity { repeat }),
            Spec::Expanded { .. } => Err("An expanded sub-process cannot be transformed to a call activity while it is open; it holds shapes.".to_string()),
            _ => Err("Only an activity (task or sub-process) can be transformed to a call activity.".to_string()),
        },
        "taskKind" => match spec {
            Spec::Task { repeat, .. } => {
                let kind = parse_task_kind(value).ok_or_else(|| format!("\"{value}\" is not a BPMN task type."))?;
                Ok(Spec::Task { kind, repeat })
            }
            _ => Err("Only a task has a task type; transform the element to a task first.".to_string()),
        },
        "subProcessKind" => match spec {
            Spec::Collapsed { kind: SubKind::CallActivity, .. } => Err("The element is a call activity, not a sub-process; transform it to a sub-process first.".to_string()),
            Spec::Collapsed { repeat, .. } => {
                let kind = parse_sub_kind(value).ok_or_else(|| format!("\"{value}\" is not a sub-process type (embedded, event, transaction or adHoc)."))?;
                Ok(Spec::Collapsed { kind, repeat })
            }
            Spec::Expanded { .. } => {
                let kind = parse_sub_kind(value).ok_or_else(|| format!("\"{value}\" is not a sub-process type (embedded, event, transaction or adHoc)."))?;
                Ok(Spec::Expanded { kind })
            }
            _ => Err("Only a sub-process has a sub-process type.".to_string()),
        },
        "loop" => {
            let repeat = parse_repeat(value).ok_or_else(|| format!("\"{value}\" is not a loop type (none, standard, parallel, sequential or compensation)."))?;
            match spec {
                Spec::Task { kind, .. } => Ok(Spec::Task { kind, repeat }),
                Spec::Collapsed { kind, .. } => Ok(Spec::Collapsed { kind, repeat }),
                Spec::CallActivity { .. } => Ok(Spec::CallActivity { repeat }),
                Spec::Expanded { .. } => Err("An expanded sub-process has no repeat marker in this notation.".to_string()),
                _ => Err("Only an activity (task, sub-process or call activity) has a loop marker.".to_string()),
            }
        }
        "eventPosition" => match spec {
            Spec::Event { interrupting, sign, .. } => {
                let position = parse_position(value).ok_or_else(|| format!("\"{value}\" is not an event position (start, intermediateCatch, intermediateThrow, end or boundary)."))?;
                let interrupting = match position {
                    EventPosition::Start | EventPosition::Boundary => interrupting,
                    _ => true,
                };
                let sign = event_sign_for(position, interrupting, sign);
                Ok(Spec::Event { position, interrupting, sign })
            }
            _ => Err("Only an event has an event position.".to_string()),
        },
        "eventSign" => match spec {
            Spec::Event { position, interrupting, .. } => {
                let sign = parse_sign(value).ok_or_else(|| format!("\"{value}\" is not an event trigger."))?;
                let available = available_signs(position, interrupting);
                if !available.contains(&sign) {
                    return Err(format!("The trigger {} cannot be shown on this kind of event.", sign_name(sign)));
                }
                Ok(Spec::Event { position, interrupting, sign })
            }
            _ => Err("Only an event has a trigger.".to_string()),
        },
        "eventInterrupting" => match spec {
            Spec::Event { position, interrupting: _, sign } if matches!(position, EventPosition::Start | EventPosition::Boundary) => {
                let interrupting = match value {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    _ => return Err(format!("\"{value}\" is not true or false.")),
                };
                let sign = event_sign_for(position, interrupting, sign);
                Ok(Spec::Event { position, interrupting, sign })
            }
            _ => Err("Only a start or boundary event can be interrupting or non-interrupting.".to_string()),
        },
        "gatewayKind" => match spec {
            Spec::Gateway { kind: old, sign_shown, parallel_event } => {
                let kind = parse_gateway_kind(value).ok_or_else(|| format!("\"{value}\" is not a BPMN gateway type."))?;
                let sign_shown = if kind == GatewayKind::Exclusive && old == GatewayKind::Exclusive { sign_shown } else { true };
                let parallel_event = if kind == GatewayKind::EventBased && old == GatewayKind::EventBased { parallel_event } else { false };
                Ok(Spec::Gateway { kind, sign_shown, parallel_event })
            }
            _ => Err("Only a gateway has a gateway type.".to_string()),
        },
        _ => Err(format!("Unknown BPMN transform \"{action}\".")),
    }
}

/// Whether the file marks the activity `node` as one that compensates.
pub fn for_compensation(node: &FlowNode) -> bool {
    node.common.attrs.iter().any(|attr| attr.name.ns.is_none() && attr.name.local == "isForCompensation" && matches!(attr.value.as_str(), "true" | "1"))
}

/// The master that shows `node` and what the notation could not show of it. `expanded` is the `isExpanded` of its diagram shape (a sub-process
/// without one is drawn expanded when it has content); `sign_shown` is the `isMarkerVisible` of a gateway shape.
pub fn spec_of(node: &FlowNode, expanded: Option<bool>, sign_shown: Option<bool>) -> (Spec, Vec<String>) {
    let mut notes = Vec::new();
    let mut spec = match &node.kind {
        NodeKind::Task(kind, activity) => Spec::Task { kind: *kind, repeat: Repeat::of(activity) },
        NodeKind::CallActivity { activity, .. } => Spec::CallActivity { repeat: Repeat::of(activity) },
        NodeKind::SubProcess(sub) => {
            let kind = if sub.triggered_by_event {
                SubKind::Event
            } else {
                match sub.kind {
                    SubProcessKind::Embedded => SubKind::Plain,
                    SubProcessKind::AdHoc => SubKind::AdHoc,
                    SubProcessKind::Transaction => SubKind::Transaction,
                }
            };
            let expanded = expanded.unwrap_or(sub.content.nodes().next().is_some());
            if expanded {
                if Repeat::of(&sub.activity) != Repeat::None {
                    notes.push(format!("The repeat sign of the expanded sub-process {} is not drawn.", node.id));
                }
                Spec::Expanded { kind }
            } else {
                Spec::Collapsed { kind, repeat: Repeat::of(&sub.activity) }
            }
        }
        NodeKind::Gateway(gateway) => Spec::Gateway {
            kind: gateway.kind,
            sign_shown: sign_shown.unwrap_or(true),
            parallel_event: gateway.event_gateway_type.as_deref() == Some("Parallel"),
        },
        NodeKind::Event(event) => {
            let interrupting = match event.position {
                EventPosition::Start => event.is_interrupting != Some(false),
                EventPosition::Boundary => event.cancel_activity != Some(false),
                _ => true,
            };
            let wanted = match event.definitions.len() {
                0 => Sign::None,
                1 => Sign::of(&event.definitions[0].kind),
                _ if event.parallel_multiple == Some(true) => Sign::ParallelMultiple,
                _ => Sign::Multiple,
            };
            let available = catalogue();
            let has = |sign: Sign| available.contains(&Spec::Event { position: event.position, interrupting, sign });
            let sign = if has(wanted) {
                wanted
            } else {
                // a sign the notation has no place for here: draw the event without it, and say so
                notes.push(format!("The event {} has a definition that its kind of event cannot show; it is drawn without a sign.", node.id));
                Sign::None
            };
            // a boundary event always has a sign; one without a definition is drawn as the plainest the notation has
            let sign = if has(sign) { sign } else { Sign::Message };
            Spec::Event { position: event.position, interrupting, sign }
        }
    };
    if node.kind.activity().is_some() && for_compensation(node) {
        match &mut spec {
            Spec::Task { repeat, .. } | Spec::Collapsed { repeat, .. } | Spec::CallActivity { repeat } if *repeat == Repeat::None => *repeat = Repeat::Compensation,
            _ => notes.push(format!("The compensation sign of {} is not drawn: no shape shows it together with the other sign or an open sub-process.", node.id)),
        }
    }
    (spec, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_master_of_the_catalogue_round_trips() {
        let all = catalogue();
        let mut names: Vec<String> = all.iter().map(master_name).collect();
        for (spec, name) in all.iter().zip(&names) {
            assert_eq!(spec_of_name(name), Some(*spec), "{name}");
        }
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len(), "two specs share a name");
        assert_eq!(all.len(), 153, "the stencil has 153 masters (tools/make-bpmn-stencil-sources.py)");
    }

    #[test]
    fn the_names_are_the_files_of_the_stencil_sources() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stencils/src/bpmn");
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        let mut files: Vec<String> = entries.filter_map(Result::ok).filter_map(|entry| entry.file_name().to_str().and_then(|name| name.strip_suffix(".svg")).map(str::to_string)).collect();
        let mut names: Vec<String> = catalogue().iter().map(master_name).collect();
        files.sort();
        names.sort();
        assert_eq!(files, names, "the notation table and the stencil sources disagree");
    }

    #[test]
    fn what_the_notation_cannot_show_is_reported() {
        let node = FlowNode {
            id: "e".into(),
            name: None,
            kind: NodeKind::Event(Event {
                position: EventPosition::Start,
                definitions: vec![EventDefinition { id: None, kind: EventDefinitionKind::Terminate, common: Common::default() }],
                attached_to: None,
                cancel_activity: None,
                is_interrupting: None,
                parallel_multiple: None,
                io: vec![],
            }),
            incoming: vec![],
            outgoing: vec![],
            common: Common::default(),
        };
        let (spec, notes) = spec_of(&node, None, None);
        assert_eq!(spec, Spec::Event { position: EventPosition::Start, interrupting: true, sign: Sign::None });
        assert_eq!(notes.len(), 1);
    }
}

#[cfg(test)]
mod transform_tests {
    use super::*;

    #[test]
    fn flow_markers_pick_the_slash_first_and_the_diamond_for_a_condition() {
        assert_eq!(flow_marker(false, false), FlowMarker::None);
        assert_eq!(flow_marker(true, false), FlowMarker::DefaultSlash);
        assert_eq!(flow_marker(true, true), FlowMarker::DefaultSlash);
        assert_eq!(flow_marker(false, true), FlowMarker::ConditionalDiamond);
    }

    #[test]
    fn task_and_activity_transforms_keep_the_repeat_mark_and_refuse_other_kinds() {
        let task = Spec::Task { kind: TaskKind::User, repeat: Repeat::Parallel };
        assert_eq!(transform_spec(task, "taskKind", "serviceTask"), Ok(Spec::Task { kind: TaskKind::Service, repeat: Repeat::Parallel }));
        assert!(transform_spec(task, "taskKind", "subProcess").is_err());
        let sub = transform_spec(task, "toSubProcess", "").unwrap();
        assert_eq!(sub, Spec::Collapsed { kind: SubKind::Plain, repeat: Repeat::Parallel });
        let call = transform_spec(sub, "toCallActivity", "").unwrap();
        assert_eq!(call, Spec::CallActivity { repeat: Repeat::Parallel });
        assert_eq!(transform_spec(call, "toTask", "").unwrap(), Spec::Task { kind: TaskKind::None, repeat: Repeat::Parallel });
        assert!(transform_spec(Spec::Event { position: EventPosition::Start, interrupting: true, sign: Sign::None }, "toSubProcess", "").is_err());
        let expanded = Spec::Expanded { kind: SubKind::Plain };
        assert!(transform_spec(expanded, "toCallActivity", "").is_err());
        assert_eq!(transform_spec(expanded, "subProcessKind", "transaction").unwrap(), Spec::Expanded { kind: SubKind::Transaction });
        assert!(transform_spec(expanded, "loop", "standard").is_err());
    }

    #[test]
    fn event_transforms_pick_an_available_trigger_when_the_old_one_does_not_fit() {
        let start = Spec::Event { position: EventPosition::Start, interrupting: true, sign: Sign::Terminate };
        let end = transform_spec(start, "eventPosition", "end").unwrap();
        assert_eq!(end, Spec::Event { position: EventPosition::End, interrupting: true, sign: Sign::Terminate });
        // a boundary event cannot show a terminate sign: the transform moves to the plainest one it has (message)
        let boundary = transform_spec(end, "eventPosition", "boundary").unwrap();
        assert_eq!(boundary, Spec::Event { position: EventPosition::Boundary, interrupting: true, sign: Sign::Message });
        // an error start event has no non-interrupting master: the trigger falls back instead of inventing a master
        let error_start = Spec::Event { position: EventPosition::Start, interrupting: true, sign: Sign::Error };
        let non = transform_spec(error_start, "eventInterrupting", "false").unwrap();
        assert_eq!(non, Spec::Event { position: EventPosition::Start, interrupting: false, sign: Sign::Message });
        let catch = Spec::Event { position: EventPosition::IntermediateCatch, interrupting: true, sign: Sign::Timer };
        assert_eq!(transform_spec(catch, "eventSign", "link").unwrap(), Spec::Event { position: EventPosition::IntermediateCatch, interrupting: true, sign: Sign::Link });
        assert!(transform_spec(catch, "eventSign", "terminate").is_err());
        assert!(transform_spec(catch, "eventInterrupting", "false").is_err());
    }

    #[test]
    fn gateway_transforms_keep_the_exclusive_marker_choice_and_drop_parallel_event_only_when_leaving_event_based() {
        let g = Spec::Gateway { kind: GatewayKind::Exclusive, sign_shown: false, parallel_event: false };
        assert_eq!(transform_spec(g, "gatewayKind", "parallel").unwrap(), Spec::Gateway { kind: GatewayKind::Parallel, sign_shown: true, parallel_event: false });
        let event = Spec::Gateway { kind: GatewayKind::EventBased, sign_shown: true, parallel_event: true };
        assert_eq!(transform_spec(event, "gatewayKind", "inclusive").unwrap(), Spec::Gateway { kind: GatewayKind::Inclusive, sign_shown: true, parallel_event: false });
        assert!(transform_spec(g, "gatewayKind", "nope").is_err());
    }
}
