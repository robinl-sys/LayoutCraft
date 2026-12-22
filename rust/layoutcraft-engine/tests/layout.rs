//! Automatic layout (docs/52, "Automatic layout"): layers along the connectors, deterministic, locked shapes stay, one undo step.
use layoutcraft_engine::Engine;

fn centre(engine: &Engine, id: &str) -> (f64, f64) {
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let s = model["pages"][0]["shapes"].as_array().unwrap().iter().find(|s| s["visioId"].as_str() == Some(id)).unwrap().clone();
    let f = |k: &str| s[k].as_f64().unwrap();
    ((f("x") + f("w") / 2.0) / 96.0, (f("y") + f("h") / 2.0) / 96.0) // inches, y DOWN
}

/// A diamond of arrows scattered over the page: a -> b, a -> c, b -> d, c -> d, plus d -> a (a loop).
fn scattered() -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // corners in page inches, y up: a is near the top of the page, d near the bottom
    let a = engine.draw(0, 0, 6.0, 7.0, 7.0, 7.6).unwrap();
    let b = engine.draw(0, 0, 1.0, 2.9, 2.0, 3.5).unwrap();
    let c = engine.draw(0, 0, 8.0, 5.9, 9.0, 6.5).unwrap();
    let d = engine.draw(0, 0, 3.0, 0.9, 4.0, 1.5).unwrap();
    for (from, to) in [(&a, &b), (&a, &c), (&b, &d), (&c, &d), (&d, &a)] {
        engine.add_connector(0, from, None, to, None).unwrap();
    }
    (engine, vec![a, b, c, d])
}

#[test]
fn a_downward_layout_puts_each_shape_below_the_shapes_that_point_to_it() {
    let (mut engine, ids) = scattered();
    let depth = engine.undo_depth();
    let moved = engine.layout_apply(0, &[], true, 1).unwrap();
    assert!(moved >= 3, "shapes were moved: {moved}");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let at: Vec<(f64, f64)> = ids.iter().map(|id| centre(&engine, id)).collect();
    let (a, b, c, d) = (at[0], at[1], at[2], at[3]);
    assert!(b.1 > a.1 && c.1 > a.1, "b and c are below a (y grows downward): {at:?}");
    assert!((b.1 - c.1).abs() < 1e-6, "b and c are in one layer");
    assert!(d.1 > b.1 && d.1 > c.1, "d is below both: {at:?}");
    assert!((b.0 - c.0).abs() > 0.5, "b and c are side by side");
    // the arrow d -> a closes a loop and does not pull a below d
    assert!(a.1 < d.1);
    // they do not overlap
    for (i, p) in at.iter().enumerate() {
        for q in &at[i + 1..] {
            assert!((p.0 - q.0).abs() > 0.9 || (p.1 - q.1).abs() > 0.5, "no two shapes on top of each other: {at:?}");
        }
    }
    engine.undo().unwrap();
    assert_eq!(centre(&engine, &ids[0]), (6.5, 1.2), "undo puts the shapes back");
}

#[test]
fn the_same_drawing_gives_the_same_layout_and_a_laid_out_drawing_is_left_alone() {
    let (a, ids_a) = scattered();
    let (b, ids_b) = scattered();
    let plan_a = a.layout_plan(0, &[], false, 2).unwrap();
    let plan_b = b.layout_plan(0, &[], false, 2).unwrap();
    assert_eq!(plan_a.len(), plan_b.len());
    for (x, y) in plan_a.iter().zip(&plan_b) {
        assert_eq!((x.dx, x.dy), (y.dx, y.dy));
    }
    let _ = (ids_a, ids_b);
    let (mut engine, _) = scattered();
    engine.layout_apply(0, &[], false, 0).unwrap();
    let depth = engine.undo_depth();
    assert_eq!(engine.layout_apply(0, &[], false, 0).unwrap(), 0, "already laid out");
    assert_eq!(engine.undo_depth(), depth, "no undo step for nothing");
    assert!(engine.layout_plan(0, &[], true, 9).is_err());
}

#[test]
fn a_left_to_right_layout_runs_along_x_and_a_selection_leaves_the_rest() {
    let (mut engine, ids) = scattered();
    let outside = centre(&engine, &ids[3]);
    engine.layout_apply(0, &ids[..3], false, 1).unwrap();
    let (a, b, c) = (centre(&engine, &ids[0]), centre(&engine, &ids[1]), centre(&engine, &ids[2]));
    assert!(b.0 > a.0 && c.0 > a.0, "b and c are to the right of a: {a:?} {b:?} {c:?}");
    assert_eq!(centre(&engine, &ids[3]), outside, "a shape outside the selection stays");
}

