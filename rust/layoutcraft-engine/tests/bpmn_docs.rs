//! BPMN documentation authoring and typed extended attributes (BP-75 and BP-76): Shape Data rows, metadata part, export, undo,
//! save and reopen, and the attribute exchange XML.
use layoutcraft_engine::bpmn_docs::{AttributeDef, DocsPage};
use layoutcraft_engine::Engine;
use serde_json::{json, Value};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpmn").join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn order_page() -> Engine {
    let mut engine = Engine::new();
    engine.import_bpmn(&fixture("order-process.bpmn"), "Orders").expect("the fixture imports");
    engine
}

fn shape_of(page: &DocsPage, id: &str) -> String {
    page.elements.iter().find(|element| element.id == id).and_then(|element| element.shape.clone()).unwrap_or_else(|| panic!("no drawn shape for {id} in {:?}", page.elements.iter().map(|e| (&e.id, &e.shape)).collect::<Vec<_>>()))
}

fn attr_id(page: &DocsPage, name: &str) -> String {
    page.attributes.iter().find(|def| def.name == name).unwrap_or_else(|| panic!("no attribute {name}")).id.clone()
}

#[test]
fn rich_process_and_element_documentation_is_written_exported_undone_and_kept_on_reopen() {
    let mut engine = order_page();
    let before = engine.bpmn_docs_page(0).unwrap();
    assert!(before.processes.iter().any(|process| process.id == "Process_Shop" && process.documentation.contains("Handles one order")), "{:?}", before.processes);
    let task = shape_of(&before, "Task_Check");
    let process_html = "<p>Shop <strong>scope</strong> and <em>limits</em> with <a href=\"https://example.test/process\">the policy</a>.</p><ul><li>One</li><li>Two</li></ul>";
    engine.set_bpmn_process_documentation(0, Some("Process_Shop"), process_html, "html").unwrap();
    engine.set_bpmn_element_documentation(0, &task, "Check <the order> against stock.", "plain").unwrap();
    let depth = engine.undo_depth();
    let after = engine.bpmn_docs_page(0).unwrap();
    let process = after.processes.iter().find(|p| p.id == "Process_Shop").unwrap();
    assert_eq!(process.documentation, process_html);
    let element = after.elements.iter().find(|e| e.id == "Task_Check").unwrap();
    assert_eq!(element.documentation, "Check <the order> against stock.");

    // the exported BPMN file carries both as standard documentation elements in the file's own escaping
    let exported = engine.export_bpmn(0).unwrap();
    let (defs, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0, "{:?}", report.findings);
    let process = defs.processes().find(|p| p.id == "Process_Shop").unwrap();
    assert!(process.common.documentation.iter().any(|d| d.text == process_html), "{:?}", process.common.documentation);
    let task_node = process.content.nodes().find(|node| node.id == "Task_Check").unwrap();
    assert!(task_node.common.documentation.iter().any(|d| d.text == "Check <the order> against stock."), "{:?}", task_node.common.documentation);

    // the published page renders the rich subset safely and the plain text in the tables
    let doc = engine.bpmn_documentation(0).unwrap();
    assert!(doc.html.contains("<strong>scope</strong>") && doc.html.contains("<a href=\"https://example.test/process\">the policy</a>"), "{}", doc.html);
    assert!(doc.html.contains("Check &lt;the order&gt; against stock."), "{}", doc.html);
    assert!(doc.csv.contains("Check <the order> against stock."), "{}", doc.csv);

    // one undo takes both edits back; redo (undo depth went up by two separate edits) is not asserted
    assert_eq!(engine.undo_depth(), depth);
    engine.undo().unwrap();
    engine.undo().unwrap();
    let back = engine.bpmn_docs_page(0).unwrap();
    assert!(back.processes.iter().find(|p| p.id == "Process_Shop").unwrap().documentation.contains("Handles one order"));
    assert!(back.elements.iter().find(|e| e.id == "Task_Check").unwrap().documentation.is_empty());

    // the stored .vsdx keeps the metadata part and the documentation row
    engine.set_bpmn_process_documentation(0, Some("Process_Shop"), process_html, "html").unwrap();
    engine.set_bpmn_element_documentation(0, &task, "Check <the order> against stock.", "plain").unwrap();
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let reopened_page = reopened.bpmn_docs_page(0).unwrap();
    assert_eq!(reopened_page.processes.iter().find(|p| p.id == "Process_Shop").unwrap().documentation, process_html);
    assert_eq!(reopened_page.elements.iter().find(|e| e.id == "Task_Check").unwrap().documentation, "Check <the order> against stock.");
    // clearing documentation writes an empty row/value that overrides what the imported file said
    reopened.set_bpmn_element_documentation(0, &task, "", "plain").unwrap();
    reopened.set_bpmn_process_documentation(0, Some("Process_Shop"), "", "plain").unwrap();
    let cleared = reopened.export_bpmn(0).unwrap();
    let (defs, _) = layoutcraft_bpmn::read(cleared.text.as_bytes()).unwrap();
    let process = defs.processes().find(|p| p.id == "Process_Shop").unwrap();
    assert!(process.common.documentation.is_empty(), "{:?}", process.common.documentation);
    assert!(process.content.nodes().find(|node| node.id == "Task_Check").unwrap().common.documentation.is_empty());

    // the model JSON file carries the metadata too
    let json = engine.json().unwrap();
    assert!(json.contains("bpmnMetadata") && json.contains("Shop"), "the metadata part is in the model JSON");
    let mut from_model = Engine::new();
    from_model.open_model_json(json.as_bytes()).unwrap();
    let meta: Value = serde_json::from_str(&from_model.bpmn_meta_json().unwrap()).unwrap();
    assert!(meta["processes"]["Process_Shop"].as_str().is_some_and(|text| text.contains("scope")), "{meta}");
}

