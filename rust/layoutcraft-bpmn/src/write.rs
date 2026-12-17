//! The writer: the model to the text of a `.bpmn` file.
//!
//! The output is deterministic (the same model gives the same bytes), UTF-8, with the namespace declarations the model carries on the root
//! element, and the children of each element in the order the BPMN schema lists them. Everything the reader kept as written is written back.
use crate::model::*;
use crate::xml::{self, Attr, Element, Name, Node};

/// Writes the model as a BPMN 2.0 file.
pub fn write(defs: &Definitions) -> String {
    xml::write_document(&definitions_element(defs), &defs.namespaces)
}

fn el(local: &str) -> Element {
    Element::new(MODEL, local)
}

fn number(value: f64) -> String {
    format!("{value}")
}

fn set(element: &mut Element, name: &str, value: Option<&str>) {
    if let Some(value) = value {
        element.attrs.push(Attr { name: Name::new("", name), value: value.to_string() });
    }
}

fn set_flag(element: &mut Element, name: &str, value: Option<bool>) {
    set(element, name, value.map(|flag| if flag { "true" } else { "false" }));
}

fn finish_attrs(element: &mut Element, common: &Common) {
    element.attrs.extend(common.attrs.iter().cloned());
}

/// The first children of every element: documentation and extension elements.
fn base_children(element: &mut Element, common: &Common) {
    for doc in &common.documentation {
        let mut child = Element::with_text(MODEL, "documentation", &doc.text);
        set(&mut child, "id", doc.id.as_deref());
        set(&mut child, "textFormat", doc.text_format.as_deref());
        element.children.push(Node::Element(child));
    }
    if !common.extension.is_empty() {
        let mut extension = el("extensionElements");
        extension.children.extend(common.extension.iter().cloned().map(Node::Element));
        element.children.push(Node::Element(extension));
    }
    element.children.extend(common.lead.iter().cloned().map(Node::Element));
}

/// Where an element goes among its siblings in a process head, an activity or an event: the position of its name in the schema's sequence.
fn rank(element: &Element, order: &[&str]) -> usize {
    order.iter().position(|name| element.name.local == *name).unwrap_or(order.len())
}

fn sorted(items: &[Element], order: &[&str]) -> Vec<Element> {
    let mut items = items.to_vec();
    items.sort_by_key(|element| rank(element, order));
    items
}

fn unknown_children(element: &mut Element, common: &Common) {
    element.children.extend(common.children.iter().cloned().map(Node::Element));
}

fn push(element: &mut Element, child: Element) {
    element.children.push(Node::Element(child));
}

fn ref_element(local: &str, value: &str) -> Element {
    Element::with_text(MODEL, local, value)
}

fn expression(local: &str, expression: &Expression) -> Element {
    let mut element = Element::with_text(MODEL, local, &expression.text);
    if expression.formal {
        element.attrs.push(Attr { name: Name { ns: Some(xml::XSI.to_string()), local: "type".into(), prefix: Some("xsi".into()) }, value: format!("{{{MODEL}}}tFormalExpression") });
    }
    set(&mut element, "language", expression.language.as_deref());
    element
}

fn definitions_element(defs: &Definitions) -> Element {
    let mut root = el("definitions");
    set(&mut root, "id", defs.id.as_deref());
    set(&mut root, "name", defs.name.as_deref());
    set(&mut root, "targetNamespace", Some(&defs.target_namespace));
    set(&mut root, "expressionLanguage", defs.expression_language.as_deref());
    set(&mut root, "typeLanguage", defs.type_language.as_deref());
    set(&mut root, "exporter", defs.exporter.as_deref());
    set(&mut root, "exporterVersion", defs.exporter_version.as_deref());
    finish_attrs(&mut root, &defs.common);
    base_children(&mut root, &defs.common);
    for import in &defs.imports {
        let mut child = el("import");
        set(&mut child, "importType", Some(&import.import_type));
        set(&mut child, "location", Some(&import.location));
        set(&mut child, "namespace", Some(&import.namespace));
        push(&mut root, child);
    }
    for extension in &defs.extensions {
        push(&mut root, extension.clone());
    }
    for item in &defs.roots {
        push(&mut root, root_element(item));
    }
    for diagram in &defs.diagrams {
        push(&mut root, diagram_element(diagram));
    }
    for relationship in &defs.relationships {
        push(&mut root, relationship.clone());
    }
    unknown_children(&mut root, &defs.common);
    root
}

