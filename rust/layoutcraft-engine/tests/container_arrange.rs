//! Containers under move, Align and Rotate, as Visio did them in a hidden instance of its own through the automation interface
//! (`docs/45-containers.md`, "Align, distribute and rotate"). Drawings made here by our writer.
use layoutcraft_engine::Engine;
use layoutcraft_vsdx::writer::{patch_page_cells, ShapeCellPatch};

fn sheet(id: &str) -> String {
    format!("Sheet.{id}!SheetRef()")
}

/// A frame (1..7 by 1..6) holding two shapes (2..3 and 4..5 by 2..3), a shape outside (8..9).
fn framed() -> (Engine, Vec<String>) {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let ids: Vec<String> = [(1.0, 1.0, 7.0, 6.0), (2.0, 2.0, 3.0, 3.0), (4.0, 2.0, 5.0, 3.0), (8.0, 2.0, 9.0, 3.0)]
        .iter()
        .map(|(x0, y0, x1, y1)| engine.draw(0, 0, *x0, *y0, *x1, *y1).unwrap())
        .collect();
    let formulas = [
        (0, format!("SUM(DEPENDSON(1,{},{}))", sheet(&ids[1]), sheet(&ids[2]))),
        (1, format!("SUM(DEPENDSON(4,{}))", sheet(&ids[0]))),
        (2, format!("SUM(DEPENDSON(4,{}))", sheet(&ids[0]))),
    ];
    let patches: Vec<ShapeCellPatch> = formulas.iter().map(|(shape, formula)| ShapeCellPatch::new(&ids[*shape]).set_with_formula("Relationships", "0", formula.clone())).collect();
    let bytes = patch_page_cells(engine.package.as_ref().unwrap(), 0, &patches).unwrap();
    let mut read = Engine::new();
    read.open(bytes).unwrap();
    (read, ids)
}

fn members(engine: &Engine) -> Vec<String> {
    let mut all: Vec<String> = engine.document().unwrap().pages[0].containers.iter().filter_map(|record| record["members"].as_array()).flatten().filter_map(|id| id.as_str().map(str::to_string)).collect();
    all.sort();
    all
}

fn left(engine: &Engine, id: &str) -> f64 {
    engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap().x
}

#[test]
fn a_member_stays_while_its_centre_is_inside_and_leaves_when_the_centre_is_out() {
    let (mut engine, ids) = framed();
    let both = members(&engine);
    // 4..5 moved to 6.4..7.4: it overhangs the frame's edge (7) but its centre (6.9) is inside
    engine.edit(0, 2, &ids[2], 2.4, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), both, "measured in Visio: a member that overhangs stays");
    // to 6.6..7.6: the centre (7.1) is outside
    engine.edit(0, 2, &ids[2], 0.2, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), [ids[1].clone()]);
}

#[test]
fn aligning_a_container_with_a_shape_moves_the_container_alone_and_it_loses_the_members_left_behind() {
    let (mut engine, ids) = framed();
    let (a, b) = (left(&engine, &ids[1]), left(&engine, &ids[2]));
    // the shape outside is first, so it stays; the frame's left edge goes to 8
    engine.edit(0, 14, &format!("{}\n{}", ids[3], ids[0]), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert!(left(&engine, &ids[0]) > 7.0, "the frame moved");
    assert_eq!((left(&engine, &ids[1]), left(&engine, &ids[2])), (a, b), "its members did not");
    assert!(members(&engine).is_empty(), "{:?}", members(&engine));
}

#[test]
fn aligning_a_container_together_with_its_members_keeps_them() {
    let (mut engine, ids) = framed();
    engine.edit(0, 14, &format!("{}\n{}\n{}\n{}", ids[3], ids[0], ids[1], ids[2]), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    assert_eq!(members(&engine), [ids[1].clone(), ids[2].clone()]);
}

#[test]
fn a_container_cannot_be_rotated() {
    let (mut engine, ids) = framed();
    let depth = engine.undo_depth();
    assert!(engine.edit(0, 11, &ids[0], 0.5, 0.0, 0.0, 0.0, 0).is_err(), "Visio refuses: shape protection, container ... prevent it");
    assert!(engine.edit(0, 11, &format!("{}\n{}", ids[0], ids[1]), 0.5, 0.0, 0.0, 0.0, 0).is_err());
    assert_eq!(engine.undo_depth(), depth);
    // a member alone, and shapes outside, turn
    engine.edit(0, 11, &ids[1], 0.5, 0.0, 0.0, 0.0, 0).unwrap();
}
