//! Todo T2-04: a diagram from a table (CSV), one undo step.
use layoutcraft_engine::table_import::{preview, TableSpec};
use layoutcraft_engine::Engine;

fn blank() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine
}

const TREE: &str = "id,name,boss\n1,\"Ada, CEO\",\n2,Bo,1\n\n3,\"Cy \"\"C\"\"\",1\n4,Di,2\n";

fn spec() -> TableSpec {
    TableSpec::from_json(r#"{"idColumn":1,"labelColumn":2,"parentColumn":3}"#).unwrap()
}

#[test]
fn a_table_becomes_boxes_and_connectors_in_one_undo_step() {
    let mut engine = blank();
    let before = engine.export().unwrap().to_vec();
    let depth = engine.undo_depth();
    let made = engine.import_table(0, TREE, &spec()).unwrap();
    assert_eq!((made.boxes, made.connectors), (4, 3));
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    let texts: Vec<String> = engine.document().unwrap().pages[0].shapes.iter().map(|s| s.label.clone()).collect();
    for label in ["Ada, CEO", "Bo", "Cy \"C\"", "Di"] {
        assert!(texts.iter().any(|t| t == label), "{label} is in the drawing: {texts:?}");
    }
    assert!(engine.undo().unwrap());
    assert_eq!(engine.export().unwrap().to_vec(), before, "undo takes all of it back");
}

#[test]
fn children_sit_below_their_parent_and_siblings_side_by_side() {
    let mut engine = blank();
    let made = engine.import_table(0, TREE, &spec()).unwrap();
    let boxes: Vec<(f64, f64)> = made.shapes.iter().map(|id| {
        let shape = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id.as_str())).expect("the box is there");
        (shape.x, shape.y)
    }).collect();
    // the model's y runs down, in pixels
    assert!(boxes[1].1 > boxes[0].1 && boxes[2].1 > boxes[0].1, "children are lower than the parent: {boxes:?}");
    assert!(boxes[3].1 > boxes[1].1, "a grandchild is lower again");
    assert!((boxes[1].0 - boxes[2].0).abs() > 96.0, "siblings stand side by side");
}

#[test]
fn without_a_parent_column_the_boxes_form_a_grid_and_are_not_connected() {
    let mut engine = blank();
    let made = engine.import_table(0, "a,b\nx,One\ny,Two\nz,Three", &TableSpec { id_column: 0, label_column: 1, ..TableSpec::default() }).unwrap();
    assert_eq!((made.boxes, made.connectors), (3, 0));
}

#[test]
fn a_wide_tree_makes_the_page_larger() {
    let mut text = String::from("id,parent\nroot,\n");
    for n in 0..12 {
        text.push_str(&format!("c{n},root\n"));
    }
    let mut engine = blank();
    let before: serde_json::Value = serde_json::from_str(&engine.page_size_json(0).unwrap()).unwrap();
    engine.import_table(0, &text, &TableSpec::from_json(r#"{"parentColumn":2}"#).unwrap()).unwrap();
    let after: serde_json::Value = serde_json::from_str(&engine.page_size_json(0).unwrap()).unwrap();
    assert!(after["w"].as_f64().unwrap() > before["w"].as_f64().unwrap(), "{before} -> {after}");
}

#[test]
fn a_bad_table_changes_nothing_and_says_why() {
    let mut engine = blank();
    let before = engine.export().unwrap().to_vec();
    assert!(engine.import_table(0, "a,b\n1,\"open", &TableSpec::default()).unwrap_err().contains("not closed"));
    assert!(engine.import_table(0, "id\n", &TableSpec::default()).is_err(), "a header and no rows");
    assert!(engine.import_table(0, "", &TableSpec::default()).is_err());
    assert_eq!(engine.export().unwrap().to_vec(), before);
    assert!(preview("a,b\n1,2", &TableSpec::from_json(r#"{"parentColumn":9}"#).unwrap()).is_err());
    assert!(TableSpec::from_json(r#"{"idColumn":0}"#).is_err(), "columns count from 1");
}

#[test]
fn columns_can_be_chosen_by_header_name() {
    let mut engine = blank();
    let spec = TableSpec::from_json(r#"{"idColumn":"id","labelColumn":"name","parentColumn":"boss"}"#).unwrap();
    let made = engine.import_table(0, TREE, &spec).unwrap();
    assert_eq!((made.boxes, made.connectors), (4, 3));
    let texts: Vec<String> = engine.document().unwrap().pages[0].shapes.iter().map(|s| s.label.clone()).collect();
    assert!(texts.iter().any(|t| t == "Ada, CEO") && !texts.iter().any(|t| t == "1"), "{texts:?}");
    // the same columns in another order give the same diagram
    let reordered = TableSpec::from_json(r#"{"idColumn":"id","labelColumn":"name","parentColumn":"boss"}"#).unwrap();
    let p = preview("boss,name,id\n,Ada,1\n1,Bo,2\n1,Cy,3", &reordered).unwrap();
    assert_eq!((p.boxes, p.connectors), (3, 2), "{p:?}");
    let missing = TableSpec::from_json(r#"{"parentColumn":"manager"}"#).unwrap();
    assert!(preview(TREE, &missing).unwrap_err().contains("no parent column is called \"manager\""));
}