fn root_element(root: &Root) -> Element {
    match root {
        Root::Process(process) => {
            let mut element = el("process");
            set(&mut element, "id", Some(&process.id));
            set(&mut element, "name", process.name.as_deref());
            set_flag(&mut element, "isExecutable", process.is_executable);
            finish_attrs(&mut element, &process.common);
            base_children(&mut element, &process.common);
            content_children(&mut element, &process.content);
            unknown_children(&mut element, &process.common);
            element
        }
        Root::Collaboration(collaboration) => collaboration_element(collaboration),
        Root::Simple(kind, simple) => simple_element(kind.xml_name(), simple),
        Root::Other(element) => element.clone(),
    }
}

fn simple_element(local: &str, simple: &Simple) -> Element {
    let mut element = el(local);
    set(&mut element, "id", Some(&simple.id));
    set(&mut element, "name", simple.name.as_deref());
    finish_attrs(&mut element, &simple.common);
    base_children(&mut element, &simple.common);
    unknown_children(&mut element, &simple.common);
    element
}

/// The children of a process or sub-process, in the order of the schema: head, lane sets, flow elements, artifacts, tail.
fn content_children(parent: &mut Element, content: &FlowContent) {
    for head in sorted(&content.head, &["supportedInterfaceRef", "ioSpecification", "ioBinding", "auditing", "monitoring", "property"]) {
        push(parent, head);
    }
    for set in &content.lane_sets {
        push(parent, lane_set_element("laneSet", set));
    }
    for item in &content.items {
        match item {
            FlowItem::Node(node) => push(parent, node_element(node)),
            FlowItem::Flow(flow) => push(parent, flow_element(flow)),
            FlowItem::DataObject(simple) => push(parent, simple_element("dataObject", simple)),
            FlowItem::DataObjectReference(reference) => push(parent, data_reference_element("dataObjectReference", "dataObjectRef", reference)),
            FlowItem::DataStoreReference(reference) => push(parent, data_reference_element("dataStoreReference", "dataStoreRef", reference)),
            FlowItem::Other(element) => push(parent, element.clone()),
            FlowItem::Artifact(_) => {}
        }
    }
    for item in &content.items {
        if let FlowItem::Artifact(artifact) = item {
            push(parent, artifact_element(artifact));
        }
    }
    for tail in &content.tail {
        push(parent, tail.clone());
    }
}

fn data_reference_element(local: &str, target: &str, reference: &DataReference) -> Element {
    let mut element = el(local);
    set(&mut element, "id", Some(&reference.id));
    set(&mut element, "name", reference.name.as_deref());
    set(&mut element, target, reference.target_ref.as_deref());
    finish_attrs(&mut element, &reference.common);
    base_children(&mut element, &reference.common);
    unknown_children(&mut element, &reference.common);
    element
}

fn lane_set_element(local: &str, set_: &LaneSet) -> Element {
    let mut element = el(local);
    set(&mut element, "id", set_.id.as_deref());
    set(&mut element, "name", set_.name.as_deref());
    finish_attrs(&mut element, &set_.common);
    base_children(&mut element, &set_.common);
    for lane in &set_.lanes {
        let mut child = el("lane");
        set(&mut child, "id", Some(&lane.id));
        set(&mut child, "name", lane.name.as_deref());
        finish_attrs(&mut child, &lane.common);
        base_children(&mut child, &lane.common);
        unknown_children(&mut child, &lane.common);
        for node in &lane.flow_node_refs {
            push(&mut child, ref_element("flowNodeRef", node));
        }
        if let Some(inner) = &lane.child_lane_set {
            push(&mut child, lane_set_element("childLaneSet", inner));
        }
        push(&mut element, child);
    }
    unknown_children(&mut element, &set_.common);
    element
}

fn flow_element(flow: &SequenceFlow) -> Element {
    let mut element = el("sequenceFlow");
    set(&mut element, "id", Some(&flow.id));
    set(&mut element, "name", flow.name.as_deref());
    set(&mut element, "sourceRef", Some(&flow.source_ref));
    set(&mut element, "targetRef", Some(&flow.target_ref));
    set_flag(&mut element, "isImmediate", flow.is_immediate);
    finish_attrs(&mut element, &flow.common);
    base_children(&mut element, &flow.common);
    if let Some(condition) = &flow.condition {
        push(&mut element, expression("conditionExpression", condition));
    }
    unknown_children(&mut element, &flow.common);
    element
}

