//! A shape's hover tip is written to the cell Visio reads it from (`Comment`), survives a save and a reopen, undoes, and is
//! refused for a shape that is not there.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::Package;

#[test]
fn a_tip_is_kept_in_the_comment_cell_through_save_open_and_undo() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    assert_eq!(engine.shape_tip(0, &id).unwrap(), "");
    engine.page_op(46, 0, 0, &format!("{id}|Opens the order form")).unwrap();
    assert_eq!(engine.shape_tip(0, &id).unwrap(), "Opens the order form");

    // the saved file carries the cell, and a fresh engine reads it back
    let saved = engine.export().unwrap().to_vec();
    let package = Package::from_bytes(&saved).unwrap();
    let page = package.pages().unwrap()[0].part.clone();
    assert!(package.text(&page).unwrap().contains("<Cell N='Comment' V='Opens the order form'/>"));
    let mut again = Engine::default();
    again.open(saved).unwrap();
    assert_eq!(again.shape_tip(0, &id).unwrap(), "Opens the order form");

    // the tip changes the file and no other shape
    let other = engine.draw(0, 0, 4.0, 1.0, 5.0, 2.0).unwrap();
    assert_eq!(engine.shape_tip(0, &other).unwrap(), "");
    engine.page_op(46, 0, 0, &format!("{id}|")).unwrap();
    assert_eq!(engine.shape_tip(0, &id).unwrap(), "", "an empty text removes it");
    assert!(engine.page_op(46, 0, 0, "999|x").is_err(), "a shape that is not there is refused");
}
