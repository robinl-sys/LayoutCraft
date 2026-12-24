//! The header and footer of Print on pages exported as pictures.
use layoutcraft_engine::pdf::PageMarks;
use layoutcraft_engine::Engine;

#[test]
fn an_exported_picture_carries_the_header_and_footer_and_stays_as_it_was_without_them() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Plan").unwrap();
    let marks = PageMarks { header: ["{title} <draft>".into(), String::new(), "{date}".into()], footer: [String::new(), "{page} of {pages}".into(), String::new()], date: "2026-12-24".into() };
    let svg = engine.svg_marked(0, &marks).unwrap().unwrap();
    assert!(svg.contains(">Plan &lt;draft&gt;</text>") && svg.contains(">2026-12-24</text>") && svg.contains(">1 of 1</text>"), "{svg}");
    assert!(!engine.svg_described(0, true).unwrap().unwrap().contains("2026-12-24"));
    let plain = engine.png_with_options(0, 1.0, false).unwrap().unwrap();
    let marked = engine.png_marked(0, 1.0, false, &marks).unwrap().unwrap();
    assert_ne!(plain, marked, "the text is drawn on the picture");
    assert_eq!(engine.png_marked(0, 1.0, false, &PageMarks::default()).unwrap().unwrap(), plain);
}
