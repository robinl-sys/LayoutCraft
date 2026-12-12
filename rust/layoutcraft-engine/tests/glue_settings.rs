//! The drawing's glue settings are kept in the file, are one undo step, and refuse bits that do not exist. Runs without
//! the private corpus.
use layoutcraft_engine::{gluesettings as bits, Engine};

#[test]
fn glue_settings_are_saved_with_the_drawing() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let start = engine.glue_settings();
    assert!(start.glues() && start.to_connection_points(), "a new drawing glues to connection points: {start:?}");
    let depth = engine.undo_depth();
    engine.set_glue_settings(bits::GLUE_TO_GUIDES).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert!(engine.glue_settings().glues() && !engine.glue_settings().to_connection_points());
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    assert_eq!(reopened.glue_settings().0, bits::GLUE_TO_GUIDES, "kept in the file");
    engine.set_glue_settings(bits::GLUE_OFF | bits::GLUE_TO_CONNECTION_POINTS).unwrap();
    assert!(!engine.glue_settings().glues() && !engine.glue_settings().to_connection_points(), "off wins");
    engine.undo().unwrap();
    assert_eq!(engine.glue_settings().0, bits::GLUE_TO_GUIDES);
    assert!(engine.set_glue_settings(0x10).is_err(), "0x10 is no glue setting");
}