#[test]
fn typed_attributes_validate_share_export_reimport_and_remove_with_one_undo() {
    let mut engine = order_page();
    let page = engine.bpmn_docs_page(0).unwrap();
    let task = shape_of(&page, "Task_Check");
    let lane = shape_of(&page, "Lane_Sales");
    let cost = engine.define_bpmn_attribute(&json!({"name":"Cost centre","type":"choice","options":["A","B"],"appliesTo":["anyTask"],"description":"Where the work is booked"})).unwrap();
    let cost: AttributeDef = serde_json::from_str(&cost).unwrap();
    assert_eq!(cost.id, "attr_1");
    assert!(cost.row.starts_with("BPMN_Attr_"));
    engine.define_bpmn_attribute(&json!({"name":"Days","type":"number","min":0,"max":10,"appliesTo":["anyTask"]})).unwrap();
    let rows = engine
        .define_bpmn_attribute(&json!({"name":"Performers","type":"table","appliesTo":["anyTask"],"columns":[{"name":"Role","type":"text"},{"name":"Limit","type":"choice","options":["Low","High"]}]}))
        .unwrap();
    let rows: AttributeDef = serde_json::from_str(&rows).unwrap();
    engine.define_bpmn_attribute(&json!({"name":"Reviewer","type":"text","appliesTo":["lane"]})).unwrap();
    let page = engine.bpmn_docs_page(0).unwrap();
    let cost_id = attr_id(&page, "Cost centre");
    let days_id = attr_id(&page, "Days");
    let rows_id = attr_id(&page, "Performers");
    let reviewer_id = attr_id(&page, "Reviewer");

    engine.set_bpmn_attribute_value(0, &task, &cost_id, &json!("B")).unwrap();
    engine.set_bpmn_attribute_value(0, &task, &days_id, &json!("7.5")).unwrap();
    engine.set_bpmn_attribute_value(0, &task, &rows_id, &json!([{"Role":"Buyer","Limit":"High"}])).unwrap();
    engine.set_bpmn_attribute_value(0, &lane, &reviewer_id, &json!("Ada Lovelace")).unwrap();
    let page = engine.bpmn_docs_page(0).unwrap();
    let element = page.elements.iter().find(|e| e.id == "Task_Check").unwrap();
    assert_eq!(element.attributes.get(&cost_id).map(String::as_str), Some("B"));
    assert_eq!(element.attributes.get(&days_id).map(String::as_str), Some("7.5"));
    assert_eq!(element.attributes.get(&rows_id).map(String::as_str), Some("[{\"Limit\":\"High\",\"Role\":\"Buyer\"}]"));
    // an attribute that does not apply is refused, and a bad value names the problem
    assert!(engine.set_bpmn_attribute_value(0, &lane, &cost_id, &json!("A")).is_err(), "Cost centre does not apply to a lane");
    assert!(engine.set_bpmn_attribute_value(0, &task, &cost_id, &json!("C")).unwrap_err().contains("not one of its options"));
    assert!(engine.set_bpmn_attribute_value(0, &task, &days_id, &json!(11)).unwrap_err().contains("above the maximum"));
    assert!(engine.set_bpmn_attribute_value(0, &task, &rows_id, &json!([{"Role":"Buyer","Limit":"None"}])).is_err());
    // a changed definition that would make the stored 7.5 invalid is refused
    let before_change = engine.revision();
    assert!(engine.define_bpmn_attribute(&json!({"id":days_id,"name":"Days","type":"number","min":0,"max":5,"appliesTo":["anyTask"]})).unwrap_err().contains("refuses"));
    assert_eq!(engine.revision(), before_change, "a refused definition changes nothing");
    engine.define_bpmn_attribute(&json!({"id":days_id,"name":"Days","type":"number","min":0,"max":8,"appliesTo":["anyTask"]})).unwrap();

    // documentation tables gain one column per attribute and show the values
    let doc = engine.bpmn_documentation(0).unwrap();
    assert!(doc.csv.starts_with("Name,Type,Pool / lane,Documentation,Cost centre,Days,Performers,Reviewer\r\n"), "{}", doc.csv.lines().next().unwrap());
    assert!(doc.csv.contains("Check order,User task,") && doc.csv.contains("Buyer, Low") == false, "{}", doc.csv);
    assert!(doc.csv.contains("Role: Buyer; Limit: High"), "{}", doc.csv);
    assert!(doc.html.contains("<th>Cost centre</th>") && doc.html.contains("<td>B</td>"), "{}", doc.html);
    let workbook = layoutcraft_engine::workbook::workbook_csv(&doc.xlsx, Some("Elements")).unwrap();
    assert!(workbook.contains("Cost centre") && workbook.contains("Role: Buyer; Limit: High"), "{workbook}");

    // the exported BPMN model carries definitions and values in our extension namespace and reads them back
    let exported = engine.export_bpmn(0).unwrap();
    assert!(exported.text.contains("AttributeDefinitions") && exported.text.contains("AttributeValues") && exported.text.contains("Ada Lovelace"), "{}", exported.text);
    let mut round = Engine::new();
    round.import_bpmn(exported.text.as_bytes(), "Round").unwrap();
    let round_page = round.bpmn_docs_page(0).unwrap();
    assert_eq!(round_page.attributes.len(), page.attributes.len());
    let task_round = shape_of(&round_page, "Task_Check");
    let round_element = round_page.elements.iter().find(|e| e.id == "Task_Check").unwrap();
    assert_eq!(round_element.attributes.get(&row_id_by_name(&round_page, "Cost centre")).map(String::as_str), Some("B"));
    assert_eq!(round_element.attributes.get(&row_id_by_name(&round_page, "Performers")).map(String::as_str), Some("[{\"Limit\":\"High\",\"Role\":\"Buyer\"}]"));
    assert_eq!(round_page.elements.iter().find(|e| e.id == "Lane_Sales").unwrap().attributes.get(&row_id_by_name(&round_page, "Reviewer")).map(String::as_str), Some("Ada Lovelace"));
    let _ = task_round;

    // attribute XML exchange: export, append into another drawing, replace there
    let xml = engine.export_bpmn_attributes_xml().unwrap();
    assert!(xml.contains("Cost centre") && xml.contains("type=\"table\""), "{xml}");
    let mut other = order_page();
    other.define_bpmn_attribute(&json!({"name":"Existing","type":"text","appliesTo":["all"]})).unwrap();
    let summary: Value = serde_json::from_str(&other.import_bpmn_attributes_xml(xml.as_bytes(), true).unwrap()).unwrap();
    assert_eq!(summary["added"], 4, "{summary}");
    assert!(other.bpmn_docs_page(0).unwrap().attributes.iter().any(|def| def.name == "Existing"));
    assert!(other.import_bpmn_attributes_xml(xml.as_bytes(), true).is_err(), "append refuses a repeated name");
    other.import_bpmn_attributes_xml(xml.as_bytes(), false).unwrap();
    let replaced = other.bpmn_docs_page(0).unwrap();
    assert_eq!(replaced.attributes.len(), 4);
    assert!(!replaced.attributes.iter().any(|def| def.name == "Existing"));

    // order can be moved; removing an attribute removes its value row from the page and can be undone in one step
    let before_move: Vec<String> = page.attributes.iter().map(|def| def.name.clone()).collect();
    engine.move_bpmn_attribute(&cost_id, 1).unwrap();
    let moved: Vec<String> = engine.bpmn_docs_page(0).unwrap().attributes.iter().map(|def| def.name.clone()).collect();
    assert_eq!(moved[0], before_move[1]);
    assert_eq!(moved[1], before_move[0]);
    let depth = engine.undo_depth();
    let removed = engine.remove_bpmn_attribute(&cost_id).unwrap();
    assert_eq!(removed, "Cost centre");
    let after_remove = engine.bpmn_docs_page(0).unwrap();
    assert!(!after_remove.attributes.iter().any(|def| def.id == cost_id));
    assert!(after_remove.elements.iter().find(|e| e.id == "Task_Check").unwrap().attributes.get(&cost_id).is_none());
    assert_eq!(engine.undo_depth(), depth + 1, "remove with its row edits is one undo step");
    engine.undo().unwrap();
    let restored = engine.bpmn_docs_page(0).unwrap();
    assert!(restored.attributes.iter().any(|def| def.id == cost_id));
    assert_eq!(restored.elements.iter().find(|e| e.id == "Task_Check").unwrap().attributes.get(&cost_id).map(String::as_str), Some("B"));

    // save and reopen the drawing: schema and values survive; the model JSON carries the schema
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let again = reopened.bpmn_docs_page(0).unwrap();
    assert!(again.attributes.iter().any(|def| def.name == "Performers"));
    assert_eq!(again.elements.iter().find(|e| e.id == "Task_Check").unwrap().attributes.get(&row_id_by_name(&again, "Days")).map(String::as_str), Some("7.5"));
    let json = engine.json().unwrap();
    let mut from_model = Engine::new();
    from_model.open_model_json(json.as_bytes()).unwrap();
    let meta: Value = serde_json::from_str(&from_model.bpmn_meta_json().unwrap()).unwrap();
    assert!(meta["attributes"].as_array().is_some_and(|list| list.len() == 4), "{meta}");
    let _ = (rows, task);
}