fn artifact_element(artifact: &Artifact) -> Element {
    match artifact {
        Artifact::TextAnnotation { id, text_format, text, common } => {
            let mut element = el("textAnnotation");
            set(&mut element, "id", Some(id));
            set(&mut element, "textFormat", text_format.as_deref());
            finish_attrs(&mut element, common);
            base_children(&mut element, common);
            push(&mut element, Element::with_text(MODEL, "text", text));
            unknown_children(&mut element, common);
            element
        }
        Artifact::Association { id, source_ref, target_ref, direction, common } => {
            let mut element = el("association");
            set(&mut element, "id", Some(id));
            set(&mut element, "sourceRef", Some(source_ref));
            set(&mut element, "targetRef", Some(target_ref));
            set(&mut element, "associationDirection", direction.map(|d| match d {
                AssociationDirection::None => "None",
                AssociationDirection::One => "One",
                AssociationDirection::Both => "Both",
            }));
            finish_attrs(&mut element, common);
            base_children(&mut element, common);
            unknown_children(&mut element, common);
            element
        }
        Artifact::Group { id, category_value_ref, common } => {
            let mut element = el("group");
            set(&mut element, "id", Some(id));
            set(&mut element, "categoryValueRef", category_value_ref.as_deref());
            finish_attrs(&mut element, common);
            base_children(&mut element, common);
            unknown_children(&mut element, common);
            element
        }
    }
}

fn data_association_element(local: &str, association: &DataAssociation) -> Element {
    let mut element = el(local);
    set(&mut element, "id", association.id.as_deref());
    finish_attrs(&mut element, &association.common);
    base_children(&mut element, &association.common);
    for source in &association.sources {
        push(&mut element, ref_element("sourceRef", source));
    }
    if let Some(target) = &association.target {
        push(&mut element, ref_element("targetRef", target));
    }
    unknown_children(&mut element, &association.common);
    element
}

fn activity_children(element: &mut Element, activity: &Activity) {
    for io in sorted(&activity.io, &["ioSpecification", "property"]) {
        push(element, io);
    }
    for association in &activity.data_inputs {
        push(element, data_association_element("dataInputAssociation", association));
    }
    for association in &activity.data_outputs {
        push(element, data_association_element("dataOutputAssociation", association));
    }
    for resource in &activity.resources {
        push(element, resource.clone());
    }
    if let Some(loop_characteristics) = &activity.loop_characteristics {
        push(element, loop_characteristics.element.clone());
    }
}

fn node_element(node: &FlowNode) -> Element {
    let local = match &node.kind {
        NodeKind::Task(kind, _) => kind.xml_name(),
        NodeKind::SubProcess(sub) => match sub.kind {
            SubProcessKind::Embedded => "subProcess",
            SubProcessKind::AdHoc => "adHocSubProcess",
            SubProcessKind::Transaction => "transaction",
        },
        NodeKind::CallActivity { .. } => "callActivity",
        NodeKind::Event(event) => event.position.xml_name(),
        NodeKind::Gateway(gateway) => gateway.kind.xml_name(),
    };
    let mut element = el(local);
    set(&mut element, "id", Some(&node.id));
    set(&mut element, "name", node.name.as_deref());
    match &node.kind {
        NodeKind::Task(_, activity) => set(&mut element, "default", activity.default_flow.as_deref()),
        NodeKind::SubProcess(sub) => {
            set(&mut element, "default", sub.activity.default_flow.as_deref());
            if sub.triggered_by_event {
                set(&mut element, "triggeredByEvent", Some("true"));
            }
        }
        NodeKind::CallActivity { called_element, activity } => {
            set(&mut element, "default", activity.default_flow.as_deref());
            set(&mut element, "calledElement", called_element.as_deref());
        }
        NodeKind::Event(event) => {
            set(&mut element, "attachedToRef", event.attached_to.as_deref());
            set_flag(&mut element, "cancelActivity", event.cancel_activity);
            set_flag(&mut element, "isInterrupting", event.is_interrupting);
            set_flag(&mut element, "parallelMultiple", event.parallel_multiple);
        }
        NodeKind::Gateway(gateway) => {
            set(&mut element, "default", gateway.default_flow.as_deref());
            set_flag(&mut element, "instantiate", gateway.instantiate);
            set(&mut element, "eventGatewayType", gateway.event_gateway_type.as_deref());
        }
    }
    finish_attrs(&mut element, &node.common);
    base_children(&mut element, &node.common);
    for incoming in &node.incoming {
        push(&mut element, ref_element("incoming", incoming));
    }
    for outgoing in &node.outgoing {
        push(&mut element, ref_element("outgoing", outgoing));
    }
    if let Some(activity) = node.kind.activity() {
        activity_children(&mut element, activity);
    }
    match &node.kind {
        NodeKind::SubProcess(sub) => content_children(&mut element, &sub.content),
        NodeKind::Event(event) => {
            for io in sorted(&event.io, &["property", "dataInput", "dataOutput", "dataInputAssociation", "dataOutputAssociation", "inputSet", "outputSet"]) {
                push(&mut element, io);
            }
            for definition in &event.definitions {
                push(&mut element, event_definition_element(definition));
            }
        }
        _ => {}
    }
    unknown_children(&mut element, &node.common);
    element
}

