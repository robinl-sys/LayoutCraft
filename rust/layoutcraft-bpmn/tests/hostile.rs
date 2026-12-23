//! Files that are not what they say, or that are made to hurt: each is refused with a plain message and no panic.
use layoutcraft_bpmn::xml::{MAX_BYTES, MAX_DEPTH};
use layoutcraft_bpmn::{read, read_str};

fn refused(bytes: &[u8]) -> String {
    read(bytes).expect_err("must be refused").to_string()
}

#[test]
fn a_dtd_is_refused_so_no_entity_can_expand() {
    let bomb = r#"<?xml version="1.0"?>
<!DOCTYPE lolz [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" name="&b;"/>"#;
    assert!(refused(bomb.as_bytes()).contains("DOCTYPE"));
}

#[test]
fn a_file_that_is_not_bpmn_says_what_it_is_instead() {
    let message = refused(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#);
    assert!(message.contains("not a BPMN 2.0 file") && message.contains("svg"), "{message}");
    assert!(refused(b"<definitions/>").contains("not a BPMN 2.0 file"));
    assert!(refused(b"not xml at all").contains("not well-formed"));
    assert!(refused(b"").contains("not well-formed"));
}

#[test]
fn deep_nesting_is_refused() {
    let depth = MAX_DEPTH + 40;
    let mut text = String::from(r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t"><process id="p">"#);
    for _ in 0..depth {
        text.push_str("<x>");
    }
    for _ in 0..depth {
        text.push_str("</x>");
    }
    text.push_str("</process></definitions>");
    let message = read_str(&text).expect_err("too deep").to_string();
    assert!(message.contains("nested"), "{message}");
}

#[test]
fn a_file_over_the_size_limit_is_refused_before_it_is_parsed() {
    let message = refused(&vec![b' '; MAX_BYTES + 1]);
    assert!(message.contains("MB"), "{message}");
}

#[test]
fn encodings_are_read_as_declared_and_unknown_ones_are_refused() {
    let latin1 = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\" name=\"Caf\xe9\"/>";
    let (defs, _) = read(latin1).expect("latin-1 reads");
    assert_eq!(defs.name.as_deref(), Some("Caf\u{e9}"));
    let cp1252 = b"<?xml version=\"1.0\" encoding=\"windows-1252\"?>\n<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\" name=\"\x80 5\"/>";
    assert_eq!(read(cp1252).expect("1252 reads").0.name.as_deref(), Some("\u{20ac} 5"));
    let text = "<?xml version=\"1.0\"?><definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\" name=\"\u{e9}\u{4e2d}\"/>";
    let mut utf16 = vec![0xFF, 0xFE];
    utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(read(&utf16).expect("utf-16 reads").0.name.as_deref(), Some("\u{e9}\u{4e2d}"));
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend(text.as_bytes());
    assert!(read(&bom).is_ok());
    assert!(refused(b"<?xml version=\"1.0\" encoding=\"EBCDIC\"?><definitions/>").contains("EBCDIC"));
    assert!(refused(b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><definitions name=\"\xff\xfe\"/>").contains("UTF-8"));
}

#[test]
fn numbers_that_are_not_numbers_do_not_poison_the_diagram() {
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" targetNamespace="urn:t">
  <process id="p"><task id="t"/></process>
  <bpmndi:BPMNDiagram id="d"><bpmndi:BPMNPlane bpmnElement="p"><bpmndi:BPMNShape id="s" bpmnElement="t"><dc:Bounds x="NaN" y="inf" width="1e400" height="oops"/></bpmndi:BPMNShape></bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
</definitions>"#;
    let (defs, report) = read_str(source).expect("reads");
    assert!(report.findings.iter().any(|finding| finding.message.contains("not a number")));
    let shape = defs.diagrams[0].plane.items.iter().find_map(|item| if let layoutcraft_bpmn::model::DiItem::Shape(shape) = item { Some(shape) } else { None }).expect("the shape");
    assert!(shape.bounds.x.is_finite() && shape.bounds.y.is_finite() && shape.bounds.width.is_finite() && shape.bounds.height.is_finite());
}

#[test]
fn coordinates_far_beyond_any_diagram_are_not_kept() {
    let source = r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" targetNamespace="urn:t">
  <process id="p"><task id="t"/></process>
  <bpmndi:BPMNDiagram id="d"><bpmndi:BPMNPlane bpmnElement="p"><bpmndi:BPMNShape id="s" bpmnElement="t"><dc:Bounds x="1e300" y="-9e12" width="5e9" height="80"/></bpmndi:BPMNShape></bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
</definitions>"#;
    let (defs, report) = read(source.as_bytes()).expect("the file is still read");
    let layoutcraft_bpmn::model::DiItem::Shape(shape) = &defs.diagrams[0].plane.items[0] else { panic!("a shape") };
    let bounds = shape.bounds;
    assert!([bounds.x, bounds.y, bounds.width].iter().all(|value| *value == 0.0), "{bounds:?}");
    assert_eq!(bounds.height, 80.0, "an ordinary value stays");
    assert!(format!("{report:?}").contains("beyond"), "the person is told: {report:?}");
}
