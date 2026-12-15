//! A dropped master that is one group. Drawings and the master are made here, by our writer.
use layoutcraft_engine::Engine;

/// The instance lists a shape for every member of the group, as Visio writes it, so that a member's connection points can
/// be seen and glued to.
#[test]
fn the_members_of_a_dropped_group_are_shapes_of_their_own_with_their_connection_points() {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let first = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let second = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    engine.page_op(24, 0, 0, &format!("{second}|0.5|1")).unwrap();
    let group = engine.group_op(0, 0, &format!("{first}\n{second}")).unwrap();
    let stencil: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let index = stencil["index"].as_u64().unwrap() as usize;
    engine.stencil_add_master(index, 0, &[group], "Pair").unwrap();
    let package = engine.package.as_ref().unwrap();
    let before: Vec<u64> = package.text(&package.pages().unwrap()[0].part).unwrap().split("<Shape ID=").skip(1).filter_map(|rest| rest[1..].split(['\'', '"']).next()?.parse().ok()).collect();
    let masters: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(index, 0, &[before[0].to_string()], "Pair again").unwrap()).unwrap();
    let id = masters["masters"][0]["id"].as_str().map_or_else(|| masters["masters"][0]["id"].to_string(), str::to_string);

    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let dropped: u64 = engine.stencil_drop(0, index, &id, 4.0, 3.0).unwrap().parse().unwrap();
    let members: Vec<Vec<serde_json::Value>> = (dropped + 1..=dropped + 2)
        .map(|shape| serde_json::from_str(&engine.connection_points_json(0, &shape.to_string()).unwrap()).unwrap())
        .collect();
    // a rectangle brings four points of its own; the right member has the one added on top
    assert!(!members[0].is_empty() && members[1].len() == members[0].len() + 1, "{members:?}");
    assert!(members[1].iter().all(|point| point["x"].as_f64().unwrap() > 4.0), "the right of a group centred on the drop: {members:?}");
}

/// Shapes that come after a picture in a master are drawn over it, also when nothing of the master comes before the picture.
#[test]
fn the_shapes_after_a_masters_picture_are_drawn_over_it() {
    // a 1 x 1 PNG
    const DOT: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248,
        207, 192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let picture = engine.insert_picture(0, DOT, 1.0, 1.0, 4.0, 4.0).unwrap();
    let square = engine.draw(0, 0, 2.0, 2.0, 3.0, 3.0).unwrap();
    let group = engine.group_op(0, 0, &format!("{picture}\n{square}")).unwrap();
    let stencil: serde_json::Value = serde_json::from_str(&engine.stencil_new().unwrap()).unwrap();
    let index = stencil["index"].as_u64().unwrap() as usize;
    let masters: serde_json::Value = serde_json::from_str(&engine.stencil_add_master(index, 0, &[group], "Labelled picture").unwrap()).unwrap();
    let id = masters["masters"][0]["id"].as_str().map_or_else(|| masters["masters"][0]["id"].to_string(), str::to_string);

    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine.stencil_drop(0, index, &id, 4.0, 3.0).unwrap();
    let svg = engine.svg(0, false).unwrap().unwrap_or_else(|other| other);
    let at = svg.find("<image ").expect("the picture is drawn");
    assert!(svg[at..].contains("<path "), "the square is painted after the picture:\n{svg}");
}
