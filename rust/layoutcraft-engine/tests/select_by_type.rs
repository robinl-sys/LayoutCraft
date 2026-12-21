//! Select > By type (docs/48-features.md): pictures, groups and shapes with text on a page.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::{write_blank_document, BlankOptions};

/// A 1 x 1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xfc, 0xff, 0xff, 0x3f, 0x03, 0x00, 0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

fn page() -> Engine {
    let mut engine = Engine::new();
    engine.open(write_blank_document(&BlankOptions { width_in: 11.0, height_in: 8.5, metric: false, name: "Page-1".into() }).expect("blank")).expect("opens");
    engine
}

#[test]
fn shapes_by_type_finds_pictures_groups_and_shapes_with_text() {
    let mut engine = page();
    let labeled = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{labeled}\nhello"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let plain = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    let one = engine.draw(0, 0, 5.0, 1.0, 6.0, 2.0).unwrap();
    let two = engine.draw(0, 0, 6.0, 1.0, 7.0, 2.0).unwrap();
    let grouped = engine.group_op(0, 0, &format!("{one}\n{two}")).unwrap();
    let picture = engine.insert_picture(0, PNG, 1.0, 4.0, 2.0, 5.0).unwrap();

    let pictures = engine.shapes_by_type(0, "picture").unwrap();
    assert_eq!(pictures, vec![picture.clone()], "the picture alone");
    let groups = engine.shapes_by_type(0, "group").unwrap();
    assert_eq!(groups.len(), 1, "one group: {groups:?}");
    assert!(groups[0] == grouped || groups[0] == one || groups[0] == two, "the group's id, not a plain shape: {groups:?}");
    assert!(!groups.contains(&plain), "the plain rectangle is not in a group");
    let texts = engine.shapes_by_type(0, "text").unwrap();
    assert_eq!(texts, vec![labeled.clone()], "only the shape with text");
    assert!(engine.shapes_by_type(0, "other").is_err(), "an unknown type is refused");

    let counts: serde_json::Value = serde_json::from_str(&engine.page_shape_types_json(0).unwrap()).unwrap();
    let count = |id: &str| counts.as_array().unwrap().iter().find(|entry| entry["id"] == id).map(|entry| entry["count"].as_u64().unwrap()).unwrap();
    assert_eq!((count("picture"), count("group"), count("text")), (1, 1, 1));
    let names: Vec<String> = counts.as_array().unwrap().iter().map(|entry| entry["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["Pictures", "Groups", "Shapes with text"]);

    // after deleting the picture the page has none
    engine.edit(0, 4, &picture, 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(engine.shapes_by_type(0, "picture").unwrap().is_empty());
}

#[test]
fn a_group_holding_a_picture_counts_as_a_picture_and_not_as_text() {
    let mut engine = page();
    let picture = engine.insert_picture(0, PNG, 1.0, 1.0, 2.0, 2.0).unwrap();
    let shape = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{shape}\ntext"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let group = engine.group_op(0, 0, &format!("{picture}\n{shape}")).unwrap();
    let pictures = engine.shapes_by_type(0, "picture").unwrap();
    assert_eq!(pictures.len(), 1, "the group holds the picture: {pictures:?}");
    assert!(pictures[0] == group || pictures[0] == picture || pictures[0] == shape, "{pictures:?}");
    let groups = engine.shapes_by_type(0, "group").unwrap();
    assert_eq!(groups.len(), 1, "the group is one group: {groups:?}");
    assert!(engine.shapes_by_type(0, "text").unwrap().is_empty(), "a group is not a shape with text");
}
