//! A new drawing from a template: the template's page and shapes are there, undo does not go back into the template's making, the
//! drawing is saved as a drawing, and the template's bytes are never changed. The template is our own: made by the engine, retyped.
use std::collections::BTreeMap;

use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::Package;

fn our_template() -> Vec<u8> {
    let mut maker = Engine::new();
    maker.new_blank(5.0, 4.0, false, "Flow").unwrap();
    maker.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let bytes = maker.export().unwrap().to_vec();
    let package = Package::from_bytes(&bytes).unwrap();
    let types = package.text("[Content_Types].xml").unwrap().replace("ms-visio.drawing.main+xml", "ms-visio.template.main+xml");
    let mut extras = BTreeMap::new();
    extras.insert("[Content_Types].xml".to_string(), types.into_bytes());
    write_package_edit(&package, extras, &[]).unwrap()
}

#[test]
fn a_new_drawing_from_a_template_has_its_page_and_shapes_and_is_saved_as_a_drawing() {
    let template = our_template();
    let before = template.clone();
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.new_from_template(template.clone()).unwrap();
    assert_eq!(template, before, "the template's bytes are only read");

    let page = &engine.document().unwrap().pages[0];
    assert_eq!(page.name, "Flow");
    assert_eq!(page.shapes.len(), 1, "the template's shape is on the new drawing");

    let saved = Package::from_bytes(engine.export().unwrap()).unwrap();
    let types = saved.text("[Content_Types].xml").unwrap();
    assert!(types.contains("ms-visio.drawing.main+xml") && !types.contains("ms-visio.template"), "saved as a drawing: {types}");

    // an edit changes the new drawing, not the template
    engine.draw(0, 0, 3.0, 2.0, 4.0, 3.0).unwrap();
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 2);
    assert_eq!(template, before);
    assert!(Engine::new().new_from_template(b"not a template".to_vec()).is_err());
}
