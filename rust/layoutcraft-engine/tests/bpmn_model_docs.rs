//! Model-wide BPMN documentation (BP-60/BP-80 slice): page selection and order, one interactive HTML document with process list,
//! search, element anchors and deep links, one Word document with a section per page, and CSV/XLSX elements tables with a Page column.
use std::io::Read;

use layoutcraft_engine::bpmn_docs::AttributeDef;
use layoutcraft_engine::bpmn_model_docs::{BpmnModelDocFormat, BpmnModelDocOptions, BpmnModelDocStyle};
use layoutcraft_engine::Engine;
use serde_json::json;

const TWO_PAGES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="Defs" targetNamespace="https://layoutcraft.invalid/tests/modeldocs">
  <bpmn:process id="Process_Order" name="Order process">
    <bpmn:startEvent id="Start_Order" name="Start"/><bpmn:userTask id="Task_Check" name="Check order"/><bpmn:endEvent id="End_Order" name="End"/>
    <bpmn:sequenceFlow id="F_Order_1" sourceRef="Start_Order" targetRef="Task_Check"/><bpmn:sequenceFlow id="F_Order_2" sourceRef="Task_Check" targetRef="End_Order"/>
  </bpmn:process>
  <bpmn:process id="Process_Ship" name="Ship process">
    <bpmn:startEvent id="Start_Ship" name="Start"/><bpmn:serviceTask id="Task_Ship" name="Ship goods"/><bpmn:endEvent id="End_Ship" name="End"/>
    <bpmn:sequenceFlow id="F_Ship_1" sourceRef="Start_Ship" targetRef="Task_Ship"/><bpmn:sequenceFlow id="F_Ship_2" sourceRef="Task_Ship" targetRef="End_Ship"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="D1" name="Order page">
    <bpmndi:BPMNPlane id="Plane1" bpmnElement="Process_Order">
      <bpmndi:BPMNShape id="Sh_Start_Order" bpmnElement="Start_Order"><dc:Bounds x="40" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_Task_Check" bpmnElement="Task_Check"><dc:Bounds x="120" y="20" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_End_Order" bpmnElement="End_Order"><dc:Bounds x="260" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Ed_F_Order_1" bpmnElement="F_Order_1"><di:waypoint x="76" y="58"/><di:waypoint x="120" y="60"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_F_Order_2" bpmnElement="F_Order_2"><di:waypoint x="220" y="60"/><di:waypoint x="260" y="58"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
  <bpmndi:BPMNDiagram id="D2" name="Ship page">
    <bpmndi:BPMNPlane id="Plane2" bpmnElement="Process_Ship">
      <bpmndi:BPMNShape id="Sh_Start_Ship" bpmnElement="Start_Ship"><dc:Bounds x="40" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_Task_Ship" bpmnElement="Task_Ship"><dc:Bounds x="120" y="20" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Sh_End_Ship" bpmnElement="End_Ship"><dc:Bounds x="260" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Ed_F_Ship_1" bpmnElement="F_Ship_1"><di:waypoint x="76" y="58"/><di:waypoint x="120" y="60"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Ed_F_Ship_2" bpmnElement="F_Ship_2"><di:waypoint x="220" y="60"/><di:waypoint x="260" y="58"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>"#;

fn shape(engine: &Engine, page: usize, bpmn_id: &str) -> String {
    engine.document().unwrap().pages[page]
        .shapes
        .iter()
        .find(|item| item.data.iter().any(|row| row.name == "BPMN_Id" && row.value == bpmn_id) && !item.data.iter().any(|row| row.name == "BPMN_LabelOf"))
        .and_then(|item| item.visio_id.clone())
        .unwrap_or_else(|| panic!("{bpmn_id} is drawn on page {page}"))
}

