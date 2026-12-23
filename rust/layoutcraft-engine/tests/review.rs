//! Todo T3-09 and T3-12 step 3: review a batch of changes, then keep it or reject it, each as one undo step.
use layoutcraft_engine::Engine;

fn start() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{a}\nKeep me"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    (engine, a)
}

/// A batch: one shape added, one moved, one text changed, one deleted.
fn batch(engine: &mut Engine, a: &str) {
    let b = engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{b}\nNew"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{a}\nChanged"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let gone = engine.draw(0, 0, 1.0, 4.0, 2.0, 5.0).unwrap();
    engine.edit(0, 4, &gone, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
}

#[test]
fn the_changes_since_the_review_began_are_listed_by_kind() {
    let (mut engine, a) = start();
    assert!(engine.review_changes().is_err(), "no review yet");
    engine.review_begin().unwrap();
    assert!(engine.review_begin().is_err(), "one review at a time");
    assert!(engine.review_changes().unwrap().diffs.is_empty(), "nothing has changed yet");
    batch(&mut engine, &a);
    let changes = engine.review_changes().unwrap();
    assert_eq!((changes.added, changes.removed, changes.changed), (1, 0, 1), "{:?}", changes.diffs);
    let json = changes.to_json();
    assert_eq!(json["differences"].as_array().unwrap().len(), 2);
}

#[test]
fn a_partial_keep_applies_only_the_chosen_differences_and_undo_brings_the_batch_back() {
    let (mut engine, a) = start();
    let c = engine.draw(0, 0, 4.0, 4.0, 5.0, 5.0).unwrap();
    engine.edit(0, 8, &format!("{c}\nGone"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.review_begin().unwrap();
    let b = engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{b}\nNew"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{a}\nChanged"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 4, &c, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let diffs = engine.review_changes().unwrap().diffs;
    assert_eq!(diffs.len(), 3, "{diffs:?}");
    let added_b = diffs.iter().position(|d| d.kind == "added" && d.what == "shape" && d.id == b).expect("b added");
    assert_eq!(engine.review_accept_partial(&[added_b]).unwrap(), 1);
    let label = |engine: &Engine, id: &str| {
        engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id)).map(|s| s.label.clone())
    };
    assert_eq!(label(&engine, &b).as_deref(), Some("New"), "the kept addition stays");
    assert_eq!(label(&engine, &a).as_deref(), Some("Keep me"), "the rejected text change went back to Before");
    assert_eq!(label(&engine, &c).as_deref(), Some("Gone"), "the rejected deletion went back to Before");
    assert!(!engine.review_active(), "the review is over");
    // one Undo brings the whole batch back; a second goes to Before
    assert!(engine.undo().unwrap());
    assert_eq!(label(&engine, &a).as_deref(), Some("Changed"));
    assert_eq!(label(&engine, &c), None);
    assert!(engine.undo().unwrap());
    assert_eq!(label(&engine, &b), None);
    assert_eq!(label(&engine, &a).as_deref(), Some("Keep me"));
    assert_eq!(label(&engine, &c).as_deref(), Some("Gone"));
}

#[test]
fn a_partial_keep_of_an_added_connector_copies_its_glue_and_all_or_none_match_accept_and_reject() {
    let (mut engine, a) = start();
    let c = engine.draw(0, 0, 4.0, 4.0, 5.0, 5.0).unwrap();
    engine.review_begin().unwrap();
    let connector = engine.add_connector(0, &a, None, &c, None).unwrap();
    engine.edit(0, 8, &format!("{a}\nChanged"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let diffs = engine.review_changes().unwrap().diffs;
    let added_connector = diffs.iter().position(|d| d.kind == "added" && d.what == "connector" && d.id == connector).expect("connector added");
    assert_eq!(engine.review_accept_partial(&[added_connector]).unwrap(), 1);
    let document = engine.document().unwrap();
    let line = document.pages[0].connectors.iter().find(|k| k.visio_id.as_deref() == Some(connector.as_str())).expect("connector kept");
    assert!(line.r#from.shape_id.as_deref().is_some_and(|id| id.ends_with(&a)), "glued to a: {:?}", line.r#from);
    assert!(line.to.shape_id.as_deref().is_some_and(|id| id.ends_with(&c)), "glued to c: {:?}", line.to);
    assert_eq!(document.pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(a.as_str())).unwrap().label, "Keep me");

    // keeping every difference is review_accept; keeping none is review_reject
    let (mut engine, a) = start();
    engine.review_begin().unwrap();
    let b = engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    assert_eq!(engine.review_changes().unwrap().diffs.len(), 1);
    assert_eq!(engine.review_accept_partial(&[0]).unwrap(), 1);
    assert!(!engine.review_active());
    assert!(engine.document().unwrap().pages[0].shapes.iter().any(|s| s.visio_id.as_deref() == Some(b.as_str())));
    assert!(engine.undo().unwrap());
    assert!(!engine.document().unwrap().pages[0].shapes.iter().any(|s| s.visio_id.as_deref() == Some(b.as_str())));
    let _ = a;
    engine.review_begin().unwrap();
    engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    assert_eq!(engine.review_accept_partial(&[]).unwrap(), 0);
    assert!(!engine.review_active());
    assert!(engine.undo().unwrap(), "a rejected batch can be brought back with one undo");
}

#[test]
fn a_partial_keep_refuses_bad_positions_and_page_changes_leaving_the_review_going() {
    let (mut engine, _) = start();
    engine.review_begin().unwrap();
    engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    let error = engine.review_accept_partial(&[7]).unwrap_err();
    assert!(error.contains("out of range"), "{error}");
    assert!(engine.review_changes().is_ok(), "a refused partial keep leaves the review going");
    engine.page_op(1, 0, 0, "Second").unwrap();
    let error = engine.review_accept_partial(&[0]).unwrap_err();
    assert!(error.contains("page"), "{error}");
    assert!(engine.review_changes().is_ok(), "still going after the page refusal");
}

#[test]
fn keeping_a_batch_makes_it_one_undo_step() {
    let (mut engine, a) = start();
    let before = engine.export().unwrap().to_vec();
    engine.review_begin().unwrap();
    let depth = engine.undo_depth();
    batch(&mut engine, &a);
    assert!(engine.undo_depth() > depth + 1, "the batch took several steps");
    assert_eq!(engine.review_accept().unwrap(), 5, "the five edits are merged");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    assert!(!engine.review_active());
    assert!(engine.undo().unwrap());
    assert_eq!(engine.export().unwrap().to_vec(), before, "one Undo takes the whole batch back");
}

#[test]
fn rejecting_a_batch_restores_the_drawing_and_one_undo_brings_the_batch_back() {
    let (mut engine, a) = start();
    let before_shapes = engine.document().unwrap().pages[0].shapes.len();
    engine.review_begin().unwrap();
    batch(&mut engine, &a);
    let after = engine.export().unwrap().to_vec();
    assert_eq!(engine.review_reject().unwrap(), 5);
    let page = &engine.document().unwrap().pages[0];
    assert_eq!(page.shapes.len(), before_shapes);
    assert_eq!(page.shapes.iter().find(|s| s.visio_id.as_deref() == Some(a.as_str())).unwrap().label, "Keep me", "the text is as it was");
    assert!(engine.undo().unwrap(), "the reject is an undo step");
    assert_eq!(engine.export().unwrap().to_vec(), after, "and it brings the rejected batch back");
    assert!(!engine.review_active());
}

#[test]
fn rejecting_when_nothing_changed_adds_no_undo_step() {
    let (mut engine, _) = start();
    engine.review_begin().unwrap();
    let depth = engine.undo_depth();
    assert_eq!(engine.review_reject().unwrap(), 0);
    assert_eq!(engine.undo_depth(), depth);
}

#[test]
fn the_before_picture_shows_the_page_as_it_was() {
    let (mut engine, a) = start();
    engine.review_begin().unwrap();
    batch(&mut engine, &a);
    let before = engine.review_before_svg(0).unwrap();
    let after = engine.svg(0, false).unwrap().unwrap();
    assert!(before.contains("Keep"), "Before shows the first text");
    assert!(!before.contains("Changed"), "Before does not show the new text");
    assert!(!before.contains(">New<"), "Before has no new shape");
    assert!(after.contains("Changed") && after.contains("New"));
}

#[test]
fn undoing_past_the_start_or_opening_another_drawing_ends_the_review() {
    let (mut engine, a) = start();
    engine.review_begin().unwrap();
    batch(&mut engine, &a);
    while engine.undo().unwrap() {}
    assert!(engine.review_changes().unwrap_err().contains("undone past"));
    assert!(!engine.review_active(), "and the review is over");
    let (mut engine, _) = start();
    engine.review_begin().unwrap();
    engine.new_blank(8.0, 6.0, false, "Other").unwrap();
    assert!(!engine.review_active(), "a new drawing ends it");
}

#[test]
fn the_before_picture_is_the_drawing_at_review_start_and_matches_the_after_size() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    engine.review_begin().unwrap();
    engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    let (bw, bh, before) = engine.review_before_rgba(0, 1.0).expect("the Before picture");
    let (aw, ah, after) = engine.review_after_rgba(0, 1.0).expect("the After picture");
    assert_eq!((bw, bh), (aw, ah), "Before and After have the same size for the same page and scale");
    assert!(bw > 0 && bh > 0);
    assert_ne!(before, after, "the added shape shows in After only");
    // after keeping, there is no Before drawing any more
    engine.review_accept().unwrap();
    assert!(engine.review_before_rgba(0, 1.0).is_err());
}
