//! Connectors keep clear of the other shapes of the page when `avoid_shapes` is on (`docs/66-connector-reroute.md`, measured in Visio): a route with a
//! bend goes round a shape that stands in its way, a straight one is left alone, and off is the router as it was.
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

/// True when a leg of the route (consecutive corners) passes through the inside of the box.
fn crosses(route: &[(f64, f64)], x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    route.windows(2).any(|leg| {
        let (lx0, lx1) = (leg[0].0.min(leg[1].0), leg[0].0.max(leg[1].0));
        let (ly0, ly1) = (leg[0].1.min(leg[1].1), leg[0].1.max(leg[1].1));
        lx1 > x0 + 1e-6 && lx0 < x1 - 1e-6 && ly1 > y0 + 1e-6 && ly0 < y1 - 1e-6
    })
}

/// The test drawing is in inches with y up; `draw` takes the box corners.
#[test]
fn a_bent_route_goes_round_a_shape_in_its_way_when_asked_and_through_it_when_not() {
    let (mut engine, _a, b, connector) = setup();
    let before = corners(&engine, &connector);
    assert!(before.len() > 2, "the setup route has a bend: {before:?}");
    // a shape across the middle of the first long leg of the route
    let (p, q) = (before[1], before[2]);
    let (mx, my) = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    let _wall = engine.draw(0, 0, mx - 0.4, my - 0.4, mx + 0.4, my + 0.4).unwrap();
    // off: a move of a glued shape routes as before, through the wall
    engine.edit(0, 2, &b, 0.0, 0.1, 0.0, 0.0, 0).unwrap();
    let off = corners(&engine, &connector);
    assert!(crosses(&off, mx - 0.4, my - 0.4, mx + 0.4, my + 0.4), "off: the route goes through the shape: {off:?}");
    // on: the same move again keeps clear of it
    engine.set_avoid_shapes(true);
    engine.edit(0, 2, &b, 0.0, -0.1, 0.0, 0.0, 0).unwrap();
    let on = corners(&engine, &connector);
    assert!(!crosses(&on, mx - 0.4, my - 0.4, mx + 0.4, my + 0.4), "on: the route keeps out of the shape: {on:?}");
    assert!(on.len() >= off.len(), "going round costs bends, not fewer");
}

#[test]
fn a_straight_route_is_left_alone_even_with_a_shape_in_its_way() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.set_avoid_shapes(true);
    let a = engine.draw(0, 0, 1.0, 4.0, 2.0, 5.0).unwrap();
    let b = engine.draw(0, 0, 7.0, 4.0, 8.0, 5.0).unwrap();
    let _wall = engine.draw(0, 0, 4.0, 3.5, 5.0, 5.5).unwrap();
    let connector = engine.add_connector(0, &a, None, &b, None).unwrap();
    engine.edit(0, 2, &b, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let route = corners(&engine, &connector);
    assert_eq!(route.len(), 2, "a straight route stays straight, as in Visio: {route:?}");
}
