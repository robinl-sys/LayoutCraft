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

#[test]
fn several_parents_and_extra_columns_become_connectors_and_shape_data() {
    let mut engine = blank();
    let spec = TableSpec::from_json(r#"{"idColumn":1,"labelColumn":2,"parentColumn":3}"#).unwrap();
    let csv = "id,name,boss,team\nr,Root,,Core\na,Ada,r,Ops\nb,Bo,r,Ops\nc,Cy,a;b,Ops";
    let made = engine.import_table(0, csv, &spec).unwrap();
    assert_eq!((made.boxes, made.connectors), (4, 4), "a and b hang from r, and c from both a and b: {}", made.warnings.join(" | "));
    let doc = engine.document().unwrap();
    let cy = doc.pages[0].shapes.iter().find(|s| s.label == "Cy").expect("the Cy box");
    let cy_id = cy.visio_id.clone().unwrap();
    let names: Vec<(&str, &str)> = cy.data.iter().map(|row| (row.name.as_str(), row.value.as_str())).collect();
    assert!(names.contains(&("id", "c")), "the id column is Shape Data: {names:?}");
    assert!(names.contains(&("team", "Ops")), "the extra team column is Shape Data: {names:?}");
    assert!(names.iter().all(|(name, _)| *name != "name" && *name != "boss"), "label and parent columns are not Shape Data: {names:?}");
    let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let into_cy = all.as_array().unwrap().iter().filter(|c| c["end"]["glue"]["sheet"].as_str() == Some(cy_id.as_str())).count();
    assert_eq!(into_cy, 2, "two connectors end at Cy, one from Ada and one from Bo");
}

#[test]
fn a_second_table_can_attach_to_shapes_already_on_the_page() {
    let mut engine = blank();
    let grid = TableSpec::from_json(r#"{"idColumn":1,"labelColumn":2}"#).unwrap();
    let first = engine.import_table(0, "id,name\n1,Ada\n2,Bo", &grid).unwrap();
    assert_eq!((first.boxes, first.connectors), (2, 0));
    let (ada_id, bo_id) = {
        let doc = engine.document().unwrap();
        let find = |label: &str| doc.pages[0].shapes.iter().find(|s| s.label == label).unwrap().visio_id.clone().unwrap();
        (find("Ada"), find("Bo"))
    };
    let right_of_existing = engine.document().unwrap().pages[0].shapes.iter().map(|s| s.x + s.w).fold(f64::MIN, f64::max);
    let spec = TableSpec::from_json(r#"{"idColumn":1,"labelColumn":2,"parentColumn":3}"#).unwrap();
    let csv = "id,name,boss,dept\n3,Cy,Ada,Ops\n4,Di,2,Ops";
    let seen = engine.table_preview_on_page(0, csv, &spec).unwrap();
    assert_eq!((seen.boxes, seen.connectors), (2, 2), "two boxes and two connectors to the existing shapes: {:?}", seen.warnings);
    assert!(seen.warnings.is_empty(), "the existing parents are not warned about: {:?}", seen.warnings);
    let depth = engine.undo_depth();
    let second = engine.import_table(0, csv, &spec).unwrap();
    assert_eq!((second.boxes, second.connectors), (2, 2));
    assert_eq!(engine.undo_depth(), depth + 1, "the second table is one undo step");
    let doc = engine.document().unwrap();
    let new_ids: Vec<String> = second.shapes.clone();
    for id in &new_ids {
        let shape = doc.pages[0].shapes.iter().find(|s| s.visio_id.as_deref() == Some(id.as_str())).unwrap();
        assert!(shape.x > right_of_existing, "a new box is placed to the right of the existing drawing: {} vs {right_of_existing}", shape.x);
    }
    let cy_id = doc.pages[0].shapes.iter().find(|s| s.label == "Cy").unwrap().visio_id.clone().unwrap();
    let di_id = doc.pages[0].shapes.iter().find(|s| s.label == "Di").unwrap().visio_id.clone().unwrap();
    let all: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).unwrap()).unwrap();
    let glued = |child: &str, parent: &str| all.as_array().unwrap().iter().any(|c| c["begin"]["glue"]["sheet"].as_str() == Some(parent) && c["end"]["glue"]["sheet"].as_str() == Some(child));
    assert!(glued(&cy_id, &ada_id), "Cy hangs from the existing Ada by its text: {all}");
    assert!(glued(&di_id, &bo_id), "Di hangs from the existing Bo by its Shape Data id: {all}");
    engine.undo().unwrap();
    assert_eq!(engine.document().unwrap().pages[0].shapes.len(), 2, "one undo removes the second table's boxes");
}
