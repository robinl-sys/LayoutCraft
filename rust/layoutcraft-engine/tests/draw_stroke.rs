//! A dragged stroke becomes one freeform curve. Runs without the private corpus.
use layoutcraft_engine::Engine;

fn shape_box(engine: &Engine, id: &str) -> (f64, f64) {
    let doc: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
    let shape = doc["pages"][0]["shapes"].as_array().unwrap().iter().find(|shape| shape["visioId"] == id).expect("the new shape").clone();
    (shape["w"].as_f64().unwrap(), shape["h"].as_f64().unwrap())
}

#[test]
fn a_long_wavy_stroke_becomes_one_curve_and_a_tiny_one_is_refused() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // 500 pointer samples along two waves, 4 in wide and 1 in high: more than draw_curve takes (4 to 200)
    let stroke: Vec<(f64, f64)> = (0..500).map(|i| {
        let t = f64::from(i) / 499.0;
        (1.0 + 4.0 * t, 4.0 + 0.5 * (t * std::f64::consts::TAU * 2.0).sin())
    }).collect();
    let id = engine.draw_stroke(0, &stroke).expect("the stroke is drawn");
    let (w, h) = shape_box(&engine, &id);
    let rectangle = engine.draw(0, 0, 1.0, 1.0, 5.0, 2.0).unwrap();
    let wide = shape_box(&engine, &rectangle).0;
    // the curve keeps the stroke's extent: as wide as a 4 in rectangle, and bowed up and down
    assert!((w - wide).abs() < wide * 0.05 && h > wide / 8.0, "{w} x {h} (4 in = {wide})");
    // a straight two-point stroke still gives a curve (topped up to four points)
    assert!(engine.draw_stroke(0, &[(1.0, 6.0), (3.0, 6.5)]).is_ok());
    // a twitch of the pointer is not a curve
    assert!(engine.draw_stroke(0, &[(1.0, 1.0), (1.05, 1.02)]).is_err());
}
