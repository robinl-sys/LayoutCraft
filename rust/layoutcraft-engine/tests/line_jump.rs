//! Line jump settings of a page: set, read back, saved, and the connectors' hops follow (docs/66).
use layoutcraft_engine::Engine;
use layoutcraft_model::LineJump;

fn hops(engine: &Engine) -> usize {
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    model["pages"][0]["connectors"].as_array().unwrap().iter().map(|c| c["hops"].as_array().map_or(0, Vec::len)).sum()
}

/// A horizontal connector crossed by a vertical one.
fn crossing() -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 4.0, 2.0, 4.6).unwrap();
    let b = engine.draw(0, 0, 8.0, 4.0, 9.0, 4.6).unwrap();
    let c = engine.draw(0, 0, 4.5, 7.0, 5.5, 7.6).unwrap();
    let d = engine.draw(0, 0, 4.5, 1.0, 5.5, 1.6).unwrap();
    engine.add_connector(0, &a, None, &b, None).unwrap();
    engine.add_connector(0, &c, None, &d, None).unwrap();
    engine
}

#[test]
fn the_setting_is_written_read_back_and_the_connectors_hop_or_stop_hopping() {
    let mut engine = crossing();
    let none = LineJump { code: 0, style: 0, factor_x: 1.0, factor_y: 1.0 };
    engine.set_line_jump(0, &none).unwrap();
    assert_eq!(hops(&engine), 0, "no line hops with code 0");
    let depth = engine.undo_depth();
    let both = LineJump { code: 3, style: 2, factor_x: 2.0, factor_y: 1.5 };
    engine.set_line_jump(0, &both).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    assert_eq!(engine.line_jump(0).unwrap(), both);
    assert!(hops(&engine) > 0, "a crossing hops now: {}", serde_json::to_value(engine.document().unwrap()).unwrap()["pages"][0]["connectors"]);
    // saved and read again
    let bytes = engine.export().unwrap();
    let mut again = Engine::new();
    again.open(bytes.to_vec()).unwrap();
    assert_eq!(again.line_jump(0).unwrap(), both);
    engine.undo().unwrap();
    assert_eq!(engine.line_jump(0).unwrap(), none);
    assert_eq!(hops(&engine), 0);
}

#[test]
fn a_setting_out_of_range_is_refused_and_changes_nothing() {
    let mut engine = crossing();
    let depth = engine.undo_depth();
    for bad in [LineJump { code: 9, style: 0, factor_x: 1.0, factor_y: 1.0 }, LineJump { code: 1, style: 12, factor_x: 1.0, factor_y: 1.0 }, LineJump { code: 1, style: 0, factor_x: 0.0, factor_y: 1.0 }] {
        assert!(engine.set_line_jump(0, &bad).is_err());
    }
    assert_eq!(engine.undo_depth(), depth);
}

/// The bump on a line follows the line that crossed it: when the crossing connector is moved away, the bump goes; when it comes back, it returns.
#[test]
fn a_bump_goes_when_the_connector_under_it_is_moved_away_and_returns_when_it_comes_back() {
    let mut engine = crossing();
    engine.set_line_jump(0, &LineJump { code: 3, style: 0, factor_x: 1.0, factor_y: 1.0 }).unwrap();
    assert!(hops(&engine) > 0, "the crossing has a bump");
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let vertical = model["pages"][0]["connectors"].as_array().unwrap().iter().find(|c| c["from"]["shapeId"] == "shape:visio:3").unwrap()["visioId"].as_str().unwrap().to_string();
    // the vertical connector's upper end is let go and put below the horizontal one, so its right-angle route stays under it
    engine.move_connector_end(0, &vertical, true, None, (2.5, 3.0)).unwrap();
    assert_eq!(hops(&engine), 0, "nothing crosses any more, so no bump is left");
    // and put back above the line, the crossing needs its bump again
    engine.move_connector_end(0, &vertical, true, None, (5.0, 7.0)).unwrap();
    assert!(hops(&engine) > 0, "the crossing is back with its bump");
}
