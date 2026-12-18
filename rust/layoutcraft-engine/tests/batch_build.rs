//! A page batch (issue #325): shapes, their text and connectors drawn inside `begin_batch`/`end_batch` are
//! written once as ONE undo step and give the same document as the same commands run one at a time.
use layoutcraft_engine::{EndTarget, Engine};

fn build(engine: &mut Engine, batch: bool) {
    engine.new_blank(30.0, 20.0, false, "Page-1").unwrap();
    if batch {
        engine.begin_batch(0).unwrap();
    }
    let ids: Vec<String> = (0..8)
        .map(|n| {
            let id = engine.draw(0, 0, 1.0 + f64::from(n) * 2.0, 2.0, 2.5 + f64::from(n) * 2.0, 2.8).unwrap();
            engine.edit(0, 8, &format!("{id}\nBox {n}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
            id
        })
        .collect();
    for pair in ids.windows(2) {
        engine.add_connector_between(0, &EndTarget::Glue(pair[0].clone(), None), &EndTarget::Glue(pair[1].clone(), None)).unwrap();
    }
    if batch {
        let summary = engine.end_batch().unwrap();
        assert_eq!((summary.shapes, summary.connectors, summary.page), (8, 7, 0));
    }
}

#[test]
fn a_batch_builds_the_same_drawing_as_one_command_at_a_time_in_one_undo_step() {
    let (mut one_by_one, mut batched) = (Engine::new(), Engine::new());
    build(&mut one_by_one, false);
    build(&mut batched, true);
    assert_eq!(serde_json::to_value(batched.document().unwrap()).unwrap(), serde_json::to_value(one_by_one.document().unwrap()).unwrap());
    assert_eq!(batched.undo_depth(), 1, "the whole batch is one undo step");
    assert!(one_by_one.undo_depth() > 1);
    // undo and redo of the batch
    assert!(batched.undo().unwrap());
    assert!(batched.document().unwrap().pages[0].shapes.is_empty());
    assert!(batched.redo().unwrap());
    assert_eq!(serde_json::to_value(batched.document().unwrap()).unwrap(), serde_json::to_value(one_by_one.document().unwrap()).unwrap());
}

#[test]
fn a_batch_refuses_other_commands_and_can_be_cancelled() {
    let mut engine = Engine::new();
    engine.new_blank(10.0, 8.0, false, "Page-1").unwrap();
    assert!(engine.end_batch().is_err(), "no batch is open");
    engine.begin_batch(0).unwrap();
    assert!(engine.begin_batch(0).is_err(), "a second batch is refused");
    let id = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    let err = engine.edit(0, 2, &id, 0.5, 0.0, 0.0, 0.0, 0).unwrap_err();
    assert!(err.contains("batch is open"), "{err}");
    assert!(engine.undo().is_err(), "undo waits for the batch");
    assert_eq!(engine.cancel_batch().unwrap(), 1);
    assert!(engine.document().unwrap().pages[0].shapes.is_empty(), "cancel writes nothing");
    // text of an existing shape can be set inside a batch too
    let fixed = engine.draw(0, 0, 1.0, 4.0, 3.0, 5.0).unwrap();
    engine.begin_batch(0).unwrap();
    engine.edit(0, 8, &format!("{fixed}\nChanged"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.end_batch().unwrap();
    assert_eq!(engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(fixed.as_str())).unwrap().label, "Changed");
}