fn event_definition_element(definition: &EventDefinition) -> Element {
    let (local, attr, value): (&str, &str, Option<&str>) = match &definition.kind {
        EventDefinitionKind::Other(element) => return element.clone(),
        EventDefinitionKind::Message { message_ref } => ("messageEventDefinition", "messageRef", message_ref.as_deref()),
        EventDefinitionKind::Timer { .. } => ("timerEventDefinition", "", None),
        EventDefinitionKind::Error { error_ref } => ("errorEventDefinition", "errorRef", error_ref.as_deref()),
        EventDefinitionKind::Escalation { escalation_ref } => ("escalationEventDefinition", "escalationRef", escalation_ref.as_deref()),
        EventDefinitionKind::Signal { signal_ref } => ("signalEventDefinition", "signalRef", signal_ref.as_deref()),
        EventDefinitionKind::Conditional { .. } => ("conditionalEventDefinition", "", None),
        EventDefinitionKind::Link { name } => ("linkEventDefinition", "name", name.as_deref()),
        EventDefinitionKind::Terminate => ("terminateEventDefinition", "", None),
        EventDefinitionKind::Cancel => ("cancelEventDefinition", "", None),
        EventDefinitionKind::Compensate { activity_ref, .. } => ("compensateEventDefinition", "activityRef", activity_ref.as_deref()),
    };
    let mut element = el(local);
    set(&mut element, "id", definition.id.as_deref());
    if !attr.is_empty() {
        set(&mut element, attr, value);
    }
    if let EventDefinitionKind::Compensate { wait_for_completion, .. } = &definition.kind {
        set_flag(&mut element, "waitForCompletion", *wait_for_completion);
    }
    finish_attrs(&mut element, &definition.common);
    base_children(&mut element, &definition.common);
    match &definition.kind {
        EventDefinitionKind::Timer { kind: Some(kind), value: Some(value) } => push(&mut element, expression(kind.xml_name(), value)),
        EventDefinitionKind::Conditional { condition: Some(condition) } => push(&mut element, expression("condition", condition)),
        _ => {}
    }
    unknown_children(&mut element, &definition.common);
    element
}

fn collaboration_element(collaboration: &Collaboration) -> Element {
    let mut element = el("collaboration");
    set(&mut element, "id", Some(&collaboration.id));
    set(&mut element, "name", collaboration.name.as_deref());
    finish_attrs(&mut element, &collaboration.common);
    base_children(&mut element, &collaboration.common);
    for participant in &collaboration.participants {
        let mut child = el("participant");
        set(&mut child, "id", Some(&participant.id));
        set(&mut child, "name", participant.name.as_deref());
        set(&mut child, "processRef", participant.process_ref.as_deref());
        finish_attrs(&mut child, &participant.common);
        base_children(&mut child, &participant.common);
        unknown_children(&mut child, &participant.common);
        push(&mut element, child);
    }
    for flow in &collaboration.message_flows {
        let mut child = el("messageFlow");
        set(&mut child, "id", Some(&flow.id));
        set(&mut child, "name", flow.name.as_deref());
        set(&mut child, "sourceRef", Some(&flow.source_ref));
        set(&mut child, "targetRef", Some(&flow.target_ref));
        set(&mut child, "messageRef", flow.message_ref.as_deref());
        finish_attrs(&mut child, &flow.common);
        base_children(&mut child, &flow.common);
        unknown_children(&mut child, &flow.common);
        push(&mut element, child);
    }
    for artifact in &collaboration.artifacts {
        push(&mut element, artifact_element(artifact));
    }
    for rest in &collaboration.rest {
        push(&mut element, rest.clone());
    }
    unknown_children(&mut element, &collaboration.common);
    element
}

