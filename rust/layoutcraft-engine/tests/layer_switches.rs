//! A layer's Active, Snap and Glue switches are kept in the file and used: new shapes go onto the active layers in the
//! same undo step, and shapes on a layer with Snap or Glue off are listed as kept from snapping or gluing. Runs without
//! the private corpus.
use layoutcraft_engine::Engine;

fn layers_of(engine: &Engine, id: &str) -> Vec<u32> {
    engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).unwrap().layers.clone()
}

#[test]
fn active_snap_and_glue_switches_are_kept_and_used() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.page_op(7, 0, 0, "Notes").unwrap();
    engine.page_op(7, 0, 0, "Walls").unwrap();
    let switches = engine.layer_switches(0).unwrap();
    assert!(switches.len() == 2 && switches.iter().all(|l| !l.active && l.snap && l.glue), "a new layer: {switches:?}");
    let before = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    assert!(layers_of(&engine, &before).is_empty(), "no active layer: no layer");
    // Notes active; Walls neither snapped nor glued to
    let notes = switches[0].index as usize;
    let walls = switches[1].index as usize;
    engine.page_op(8, 0, notes, "||||1").unwrap();
    engine.page_op(8, 0, walls, "|||||0|0").unwrap();
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let kept = reopened.layer_switches(0).unwrap();
    assert!(kept[0].active && kept[0].snap && kept[0].glue && !kept[1].active && !kept[1].snap && !kept[1].glue, "kept in the file: {kept:?}");
    // a new shape goes onto the active layer, in the one undo step that adds it
    let depth = engine.undo_depth();
    let drawn = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(layers_of(&engine, &drawn), vec![notes as u32]);
    engine.undo().unwrap();
    assert!(engine.document().unwrap().pages[0].shapes.iter().all(|s| s.visio_id.as_deref() != Some(drawn.as_str())), "one undo takes it away");
    // a shape on Walls is kept from gluing and snapping; one on Notes is not
    engine.edit(0, 16, &before, walls as f64, 0.0, 0.0, 0.0, 1).unwrap();
    let curve = engine.draw_curve(0, &[(5.0, 5.0), (6.0, 6.0), (7.0, 5.0), (8.0, 6.0)]).unwrap();
    assert!(engine.shapes_kept_from(0, true).contains(&before) && engine.shapes_kept_from(0, false).contains(&before));
    assert!(!engine.shapes_kept_from(0, true).contains(&curve), "the curve is on Notes only: {:?}", layers_of(&engine, &curve));
}
