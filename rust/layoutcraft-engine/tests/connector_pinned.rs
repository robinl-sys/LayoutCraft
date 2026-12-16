//! A route edited by hand is kept (`docs/66-connector-reroute.md`): the connector is pinned, shows it, and a later move of a glued shape leaves
//! the corridor of its route alone; "reset" gives it back to the router.
use layoutcraft_engine::Engine;

/// Two rectangles with a connector glued between them; returns (engine, left shape, right shape, connector).
fn setup() -> (Engine, String, String, String) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 5.0, 2.0, 6.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 2.0, 6.0, 3.0).unwrap();
    let connector = engine.add_connector(0, &a, None, &b, None).unwrap();
    (engine, a, b, connector)
}

/// The vertices of the connector's route in page inches: its Geometry rows (relative to the begin point) added to the begin point.
fn corners(engine: &Engine, connector: &str) -> Vec<(f64, f64)> {
    let package = engine.package.as_ref().unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let xml = package.text(&part).unwrap().to_string();
    let at = xml.find(&format!("<Shape ID='{connector}'")).unwrap();
    let shape = &xml[at..at + xml[at..].find("</Shape>").unwrap()];
    let cell = |name: &str, from: &str| -> Option<f64> {
        let key = format!("<Cell N='{name}' V='");
        let start = from.find(&key)? + key.len();
        from[start..start + from[start..].find('\'')?].parse().ok()
    };
    let (bx, by) = (cell("BeginX", shape).unwrap(), cell("BeginY", shape).unwrap());
    let mut out = Vec::new();
    let mut rest = shape;
    while let Some(row) = rest.find("<Row T='") {
        rest = &rest[row..];
        let end = rest.find("</Row>").unwrap_or(rest.len());
        let one = &rest[..end];
        if one.starts_with("<Row T='MoveTo'") || one.starts_with("<Row T='LineTo'") {
            if let (Some(x), Some(y)) = (cell("X", one), cell("Y", one)) {
                out.push((bx + x, by + y));
            }
        }
        rest = &rest[end..];
    }
    out
}

#[test]
fn a_new_connector_is_automatic_and_only_a_connector_can_be_pinned() {
    let (mut engine, a, _b, connector) = setup();
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(false));
    assert_eq!(engine.connector_route_pinned(0, &a), None, "a rectangle is not a connector");
    assert!(engine.set_connector_route_pinned(0, &a, true).is_err());
}

#[test]
fn pinning_and_resetting_are_one_undo_step_each() {
    let (mut engine, _a, _b, connector) = setup();
    let depth = engine.undo_depth();
    engine.set_connector_route_pinned(0, &connector, true).unwrap();
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(true));
    assert_eq!(engine.undo_depth(), depth + 1);
    engine.set_connector_route_pinned(0, &connector, false).unwrap();
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(false));
    assert!(engine.undo().unwrap());
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(true), "undo of the reset");
}

#[test]
fn moving_a_segment_pins_the_connector_and_a_later_move_keeps_the_corridor_while_the_router_would_not() {
    let (mut engine, _a, b, connector) = setup();
    let initial = corners(&engine, &connector);
    assert_eq!(initial.len(), 3, "{initial:?}");
    // the leg that leaves the left shape goes 0.9 in sideways: the line has to leave the shape and turn, so corners are added
    let depth = engine.undo_depth();
    engine.connector_move_segment(0, &connector, 0, 0.9).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(true), "moving a segment pins the connector");
    let edited = corners(&engine, &connector);
    assert!(edited.len() > initial.len() && edited.first() == initial.first() && edited.last() == initial.last(), "{initial:?} -> {edited:?}");
    let corridor = edited.iter().map(|p| p.0).fold(f64::MIN, f64::max).min(initial[1].0 + 0.9);
    assert!(edited.iter().any(|p| (p.0 - (initial[1].0 + 0.9)).abs() < 1e-6), "the vertical leg is 0.9 in to the right of where it was: {edited:?} ({corridor})");
    // a small move of the right shape: the pinned route keeps its corridor, only what touches the moved end follows
    engine.edit(0, 2, &b, 0.3, -0.4, 0.0, 0.0, 0).unwrap();
    let after = corners(&engine, &connector);
    assert!(after.iter().any(|p| (p.0 - (initial[1].0 + 0.9)).abs() < 1e-6), "the corridor stays where the user put it: {edited:?} -> {after:?}");
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(true));
    // reset: the router has it again and its route is the plain one
    engine.set_connector_route_pinned(0, &connector, false).unwrap();
    let reset = corners(&engine, &connector);
    assert_eq!(reset.len(), 3, "{reset:?}");
    assert!(engine.connector_move_segment(0, &connector, 7, 1.0).is_err());
    assert!(engine.connector_move_segment(0, &_a, 0, 1.0).is_err(), "not a connector");
}

#[test]
fn many_connectors_are_kept_or_given_back_in_one_undo_step() {
    let (mut engine, a, b, first) = setup();
    let second = engine.add_connector(0, &b, None, &a, None).unwrap();
    let depth = engine.undo_depth();
    // the shapes among the ids are passed over; no ids means every connector of the page
    assert_eq!(engine.set_connectors_route_pinned(0, &[a.clone()], true).unwrap(), 0);
    assert_eq!(engine.undo_depth(), depth, "nothing changed, no undo step");
    assert_eq!(engine.set_connectors_route_pinned(0, &[], true).unwrap(), 2);
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!((engine.connector_route_pinned(0, &first), engine.connector_route_pinned(0, &second)), (Some(true), Some(true)));
    assert_eq!(engine.set_connectors_route_pinned(0, &[first.clone()], false).unwrap(), 1);
    assert_eq!((engine.connector_route_pinned(0, &first), engine.connector_route_pinned(0, &second)), (Some(false), Some(true)));
}

#[test]
fn with_the_setting_off_a_hand_edit_does_not_pin_the_connector() {
    let (mut engine, _a, _b, connector) = setup();
    assert!(engine.pin_edited_routes(), "on by default");
    engine.set_pin_edited_routes(false);
    engine.connector_move_segment(0, &connector, 0, 0.9).unwrap();
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(false), "the edit is written, the connector stays automatic");
    assert!(corners(&engine, &connector).len() > 3, "the moved segment is in the route");
    engine.set_pin_edited_routes(true);
    engine.connector_move_segment(0, &connector, 0, 0.3).unwrap();
    assert_eq!(engine.connector_route_pinned(0, &connector), Some(true));
}
