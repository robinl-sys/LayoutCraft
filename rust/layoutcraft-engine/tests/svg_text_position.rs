//! The SVG of a page is cropped to what is on it. The text of a shape must stay inside its shape however close to the page edge the shape is
//! (a text that shifts after fitting the picture to the drawing was a bug of another editor; the test guards against the same here).
use layoutcraft_engine::Engine;

/// The `y` values of the `<text>` / `<tspan>` elements of an SVG, and its viewBox height.
fn text_ys(svg: &str) -> Vec<f64> {
    let mut found = Vec::new();
    for piece in svg.split("<text").skip(1) {
        let tag = &piece[..piece.find('>').unwrap_or(piece.len())];
        if let Some(at) = tag.find(" y=\"") {
            let rest = &tag[at + 4..];
            if let Ok(y) = rest[..rest.find('"').unwrap_or(0)].parse::<f64>() {
                found.push(y);
            }
        }
    }
    found
}

/// The text positions as a fraction of the picture's height, measured from the top of its viewBox, and that height.
fn picture(shape_y0: f64) -> (Vec<f64>, f64) {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 1.0, shape_y0, 3.0, shape_y0 + 1.0).unwrap();
    engine.edit(0, 8, &format!("{id}\nHello"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let svg = engine.svg(0, false).unwrap().unwrap();
    let view: Vec<f64> = svg.split("viewBox=\"").nth(1).and_then(|v| v.split('"').next()).map(|v| v.split_whitespace().filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    assert_eq!(view.len(), 4, "the picture has a viewBox");
    (text_ys(&svg).into_iter().map(|y| (y - view[1]) / view[3]).collect(), view[3])
}

#[test]
fn the_picture_of_a_shape_at_the_page_edge_keeps_its_text_inside_the_shape() {
    // one shape near the top edge of the page, one in the middle: the cropped pictures put the text at the same distance from the shape's top
    let (edge, _) = picture(7.4);
    let (middle, _) = picture(4.0);
    assert!(!edge.is_empty(), "the text is in the picture");
    assert_eq!(edge.len(), middle.len(), "the same number of text lines");
    for (a, b) in edge.iter().zip(&middle) {
        assert!(*a > 0.0 && *a < 1.0, "the text is inside the picture: {a}");
        assert!((a - b).abs() < 0.1, "text at {a} of the picture's height at the page edge, {b} in the middle");
    }
}
