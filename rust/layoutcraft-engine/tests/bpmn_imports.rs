//! A BPMN file that imports another (`definitions` `import`): the imported content is drawn and written with the rest.
use layoutcraft_engine::Engine;

const MAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:lib="urn:layoutcraft:lib" targetNamespace="urn:layoutcraft:main">
  <bpmn:import importType="http://www.omg.org/spec/BPMN/20100524/MODEL" location="parts/pay.bpmn" namespace="urn:layoutcraft:lib"/>
  <bpmn:collaboration id="C"><bpmn:participant id="P" name="Payments" processRef="lib:Pay"/></bpmn:collaboration>
</bpmn:definitions>"#;

const PART: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:layoutcraft:lib">
  <bpmn:process id="Pay"><bpmn:task id="Charge" name="Charge the card"/></bpmn:process>
</bpmn:definitions>"#;

/// `tools/bpmn-schema-check.sh` validates the files written into the folder named by this variable.
fn dump(name: &str, text: &str) {
    if let Some(folder) = std::env::var_os("LAYOUTCRAFT_BPMN_DUMP") {
        std::fs::write(std::path::Path::new(&folder).join(format!("{name}.bpmn")), text).unwrap();
    }
}

#[test]
fn an_imported_process_is_drawn_in_its_pool_and_written_back() {
    let mut engine = Engine::default();
    let mut asked = Vec::new();
    let made = engine
        .import_bpmn_linked(MAIN.as_bytes(), "Main", &mut |path| {
            asked.push(path.to_string());
            Ok(PART.as_bytes().to_vec())
        })
        .unwrap();
    assert_eq!(asked, ["parts/pay.bpmn"]);
    assert!(made.losses.iter().any(|line| line.contains("parts/pay.bpmn") && line.contains("one file")), "{:?}", made.losses);
    assert!(engine.document().unwrap().pages[0].shapes.iter().any(|shape| shape.label.contains("Charge the card")), "the task of the imported process is on the page");
    let written = String::from_utf8(engine.export_bpmn(0).unwrap().text.into_bytes()).unwrap();
    assert!(written.contains("Charge the card") && !written.contains("<bpmn:import"), "one file holds both: {written}");
    dump("imported", &written);

    let mut alone = Engine::default();
    let made = alone.import_bpmn(MAIN.as_bytes(), "Main").unwrap();
    assert!(made.losses.iter().any(|line| line.contains("was not read")), "without a loader it says so: {:?}", made.losses);
}

#[test]
fn a_call_activity_links_to_the_page_that_shows_the_process_it_calls() {
    let main = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" targetNamespace="urn:layoutcraft:main">
  <bpmn:process id="Order"><bpmn:callActivity id="Call" name="Take payment" calledElement="Pay"/></bpmn:process>
  <bpmn:process id="Pay"><bpmn:task id="Charge" name="Charge the card"/></bpmn:process>
  <bpmndi:BPMNDiagram id="D1" name="Order"><bpmndi:BPMNPlane id="L1" bpmnElement="Order">
    <bpmndi:BPMNShape id="S1" bpmnElement="Call"><dc:Bounds x="100" y="100" width="100" height="80"/></bpmndi:BPMNShape>
  </bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
  <bpmndi:BPMNDiagram id="D2" name="Payment"><bpmndi:BPMNPlane id="L2" bpmnElement="Pay">
    <bpmndi:BPMNShape id="S2" bpmnElement="Charge"><dc:Bounds x="100" y="100" width="100" height="80"/></bpmndi:BPMNShape>
  </bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
</bpmn:definitions>"#;
    let mut engine = Engine::default();
    let made = engine.import_bpmn(main.as_bytes(), "Main").unwrap();
    assert_eq!(made.pages, 2, "{:?}", made.losses);
    let call = engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.label.contains("Take payment")).and_then(|shape| shape.visio_id.clone()).unwrap();
    let links = engine.hyperlinks_json(0, &call).unwrap();
    assert!(links.contains("\"subAddress\":\"Payment\""), "{links}");
}

#[test]
fn a_message_flow_to_a_black_box_pool_is_drawn_and_kept() {
    let main = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:layoutcraft:main">
  <bpmn:collaboration id="C">
    <bpmn:participant id="Us" name="Shop" processRef="Order"/>
    <bpmn:participant id="Them" name="Bank"/>
    <bpmn:messageFlow id="Ask" name="Payment request" sourceRef="Send" targetRef="Them"/>
  </bpmn:collaboration>
  <bpmn:process id="Order"><bpmn:sendTask id="Send" name="Ask the bank"/></bpmn:process>
</bpmn:definitions>"#;
    let mut engine = Engine::default();
    let made = engine.import_bpmn(main.as_bytes(), "Main").unwrap();
    assert_eq!(made.connectors, 1, "{:?}", made.losses);
    let written = engine.export_bpmn(0).unwrap();
    dump("black-box", &written.text);
    for part in ["messageFlow", "sourceRef=\"Send\"", "targetRef=\"Them\"", "name=\"Bank\""] {
        assert!(written.text.contains(part), "{part} is kept: {}", written.text);
    }
}
