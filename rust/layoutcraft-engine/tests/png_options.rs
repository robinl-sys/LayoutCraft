//! PNG export options of the engine: resolution through the scale and a transparent background (docs/48-features.md).
use layoutcraft_engine::Engine;

fn width(png: &[u8]) -> u32 {
    u32::from_be_bytes([png[16], png[17], png[18], png[19]])
}

#[test]
fn png_options_change_the_size_and_leave_the_background_out() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let opaque = engine.png(0, 1.0).unwrap().unwrap();
    let clear = engine.png_with_options(0, 1.0, true).unwrap().unwrap();
    assert!(opaque.starts_with(b"\x89PNG") && clear.starts_with(b"\x89PNG"));
    assert_eq!(width(&opaque), width(&clear), "the same page size at the same scale");
    assert_ne!(opaque, clear, "a transparent background writes different pixels");
    assert_eq!(engine.png_with_options(0, 1.0, false).unwrap().unwrap(), opaque, "false is the default of png");
    let twice = engine.png(0, 2.0).unwrap().unwrap();
    assert!(width(&twice) > width(&opaque) * 2 - 2, "2x is twice as wide: {} against {}", width(&twice), width(&opaque));
    assert!(engine.png(9, 1.0).unwrap().is_err(), "no such page is an error");
    assert!(engine.png_with_options(0, 0.0, true).unwrap().is_err(), "a scale of zero is refused");
}

#[test]
fn a_selection_window_is_smaller_than_the_page_and_drawn_sharp() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let small = engine.draw(0, 0, 2.0, 4.0, 3.0, 5.0).unwrap();
    let region = engine.picture_region(0, std::slice::from_ref(&small)).expect("the shape has a box");
    assert!(region[2] > 0.96 * 96.0 && region[2] < 2.0 * 96.0, "the shape and a small margin: {region:?}");
    assert!((region[2] - region[3]).abs() < 1e-6, "a square shape has a square box: {region:?}");
    let window = engine.png_region(0, region, 1.0).unwrap().unwrap();
    assert!(window.starts_with(b"\x89PNG"));
    let window_w = width(&window);
    assert!(window_w >= 96 && window_w as f64 <= region[2] + 1.0, "only the shape and its margin are drawn: {window_w} px for {region:?}");
    assert!((window_w as f64) < 8.0 * 96.0, "far smaller than the page");
    assert!(engine.picture_region(0, &["nope".to_string()]).is_none(), "no such shape is no box");
    assert!(engine.png_region(0, [0.0, 0.0, 0.0, 0.0], 1.0).unwrap().is_err(), "an empty window is refused");
}