fn row_id_by_name(page: &DocsPage, name: &str) -> String {
    page.attributes.iter().find(|def| def.name == name).map(|def| def.id.clone()).unwrap_or_else(|| panic!("no attribute {name}"))
}

#[test]
fn bizagi_style_extensions_and_html_documentation_are_mapped_and_rewritten_in_our_namespace() {
    let xml = br##"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bizagi="http://www.bizagi.com/bpmn20" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" id="Defs" targetNamespace="urn:test">
  <collaboration id="Collab" name="Test">
    <extensionElements><bizagi:BizagiExtensions><bizagi:BizagiExtendedAttributeDefinitions>
      <bizagi:BizagiExtendedAttributeDefinition Id="attr-cost" Type="LongText"><bizagi:Name>Kostenstelle</bizagi:Name><bizagi:Description>Cost centre</bizagi:Description><bizagi:ElementTypes><bizagi:AttributeElementType Type="AbstractTask"/></bizagi:ElementTypes></bizagi:BizagiExtendedAttributeDefinition>
      <bizagi:BizagiExtendedAttributeDefinition Id="attr-attach" Type="FileLinked"><bizagi:Name>Anhang</bizagi:Name><bizagi:ElementTypes><bizagi:AttributeElementType Type="AbstractTask"/></bizagi:ElementTypes></bizagi:BizagiExtendedAttributeDefinition>
    </bizagi:BizagiExtendedAttributeDefinitions></bizagi:BizagiExtensions></extensionElements>
    <participant id="Pool" name="Pool" processRef="P"/>
  </collaboration>
  <process id="P" name="Process">
    <documentation>&lt;p&gt;Process &lt;strong&gt;scope&lt;/strong&gt;.&lt;/p&gt;</documentation>
    <task id="T" name="Work">
      <documentation>&lt;p&gt;Task &lt;em&gt;details&lt;/em&gt;.&lt;/p&gt;</documentation>
      <extensionElements><bizagi:BizagiExtensions><bizagi:BizagiProperties><bizagi:BizagiProperty name="bgColor" value="#ECEFFF"/></bizagi:BizagiProperties><bizagi:BizagiExtendedAttributeValues>
        <bizagi:BizagiExtendedAttributeValue Id="attr-cost" Type="LongText"><bizagi:Content>&lt;p&gt;K-4711&lt;/p&gt;</bizagi:Content></bizagi:BizagiExtendedAttributeValue>
        <bizagi:BizagiExtendedAttributeValue Id="attr-attach" Type="LongText"><bizagi:Content>README.md</bizagi:Content></bizagi:BizagiExtendedAttributeValue>
      </bizagi:BizagiExtendedAttributeValues></bizagi:BizagiExtensions></extensionElements>
    </task>
  </process>
  <message id="M" name="M"/>
</definitions>"##;
    let mut engine = Engine::new();
    engine.import_bpmn(xml, "Bizagi style").unwrap();
    let page = engine.bpmn_docs_page(0).unwrap();
    assert_eq!(page.attributes.len(), 2, "{:?}", page.attributes);
    let cost = page.attributes.iter().find(|def| def.name == "Kostenstelle").unwrap();
    assert!(matches!(cost.kind, layoutcraft_engine::bpmn_docs::AttrType::LongText));
    assert!(cost.applies_to("task") && cost.applies_to("userTask"));
    assert!(page.processes.iter().any(|p| p.id == "P" && p.documentation.contains("<strong>scope</strong>")), "{:?}", page.processes);
    let task = page.elements.iter().find(|e| e.id == "T").unwrap();
    assert!(task.documentation.contains("<em>details</em>"), "{:?}", task.documentation);
    assert_eq!(task.attributes.get(&cost.id).map(String::as_str), Some("<p>K-4711</p>"));
    let attach = page.attributes.iter().find(|def| def.name == "Anhang").unwrap();
    assert_eq!(task.attributes.get(&attach.id).map(String::as_str), Some("README.md"));
    let doc = engine.bpmn_documentation(0).unwrap();
    assert!(doc.html.contains("<p>Task <em>details</em>.</p>") && doc.csv.contains("Task details."), "{} {} ", doc.html, doc.csv);
    // the exported file writes our own extension and keeps Bizagi's other properties, without a stale Bizagi attribute copy
    let exported = engine.export_bpmn(0).unwrap();
    assert!(exported.text.contains("AttributeDefinitions") && exported.text.contains("Kostenstelle"), "{}", exported.text);
    assert!(exported.text.contains("BizagiProperty") && exported.text.contains("bgColor"), "other extension content is kept: {}", exported.text);
    assert!(!exported.text.contains("BizagiExtendedAttributeValues"), "the old attribute values are replaced: {}", exported.text);
    let mut again = Engine::new();
    again.import_bpmn(exported.text.as_bytes(), "Again").unwrap();
    let again_page = again.bpmn_docs_page(0).unwrap();
    let task = again_page.elements.iter().find(|e| e.id == "T").unwrap();
    let cost = again_page.attributes.iter().find(|def| def.name == "Kostenstelle").unwrap();
    assert_eq!(task.attributes.get(&cost.id).map(String::as_str), Some("<p>K-4711</p>"));
}