// ---- diagram interchange -----------------------------------------------------------------------------------------------------------

fn di(ns: &str, local: &str, hint: &str) -> Element {
    let mut element = Element::new(ns, local);
    element.name.prefix = Some(hint.to_string());
    element
}

fn bounds_element(bounds: &Bounds) -> Element {
    let mut element = di(DC, "Bounds", "dc");
    set(&mut element, "x", Some(&number(bounds.x)));
    set(&mut element, "y", Some(&number(bounds.y)));
    set(&mut element, "width", Some(&number(bounds.width)));
    set(&mut element, "height", Some(&number(bounds.height)));
    element
}

fn label_element(label: &Label) -> Element {
    let mut element = di(BPMNDI, "BPMNLabel", "bpmndi");
    set(&mut element, "labelStyle", label.label_style.as_deref());
    finish_attrs(&mut element, &label.common);
    if let Some(bounds) = &label.bounds {
        push(&mut element, bounds_element(bounds));
    }
    unknown_children(&mut element, &label.common);
    element
}

fn diagram_element(diagram: &Diagram) -> Element {
    let mut element = di(BPMNDI, "BPMNDiagram", "bpmndi");
    set(&mut element, "id", diagram.id.as_deref());
    set(&mut element, "name", diagram.name.as_deref());
    finish_attrs(&mut element, &diagram.common);
    let plane = &diagram.plane;
    let mut plane_element = di(BPMNDI, "BPMNPlane", "bpmndi");
    set(&mut plane_element, "id", plane.id.as_deref());
    set(&mut plane_element, "bpmnElement", plane.bpmn_element.as_deref());
    finish_attrs(&mut plane_element, &plane.common);
    for item in &plane.items {
        match item {
            DiItem::Shape(shape) => {
                let mut child = di(BPMNDI, "BPMNShape", "bpmndi");
                set(&mut child, "id", Some(&shape.id));
                set(&mut child, "bpmnElement", shape.bpmn_element.as_deref());
                set_flag(&mut child, "isHorizontal", shape.is_horizontal);
                set_flag(&mut child, "isExpanded", shape.is_expanded);
                set_flag(&mut child, "isMarkerVisible", shape.is_marker_visible);
                finish_attrs(&mut child, &shape.common);
                push(&mut child, bounds_element(&shape.bounds));
                if let Some(label) = &shape.label {
                    push(&mut child, label_element(label));
                }
                unknown_children(&mut child, &shape.common);
                push(&mut plane_element, child);
            }
            DiItem::Edge(edge) => {
                let mut child = di(BPMNDI, "BPMNEdge", "bpmndi");
                set(&mut child, "id", Some(&edge.id));
                set(&mut child, "bpmnElement", edge.bpmn_element.as_deref());
                set(&mut child, "sourceElement", edge.source_element.as_deref());
                set(&mut child, "targetElement", edge.target_element.as_deref());
                finish_attrs(&mut child, &edge.common);
                for point in &edge.waypoints {
                    let mut waypoint = di(DI, "waypoint", "di");
                    set(&mut waypoint, "x", Some(&number(point.x)));
                    set(&mut waypoint, "y", Some(&number(point.y)));
                    push(&mut child, waypoint);
                }
                if let Some(label) = &edge.label {
                    push(&mut child, label_element(label));
                }
                unknown_children(&mut child, &edge.common);
                push(&mut plane_element, child);
            }
            DiItem::Other(other) => push(&mut plane_element, other.clone()),
        }
    }
    push(&mut element, plane_element);
    for style in &diagram.label_styles {
        let mut child = di(BPMNDI, "BPMNLabelStyle", "bpmndi");
        set(&mut child, "id", Some(&style.id));
        finish_attrs(&mut child, &style.common);
        if let Some(font) = &style.font {
            let mut font_element = di(DC, "Font", "dc");
            set(&mut font_element, "name", font.name.as_deref());
            set(&mut font_element, "size", font.size.map(number).as_deref());
            set_flag(&mut font_element, "isBold", font.is_bold);
            set_flag(&mut font_element, "isItalic", font.is_italic);
            set_flag(&mut font_element, "isUnderline", font.is_underline);
            set_flag(&mut font_element, "isStrikeThrough", font.is_strike_through);
            push(&mut child, font_element);
        }
        unknown_children(&mut child, &style.common);
        push(&mut element, child);
    }
    unknown_children(&mut element, &diagram.common);
    element
}
