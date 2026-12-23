use layoutcraft_engine::Engine;

const FILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="d" targetNamespace="urn:t">
  <bpmn:process id="p">
    <bpmn:task id="t" name="Work">
      <bpmn:property id="prop" name="__targetRef_placeholder"/>
      <bpmn:dataInputAssociation id="in"><bpmn:sourceRef>order</bpmn:sourceRef><bpmn:targetRef>prop</bpmn:targetRef></bpmn:dataInputAssociation>
      <bpmn:dataOutputAssociation id="out"><bpmn:targetRef>bill</bpmn:targetRef></bpmn:dataOutputAssociation>
    </bpmn:task>
    <bpmn:dataObject id="o1"/><bpmn:dataObject id="o2"/>
    <bpmn:dataObjectReference id="order" name="Order" dataObjectRef="o1"/>
    <bpmn:dataObjectReference id="bill" name="Bill" dataObjectRef="o2"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="dg"><bpmndi:BPMNPlane id="pl" bpmnElement="p">
    <bpmndi:BPMNShape id="s1" bpmnElement="order"><dc:Bounds x="100" y="100" width="36" height="50"/></bpmndi:BPMNShape>
    <bpmndi:BPMNShape id="s2" bpmnElement="t"><dc:Bounds x="220" y="90" width="100" height="80"/></bpmndi:BPMNShape>
    <bpmndi:BPMNShape id="s3" bpmnElement="bill"><dc:Bounds x="400" y="100" width="36" height="50"/></bpmndi:BPMNShape>
    <bpmndi:BPMNEdge id="e1" bpmnElement="in"><di:waypoint x="136" y="125"/><di:waypoint x="220" y="125"/></bpmndi:BPMNEdge>
    <bpmndi:BPMNEdge id="e2" bpmnElement="out"><di:waypoint x="320" y="125"/><di:waypoint x="400" y="125"/></bpmndi:BPMNEdge>
  </bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
</bpmn:definitions>"#;

#[test]
fn data_associations_are_drawn_and_written_back_as_input_and_output() {
    let mut engine = Engine::default();
    let done = engine.import_bpmn(FILE.as_bytes(), "data").unwrap();
    assert_eq!(done.connectors, 2, "{:?}", done.losses);
    let written = engine.export_bpmn(done.page).unwrap().text;
    for part in ["dataInputAssociation id=\"in\"", "dataOutputAssociation id=\"out\"", "<bpmn:sourceRef>order</bpmn:sourceRef>", "<bpmn:targetRef>bill</bpmn:targetRef>"] {
        assert!(written.contains(part), "{part}: {written}");
    }
    assert!(!written.contains("<bpmn:association "), "not also a plain association: {written}");
    assert_eq!(written.matches("id=\"in\"").count(), 1, "{written}");
    dump("data", &written);

    // without the file it came from, the connector's direction still says which is the input
    let mut again = Engine::default();
    let back = again.import_bpmn(written.as_bytes(), "data").unwrap();
    assert_eq!(back.connectors, 2);

    // a deleted connector does not come back from the file
    let connector = engine.document().unwrap().pages[done.page].connectors[0].visio_id.clone().unwrap();
    engine.edit(done.page, 4, &connector, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let less = engine.export_bpmn(done.page).unwrap().text;
    assert_eq!(less.matches("Association id=").count(), 1, "{less}");
}

/// `tools/bpmn-schema-check.sh` validates the files written into the folder named by this variable.
fn dump(name: &str, text: &str) {
    if let Some(folder) = std::env::var_os("LAYOUTCRAFT_BPMN_DUMP") {
        std::fs::write(std::path::Path::new(&folder).join(format!("{name}.bpmn")), text).unwrap();
    }
}