#[test]
fn a_tree_layout_centres_each_parent_over_its_children_and_a_chosen_root_turns_the_tree() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let root = engine.draw(0, 0, 1.0, 6.0, 2.2, 6.6).unwrap();
    let left = engine.draw(0, 0, 1.0, 2.0, 2.0, 2.6).unwrap();
    let right = engine.draw(0, 0, 5.0, 4.0, 6.0, 4.6).unwrap();
    let leaf = engine.draw(0, 0, 8.0, 1.0, 9.0, 1.6).unwrap();
    for (from, to) in [(&root, &left), (&root, &right), (&left, &leaf)] {
        engine.add_connector(0, from, None, to, None).unwrap();
    }
    let depth = engine.undo_depth();
    assert!(engine.layout_tree_plan(0, &[], true, 1, Some("999")).is_err(), "an unknown root is refused");
    let moves = engine.layout_tree_plan(0, &[], true, 1, None).unwrap();
    assert!(!moves.is_empty());
    let moved = engine.layout_tree_apply(0, &[], true, 1, None).unwrap();
    assert_eq!(moved, moves.len());
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let at: Vec<(f64, f64)> = [&root, &left, &right, &leaf].iter().map(|id| centre(&engine, id)).collect();
    assert!(at[1].1 > at[0].1 && at[2].1 > at[0].1, "children are below the root: {at:?}");
    assert!((at[1].1 - at[2].1).abs() < 1e-6, "children are side by side in one row: {at:?}");
    assert!(at[3].1 > at[1].1, "the grandchild is below its parent: {at:?}");
    assert!((at[0].0 - (at[1].0 + at[2].0) / 2.0).abs() < 1e-6, "the root is centred over its two children: {at:?}");
    assert!(at[1].0 < at[2].0 || at[1].0 > at[2].0, "children are apart across");
    // choosing the grandchild as root turns the whole tree: the old root is now a leaf below the new root
    engine.undo().unwrap();
    assert_eq!(engine.undo_depth(), depth);
    engine.layout_tree_apply(0, &[], true, 1, Some(&leaf)).unwrap();
    let at: Vec<(f64, f64)> = [&root, &left, &right, &leaf].iter().map(|id| centre(&engine, id)).collect();
    assert!(at[1].1 > at[3].1, "with the grandchild as root its old parent is below it: {at:?}");
    assert!(at[0].1 > at[1].1, "the old root is below that: {at:?}");
}

#[test]
fn a_shape_with_two_parents_hangs_under_the_one_chosen() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let left = engine.draw(0, 0, 1.0, 6.0, 2.0, 6.6).unwrap();
    let right = engine.draw(0, 0, 6.0, 6.0, 7.0, 6.6).unwrap();
    let shared = engine.draw(0, 0, 3.0, 2.0, 4.0, 2.6).unwrap();
    for from in [&left, &right] {
        engine.add_connector(0, from, None, &shared, None).unwrap();
    }
    let choices = engine.layout_tree_choices(0, &[]).unwrap();
    assert_eq!(choices.len(), 1, "{choices:?}");
    assert!(choices[0].0 == shared && choices[0].1.contains(&left) && choices[0].1.contains(&right), "{choices:?}");
    for parent in [&left, &right] {
        engine.layout_tree_apply_with(0, &[], true, 1, None, &[(shared.clone(), parent.clone())]).unwrap();
        assert!((centre(&engine, &shared).0 - centre(&engine, parent).0).abs() < 1e-6, "the shared shape is under {parent}");
        engine.undo().unwrap();
    }
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert!(engine.layout_tree_plan_with(0, &[], true, 1, None, &[pair(&left, &right)]).is_err(), "no connector between them");
    assert!(engine.layout_tree_plan_with(0, &[], true, 1, Some(&left), &[pair(&shared, &left)]).is_err(), "not with a root");
}

#[test]
fn a_tree_layout_left_to_right_puts_parents_left_of_their_children() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let parent = engine.draw(0, 0, 1.0, 5.0, 2.2, 5.6).unwrap();
    let child = engine.draw(0, 0, 8.0, 1.0, 9.0, 1.6).unwrap();
    engine.add_connector(0, &parent, None, &child, None).unwrap();
    engine.layout_tree_apply(0, &[], false, 1, Some(&parent)).unwrap();
    let (p, c) = (centre(&engine, &parent), centre(&engine, &child));
    assert!(c.0 > p.0 && (c.1 - p.1).abs() < 1e-6, "the child is to the right of the parent on the same row: {p:?} {c:?}");
}

fn shape_centre(engine: &Engine, id: &str) -> (f64, f64) {
    let s = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).unwrap();
    (s.x + s.w / 2.0, s.y + s.h / 2.0)
}

