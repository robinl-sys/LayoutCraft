//! Headers and footers on exported PDF pages (todo T2-13): the text is on every page with its page number, it is in the page's margin (inside the
//! sheet), and without marks the file is the one that was written before.
use std::collections::HashMap;

use layoutcraft_engine::pdf::PageMarks;
use layoutcraft_engine::Engine;

fn two_page_drawing() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Plan").unwrap();
    engine.page_op(1, 0, 0, "Second").unwrap();
    engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.draw(1, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine
}

fn text_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

#[test]
fn every_page_gets_its_header_and_footer_with_its_own_page_number() {
    let engine = two_page_drawing();
    let marks = PageMarks {
        header: ["{title}".into(), String::new(), "{date}".into()],
        footer: [String::new(), "Page {page} of {pages}".into(), String::new()],
        date: "2026-12-16".into(),
    };
    let export = engine.export_pdf_marked(1.0, "#ffffff", None, &HashMap::new(), &marks).unwrap();
    assert!(export.marks_skipped.is_empty(), "{:?}", export.fallbacks);
    let pdf = text_of(&export.bytes);
    for wanted in ["(Plan)", "(2026-12-16)", "(Page 1 of 2)", "(Page 2 of 2)"] {
        assert!(pdf.contains(wanted), "{wanted} is printed");
    }
    assert!(pdf.matches("(Plan)").count() >= 2, "the header is on both pages");
    assert!(pdf.contains("/FHdr"), "the pages carry the font the marks use");
    assert!(export.bytes.starts_with(b"%PDF-"), "still a PDF");
}

#[test]
fn without_marks_the_file_is_unchanged_and_empty_parts_print_nothing() {
    let engine = two_page_drawing();
    let plain = engine.export_pdf_with(1.0, "#ffffff", None).unwrap();
    let none = engine.export_pdf_marked(1.0, "#ffffff", None, &HashMap::new(), &PageMarks::default()).unwrap();
    assert_eq!(plain.bytes, none.bytes, "no marks, same bytes");
    let blank_parts = PageMarks { header: [" ".into(), String::new(), String::new()], ..PageMarks::default() };
    assert!(blank_parts.is_empty());
    let marked = engine.export_pdf_marked(1.0, "#ffffff", None, &HashMap::new(), &PageMarks { footer: ["x".into(), String::new(), String::new()], ..PageMarks::default() }).unwrap();
    assert_ne!(plain.bytes, marked.bytes, "a mark changes the file");
}

#[test]
fn picture_pages_get_the_header_and_footer_too() {
    let mut engine = Engine::new();
    engine.open(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/sources/public-picture.vsdx")).expect("public sample")).expect("opens");
    let marks = PageMarks {
        header: ["{title}".into(), String::new(), String::new()],
        footer: [String::new(), "Page {page} of {pages}".into(), String::new()],
        date: String::new(),
    };
    let marked = engine.export_pdf_marked(2.0, "#ffffff", None, &HashMap::new(), &marks).unwrap();
    assert!(marked.fallbacks.len() == 1 && marked.vector_pages == 0, "the sample page becomes a picture: {:?}", marked.fallbacks);
    assert!(marked.marks_skipped.is_empty(), "picture pages get the marks now");
    let pdf = text_of(&marked.bytes);
    assert!(pdf.contains("/Font << /FHdr "), "the picture page names the font the marks use: {pdf}");
    assert!(pdf.contains("(Page 1 of 1)"), "the footer is written on the picture page");
    assert!(pdf.contains("BT /FHdr 9 Tf "), "the marks are drawn as text over the picture");
    // without marks the same picture page has no font resource and the file is the plain export
    let plain = engine.export_pdf_with(2.0, "#ffffff", None).unwrap();
    assert!(!text_of(&plain.bytes).contains("/FHdr"), "no marks, no mark font");
    let none = engine.export_pdf_marked(2.0, "#ffffff", None, &HashMap::new(), &PageMarks::default()).unwrap();
    assert_eq!(plain.bytes, none.bytes, "no marks gives the plain file");
}

#[test]
fn the_marks_sit_inside_the_sheet() {
    let engine = two_page_drawing();
    let marks = PageMarks { header: ["L".into(), "C".into(), "R".into()], footer: ["l".into(), "c".into(), "r".into()], date: String::new() };
    let pdf = text_of(&engine.export_pdf_marked(1.0, "#ffffff", None, &HashMap::new(), &marks).unwrap().bytes);
    // each mark is "BT /FHdr 9 Tf x y Td (t) Tj ET"; x and y lie within the 576 x 432 pt page
    let mut seen = 0;
    for line in pdf.lines().filter(|l| l.starts_with("BT /FHdr 9 Tf ")) {
        let numbers: Vec<f64> = line.split_whitespace().skip(4).take(2).filter_map(|n| n.parse().ok()).collect();
        assert_eq!(numbers.len(), 2, "{line}");
        assert!((0.0..=576.0).contains(&numbers[0]) && (0.0..=432.0).contains(&numbers[1]), "inside the sheet: {line}");
        seen += 1;
    }
    assert_eq!(seen, 12, "six marks on each of two pages");
    // left, centre, right are in that order across the sheet
    let first_line: Vec<f64> = pdf.lines().filter(|l| l.starts_with("BT /FHdr 9 Tf ")).take(3).map(|l| l.split_whitespace().nth(4).unwrap().parse().unwrap()).collect();
    assert!(first_line[0] < first_line[1] && first_line[1] < first_line[2], "{first_line:?}");
}