fn model_engine() -> Engine {
    let mut engine = Engine::new();
    engine.import_bpmn(TWO_PAGES.as_bytes(), "Model").unwrap();
    let order_task = shape(&engine, 0, "Task_Check");
    let ship_task = shape(&engine, 1, "Task_Ship");
    engine.set_bpmn_process_documentation(0, Some("Process_Order"), "Handles <strong>orders</strong>.", "html").unwrap();
    engine.set_bpmn_process_documentation(1, Some("Process_Ship"), "Ships goods.", "plain").unwrap();
    engine.set_bpmn_element_documentation(0, &order_task, "Check <the order> before packing.", "plain").unwrap();
    engine.set_bpmn_element_documentation(1, &ship_task, "Ship the packed goods.", "plain").unwrap();
    let cost: AttributeDef = serde_json::from_str(&engine.define_bpmn_attribute(&json!({"name":"Cost centre","type":"choice","options":["A","B"],"appliesTo":["anyTask"]})).unwrap()).unwrap();
    engine.set_bpmn_attribute_value(0, &order_task, &cost.id, &json!("B")).unwrap();
    let buyer = serde_json::from_str::<serde_json::Value>(&engine.define_bpmn_performer(&json!({"name":"Buyer","kind":"role"})).unwrap()).unwrap();
    let warehouse = serde_json::from_str::<serde_json::Value>(&engine.define_bpmn_performer(&json!({"name":"Warehouse","kind":"entity"})).unwrap()).unwrap();
    engine.set_bpmn_process_performers(0, Some("Process_Order"), &[buyer["id"].as_str().unwrap().to_string()]).unwrap();
    engine.set_bpmn_element_performers(0, &order_task, &[buyer["id"].as_str().unwrap().to_string()]).unwrap();
    engine.set_bpmn_process_performers(1, Some("Process_Ship"), &[warehouse["id"].as_str().unwrap().to_string()]).unwrap();
    engine.set_bpmn_element_performers(1, &ship_task, &[warehouse["id"].as_str().unwrap().to_string()]).unwrap();
    engine
}

fn unzip_text(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip package");
    let mut file = archive.by_name(name).unwrap_or_else(|_| panic!("the package has {name}"));
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    text
}

fn unzip_names(bytes: &[u8]) -> Vec<String> {
    let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip package");
    archive.file_names().filter_map(Result::ok).map(|name| name.into_owned()).collect()
}

