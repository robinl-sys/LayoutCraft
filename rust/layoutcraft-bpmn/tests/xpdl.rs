//! Plain XPDL 2.2 reader tests (docs/87-xpdl.md, BP-62 slice): the public self-authored fixture, inline extended attributes,
//! unsupported XPDL parts in the report, and refusals of other formats in plain words.
use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::{xpdl, FindingKind};

fn fixture() -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/xpdl/minimal.xpdl")).expect("the self-authored public .xpdl fixture is in the repository")
}

#[test]
fn the_public_xpdl_fixture_reads_with_inline_attributes_and_reports_unsupported_parts() {
    let bytes = fixture();
    assert!(xpdl::looks_like_xpdl(&bytes) && !xpdl::looks_like_xpdl(b"<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\"/>"));
    let (defs, report) = xpdl::read_xpdl(&bytes).expect("the public fixture reads");
    assert_eq!(defs.diagrams.len(), 1);
    assert_eq!(defs.processes().count(), 2, "hidden default process and visible process");
    assert_eq!(defs.name.as_deref(), Some("LayoutCraft minimal XPDL fixture"));
    let visible = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    assert_eq!(visible.name.as_deref(), Some("Fixture Pool"));
    let names: Vec<&str> = visible.content.nodes().filter_map(|n| n.name.as_deref()).collect();
    assert!(names.contains(&"Do the work") && names.contains(&"Done"), "{names:?}");
    assert_eq!(visible.content.flows().count(), 2);
    let task = visible.content.nodes().find(|n| n.name.as_deref() == Some("Do the work")).unwrap();
    assert!(matches!(&task.kind, NodeKind::Task(TaskKind::User, _)));
    assert!(task.common.documentation.iter().any(|d| d.text.contains("Fixture ü task in plain XPDL")), "{:?}", task.common.documentation);
    assert!(task.common.properties.iter().any(|(name, value)| name == "Owner" && value == "Team & Co"), "{:?}", task.common.properties);
    assert!(task.common.properties.iter().any(|(name, value)| name == "Anhang" && value == "report.pdf"), "the attachment is kept by file name: {:?}", task.common.properties);
    assert!(!task.common.properties.iter().any(|(_, value)| value.contains("C:\\Models") || value.contains("Files")), "the attachment source path is never stored: {:?}", task.common.properties);
    let conditioned = visible.content.flows().find(|flow| flow.condition.is_some()).expect("the conditional flow");
    assert_eq!(conditioned.condition.as_ref().map(|condition| condition.text.as_str()), Some("x > 0"));
    assert!(visible.content.lane_sets.iter().any(|set| set.lanes.iter().any(|lane| lane.name.as_deref() == Some("Lane A"))), "the lane is kept");
    let shapes = defs.diagrams[0].plane.items.iter().filter(|item| matches!(item, DiItem::Shape(_))).count();
    let edges = defs.diagrams[0].plane.items.iter().filter(|item| matches!(item, DiItem::Edge(_))).count();
    assert!(shapes >= 5 && edges >= 2, "pool, lane and three nodes with two edges: {shapes} shapes, {edges} edges");

    let messages: Vec<&str> = report.findings.iter().map(|finding| finding.message.as_str()).collect();
    for needle in [
        "hidden default pool",
        "attachment extended attribute",
        "report.pdf",
        "RuntimeProperties",
        "Performers",
        "Deadline",
        "SimulationInformation",
        "Applications",
        "TypeDeclarations",
        "ExternalPackages",
        "participant definition",
        "LayoutCraft fixture",
    ] {
        assert!(messages.iter().any(|message| message.contains(needle)), "missing report note {needle:?}: {messages:?}");
    }
    assert_eq!(report.count(FindingKind::Dangling), 0);
    assert_eq!(report.count(FindingKind::Repaired), 0);
}

