//! Linking a table to shapes by key (docs/52, "Linking data"): matches by text, keeps hand-typed values, one undo step.
use layoutcraft_engine::Engine;

fn field(engine: &Engine, id: &str, name: &str) -> Option<String> {
    let model = serde_json::to_value(engine.document().unwrap()).unwrap();
    let shape = model["pages"][0]["shapes"].as_array().unwrap().iter().find(|s| s["visioId"].as_str() == Some(id)).unwrap().clone();
    shape["data"].as_array()?.iter().find(|r| r["name"] == name).map(|r| r["value"].as_str().unwrap_or("").to_string())
}

fn table(text: &str) -> Vec<Vec<String>> {
    text.lines().map(|l| l.split(',').map(str::to_string).collect()).collect()
}

fn drawing() -> (Engine, String, String) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 5.0, 2.5, 5.8).unwrap();
    let b = engine.draw(0, 0, 4.0, 5.0, 5.5, 5.8).unwrap();
    (engine, a, b)
}

#[test]
fn rows_become_shape_data_of_the_shapes_whose_text_is_the_key() {
    let (mut engine, a, b) = drawing();
    engine.edit(0, 8, &format!("{}\n{}", a, "Web server"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.edit(0, 8, &format!("{}\n{}", b, "Database"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let rows = table("Name,Owner,Cost\nweb server,Ann,100\nDatabase ,Bo,250\nCache,Cy,5");
    let depth = engine.undo_depth();
    let report = engine.link_data(0, &rows, "name", None, false, &[]).unwrap();
    assert_eq!(report.linked, 2);
    assert_eq!(report.written, 4);
    assert_eq!(report.unmatched_rows, vec!["Cache".to_string()]);
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Ann"));
    assert_eq!(field(&engine, &b, "Cost").as_deref(), Some("250"));
    assert!(engine.link_data(0, &rows, "Nope", None, false, &[]).is_err());
    engine.undo().unwrap();
    assert_eq!(field(&engine, &a, "Owner"), None, "undo takes the data away");
}

#[test]
fn a_refresh_keeps_a_hand_typed_value_unless_told_to_overwrite() {
    let (mut engine, a, _b) = drawing();
    engine.edit(0, 8, &format!("{}\n{}", a, "Web server"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.link_data(0, &table("Name,Owner\nWeb server,Ann"), "Name", None, false, &[]).unwrap();
    // the owner is changed by hand, then the table is refreshed with new data
    engine.edit(0, 17, &format!("{a}\n{}", serde_json::json!({"name":"Owner","label":"Owner","value":"Zed","type":0})), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let fresh = table("Name,Owner\nWeb server,Bea");
    let kept = engine.link_data(0, &fresh, "Name", None, false, &[]).unwrap();
    assert_eq!((kept.kept, kept.written), (1, 0));
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Zed"));
    let depth = engine.undo_depth();
    let over = engine.link_data(0, &fresh, "Name", None, true, &[]).unwrap();
    assert_eq!(over.written, 1);
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Bea"));
    // linking again changes nothing and makes no undo step
    assert_eq!(engine.link_data(0, &fresh, "Name", None, true, &[]).unwrap().written, 0);
    assert_eq!(engine.undo_depth(), depth + 1);
}

#[test]
fn the_key_can_be_a_shape_data_field_instead_of_the_text() {
    let (mut engine, a, _b) = drawing();
    engine.edit(0, 17, &format!("{a}\n{}", serde_json::json!({"name":"Asset","label":"Asset","value":"A-7","type":0})), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let report = engine.link_data(0, &table("Asset,Status\nA-7,Live"), "Asset", Some("Asset"), false, &[]).unwrap();
    assert_eq!(report.linked, 1);
    assert_eq!(field(&engine, &a, "Status").as_deref(), Some("Live"));
}

#[test]
fn a_refresh_replaces_an_older_table_value_but_keeps_a_hand_typed_one() {
    let (mut engine, a, _b) = drawing();
    engine.edit(0, 8, &format!("{}\n{}", a, "Web server"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let first = engine.link_data(0, &table("Name,Owner\nWeb server,Ann"), "Name", None, false, &[]).unwrap();
    assert_eq!((first.written, first.refreshed, first.kept), (1, 0, 0));
    // the table changes: the old table value is replaced, one undo step, and undo brings it back
    let depth = engine.undo_depth();
    let second = engine.link_data(0, &table("Name,Owner\nWeb server,Bea"), "Name", None, false, &[]).unwrap();
    assert_eq!((second.written, second.refreshed, second.kept), (1, 1, 0), "an older table value is refreshed, not kept");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Bea"));
    engine.undo().unwrap();
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Ann"));
    engine.link_data(0, &table("Name,Owner\nWeb server,Bea"), "Name", None, false, &[]).unwrap();
    // the record is saved with the drawing: after saving and opening again the older table value is still known
    let bytes = engine.export().unwrap().to_vec();
    let mut opened = Engine::new();
    opened.open(bytes).unwrap();
    let third = opened.link_data(0, &table("Name,Owner\nWeb server,Cy"), "Name", None, false, &[]).unwrap();
    assert_eq!((third.written, third.refreshed, third.kept), (1, 1, 0));
    assert_eq!(field(&opened, &a, "Owner").as_deref(), Some("Cy"));
    // a value changed by hand is kept, and an overwrite counts as a hand-typed replacement, not a refresh
    engine.edit(0, 17, &format!("{a}\n{}", serde_json::json!({"name":"Owner","label":"Owner","value":"Zed","type":0})), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let kept = engine.link_data(0, &table("Name,Owner\nWeb server,Dee"), "Name", None, false, &[]).unwrap();
    assert_eq!((kept.written, kept.refreshed, kept.kept), (0, 0, 1));
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Zed"));
    let over = engine.link_data(0, &table("Name,Owner\nWeb server,Eve"), "Name", None, true, &[]).unwrap();
    assert_eq!((over.written, over.refreshed, over.kept), (1, 0, 0));
    assert_eq!(field(&engine, &a, "Owner").as_deref(), Some("Eve"));
    let again = engine.link_data(0, &table("Name,Owner\nWeb server,Fee"), "Name", None, false, &[]).unwrap();
    assert_eq!((again.written, again.refreshed, again.kept), (1, 1, 0), "after the overwrite the new value is the table's");
}