#[test]
fn model_wide_html_csv_and_xlsx_cover_selected_pages_in_order_with_search_and_deep_links() {
    let engine = model_engine();
    let doc = engine.bpmn_model_documentation(None, Some("Order & Ship <Model>")).unwrap();
    assert_eq!(doc.pages, ["Order page", "Ship page"]);
    assert!(doc.html.contains("<h1>Order &amp; Ship &lt;Model&gt;</h1>"));
    assert!(doc.html.contains("id=\"doc-search\"") && doc.html.contains("addEventListener('input'"), "search box and filter script");
    assert!(doc.html.contains("<nav class=\"process-list\"") && doc.html.contains("href=\"#page-1\"") && doc.html.contains("href=\"#page-2\""));
    assert!(doc.html.contains("id=\"page-1\"") && doc.html.contains("id=\"page-2\""));
    assert!(doc.html.contains("class=\"element\" id=\"page-1-el-Task_Check-"), "element anchors carry page and element id");
    assert!(doc.html.contains("data-search=") && doc.html.contains("Search"), "rows and processes are searchable");
    assert!(doc.html.contains("Check &lt;the order&gt; before packing."), "plain documentation is escaped");
    assert!(doc.html.contains("Handles <strong>orders</strong>."), "safe rich documentation stays rich");
    assert!(doc.html.contains("<th>Performers</th>") && doc.html.contains("Buyer (Role)") && doc.html.contains("Warehouse (Entity)"));
    assert!(doc.html.contains("<th>Cost centre</th>"));
    assert!(doc.html.contains("Ship the packed goods.") && doc.html.contains("Ships goods."));
    let order_page = doc.html.find("id=\"page-1\"").unwrap();
    let ship_page = doc.html.find("id=\"page-2\"").unwrap();
    assert!(order_page < ship_page);
    assert!(doc.html.find("Order page").unwrap() < doc.html.find("Ship page").unwrap());

    // a different selection and order
    let reversed = engine.bpmn_model_documentation(Some(&[1, 0]), Some("Reversed")).unwrap();
    assert_eq!(reversed.pages, ["Ship page", "Order page"]);
    assert!(reversed.html.find("id=\"page-1\"").unwrap() < reversed.html.find("id=\"page-2\"").unwrap());
    assert!(reversed.html[reversed.html.find("id=\"page-1\"").unwrap()..reversed.html.find("id=\"page-2\"").unwrap()].contains("Ship the packed goods."));
    let only_ship = engine.bpmn_model_documentation(Some(&[1]), None).unwrap();
    assert_eq!(only_ship.pages, ["Ship page"]);
    assert!(!only_ship.html.contains("Check &lt;the order&gt;"));

    // built-in styles: the classic style changes the CSS look but keeps the content and selection rules
    let classic = engine.bpmn_model_documentation_with_style(Some(&[0]), Some("Classic"), "classic").unwrap();
    assert!(classic.html.contains("font-family:Georgia") && classic.html.contains("Order page") && classic.html.contains("id=\"doc-search\""));
    assert!(!doc.html.contains("font-family:Georgia"));
    assert!(engine.bpmn_model_documentation_with_style(None, None, "neon").unwrap_err().contains("unknown documentation style"));
    assert!(engine.bpmn_model_documentation_docx_with_style(None, None, "neon").is_err());

    // CSV: a Page column first, both pages' rows in the chosen order
    assert!(doc.csv.starts_with("Page,Name,Type,Pool / lane,Documentation,Performers,Cost centre\r\n"), "{}", doc.csv.lines().next().unwrap());
    let order_row = doc.csv.lines().find(|line| line.starts_with("Order page,Check order,")).expect("the order task row");
    assert!(order_row.contains("Check <the order> before packing.") && order_row.contains("Buyer (Role)") && order_row.contains(",B"), "{order_row}");
    let ship_row = doc.csv.lines().find(|line| line.starts_with("Ship page,Ship goods,")).expect("the ship task row");
    assert!(ship_row.contains("Ship the packed goods.") && ship_row.contains("Warehouse (Entity)"));
    assert!(reversed.csv.find("Ship page,Ship goods,").unwrap() < reversed.csv.find("Order page,Check order,").unwrap());

    // XLSX: one sheet "Elements" with the same rows and a Page column
    assert!(doc.xlsx.starts_with(b"PK"));
    let sheet = unzip_text(&doc.xlsx, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(">Page</t>") && sheet.contains(">Order page</t>") && sheet.contains(">Ship page</t>"));
    assert!(sheet.contains(">Check order</t>") && sheet.contains(">Buyer (Role)</t>") && sheet.contains(">Cost centre</t>"));
}

#[test]
fn model_wide_word_document_has_one_section_and_picture_per_selected_page() {
    let engine = model_engine();
    let bytes = engine.bpmn_model_documentation_docx(Some(&[1, 0]), Some("Model & Report")).unwrap();
    assert!(bytes.starts_with(b"PK"));
    let names = unzip_names(&bytes);
    assert!(names.contains(&"word/media/diagram1.png".to_string()) && names.contains(&"word/media/diagram2.png".to_string()), "{names:?}");
    let document = unzip_text(&bytes, "word/document.xml");
    assert!(document.contains("Model &amp; Report"));
    assert!(document.contains("Ship page") && document.contains("Order page"));
    let ship_at = document.find("Ship page").unwrap();
    let order_at = document.find("Order page").unwrap();
    assert!(ship_at < order_at, "the selected order is kept in the Word document");
    assert!(document.contains("Buyer (Role)") && document.contains("Cost centre") && document.contains("Ship the packed goods."));
    assert!(document.contains("rId3"), "the second page picture has its own relationship");
    let rels = unzip_text(&bytes, "word/_rels/document.xml.rels");
    assert!(rels.contains("media/diagram1.png") && rels.contains("media/diagram2.png"));
    let classic = engine.bpmn_model_documentation_docx_with_style(Some(&[0]), Some("Classic"), "classic").unwrap();
    let classic_document = unzip_text(&classic, "word/document.xml");
    let classic_styles = unzip_text(&classic, "word/styles.xml");
    assert!(classic_document.contains("Classic") && classic_styles.contains("Georgia") && classic_styles.contains("12355B"));
    let default_styles = unzip_text(&engine.bpmn_model_documentation_docx(Some(&[0]), None).unwrap(), "word/styles.xml");
    assert!(!default_styles.contains("Georgia"));
    let only_order = engine.bpmn_model_documentation_docx(Some(&[0]), None).unwrap();
    let only_document = unzip_text(&only_order, "word/document.xml");
    assert!(only_document.contains("Order page") && !only_document.contains("Ship page"));
}