#[test]
fn a_container_and_a_list_move_as_units_with_their_contents() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 4.0, 2.0, 4.5).unwrap();
    let b = engine.draw(0, 0, 1.4, 3.0, 2.4, 3.5).unwrap();
    let container = engine.insert_container(0, &[a.clone(), b.clone()]).unwrap();
    let c = engine.draw(0, 0, 7.0, 1.0, 8.0, 1.5).unwrap();
    engine.add_connector(0, &a, None, &c, None).unwrap();
    let before: Vec<(f64, f64)> = [&container, &a, &b, &c].iter().map(|id| shape_centre(&engine, id)).collect();
    let depth = engine.undo_depth();
    let moved = engine.layout_apply(0, &[], true, 1).unwrap();
    assert!(moved >= 1, "the unit and the outside shape moved");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let after: Vec<(f64, f64)> = [&container, &a, &b, &c].iter().map(|id| shape_centre(&engine, id)).collect();
    let delta = |i: usize| (after[i].0 - before[i].0, after[i].1 - before[i].1);
    assert!(delta(0).0.abs() > 1.0 || delta(0).1.abs() > 1.0, "the container unit moved");
    for member in [1, 2] {
        assert!((delta(member).0 - delta(0).0).abs() < 1e-6 && (delta(member).1 - delta(0).1).abs() < 1e-6, "member {member} moved with its container: unit {:?} member {:?}", delta(0), delta(member));
    }
    assert!(after[0].1 < after[3].1, "the container unit is above the shape it points to (model y runs down)");
    engine.undo().unwrap();
    let back: Vec<(f64, f64)> = [&container, &a, &b, &c].iter().map(|id| shape_centre(&engine, id)).collect();
    assert_eq!(back, before, "undo restores the unit");

    // a list: its items move with the list box
    let mut listed = Engine::new();
    listed.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let i1 = listed.draw(0, 0, 1.0, 5.0, 2.0, 5.5).unwrap();
    let i2 = listed.draw(0, 0, 1.2, 4.0, 2.2, 4.5).unwrap();
    let list = listed.list_create(0, &[i1.clone(), i2.clone()], 0).unwrap();
    let out = listed.draw(0, 0, 8.0, 1.0, 9.0, 1.5).unwrap();
    listed.add_connector(0, &i1, None, &out, None).unwrap();
    let before: Vec<(f64, f64)> = [&list, &i1, &i2, &out].iter().map(|id| shape_centre(&listed, id)).collect();
    let moved = listed.layout_apply(0, &[], true, 1).unwrap();
    assert!(moved >= 1);
    let after: Vec<(f64, f64)> = [&list, &i1, &i2, &out].iter().map(|id| shape_centre(&listed, id)).collect();
    let delta = |i: usize| (after[i].0 - before[i].0, after[i].1 - before[i].1);
    assert!(delta(0).0.abs() > 1.0 || delta(0).1.abs() > 1.0, "the list unit moved");
    for item in [1, 2] {
        assert!((delta(item).0 - delta(0).0).abs() < 1e-6 && (delta(item).1 - delta(0).1).abs() < 1e-6, "item {item} moved with its list: unit {:?} item {:?}", delta(0), delta(item));
    }
}

#[test]
fn a_connector_that_skips_layers_leaves_room_for_itself_in_the_layers_it_crosses() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 4.5, 7.0, 5.5, 7.5).unwrap();
    let b = engine.draw(0, 0, 1.0, 4.0, 2.0, 4.5).unwrap();
    let c = engine.draw(0, 0, 8.0, 4.0, 9.0, 4.5).unwrap();
    let d = engine.draw(0, 0, 4.5, 1.0, 5.5, 1.5).unwrap();
    for (from, to) in [(&a, &b), (&a, &c), (&b, &d), (&c, &d), (&a, &d)] {
        engine.add_connector(0, from, None, to, None).unwrap();
    }
    engine.layout_apply(0, &[], true, 1).unwrap();
    let at: Vec<(f64, f64)> = [&a, &b, &c, &d].iter().map(|id| centre(&engine, id)).collect();
    let (a, b, c, d) = (at[0], at[1], at[2], at[3]);
    assert!(b.1 > a.1 && c.1 > a.1 && d.1 > b.1 && d.1 > c.1, "three layers down: {at:?}");
    assert!((b.1 - c.1).abs() < 1e-6, "b and c are in the same layer: {at:?}");
    // normal spacing: a gap of 0.5 in between neighbours; the long edge a -> d has a dummy between b and c, taking a gap of its own
    assert!(c.0 - b.0 > 1.75, "room is left between b and c for the connector that skips their layer: {at:?}");
}

#[test]
fn a_shape_lines_up_under_the_one_that_points_to_it() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // a points to b and c, c points to d
    let a = engine.draw(0, 0, 4.0, 7.0, 5.0, 7.6).unwrap();
    let b = engine.draw(0, 0, 1.0, 5.0, 2.0, 5.6).unwrap();
    let c = engine.draw(0, 0, 7.0, 5.0, 8.0, 5.6).unwrap();
    let d = engine.draw(0, 0, 2.0, 1.0, 3.0, 1.6).unwrap();
    for (from, to) in [(&a, &b), (&a, &c), (&c, &d)] {
        engine.add_connector(0, from, None, to, None).unwrap();
    }
    engine.layout_apply(0, &[], true, 1).unwrap();
    let (a, b, c, d) = (centre(&engine, &a), centre(&engine, &b), centre(&engine, &c), centre(&engine, &d));
    assert!((d.0 - c.0).abs() < 1e-6, "d is straight below c, not below the middle of the page: {c:?} {d:?}");
    assert!(b.0 < a.0 && a.0 < c.0, "a stays between the two it points to: {a:?} {b:?} {c:?}");
    assert!(c.0 - b.0 > 1.0, "b and c keep their gap");
    assert!(engine.layout_plan(0, &[], true, 1).unwrap().is_empty(), "laid out again, nothing moves");
}
