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
