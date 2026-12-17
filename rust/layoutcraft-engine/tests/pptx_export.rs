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
