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

#[test]
fn a_name_typed_as_a_reference_becomes_a_root_element() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Hand").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == "Start event message").unwrap()["id"].as_str().unwrap().to_string();
    for y in [4.0, 2.0] {
        let event = engine.stencil_drop(0, index, &master, 2.0, y).unwrap();
        let row = serde_json::json!({"name":"BPMN_Ref","label":"BPMN_Ref","value":"Order received","type":0,"invisible":true});
        engine.edit(0, 17, &format!("{event}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    }
    let written = engine.export_bpmn(0).unwrap().text;
    assert_eq!(written.matches("name=\"Order received\"").count(), 1, "one message for both events: {written}");
    assert_eq!(written.matches("messageRef=\"message_1\"").count(), 2, "{written}");
    assert!(written.contains("<bpmn:message id=\"message_1\""), "{written}");
    dump("named-reference", &written);
}

#[test]
fn the_compensation_sign_is_drawn_written_and_removed_with_its_shape() {
    let file = FILE.replace("<bpmn:task id=\"t\" name=\"Work\">", "<bpmn:task id=\"t\" name=\"Work\" isForCompensation=\"true\">");
    let mut engine = Engine::new();
    let done = engine.import_bpmn(file.as_bytes(), "comp").unwrap();
    let written = engine.export_bpmn(done.page).unwrap().text;
    assert_eq!(written.matches("isForCompensation=\"true\"").count(), 1, "{written}");
    dump("compensation", &written);

    // the shape drawn is the compensation one: a page without its source file says the same
    let mut hand = Engine::new();
    hand.new_blank(8.0, 6.0, false, "Hand").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&hand.stencil_bundled("BPMN").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = |name: &str| opened["masters"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
    hand.stencil_drop(0, index, &master("User task, compensation"), 2.0, 3.0).unwrap();
    assert!(hand.export_bpmn(0).unwrap().text.contains("isForCompensation=\"true\""));
}
