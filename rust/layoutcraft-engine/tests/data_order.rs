//! Shape Data rows keep the order they are moved to (their SortKey cells), and a move touches nothing else of a row.
//! Runs without the private corpus.
use layoutcraft_engine::Engine;

fn add(engine: &mut Engine, id: &str, name: &str, value: &str, kind: u32) {
    let json = serde_json::json!({ "name": name, "label": format!("{name} label"), "value": value, "type": kind });
    engine.edit(0, 17, &format!("{id}\n{json}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
}

#[test]
fn a_field_moved_up_stays_there_in_one_undo_step_and_keeps_its_value() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    add(&mut engine, &id, "Owner", "Ann", 0);
    add(&mut engine, &id, "Weight", "12.5", 2);
    add(&mut engine, &id, "Due", "2026-12-13", 5);
    assert_eq!(engine.data_rows_in_order(0, &id).unwrap(), ["Owner", "Weight", "Due"]);
    let rows_before = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id.as_str())).unwrap().data.clone();

    let depth = engine.undo_depth();
    engine.move_data_row(0, &id, "Due", -1).unwrap();
    assert_eq!(engine.data_rows_in_order(0, &id).unwrap(), ["Owner", "Due", "Weight"]);
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    // the rows keep their labels, values and types
    let rows_after = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id.as_str())).unwrap().data.clone();
    for before in &rows_before {
        let after = rows_after.iter().find(|row| row.name == before.name).expect("the row is still there");
        assert_eq!((&after.label, &after.value, after.r#type), (&before.label, &before.value, before.r#type), "{}", before.name);
    }
    // the order is in the file: it survives a save and a reopen
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    assert_eq!(reopened.data_rows_in_order(0, &id).unwrap(), ["Owner", "Due", "Weight"]);

    // moving past an end changes nothing; undo gives the old order back
    engine.move_data_row(0, &id, "Owner", -1).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    engine.undo().unwrap();
    assert_eq!(engine.data_rows_in_order(0, &id).unwrap(), ["Owner", "Weight", "Due"]);
    assert!(engine.move_data_row(0, &id, "Nothing", 1).is_err());
}
