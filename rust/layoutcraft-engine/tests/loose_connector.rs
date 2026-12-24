//! A connector with a loose end stores the right-angle line that is shown.
use layoutcraft_engine::{EndTarget, Engine};

fn route(engine: &Engine, id: &str) -> Vec<(f64, f64)> {
    let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let one = all.as_array().unwrap().iter().find(|c| c["id"] == id).expect("the connector");
    one["route"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
}

fn right_angled(route: &[(f64, f64)]) -> bool {
    route.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6)
}

#[test]
fn the_stored_route_turns_at_right_angles_and_follows_the_shape_and_the_loose_end() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Loose").unwrap();
    let shape = engine.draw(0, 0, 1.0, 4.0, 2.0, 5.0).unwrap();
    let id = engine.add_connector_between(0, &EndTarget::Glue(shape.clone(), None), &EndTarget::Free(6.0, 1.0)).unwrap();
    let ends_on_loose = |line: &[(f64, f64)], at: (f64, f64)| (line.last().unwrap().0 - at.0).abs() < 1e-6 && (line.last().unwrap().1 - at.1).abs() < 1e-6;
    let made = route(&engine, &id);
    assert!(made.len() > 2 && right_angled(&made) && ends_on_loose(&made, (6.0, 1.0)), "{made:?}");

    engine.edit(0, 2, &shape, 0.0, 0.7, 0.0, 0.0, 0).unwrap();
    let followed = route(&engine, &id);
    assert!(followed.len() > 2 && right_angled(&followed) && followed[0] != made[0], "{followed:?}");

    engine.move_connector_end(0, &id, false, None, (7.0, 2.5)).unwrap();
    let pulled = route(&engine, &id);
    assert!(pulled.len() > 2 && right_angled(&pulled) && ends_on_loose(&pulled, (7.0, 2.5)), "{pulled:?}");
}
