//! Inserting a shape onto an existing connector (docs/48-features.md): the shape lands halfway along the route and the connector
//! is split into two, glued ends stay glued, loose ends stay put, line ends and route style are kept, one undo step.
use layoutcraft_engine::{EndTarget, Engine};

fn page() -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine
}

fn connectors(engine: &Engine) -> Vec<serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(&engine.connectors_json(0).unwrap()).unwrap().as_array().unwrap().clone()
}

fn cell(engine: &Engine, id: &str, name: &str) -> String {
    let sheet: serde_json::Value = serde_json::from_str(&engine.shape_sheet_json(0, id).unwrap()).unwrap();
    sheet["cells"].as_array().unwrap().iter().find(|c| c["name"] == name).and_then(|c| c["value"].as_str()).unwrap_or("").to_string()
}

#[test]
fn a_shape_inserted_on_a_connector_splits_it_in_two_and_undo_puts_it_back() {
    let mut engine = page();
    let a = engine.draw(0, 0, 1.0, 3.0, 2.0, 4.0).unwrap();
    let b = engine.draw(0, 0, 7.0, 3.0, 8.0, 4.0).unwrap();
    let line = engine.add_connector(0, &a, None, &b, None).unwrap();
    // give the connector an arrowhead of its own: the two halves keep it
    engine.edit(0, 10, &format!("{line}\n{{\"endArrow\":27,\"endArrowSize\":4}}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(cell(&engine, &line, "EndArrow"), "27");
    let before = engine.export().unwrap().to_vec();
    let depth = engine.undo_depth();
    let shape = engine.insert_shape_on_connector(0, &line, 0).expect("inserted");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step for the whole insert");
    let document = engine.document().unwrap();
    let made = document.pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(shape.as_str())).expect("the new shape");
    // model shapes are in pixels (96 per inch) with y down from the top of the page
    assert!((made.x + made.w / 2.0 - 4.5 * 96.0).abs() < 70.0 && (made.y + made.h / 2.0 - (8.5 - 3.5) * 96.0).abs() < 70.0, "near the middle of the old route: ({}, {})", made.x + made.w / 2.0, made.y + made.h / 2.0);
    assert!(document.pages[0].connectors.iter().all(|c| c.visio_id.as_deref() != Some(line.as_str())), "the old connector is gone");
    assert_eq!(document.pages[0].connectors.len(), 2, "the two halves replace the one original connector");

    let all = connectors(&engine);
    let ends: Vec<(String, Option<String>, Option<String>)> = all
        .iter()
        .map(|c| {
            let g = |side: &str| c[side]["glue"]["sheet"].as_str().map(str::to_string);
            (c["id"].as_str().unwrap().to_string(), g("begin"), g("end"))
        })
        .collect();
    let first = ends.iter().find(|(_, begin, end)| begin.as_deref() == Some(a.as_str()) && end.as_deref() == Some(shape.as_str())).expect("a connector from the old begin to the new shape");
    let second = ends.iter().find(|(_, begin, end)| begin.as_deref() == Some(shape.as_str()) && end.as_deref() == Some(b.as_str())).expect("a connector from the new shape to the old end");
    for (id, _, _) in [first, second] {
        assert_eq!(cell(&engine, id, "EndArrow"), "27", "the arrowhead is kept on {id}");
        assert_eq!(cell(&engine, id, "EndArrowSize"), "4", "the arrowhead size is kept on {id}");
    }
    // undo brings the one original connector back and takes both halves and the shape away
    engine.undo().unwrap();
    assert_eq!(engine.undo_depth(), depth);
    assert_eq!(connectors(&engine).len(), 1, "one connector again");
    assert_eq!(connectors(&engine)[0]["id"].as_str(), Some(line.as_str()));
    assert!(engine.document().unwrap().pages[0].shapes.iter().all(|s| s.visio_id.as_deref() != Some(shape.as_str())));
    assert_eq!(engine.export().unwrap(), before, "undo restores the original package");
}

#[test]
fn a_loose_end_stays_where_it_was_and_bad_inputs_are_refused() {
    let mut engine = page();
    let a = engine.draw(0, 0, 1.0, 3.0, 2.0, 4.0).unwrap();
    let line = engine.add_connector_between(0, &EndTarget::Glue(a.clone(), None), &EndTarget::Free(7.0, 5.0)).unwrap();
    let shape = engine.insert_shape_on_connector(0, &line, 2).unwrap();
    let all = connectors(&engine);
    assert_eq!(all.len(), 2, "split into two connectors");
    let end_of = all.iter().find(|c| c["begin"]["glue"]["sheet"] == shape || c["end"]["glue"]["sheet"] == shape).unwrap();
    let _ = end_of;
    let loose = all.iter().find(|c| c["end"]["glue"].is_null()).expect("one half still has the loose end");
    assert!((loose["end"]["x"].as_f64().unwrap() - 7.0).abs() < 1e-6 && (loose["end"]["y"].as_f64().unwrap() - 5.0).abs() < 1e-6, "the loose end stays at (7, 5): {:?}", loose["end"]);
    assert_eq!(loose["begin"]["glue"]["sheet"].as_str(), Some(shape.as_str()));

    // a straight connector stays straight in both halves
    engine.set_connector_route_style(layoutcraft_engine::ConnectorRouteStyle::Straight);
    let b = engine.draw(0, 0, 8.0, 1.0, 9.0, 2.0).unwrap();
    let straight = engine.add_connector(0, &a, None, &b, None).unwrap();
    assert_eq!(connectors(&engine).iter().find(|c| c["id"] == straight.as_str()).unwrap()["begin"]["glue"]["sheet"].as_str(), Some(a.as_str()));
    engine.set_connector_route_style(layoutcraft_engine::ConnectorRouteStyle::RightAngle);
    let mid = engine.insert_shape_on_connector(0, &straight, 3).unwrap();
    let all = connectors(&engine);
    let find = |begin: &str, end: &str| -> String {
        let found = all.iter().find(|c| c["begin"]["glue"]["sheet"].as_str() == Some(begin) && c["end"]["glue"]["sheet"].as_str() == Some(end));
        found.unwrap_or_else(|| panic!("no connector from {begin} to {end}: {all:?}"))["id"].as_str().unwrap().to_string()
    };
    let document = engine.document().unwrap();
    let style_of = |id: &str| document.pages[0].connectors.iter().find(|c| c.visio_id.as_deref() == Some(id)).and_then(|c| c.route_style);
    assert_eq!(style_of(&find(&a, &mid)), Some(2), "the first half keeps the straight route style");
    assert_eq!(style_of(&find(&mid, &b)), Some(2), "the second half keeps the straight route style");

    // refusals change nothing
    let depth = engine.undo_depth();
    let bytes = engine.export().unwrap().to_vec();
    assert!(engine.insert_shape_on_connector(0, &a, 0).unwrap_err().contains("not a connector"));
    assert!(engine.insert_shape_on_connector(0, "999", 0).unwrap_err().contains("not a connector"));
    assert!(engine.insert_shape_on_connector(0, &line, 6).unwrap_err().contains("cannot be inserted"));
    assert!(engine.insert_shape_on_connector(0, &line, 9).is_err());
    assert_eq!(engine.undo_depth(), depth, "a refused insert adds no undo step");
    assert_eq!(engine.export().unwrap(), bytes, "a refused insert changes nothing");
}
