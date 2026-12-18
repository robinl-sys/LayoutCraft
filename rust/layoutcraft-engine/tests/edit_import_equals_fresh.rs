//! An edit of a page imports only the shapes the edit wrote and takes the rest of the page from the previous import
//! (`EditHint`, `import_document_with_edit`); its document must equal a fresh import of the written file after every edit.
use layoutcraft_engine::{EndTarget, Engine};
use layoutcraft_vsdx::{import_document, Package};

fn current(engine: &Engine) -> serde_json::Value {
    serde_json::to_value(engine.document().expect("document")).expect("json")
}

fn fresh(engine: &Engine) -> serde_json::Value {
    let bytes = engine.export().expect("export").to_vec();
    let package = Package::from_bytes(&bytes).expect("package");
    serde_json::to_value(import_document(&package).expect("fresh import")).expect("json")
}

fn same(engine: &Engine, what: &str) {
    assert_eq!(current(engine), fresh(engine), "{what}: the edited document differs from a fresh import");
}

#[test]
fn an_edited_page_matches_a_fresh_import_through_cell_edits_and_undo() {
    let mut engine = Engine::new();
    engine.new_blank(30.0, 20.0, false, "Page-1").unwrap();
    let ids: Vec<String> = (0..12)
        .map(|n| {
            let (x, y) = (1.0 + (n % 4) as f64 * 2.5, 1.0 + (n / 4) as f64 * 2.5);
            let id = engine.draw(0, 0, x, y, x + 1.0, y + 0.6).unwrap();
            engine.edit(0, 8, &format!("{id}\nBox {n}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
            id
        })
        .collect();
    for pair in ids.windows(2) {
        engine.add_connector_between(0, &EndTarget::Glue(pair[0].clone(), None), &EndTarget::Glue(pair[1].clone(), None)).unwrap();
    }
    same(&engine, "after building the drawing");
    // the first edits leave the import cache; the ones after it take the changed top-level shapes from the page XML only
    engine.edit(0, 2, &ids[0], 0.2, 0.1, 0.0, 0.0, 0).unwrap();
    same(&engine, "after moving one shape");
    engine.edit(0, 5, &ids[2..6].join("\n"), 0.15, -0.1, 0.0, 0.0, 0).unwrap();
    same(&engine, "after moving several shapes");
    engine.edit(0, 7, &ids[6], 0.4, 0.0, 0.0, 0.0, 0).unwrap();
    same(&engine, "after turning a shape");
    engine.edit(0, 3, &ids[8], 1.4, 0.9, 0.5, 0.5, 0).unwrap();
    same(&engine, "after resizing a shape");
    let row = serde_json::json!({"name": "Owner", "label": "Owner", "value": "Zed", "type": 0, "invisible": true});
    engine.edit(0, 17, &format!("{}\n{row}", ids[9]), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    same(&engine, "after writing a shape data row");
    assert!(engine.undo().unwrap());
    same(&engine, "after undo of the shape data edit");
    assert!(engine.redo().unwrap());
    same(&engine, "after redo of the shape data edit");
    engine.edit(0, 4, &ids[11], 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    same(&engine, "after deleting a shape");
    assert!(engine.undo().unwrap());
    same(&engine, "after undo");
}