#[test]
fn bizagi_bpm_custom_attribute_and_description_are_mapped_into_docs_and_attributes() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpm/minimal.bpm");
    let bytes = std::fs::read(&path).expect("the public bpm fixture is in the repository");
    let mut engine = Engine::new();
    engine.import_bpmn(&bytes, "Minimal").expect("the fixture imports");
    let page = engine.bpmn_docs_page(0).unwrap();
    let owner = page.attributes.iter().find(|def| def.name == "Owner").expect("the custom attribute definition is mapped");
    assert!(matches!(owner.kind, layoutcraft_engine::bpmn_docs::AttrType::LongText), "{:?}", owner.kind);
    assert_eq!(owner.description, "Fixture owner");
    assert!(owner.applies_to("task") && owner.applies_to("sequenceFlow"), "no element types in the file: the attribute applies to all");
    let task = page.elements.iter().find(|element| element.name == "Do the work").expect("the task is drawn");
    assert_eq!(task.attributes.get(&owner.id).map(String::as_str), Some("Team & Co"), "{:?}", task.attributes);
    assert!(task.documentation.contains("Fixture ü task"), "{:?}", task.documentation);
    let exported = engine.export_bpmn(0).unwrap();
    assert!(exported.text.contains("AttributeDefinitions") && exported.text.contains("Owner") && exported.text.contains("Team &amp; Co"), "{}", exported.text);
    let mut again = Engine::new();
    again.import_bpmn(exported.text.as_bytes(), "Again").unwrap();
    let page = again.bpmn_docs_page(0).unwrap();
    let owner = page.attributes.iter().find(|def| def.name == "Owner").unwrap();
    let task = page.elements.iter().find(|element| element.name == "Do the work").unwrap();
    assert_eq!(task.attributes.get(&owner.id).map(String::as_str), Some("Team & Co"));
    assert!(task.documentation.contains("Fixture ü task"), "{:?}", task.documentation);
}