#[test]
fn xpdl_reader_refuses_other_formats_and_hostile_input_in_words() {
    let bpmn = xpdl::read_xpdl(br#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"/>"#).unwrap_err().to_string();
    assert!(bpmn.contains("BPMN 2.0 XML file") && bpmn.contains(".bpmn"), "{bpmn}");
    let old = xpdl::read_xpdl(br#"<Package xmlns="http://www.wfmc.org/2002/XPDL1.0" Id="P"/>"#).unwrap_err().to_string();
    assert!(old.contains("only XPDL 2.2") && old.contains("2002/XPDL1.0"), "{old}");
    let wrong = xpdl::read_xpdl(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).unwrap_err().to_string();
    assert!(wrong.contains("not an XPDL 2.2 file") && wrong.contains("svg"), "{wrong}");
    let zipped = xpdl::read_xpdl(&[0x50, 0x4B, 0x03, 0x04]).unwrap_err().to_string();
    assert!(zipped.contains(".bpm archive"), "{zipped}");
    let dtd = xpdl::read_xpdl(br#"<?xml version="1.0"?><!DOCTYPE lolz><Package xmlns="http://www.wfmc.org/2009/XPDL2.2"/>"#).unwrap_err().to_string();
    assert!(dtd.contains("DOCTYPE"), "{dtd}");
    assert!(xpdl::read_xpdl(b"not xml at all").unwrap_err().to_string().contains("not well-formed"));
    assert!(xpdl::read_xpdl(br#"<Package xmlns="http://www.wfmc.org/2009/XPDL2.2">"#).is_err(), "truncated XML is refused");
}

#[test]
fn the_xpdl_writer_writes_a_package_that_reads_back_with_pools_lanes_activities_conditions_and_graphics() {
    let bytes = fixture();
    let (defs, _) = xpdl::read_xpdl(&bytes).unwrap();
    let (text, notes) = xpdl::write_xpdl(&defs).expect("the model writes as XPDL");
    assert!(text.starts_with("<?xml version=\"1.0\"") && text.contains("<Package ") && text.contains("xmlns=\"http://www.wfmc.org/2009/XPDL2.2\""), "{}", &text[..text.len().min(400)]);
    assert!(text.contains("<XPDLVersion>2.2</XPDLVersion>") && text.contains("<Pool ") && text.contains("<Lane ") && text.contains("<Transition "), "{}", &text[..text.len().min(800)]);
    assert!(text.contains("View=\"COLLAPSED\"") || text.contains("<Activity "), "activities are written");
    assert!(notes.is_empty(), "{notes:?}");
    let (again, report) = xpdl::read_xpdl(text.as_bytes()).expect("the written XPDL reads back");
    assert_eq!(again.diagrams.len(), 1);
    assert_eq!(again.processes().count(), defs.processes().count());
    let visible = again.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    let names: Vec<&str> = visible.content.nodes().filter_map(|n| n.name.as_deref()).collect();
    assert!(names.contains(&"Do the work") && names.contains(&"Done"), "{names:?}");
    assert_eq!(visible.content.flows().count(), 2);
    let flow = visible.content.flows().find(|flow| flow.condition.is_some()).expect("the condition survives");
    assert_eq!(flow.condition.as_ref().map(|condition| condition.text.as_str()), Some("x > 0"));
    assert!(visible.content.lane_sets.iter().any(|set| set.lanes.iter().any(|lane| lane.name.as_deref() == Some("Lane A"))), "the lane survives");
    let task = visible.content.nodes().find(|n| n.name.as_deref() == Some("Do the work")).unwrap();
    assert!(task.common.documentation.iter().any(|doc| doc.text.contains("Fixture ü task in plain XPDL")), "{:?}", task.common.documentation);
    assert!(task.common.properties.iter().any(|(name, value)| name == "Owner" && value == "Team & Co"), "{:?}", task.common.properties);
    assert!(task.common.properties.iter().any(|(name, value)| name == "Anhang" && value == "report.pdf"), "{:?}", task.common.properties);
    let shapes = again.diagrams[0].plane.items.iter().filter(|item| matches!(item, DiItem::Shape(_))).count();
    let edges = again.diagrams[0].plane.items.iter().filter(|item| matches!(item, DiItem::Edge(_))).count();
    assert!(shapes >= 5 && edges >= 2, "{shapes} shapes, {edges} edges");
    assert_eq!(report.count(FindingKind::Dangling), 0);
    assert_eq!(report.count(FindingKind::Repaired), 0);
    assert!(xpdl::write_xpdl(&Definitions::default()).is_err(), "a model without a process is refused");
}

#[test]
fn an_xpdl_version_note_is_reported_when_the_package_header_disagrees_with_the_namespace() {
    let legacy = br#"<Package xmlns="http://www.wfmc.org/2009/XPDL2.2" Id="P" Name="Version note"><PackageHeader><XPDLVersion>2.1</XPDLVersion></PackageHeader></Package>"#;
    let (_, report) = xpdl::read_xpdl(legacy).expect("the 2.2 namespace is read");
    assert!(report.findings.iter().any(|finding| finding.message.contains("XPDLVersion \"2.1\"")), "{report:?}");
}
