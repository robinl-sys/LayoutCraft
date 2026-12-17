//! A line thinner than a device pixel is drawn one device pixel wide, however far the page is zoomed out (Visio rasterises hairlines at one
//! device pixel; todo T1-06 item 8). The scale is the pixels per page unit of the raster.
use layoutcraft_model::Document;
use layoutcraft_render::{scene_from_document, to_svg_scaled};

/// The stroke width written for a line of width `width` drawn at `scale` device pixels per unit.
fn stroke_width(width: f64, scale: f64) -> f64 {
    let shape = serde_json::json!({
        "id": "1", "type": "rect", "x": 100, "y": 100, "w": 800, "h": 400, "stroke": "#000000", "strokeWidth": width,
        "parts": [{ "d": "M0 0L800 0", "fill": "none", "stroke": "#000000", "strokeWidth": width }]
    });
    let document: Document = serde_json::from_value(serde_json::json!({ "pages": [{ "name": "p", "connectors": [], "shapes": [shape] }] })).unwrap();
    let svg = to_svg_scaled(&scene_from_document(&document, 0).unwrap(), scale);
    let at = svg.find("stroke-width=\"").expect("a stroked path") + "stroke-width=\"".len();
    svg[at..].split('"').next().unwrap().parse().unwrap()
}

#[test]
fn a_thin_line_is_never_thinner_than_one_device_pixel() {
    for scale in [0.1, 0.25, 0.5, 1.0, 2.0] {
        let drawn = stroke_width(0.05, scale);
        assert!(drawn * scale >= 0.999, "at scale {scale} the line is {} device pixels", drawn * scale);
    }
    // a line that is wide enough keeps its own width
    assert!((stroke_width(4.0, 0.5) - 4.0).abs() < 1e-6);
}
