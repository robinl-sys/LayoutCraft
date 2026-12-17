//! Callouts (`docs/45-containers.md`, "Callouts and lists"): a callout is tied to its target by Relationships cells; moving the target leaves
//! the callout where it is and only the tail follows; deleting the target leaves the callout.
use layoutcraft_engine::Engine;

fn two_shapes() -> (Engine, String, String) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    // draw kind 0 is a rectangle: the target 1 x 1 in, the callout 1 x 0.4 in above and to the right
    let target = engine.draw(0, 0, 2.0, 2.0, 3.0, 3.0).unwrap();
    let callout = engine.draw(0, 0, 3.2, 3.6, 4.2, 4.0).unwrap();
    (engine, callout, target)
}

fn frame(engine: &Engine, id: &str) -> (f64, f64, f64, f64) {
    let shape = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).unwrap().clone();
    (shape.x, shape.y, shape.w, shape.h)
}

fn tail_of(engine: &Engine, callout: &str) -> String {
    let package = engine.package.as_ref().unwrap();
    let part = package.pages().unwrap()[0].part.clone();
    let xml = package.text(&part).unwrap();
    let at = xml.find(&format!("<Shape ID='{callout}'")).unwrap();
    let end = at + xml[at..].find("</Shape>").unwrap();
    let shape = &xml[at..end];
    let start = shape.find("msvSDTargetIntersection").expect("the tail cell");
    shape[start..].chars().take(160).collect()
}

#[test]
fn attaching_ties_both_ends_and_undo_takes_it_back() {
    let (mut engine, callout, target) = two_shapes();
    assert_eq!(engine.callouts_json(0).unwrap(), "[]");
    engine.callout_attach(0, &callout, &target).unwrap();
    let links: serde_json::Value = serde_json::from_str(&engine.callouts_json(0).unwrap()).unwrap();
    assert_eq!(links, serde_json::json!([{ "callout": callout, "target": target }]));
    assert!(tail_of(&engine, &callout).contains("PNT("), "the tail is written");
    assert!(engine.callout_attach(0, &callout, &callout).is_err(), "not its own target");
    assert!(engine.undo().unwrap());
    assert_eq!(engine.callouts_json(0).unwrap(), "[]");
}

#[test]
fn moving_the_target_leaves_the_callout_and_moves_the_tail() {
    let (mut engine, callout, target) = two_shapes();
    engine.callout_attach(0, &callout, &target).unwrap();
    let (callout_before, tail_before) = (frame(&engine, &callout), tail_of(&engine, &callout));
    // op 2: move one shape by (a, b) inches
    engine.edit(0, 2, &target, 2.0, 1.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(frame(&engine, &callout), callout_before, "the callout stays where it is");
    assert_ne!(tail_of(&engine, &callout), tail_before, "the tail follows the target");
    // the link survives the move
    assert_eq!(serde_json::from_str::<serde_json::Value>(&engine.callouts_json(0).unwrap()).unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn deleting_the_target_leaves_the_callout_on_the_page() {
    let (mut engine, callout, target) = two_shapes();
    engine.callout_attach(0, &callout, &target).unwrap();
    engine.edit(0, 4, &target, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(engine.document().unwrap().pages[0].shapes.iter().any(|s| s.visio_id.as_deref() == Some(callout.as_str())));
    assert_eq!(engine.callouts_json(0).unwrap(), "[]", "nothing is left to tie it to");
}

#[test]
fn a_callout_has_one_target_and_can_be_let_go() {
    let (mut engine, callout, target) = two_shapes();
    let other = engine.draw(0, 0, 6.0, 6.0, 7.0, 7.0).unwrap();
    engine.callout_attach(0, &callout, &target).unwrap();
    engine.callout_attach(0, &callout, &other).unwrap();
    let links: serde_json::Value = serde_json::from_str(&engine.callouts_json(0).unwrap()).unwrap();
    assert_eq!(links, serde_json::json!([{ "callout": callout, "target": other }]), "the first target was let go");
    engine.callout_detach(0, &callout).unwrap();
    assert_eq!(engine.callouts_json(0).unwrap(), "[]");
    assert!(engine.callout_detach(0, &callout).is_err());
}
