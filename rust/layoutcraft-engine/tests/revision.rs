//! Document revision token (docs/32-mcp.md): a stable token of the drawing's bytes for an assistant to check that its edit
//! is against the state it read; the same contents give the same token and an undo returns to the earlier one.
use layoutcraft_engine::Engine;

#[test]
fn the_revision_is_none_without_a_drawing_and_changes_with_edits_and_undo() {
    let mut engine = Engine::new();
    assert!(engine.revision().is_none(), "no drawing has no revision");

    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let opened = engine.revision().expect("a revision after a new drawing");
    assert_eq!(opened.len(), 16, "16 hex digits: {opened}");
    assert!(opened.bytes().all(|b| b.is_ascii_hexdigit()), "hex digits only: {opened}");

    // two drawings with the same contents have the same revision
    let mut other = Engine::new();
    other.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    assert_eq!(engine.revision(), other.revision(), "the same contents give the same revision");

    let shape = engine.draw(0, 0, 1.0, 5.0, 2.0, 6.0).unwrap();
    let drawn = engine.revision().expect("a revision after an edit");
    assert_ne!(drawn, opened, "an edit changes the revision");

    engine.edit(0, 8, &format!("{shape}\nBox"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let edited = engine.revision().expect("a revision after a text edit");
    assert_ne!(edited, drawn, "a second edit changes the revision again");

    assert!(engine.undo().unwrap());
    assert_eq!(engine.revision(), Some(drawn.clone()), "undo returns to the earlier revision");
    assert!(engine.redo().unwrap());
    assert_eq!(engine.revision(), Some(edited.clone()), "redo returns to the later revision");

    // a refused edit changes nothing, not even the revision
    assert!(engine.edit(0, 8, "no-such-shape\nBox", 0.0, 0.0, 0.0, 0.0, 0).is_err());
    assert_eq!(engine.revision(), Some(edited));
}