#[test]
fn model_wide_pdf_has_cover_sections_images_tables_glossary_and_styles() {
    let engine = model_engine();
    let bytes = engine.bpmn_model_documentation_pdf(Some(&[1, 0]), Some("Model & Report")).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"), "a PDF file");
    let text = String::from_utf8_lossy(&bytes).to_string();
    assert!(text.contains("/Title (Model & Report)") && text.contains("(Model & Report) Tj"), "title in info and on the cover");
    assert!(text.contains("(Processes) Tj") && text.contains("(Glossary) Tj") && text.contains("(Diagram) Tj") && text.contains("(Elements) Tj"));
    let ship = text.find("(Ship page) Tj").expect("the ship section heading");
    let order = text.find("(Order page) Tj").expect("the order section heading");
    assert!(ship < order, "the selected page order is kept in the PDF");
    assert!(text.contains("(Performers) Tj") && text.contains("(Cost centre) Tj"), "table headers include performers and attributes");
    assert!(text.contains("Buyer \\(Role\\)") && text.contains("Ship the packed goods.") && text.contains("Ships goods."), "rows carry performers, documentation and processes");
    assert!(text.contains("/Subtype /Image") && text.contains("/Filter /FlateDecode"), "each diagram is an embedded Flate picture");
    assert!(text.contains("/BaseFont /Helvetica") && !text.contains("/BaseFont /Times-Roman"), "the default style uses Helvetica only");
    let count_start = text.find("/Count ").expect("pages count") + "/Count ".len();
    let count: usize = text[count_start..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
    assert!(count >= 4, "cover, two page sections and the glossary take several pages: {count}");
    assert!(text.contains(&format!("(Page 1 of {count}) Tj")) && text.contains(&format!("(Page {count} of {count}) Tj")), "page numbers in the footer");
    assert!(engine.bpmn_model_documentation_pdf(Some(&[]), None).is_err());
    assert!(engine.bpmn_model_documentation_pdf(Some(&[9]), None).is_err());

    let classic = engine.bpmn_model_documentation_pdf_with_style(Some(&[0]), Some("Classic"), "classic").unwrap();
    let classic_text = String::from_utf8_lossy(&classic).to_string();
    assert!(classic_text.contains("(Classic) Tj") && classic_text.contains("(Order page) Tj") && !classic_text.contains("(Ship page) Tj"));
    assert!(classic_text.contains("/BaseFont /Times-Roman") && classic_text.contains("/BaseFont /Times-Bold"), "classic uses the Times fonts");
    assert!(classic_text.contains("0.071 0.208 0.357 rg"), "classic headings are deep blue");
    assert!(!classic_text.contains("Ship the packed goods."), "only the selected page is in the PDF");
    assert!(engine.bpmn_model_documentation_pdf_with_style(None, None, "neon").unwrap_err().contains("unknown documentation style"));
}

#[test]
fn model_wide_pdf_paginates_a_long_elements_table_and_repeats_its_header() {
    let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" id="DefsMany" targetNamespace="https://layoutcraft.invalid/tests/many">
  <bpmn:process id="Process_Many" name="Many tasks">"#);
    for i in 1..=30 {
        xml.push_str(&format!("<bpmn:task id=\"Task_{i}\" name=\"Task {i}\"/>"));
    }
    for i in 1..30 {
        xml.push_str(&format!("<bpmn:sequenceFlow id=\"F_{i}\" sourceRef=\"Task_{i}\" targetRef=\"Task_{}\"/>", i + 1));
    }
    xml.push_str("</bpmn:process><bpmndi:BPMNDiagram id=\"DMany\" name=\"Many page\"><bpmndi:BPMNPlane id=\"PlaneMany\" bpmnElement=\"Process_Many\">");
    for i in 1..=30 {
        let x = ((i - 1) % 5) * 120 + 20;
        let y = ((i - 1) / 5) * 100 + 20;
        xml.push_str(&format!("<bpmndi:BPMNShape id=\"Sh_Task_{i}\" bpmnElement=\"Task_{i}\"><dc:Bounds x=\"{x}\" y=\"{y}\" width=\"100\" height=\"80\"/></bpmndi:BPMNShape>"));
    }
    for i in 1..30 {
        let (x1, y1) = (((i - 1) % 5) * 120 + 120, ((i - 1) / 5) * 100 + 60);
        let (x2, y2) = ((i % 5) * 120 + 20, (i / 5) * 100 + 60);
        xml.push_str(&format!("<bpmndi:BPMNEdge id=\"Ed_F_{i}\" bpmnElement=\"F_{i}\"><di:waypoint x=\"{x1}\" y=\"{y1}\"/><di:waypoint x=\"{x2}\" y=\"{y2}\"/></bpmndi:BPMNEdge>"));
    }
    xml.push_str("</bpmndi:BPMNPlane></bpmndi:BPMNDiagram></bpmn:definitions>");
    let mut engine = Engine::new();
    engine.import_bpmn(xml.as_bytes(), "Many").unwrap();
    let bytes = engine.bpmn_model_documentation_pdf(None, Some("Many pages")).unwrap();
    let text = String::from_utf8_lossy(&bytes).to_string();
    let count_start = text.find("/Count ").unwrap() + "/Count ".len();
    let count: usize = text[count_start..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
    assert!(count >= 5, "the long table takes more than one page: {count}");
    assert!(text.matches("(Name) Tj").count() >= 2, "the table header is repeated on the continuation page");
    assert!(text.contains("(Task 1) Tj") && text.contains("(Task 30) Tj"), "the first and last rows are present");
    assert!(text.contains(&format!("(Page {count} of {count}) Tj")), "footer page numbering reaches the last page");
}

#[test]
fn model_wide_documentation_selects_elements_per_page_across_html_word_pdf_and_tables() {
    let engine = model_engine();
    let choices = engine.bpmn_model_documentation_elements(0).unwrap();
    assert!(choices.iter().any(|element| element.id == "Task_Check" && element.name == "Check order" && element.kind == "User task"), "{choices:?}");
    assert!(choices.iter().any(|element| element.id == "Start_Order" && element.kind == "Start event"));
    let ship_choices = engine.bpmn_model_documentation_elements(1).unwrap();
    assert!(ship_choices.iter().any(|element| element.id == "Task_Ship" && element.name == "Ship goods" && element.kind == "Service task"));
    assert!(engine.bpmn_model_documentation_elements(9).unwrap_err().contains("does not exist"));

    let options = BpmnModelDocOptions {
        pages: Some(vec![1, 0]),
        title: Some("Pick".to_string()),
        style: "default".to_string(),
        custom_style: None,
        elements: vec![(0, vec!["Task_Check".to_string()]), (1, vec!["Task_Ship".to_string(), "F_Ship_1".to_string()])],
    };
    let doc = engine.bpmn_model_documentation_with_options(&options).unwrap();
    assert_eq!(doc.title, "Pick");
    assert_eq!(doc.pages, ["Ship page", "Order page"]);
    assert!(doc.html.contains("id=\"page-1-el-Task_Ship-") && doc.html.contains("id=\"page-2-el-Task_Check-"), "the selected rows have anchors in the chosen page order");
    assert!(doc.html.contains("el-F_Ship_1-"), "a selected sequence flow keeps its row");
    assert!(!doc.html.contains("el-Start_Order-") && !doc.html.contains("el-End_Order-") && !doc.html.contains("el-Start_Ship-") && !doc.html.contains("el-End_Ship-"), "unselected elements are left out of the HTML table");
    let lines: Vec<&str> = doc.csv.lines().collect();
    assert_eq!(lines.len(), 4, "a header and the three selected rows: {lines:?}");
    assert!(lines[1].starts_with("Ship page,Ship goods,") || lines[2].starts_with("Ship page,Ship goods,"), "{lines:?}");
    assert!(doc.csv.contains("Order page,Check order,") && doc.csv.contains("Ship page,,Sequence flow,"), "{}", doc.csv);
    assert!(!doc.csv.contains("Order page,Start,") && !doc.csv.contains("Ship page,End,"), "unselected rows are not in CSV");
    let sheet = unzip_text(&doc.xlsx, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(">Check order</t>") && sheet.contains(">Ship goods</t>") && !sheet.contains(">Start event</t>") && !sheet.contains(">End event</t>"), "the workbook keeps only selected rows");

    let docx = engine.bpmn_model_documentation_docx_with_options(&options).unwrap();
    let document = unzip_text(&docx, "word/document.xml");
    assert!(document.contains("Check order") && document.contains("Ship goods") && !document.contains(">Start event<") && !document.contains(">End event<"), "the Word document keeps only selected rows");

    let mut classic_options = options.clone();
    classic_options.style = "classic".to_string();
    let pdf = engine.bpmn_model_documentation_pdf_with_options(&classic_options).unwrap();
    let pdf_text = String::from_utf8_lossy(&pdf).to_string();
    assert!(pdf_text.contains("Check order") && pdf_text.contains("Ship goods") && !pdf_text.contains("Start event") && !pdf_text.contains("End event"), "the PDF keeps only selected rows");
    assert!(pdf_text.contains("/BaseFont /Times-Roman"), "the style still reaches the PDF");

    // An explicit empty selection keeps the page and diagram but has no element rows in any format.
    let none = BpmnModelDocOptions { pages: Some(vec![0]), elements: vec![(0, Vec::new())], ..BpmnModelDocOptions::default() };
    let empty_doc = engine.bpmn_model_documentation_with_options(&none).unwrap();
    assert!(empty_doc.html.contains("No flow nodes or sequence flows are included for this page."));
    assert_eq!(empty_doc.csv.lines().count(), 1, "CSV has only the header");
    let empty_docx = engine.bpmn_model_documentation_docx_with_options(&none).unwrap();
    let empty_document = unzip_text(&empty_docx, "word/document.xml");
    assert!(!empty_document.contains("Check order"), "no element row is in the Word document");
    let empty_pdf = engine.bpmn_model_documentation_pdf_with_options(&none).unwrap();
    assert!(String::from_utf8_lossy(&empty_pdf).contains("No flow nodes or sequence flows are included for this page."), "the PDF says no rows are included");

    // The default options equal the existing all-pages, all-elements behavior.
    let default_doc = engine.bpmn_model_documentation_with_options(&BpmnModelDocOptions::default()).unwrap();
    assert_eq!(default_doc.pages, ["Order page", "Ship page"]);
    assert!(default_doc.html.contains("el-Start_Order-") && default_doc.html.contains("el-Task_Ship-"));

    // The format enum gives the bytes, page count and extension for every model-wide format.
    assert_eq!(BpmnModelDocFormat::parse(" HTML ").unwrap(), BpmnModelDocFormat::Html);
    assert_eq!(BpmnModelDocFormat::parse("pdf").unwrap().extension(), "pdf");
    assert!(BpmnModelDocFormat::parse("doc").unwrap_err().contains("unknown documentation format"));
    let picked = BpmnModelDocOptions { pages: Some(vec![0]), elements: vec![(0, vec!["Task_Check".to_string()])], ..BpmnModelDocOptions::default() };
    for format in [BpmnModelDocFormat::Html, BpmnModelDocFormat::Csv, BpmnModelDocFormat::Xlsx, BpmnModelDocFormat::Docx, BpmnModelDocFormat::Pdf] {
        let made = engine.bpmn_model_documentation_export(format, &picked).unwrap();
        assert_eq!(made.pages, 1, "{format:?}");
        assert_eq!(made.extension, format.name());
        assert!(!made.bytes.is_empty(), "{format:?}");
        let bytes = &made.bytes;
        match format {
            BpmnModelDocFormat::Html => assert!(String::from_utf8_lossy(bytes).contains("id=\"page-1-el-Task_Check-")),
            BpmnModelDocFormat::Csv => assert_eq!(String::from_utf8_lossy(bytes).lines().count(), 2, "header and selected row"),
            BpmnModelDocFormat::Xlsx | BpmnModelDocFormat::Docx => assert!(bytes.starts_with(b"PK"), "{format:?}"),
            BpmnModelDocFormat::Pdf => assert!(bytes.starts_with(b"%PDF-1.4"), "pdf"),
        }
    }
}

#[test]
fn user_style_json_changes_the_html_word_and_pdf_look() {
    let engine = model_engine();
    let style = BpmnModelDocStyle::parse_json(
        r##"{"name":"Brand","basedOn":"classic","serif":false,"heading":"#0B57A4","paper":"#FFFDF7","headFill":"#EEF4FF","grid":"#88AACC","body":"#222222","muted":"#555555","rule":"#0B57A4"}"##,
    )
    .unwrap();
    assert_eq!(style.name, "Brand");
    assert!(!style.serif);
    assert_eq!(style.heading, "#0b57a4");
    assert_eq!(style.paper, "#fffdf7");
    let base = BpmnModelDocStyle::parse_json("{}").unwrap();
    assert_eq!(base.name, "Custom");
    assert_eq!(base, BpmnModelDocStyle { name: "Custom".to_string(), ..BpmnModelDocStyle::default_style() });
    let classic = BpmnModelDocStyle::parse_json(r#"{"basedOn":"classic"}"#).unwrap();
    assert!(classic.serif && classic.heading == "#12355b" && classic.name == "Custom");
    assert!(BpmnModelDocStyle::parse_json("[]").unwrap_err().contains("JSON object"));
    assert!(BpmnModelDocStyle::parse_json(r#"{"unknown":1}"#).unwrap_err().contains("unknown style field"));
    assert!(BpmnModelDocStyle::parse_json(r#"{"basedOn":"neon"}"#).unwrap_err().contains("basedOn"));
    assert!(BpmnModelDocStyle::parse_json(r#"{"serif":"yes"}"#).unwrap_err().contains("serif"));
    assert!(BpmnModelDocStyle::parse_json(r#"{"heading":"red"}"#).unwrap_err().contains("colour"));
    assert!(BpmnModelDocStyle::parse_json(r##"{"paper":"#12345"}"##).unwrap_err().contains("colour"));
    assert!(BpmnModelDocStyle::parse_json(r#"{"name":"   "}"#).unwrap_err().contains("name"));
    let mut bad = BpmnModelDocStyle::default_style();
    bad.paper = "blue".to_string();
    assert!(bad.validate().unwrap_err().contains("paper"));

    // The custom style overrides the built-in style name and reaches HTML, Word and PDF.
    let options = BpmnModelDocOptions { pages: Some(vec![0]), custom_style: Some(style.clone()), style: "ignored".to_string(), ..BpmnModelDocOptions::default() };
    let doc = engine.bpmn_model_documentation_with_options(&options).unwrap();
    assert!(doc.html.contains("color:#222222") && doc.html.contains("background:#fffdf7") && doc.html.contains("h1,h2,h3{color:#0b57a4}"), "the custom CSS is in the HTML");
    assert!(doc.html.contains("font-family:system-ui,sans-serif") && !doc.html.contains("font-family:Georgia"), "sans-serif custom style");
    let docx = engine.bpmn_model_documentation_docx_with_options(&options).unwrap();
    let styles = unzip_text(&docx, "word/styles.xml");
    assert!(styles.contains("0B57A4") && !styles.contains("Georgia") && !styles.contains("12355B"), "{styles}");
    let pdf = engine.bpmn_model_documentation_pdf_with_options(&options).unwrap();
    let pdf_text = String::from_utf8_lossy(&pdf).to_string();
    assert!(pdf_text.contains("0.043 0.341 0.643 rg") && !pdf_text.contains("/BaseFont /Times-Roman"), "the custom PDF uses sans-serif Helvetica and the heading colour");

    let mut serif = style.clone();
    serif.serif = true;
    serif.heading = "#123456".to_string();
    let serif_options = BpmnModelDocOptions { pages: Some(vec![0]), custom_style: Some(serif), ..BpmnModelDocOptions::default() };
    let serif_docx = engine.bpmn_model_documentation_docx_with_options(&serif_options).unwrap();
    let serif_styles = unzip_text(&serif_docx, "word/styles.xml");
    assert!(serif_styles.contains("Georgia") && serif_styles.contains("123456"), "{serif_styles}");
    let serif_pdf = engine.bpmn_model_documentation_pdf_with_options(&serif_options).unwrap();
    let serif_text = String::from_utf8_lossy(&serif_pdf).to_string();
    assert!(serif_text.contains("/BaseFont /Times-Roman") && serif_text.contains("0.071 0.204 0.337 rg"), "the custom serif PDF uses Times and the heading colour");

    let mut broken = style.clone();
    broken.grid = "blue".to_string();
    let broken_options = BpmnModelDocOptions { pages: Some(vec![0]), custom_style: Some(broken), ..BpmnModelDocOptions::default() };
    assert!(engine.bpmn_model_documentation_with_options(&broken_options).unwrap_err().contains("grid"), "a hand-built style is validated on use");
}

#[test]
fn model_wide_documentation_refuses_bad_selections_and_a_drawing_without_a_bpmn_page() {
    let engine = model_engine();
    assert!(engine.bpmn_model_documentation(Some(&[]), None).is_err());
    assert!(engine.bpmn_model_documentation(Some(&[0, 0]), None).unwrap_err().contains("more than once"));
    assert!(engine.bpmn_model_documentation(Some(&[5]), None).unwrap_err().contains("does not exist"));
    let mut blank = Engine::new();
    blank.new_blank(11.0, 8.5, false, "Blank").unwrap();
    assert!(blank.bpmn_model_documentation(None, None).unwrap_err().contains("BPMN process"));
    assert!(blank.bpmn_model_documentation_elements(0).unwrap().is_empty(), "a page without BPMN shapes has no element choices");

    // element selection refusals: unknown, duplicate, empty id, unselected page, missing page, duplicate page entry
    let select = |pages: Option<Vec<usize>>, elements: Vec<(usize, Vec<String>)>| BpmnModelDocOptions { pages, elements, ..BpmnModelDocOptions::default() };
    let ids = |list: &[&str]| list.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let error = |options: BpmnModelDocOptions| engine.bpmn_model_documentation_with_options(&options).unwrap_err();
    assert!(error(select(Some(vec![0]), vec![(0, ids(&["No_Such"]))])).contains("is not on page"), "an unknown element id is refused");
    assert!(error(select(Some(vec![0]), vec![(0, ids(&["Task_Check", "Task_Check"]))])).contains("more than once"), "a duplicate element id is refused");
    assert!(error(select(Some(vec![0]), vec![(0, ids(&[" "]))])).contains("empty"), "a blank element id is refused");
    assert!(error(select(Some(vec![0]), vec![(1, ids(&["Task_Ship"]))])).contains("not one of the selected pages"), "a filter for an unselected page is refused");
    assert!(error(select(Some(vec![0]), vec![(9, ids(&["Task_Check"]))])).contains("does not exist"), "a filter for a missing page is refused");
    assert!(error(select(Some(vec![0]), vec![(0, ids(&["Task_Check"])), (0, ids(&["Start_Order"]))])).contains("more than once"), "a duplicate filter page is refused");
    assert!(select(Some(vec![0]), vec![(0, ids(&["Task_Check"]))]).style == "default", "options can be built by hand");
    assert!(engine.bpmn_model_documentation_with_options(&select(Some(vec![0]), vec![(0, ids(&["Task_Check"]))])).is_ok());
    assert!(engine.bpmn_model_documentation_docx_with_options(&select(Some(vec![0]), vec![(0, ids(&["Task_Check"]))])).is_ok());
    assert!(engine.bpmn_model_documentation_pdf_with_options(&select(Some(vec![0]), vec![(0, ids(&["Task_Check"]))])).is_ok());
}
