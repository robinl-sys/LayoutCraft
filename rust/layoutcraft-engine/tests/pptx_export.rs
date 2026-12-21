//! Export to a presentation (docs/48-features.md): a package of well formed parts, one slide and one picture per page, the page's size on the slide.
use layoutcraft_engine::Engine;
use std::io::Read;

#[test]
fn every_page_becomes_a_slide_with_its_picture_and_every_part_is_well_formed() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "First & <one>").unwrap();
    engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.page_op(1, 0, 0, "Second").unwrap();
    let bytes = engine.export_pptx().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    for wanted in ["[Content_Types].xml", "_rels/.rels", "ppt/presentation.xml", "ppt/slides/slide1.xml", "ppt/slides/slide2.xml", "ppt/media/image1.png", "ppt/media/image2.png", "ppt/theme/theme1.xml"] {
        assert!(names.iter().any(|n| n == wanted), "{wanted} in {names:?}");
    }
    for name in &names {
        let mut data = Vec::new();
        zip.by_name(name).unwrap().read_to_end(&mut data).unwrap();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            roxmltree::Document::parse(std::str::from_utf8(&data).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        } else {
            assert_eq!(&data[..4], b"\x89PNG", "{name} is a picture");
        }
    }
    let mut slide = String::new();
    zip.by_name("ppt/slides/slide1.xml").unwrap().read_to_string(&mut slide).unwrap();
    assert!(slide.contains("Drawing page First"), "the page name is the picture text");
    let mut presentation = String::new();
    zip.by_name("ppt/presentation.xml").unwrap().read_to_string(&mut presentation).unwrap();
    assert!(presentation.contains("cx=\"10058400\"") && presentation.contains("cy=\"7772400\""), "the slide is the page's 11 x 8.5 inches: {presentation}");
    assert_eq!(presentation.matches("<p:sldId ").count(), 2);
}

#[test]
fn a_very_large_page_is_scaled_to_the_slide_limit() {
    let mut engine = Engine::new();
    engine.new_blank(120.0, 60.0, false, "Big").unwrap();
    let bytes = engine.export_pptx().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut presentation = String::new();
    zip.by_name("ppt/presentation.xml").unwrap().read_to_string(&mut presentation).unwrap();
    let cx: i64 = presentation.split("<p:sldSz cx=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
    assert!(cx <= 51_206_400, "the format's limit of 56 inches: {cx}");
}

#[test]
fn document_properties_are_written_into_the_presentation() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // a drawing with every property empty has no core properties part
    engine
        .page_op(11, 0, 0, &serde_json::json!({"title": "", "subject": "", "creator": "", "keywords": "", "description": "", "category": ""}).to_string())
        .unwrap();
    let plain = engine.export_pptx().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(plain)).unwrap();
    assert!(zip.by_name("docProps/core.xml").is_err(), "no properties, no core.xml");
    engine
        .page_op(11, 0, 0, &serde_json::json!({"title": "Plan A & B", "subject": "Phase 1", "creator": "Ada Lovelace", "keywords": "plan, phase", "description": "The plan", "category": "Plans"}).to_string())
        .unwrap();
    let bytes = engine.export_pptx().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut core = String::new();
    zip.by_name("docProps/core.xml").unwrap().read_to_string(&mut core).unwrap();
    let doc = roxmltree::Document::parse(&core).unwrap();
    let text = |tag: &str| doc.descendants().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).unwrap_or("");
    assert_eq!(text("title"), "Plan A & B");
    assert_eq!(text("subject"), "Phase 1");
    assert_eq!(text("creator"), "Ada Lovelace");
    assert_eq!(text("keywords"), "plan, phase");
    assert_eq!(text("description"), "The plan");
    assert_eq!(text("category"), "Plans");
    let mut types = String::new();
    zip.by_name("[Content_Types].xml").unwrap().read_to_string(&mut types).unwrap();
    assert!(types.contains("/docProps/core.xml"), "the core properties part has its content type");
    let mut root = String::new();
    zip.by_name("_rels/.rels").unwrap().read_to_string(&mut root).unwrap();
    assert!(root.contains("docProps/core.xml"), "the package relationship points at it");
}
