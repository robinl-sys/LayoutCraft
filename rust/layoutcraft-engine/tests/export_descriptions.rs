//! The document's description and title go into the SVG (`<desc>`, escaped) and the PDF (`/Subject`, `/Title`), and the alt text of a shape stays
//! in the SVG.
use layoutcraft_engine::Engine;

fn drawing() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.page_op(39, 0, 0, &format!("{id}|A <b>box</b> & more")).unwrap();
    (engine, id)
}

#[test]
fn the_svg_carries_the_description_escaped_and_the_alt_text_of_a_shape() {
    let (mut engine, _) = drawing();
    let plain = engine.svg(0, false).unwrap().unwrap();
    assert!(!plain.contains("<desc"), "no description, no <desc>");
    engine.page_op(11, 0, 0, r#"{"title":"Plan","description":"Rack <A> & rack B"}"#).unwrap();
    let svg = engine.svg(0, false).unwrap().unwrap();
    assert!(svg.contains("<desc id=\"vl-desc\">Rack &lt;A&gt; &amp; rack B</desc>"), "{}", &svg[..svg.len().min(400)]);
    assert!(svg.contains("aria-describedby=\"vl-desc\""));
    assert!(svg.contains("A &lt;b&gt;box&lt;/b&gt; &amp; more"), "the alt text of the shape stays");
}

#[test]
fn the_pdf_carries_the_title_and_the_subject_or_else_the_description() {
    let (mut engine, _) = drawing();
    engine.page_op(11, 0, 0, r#"{"title":"Plan (v2)","description":"About racks"}"#).unwrap();
    let pdf = String::from_utf8_lossy(&engine.export_pdf(2.0).unwrap().bytes).to_string();
    assert!(pdf.contains("/Title (Plan \\(v2\\)) /Subject (About racks) /Producer"), "the description stands in for an empty subject");
    engine.page_op(11, 0, 0, r#"{"title":"Plan","subject":"Racks","description":"About racks"}"#).unwrap();
    let pdf = String::from_utf8_lossy(&engine.export_pdf(2.0).unwrap().bytes).to_string();
    assert!(pdf.contains("/Subject (Racks)"), "a subject wins over the description");
}
