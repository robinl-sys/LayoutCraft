//! A template becomes a new drawing: same content, main part retyped as a drawing, the template's bytes untouched.
//! The template is our own: a blank drawing of our writer, retyped as a template.
use std::collections::BTreeMap;

use layoutcraft_vsdx::template::template_as_drawing;
use layoutcraft_vsdx::writer::write_package_edit;
use layoutcraft_vsdx::{write_blank_document, BlankOptions, Package};

fn blank() -> Vec<u8> {
    write_blank_document(&BlankOptions { width_in: 5.0, height_in: 4.0, metric: false, name: "Flow".into() }).expect("blank drawing")
}

fn retyped(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let package = Package::from_bytes(bytes).expect("package");
    let types = package.text("[Content_Types].xml").expect("types").replace(from, to);
    let mut extras = BTreeMap::new();
    extras.insert("[Content_Types].xml".to_string(), types.into_bytes());
    write_package_edit(&package, extras, &[]).expect("rewrite")
}

#[test]
fn a_template_becomes_a_drawing_and_the_template_is_not_changed() {
    let template = retyped(&blank(), "ms-visio.drawing.main+xml", "ms-visio.template.main+xml");
    let before = template.clone();
    let drawing = template_as_drawing(&template).expect("a template is accepted");
    assert_eq!(template, before, "the template's bytes are only read");
    let types = Package::from_bytes(&drawing).unwrap().text("[Content_Types].xml").unwrap().to_string();
    assert!(types.contains("ms-visio.drawing.main+xml") && !types.contains("ms-visio.template"), "{types}");
    // the page of the template is the page of the new drawing
    let page = |bytes: &[u8]| {
        let package = Package::from_bytes(bytes).unwrap();
        let name = package.names().find(|n| n.starts_with("visio/pages/page") && n.ends_with(".xml")).unwrap().to_string();
        package.text(&name).unwrap().to_string()
    };
    assert_eq!(page(&template), page(&drawing));
}

#[test]
fn a_file_that_is_no_usable_template_is_refused_in_plain_words() {
    let macros = retyped(&blank(), "ms-visio.drawing.main+xml", "ms-visio.template.macroEnabled.main+xml");
    assert!(template_as_drawing(&macros).unwrap_err().0.contains("macros"));
    let stencil = retyped(&blank(), "ms-visio.drawing.main+xml", "ms-visio.stencil.main+xml");
    assert!(template_as_drawing(&stencil).unwrap_err().0.contains("stencil"));
    assert!(template_as_drawing(b"not a zip").unwrap_err().0.contains("template"));
    // a plain drawing is accepted as a model and left as it is
    let drawing = blank();
    assert_eq!(template_as_drawing(&drawing).unwrap(), drawing);
}
