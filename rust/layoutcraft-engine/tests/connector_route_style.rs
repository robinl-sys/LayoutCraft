//! Connector route style (docs/48-features.md): new connectors are right-angle elbows by default; with the session style
//! `Straight` they are written as straight connectors (ShapeRouteStyle 2), stay straight after a move, and are previewed straight.
use layoutcraft_engine::{ConnectorRouteStyle, EndTarget, Engine};

fn page() -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine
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
fn straight_new_connectors_are_written_straight_and_stay_straight_when_a_shape_moves() {
    let mut engine = page();
    assert_eq!(engine.connector_route_style(), ConnectorRouteStyle::RightAngle, "right-angle elbows by default");
    let a = engine.draw(0, 0, 1.0, 5.0, 2.0, 6.0).unwrap();
    let b = engine.draw(0, 0, 5.0, 2.0, 6.0, 3.0).unwrap();
    // with the default style the route bends between shapes that are side by side and below each other
    let elbow = engine.add_connector(0, &a, None, &b, None).unwrap();
    assert!(corners(&engine, &elbow).len() > 2, "an elbow route has corners: {:?}", corners(&engine, &elbow));

    engine.set_connector_route_style(ConnectorRouteStyle::Straight);
    let straight = engine.add_connector(0, &a, None, &b, None).unwrap();
    let route_of = |engine: &Engine, id: &str| {
        let document = engine.document().unwrap();
        let connector = document.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some(id)).expect("the connector").clone();
        (connector.route.clone(), connector.route_style, connector.waypoints.len())
    };
    let (route, style, waypoints) = route_of(&engine, &straight);
    assert_eq!(route, "straight", "read back as a straight route");
    assert_eq!(style, Some(2), "ShapeRouteStyle 2");
    assert_eq!(waypoints, 0, "no bend points: {waypoints}");
    let before = corners(&engine, &straight);
    assert_eq!(before.len(), 2, "the geometry is one straight segment: {before:?}");

    // move the first shape up and left: the glued ends follow and the connector is still a straight segment
    engine.edit(0, 2, &a, -0.5, 2.0, 0.0, 0.0, 0).unwrap();
    let after = corners(&engine, &straight);
    assert_eq!(after.len(), 2, "still one straight segment after the move: {after:?}");
    assert!((after[0].0 - before[0].0).abs() > 0.4 || (after[0].1 - before[0].1).abs() > 0.5, "the end followed the moved shape: {before:?} to {after:?}");
    let (route, style, _) = route_of(&engine, &straight);
    assert_eq!((route.as_str(), style), ("straight", Some(2)), "still a straight connector");
    // the elbow connector kept its own route style
    assert_eq!(route_of(&engine, &elbow).0, "elbow");
}

#[test]
fn a_connector_with_one_loose_end_and_a_batch_connector_take_the_route_style() {
    let mut engine = page();
    let a = engine.draw(0, 0, 1.0, 5.0, 2.0, 6.0).unwrap();
    engine.set_connector_route_style(ConnectorRouteStyle::Straight);
    let loose = engine.add_connector_between(0, &EndTarget::Glue(a.clone(), None), &EndTarget::Free(4.0, 4.0)).unwrap();
    let doc = engine.document().unwrap();
    let connector = doc.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some(loose.as_str())).unwrap();
    assert_eq!(connector.route_style, Some(2), "a glued-to-loose connector takes the style");

    // a page batch uses the same style
    engine.begin_batch(0).unwrap();
    let c = engine.draw(0, 0, 6.0, 1.0, 7.0, 2.0).unwrap();
    let d = engine.draw(0, 0, 9.0, 4.0, 10.0, 5.0).unwrap();
    let made = engine.add_connector_between(0, &EndTarget::Glue(c.clone(), None), &EndTarget::Glue(d.clone(), None)).unwrap();
    engine.end_batch().unwrap();
    let doc = engine.document().unwrap();
    let connector = doc.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some(made.as_str())).expect("the batch connector");
    assert_eq!((connector.route.as_str(), connector.route_style), ("straight", Some(2)));
    assert_eq!(corners(&engine, &made).len(), 2, "the batch connector is straight too");

    // the preview shows the straight route
    let preview = engine.preview_connector(0, &EndTarget::Glue(c.clone(), None), &EndTarget::Glue(d.clone(), None)).unwrap();
    let route = serde_json::from_str::<serde_json::Value>(&preview).unwrap()["route"].as_array().unwrap().len();
    assert_eq!(route, 2, "the preview is a straight route: {preview}");
    // and switching back gives elbows again
    engine.set_connector_route_style(ConnectorRouteStyle::RightAngle);
    let elbow = engine.add_connector_between(0, &EndTarget::Glue(c, None), &EndTarget::Glue(d, None)).unwrap();
    let doc = engine.document().unwrap();
    let connector = doc.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some(elbow.as_str())).unwrap();
    assert_eq!(connector.route_style, Some(1), "back to the right-angle default");
}
