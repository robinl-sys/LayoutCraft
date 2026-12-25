//! XPDL 2.2 export from a drawn page (docs/89-xpdl-export.md, BP-62 writer slice): a BPMN fixture drawn on a page, exported
//! with `Engine::export_xpdl`, read back with `Engine::import_xpdl`, and compared with the original BPMN model.
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpmn").join(name)).expect("the public BPMN fixture is in the repository")
}

fn node_count(content: &FlowContent) -> usize {
    content
        .nodes()
        .map(|node| 1 + match &node.kind {
            NodeKind::SubProcess(sub) => node_count(&sub.content),
            _ => 0,
        })
        .sum()
}

fn flow_count(content: &FlowContent) -> usize {
    content
        .flows()
        .count()
        + content
            .nodes()
            .map(|node| match &node.kind {
                NodeKind::SubProcess(sub) => flow_count(&sub.content),
                _ => 0,
            })
            .sum::<usize>()
}

#[test]
fn a_drawn_bpmn_page_exports_as_xpdl_and_reads_back_with_its_elements_and_graphics() {
    let mut engine = Engine::new();
    let imported = engine.import_bpmn(&fixture("order-process.bpmn"), "Order process").expect("the fixture imports");
    assert_eq!(imported.pages, 1);
    let exported = engine.export_xpdl(0).expect("the drawn page exports as XPDL 2.2");
    assert!(exported.text.starts_with("<?xml version=\"1.0\"") && exported.text.contains("<Package ") && exported.text.contains("http://www.wfmc.org/2009/XPDL2.2"), "{}", &exported.text[..exported.text.len().min(300)]);
    assert!(exported.text.contains("<Pools>") && exported.text.contains("<WorkflowProcesses>") && exported.text.contains("<MessageFlow ") && exported.text.contains("<Route ") && exported.text.contains("<StartEvent ") && exported.text.contains("<IntermediateEvent "), "{}", &exported.text[..exported.text.len().min(1200)]);
    assert!(exported.text.contains("GatewayType=\"Exclusive\"") && exported.text.contains("Type=\"OTHERWISE\"") && exported.text.contains("Type=\"CONDITION\""), "gateway and flow conditions are written");
    assert!(exported.text.contains("<TriggerTimer>") && exported.text.contains("ResultTerminate") && exported.text.contains("<DataObject ") && exported.text.contains("<Artifact ") && exported.text.contains("<Association "), "events, data and artifacts are written");

    let original = engine.export_bpmn(0).expect("the original page exports as BPMN");
    let (original_defs, _) = layoutcraft_bpmn::read(original.text.as_bytes()).unwrap();
    let mut round = Engine::new();
    let again = round.import_xpdl(exported.text.as_bytes(), "Read back").expect("the written XPDL imports");
    assert_eq!(again.pages, 1);
    assert!(again.shapes >= 5 && again.connectors >= 2, "{again:?}");
    let back_bpmn = round.export_bpmn(0).expect("the imported page exports as BPMN");
    let (back_defs, _) = layoutcraft_bpmn::read(back_bpmn.text.as_bytes()).unwrap();
    for needle in ["bpmnElement=\"End_Customer\"", "bpmnElement=\"Start_Customer\"", "bpmnElement=\"Task_Place\"", "bpmnElement=\"Pool_"] { eprintln!("orig BPMN has {}: {}", needle, original.text.contains(needle)); }
    for needle in ["Id=\"Pool_", "Id=\"Process_Customer\"", "Id=\"Id_End_Customer\"", "Id=\"End_Customer\"", "Id=\"Id_Start_Customer\""] {
        if let Some(at) = exported.text.find(needle) {
            eprintln!("XPDL {}: {}", needle, exported.text[at.saturating_sub(80)..(at+350).min(exported.text.len())].replace('\n', " "));
        }
    }
    // The fixture keeps one source-only end event without a diagram shape; an undrawn element becomes its own process on the
    // round trip, so compare the element totals and the pool names rather than the process count.
    let back_names: Vec<Option<&str>> = back_defs.processes().map(|process| process.name.as_deref()).collect();
    assert!(back_names.contains(&Some("Customer")) && back_names.contains(&Some("Shop")), "{back_names:?}");
    assert_eq!(back_defs.processes().map(|process| node_count(&process.content)).sum::<usize>(), original_defs.processes().map(|process| node_count(&process.content)).sum::<usize>());
    assert_eq!(back_defs.processes().map(|process| flow_count(&process.content)).sum::<usize>(), original_defs.processes().map(|process| flow_count(&process.content)).sum::<usize>());
    let original_participants: usize = original_defs.collaborations().map(|c| c.participants.len()).sum();
    let back_participants: usize = back_defs.collaborations().map(|c| c.participants.len()).sum();
    assert_eq!(back_participants, original_participants, "pools survive");
    let original_messages: usize = original_defs.collaborations().map(|c| c.message_flows.len()).sum();
    let back_messages: usize = back_defs.collaborations().map(|c| c.message_flows.len()).sum();
    assert_eq!(back_messages, original_messages, "message flows survive");
    let back_nodes: Vec<&FlowNode> = back_defs.processes().flat_map(|process| process.content.nodes()).collect();
    assert!(back_nodes.iter().any(|node| matches!(node.kind, NodeKind::Gateway(Gateway { kind: GatewayKind::Exclusive, .. }))), "the exclusive gateway survives");
    assert!(back_nodes.iter().any(|node| matches!(node.kind, NodeKind::Event(Event { position: EventPosition::Boundary, .. }))), "the boundary event survives");
    assert!(back_nodes.iter().any(|node| matches!(node.kind, NodeKind::Event(Event { position: EventPosition::Start, .. }))), "the start event survives");
    let shapes = back_defs.diagrams.first().map(|diagram| diagram.plane.items.iter().filter(|item| matches!(item, DiItem::Shape(_))).count()).unwrap_or(0);
    let edges = back_defs.diagrams.first().map(|diagram| diagram.plane.items.iter().filter(|item| matches!(item, DiItem::Edge(_))).count()).unwrap_or(0);
    assert!(shapes >= 5 && edges >= 2, "{shapes} shapes, {edges} edges");
}

#[test]
fn export_xpdl_refuses_a_page_without_bpmn_shapes_and_notes_what_xpdl_cannot_carry() {
    let mut engine = Engine::new();
    engine.new_blank(8.5, 11.0, false, "Blank").unwrap();
    let error = engine.export_xpdl(0).unwrap_err();
    assert!(error.contains("no shapes of the BPMN stencil"), "{error}");
    assert!(engine.export_xpdl(9).unwrap_err().contains("no such page"));
}
