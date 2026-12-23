//! The shipped Callouts stencil: its shapes attach to the shape they are dropped on.
use layoutcraft_engine::Engine;

/// The (callout, target) pairs of the first page.
fn links(engine: &Engine) -> Vec<(String, String)> {
    let all: serde_json::Value = serde_json::from_str(&engine.callouts_json(0).unwrap()).unwrap();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    all.as_array().unwrap().iter().map(|l| (text(&l["callout"]), text(&l["target"]))).collect()
}

#[test]
fn a_callout_shape_dropped_onto_a_shape_attaches_to_it_and_one_dropped_beside_does_not() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let target = engine.draw(0, 0, 2.0, 2.0, 4.0, 3.0).unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("Callouts").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = opened["masters"][0]["id"].as_str().map(str::to_string).unwrap_or_else(|| opened["masters"][0]["id"].to_string());
    let beside = engine.stencil_drop(0, index, &master, 8.0, 6.0).unwrap();
    assert!(links(&engine).is_empty(), "nothing under the drop point: a plain shape");
    let depth = engine.undo_depth();
    let made = engine.stencil_drop(0, index, &master, 3.0, 2.5).unwrap();
    assert_ne!(made, beside);
    assert_eq!(links(&engine), [(made.clone(), target.clone())]);
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let place = |id: &str| {
        let s = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).unwrap();
        (s.x, s.y, s.w, s.h)
    };
    let (c, t) = (place(&made), place(&target));
    assert!(c.0 > t.0 && c.1 + c.3 < t.1, "it stands above and to the right of its target: {c:?} {t:?}");
    engine.undo().unwrap();
    assert!(links(&engine).is_empty());
}

#[test]
fn a_callout_shape_dropped_inside_a_container_stays_an_ordinary_shape() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let member = engine.draw(0, 0, 2.0, 2.0, 3.0, 3.0).unwrap();
    let container = engine.insert_container(0, std::slice::from_ref(&member)).unwrap();
    let opened: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("Callouts").unwrap()).unwrap();
    let index = opened["index"].as_u64().unwrap() as usize;
    let master = opened["masters"][0]["id"].as_str().map(str::to_string).unwrap_or_else(|| opened["masters"][0]["id"].to_string());
    // in the container's margin, beside its member
    engine.stencil_drop(0, index, &master, 1.9, 2.5).unwrap();
    assert!(links(&engine).is_empty(), "the container is not made the target: {:?}", links(&engine));
    // on the member itself (clear of the shape just dropped) it attaches
    let made = engine.stencil_drop(0, index, &master, 2.8, 2.95).unwrap();
    assert_eq!(links(&engine), [(made, member)], "not {container}");
}
