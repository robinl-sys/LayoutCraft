//! The bow of an edit-points arc through a point, and the points along it, agree with each other and with the arc the
//! engine stores (edit points op 34). Runs without the private corpus.
use layoutcraft_engine::{arc_bow_through, arc_points, Engine};

#[test]
fn an_arc_bent_through_a_point_passes_through_it() {
    let (a, b) = ((1.0, 1.0), (4.0, 1.0));
    for p in [(2.5, 0.2), (2.5, 2.0), (3.5, 1.4), (2.5, 4.5)] {
        let bow = arc_bow_through(a, b, p);
        let along = arc_points(a, b, bow, 64);
        assert!(along.first() == Some(&a) || (along[0].0 - a.0).hypot(along[0].1 - a.1) < 1e-9);
        let last = along[along.len() - 1];
        assert!((last.0 - b.0).hypot(last.1 - b.1) < 1e-9, "the arc ends at b: {last:?}");
        // the arc's middle is on the side of the point, as far from the chord as the bow says
        let middle = along[along.len() / 2];
        assert!((middle.1 - 1.0).signum() == (p.1 - 1.0).signum() && ((middle.1 - 1.0).abs() - bow.abs()).abs() < 1e-6, "{p:?}: bow {bow}, middle {middle:?}");
    }
    assert_eq!(arc_points(a, b, 0.0, 24), vec![a, b], "a straight segment is its two ends");

    // the engine keeps the bow it was given
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw_polyline(0, &[a, b], false).unwrap();
    let bow = arc_bow_through(a, b, (2.5, 0.2));
    engine.page_op(34, 0, 0, &format!("{id}|0|{bow}")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&engine.freeform_points_json(0, &id).unwrap()).unwrap();
    assert!((value["bows"][0].as_f64().unwrap() - bow).abs() < 1e-6, "{value}");
}
