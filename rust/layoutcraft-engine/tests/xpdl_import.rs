//! Plain XPDL 2.2 files drawn as LayoutCraft pages (docs/87-xpdl.md, BP-62 slice): read-only import through `import_xpdl` and
//! through `import_bpmn` by content detection, export to `.bpmn`, and refusal of non-XPDL files.
use layoutcraft_engine::Engine;

fn fixture() -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/xpdl/minimal.xpdl")).expect("the self-authored public .xpdl fixture is in the repository")
}

#[test]
fn a_plain_xpdl_file_is_drawn_kept_in_the_bpmn_model_and_written_as_bpmn() {
    let bytes = fixture();
    let mut engine = Engine::new();
    let made = engine.import_xpdl(&bytes, "Minimal XPDL").expect("the public fixture imports");
    assert_eq!(made.pages, 1);
    assert_eq!(engine.page_count(), Some(1));
    assert!(made.shapes >= 5 && made.connectors == 2, "{made:?}");
    assert!(made.losses.iter().any(|loss| loss.contains("Performers")), "{:?}", made.losses);
    assert!(made.losses.iter().any(|loss| loss.contains("report.pdf")) && !made.losses.iter().any(|loss| loss.contains("C:\\Models")), "the attachment is reported by name only: {:?}", made.losses);
    let page = engine.document().unwrap().pages[0].clone();
    assert!(page.shapes.iter().any(|shape| shape.data.iter().any(|row| row.name == "Owner" && row.value == "Team & Co")), "the inline Owner attribute is a Shape Data row");
    assert!(page.shapes.iter().any(|shape| shape.data.iter().any(|row| row.name == "Anhang" && row.value == "report.pdf")), "the attachment is kept by file name only");
    assert!(!page.shapes.iter().any(|shape| shape.data.iter().any(|row| row.value.contains("C:\\Models") || row.value.contains("Files\\"))), "no attachment path is stored");
    let exported = engine.export_bpmn(0).expect("the imported XPDL page exports as BPMN 2.0 XML");
    let text = &exported.text;
    assert!(text.contains("<bpmn:definitions") && text.contains("Do the work") && text.contains("Fixture Pool") && text.contains("x &gt; 0"), "{}", &text[..text.len().min(500)]);
    let flow = engine.document().unwrap();
    assert!(flow.pages[0].shapes.len() >= 5);
}

#[test]
fn import_bpmn_detects_plain_xpdl_by_its_content_and_import_xpdl_refuses_other_formats() {
    let bytes = fixture();
    let mut engine = Engine::new();
    let made = engine.import_bpmn(&bytes, "XPDL by content").expect("import_bpmn routes plain XPDL by its root and namespace");
    assert_eq!(made.pages, 1);
    assert!(made.shapes >= 5 && made.connectors == 2, "{made:?}");

    let mut refused = Engine::new();
    let error = refused.import_xpdl(br#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"/>"#, "BPMN").unwrap_err();
    assert!(error.contains("BPMN 2.0 XML file"), "{error}");
    let error = refused.import_xpdl(br#"<Package xmlns="http://www.wfmc.org/2002/XPDL1.0" Id="P"/>"#, "Old").unwrap_err();
    assert!(error.contains("only XPDL 2.2"), "{error}");
    let error = refused.import_xpdl(b"not xml", "Junk").unwrap_err();
    assert!(error.contains("not well-formed"), "{error}");
}
