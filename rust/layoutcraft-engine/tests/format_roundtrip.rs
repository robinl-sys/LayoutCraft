//! Round trips through draw.io and Excalidraw (issue #298): what a save and an open keep.
//!
//! A simple drawing keeps its shapes, sizes, text and *relative* positions in both formats. `basic.excalidraw` round trips
//! exactly. The wider private fixtures also show what is not kept yet: the page origin and size move to the drawing's own box
//! (a drawing placed anywhere on a page is translated), a custom filled shape can become an SVG picture (the documented
//! fallback), a draw.io export does not carry groups, and Excalidraw text boxes come back at the size of their text. Those
//! losses belong to issue #298; the assertions here pin what is stable and that an export always imports again.
use layoutcraft_engine::Engine;

#[cfg(private_fixtures)]
fn page_shapes(engine: &Engine) -> Vec<Vec<String>> {
    let model: serde_json::Value = serde_json::from_str(&engine.json().expect("a drawing")).expect("the model");
    model["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .map(|page| {
                    let mut shapes: Vec<String> = page["shapes"]
                        .as_array()
                        .map(|shapes| shapes.iter().map(shape_text).collect())
                        .unwrap_or_default();
                    shapes.sort();
                    shapes
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(private_fixtures)]
fn shape_text(shape: &serde_json::Value) -> String {
    let number = |key: &str| shape[key].as_f64().map(|value| (value * 100.0).round() / 100.0);
    format!(
        "{} {}x{} @ {},{} rot {} {:?}",
        shape["type"].as_str().unwrap_or(""),
        number("w").unwrap_or_default(),
        number("h").unwrap_or_default(),
        number("x").unwrap_or_default(),
        number("y").unwrap_or_default(),
        number("rot").unwrap_or_default(),
        shape["label"].as_str().unwrap_or("")
    )
}

/// The shapes of every page with the page's own translation removed: a round trip may move the whole drawing but must keep
/// the shapes' sizes, text and positions relative to each other.
fn relative_shapes(engine: &Engine) -> Vec<Vec<String>> {
    let model: serde_json::Value = serde_json::from_str(&engine.json().expect("a drawing")).expect("the model");
    model["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .map(|page| {
                    let shapes: &[serde_json::Value] = page["shapes"].as_array().map_or(&[], Vec::as_slice);
                    let coordinate = |key: &str| shapes.iter().filter_map(|shape| shape[key].as_f64()).reduce(f64::min).unwrap_or_default();
                    let (min_x, min_y) = (coordinate("x"), coordinate("y"));
                    let mut out: Vec<String> = shapes
                        .iter()
                        .map(|shape| {
                            let number = |key: &str| shape[key].as_f64().map(|value| (value * 100.0).round() / 100.0);
                            format!(
                                "{} {}x{} @ {},{} rot {} {:?}",
                                shape["type"].as_str().unwrap_or(""),
                                number("w").unwrap_or_default(),
                                number("h").unwrap_or_default(),
                                number("x").map(|value| value - min_x).unwrap_or_default(),
                                number("y").map(|value| value - min_y).unwrap_or_default(),
                                number("rot").unwrap_or_default(),
                                shape["label"].as_str().unwrap_or("")
                            )
                        })
                        .collect();
                    out.sort();
                    out
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(private_fixtures)]
fn labels(engine: &Engine) -> Vec<String> {
    let model: serde_json::Value = serde_json::from_str(&engine.json().expect("a drawing")).expect("the model");
    let mut labels: Vec<String> = model["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .flat_map(|page| page["shapes"].as_array().map_or(&[][..], Vec::as_slice))
                .filter_map(|shape| shape["label"].as_str().filter(|label| !label.is_empty()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    labels.sort();
    labels
}

fn simple_drawing() -> Engine {
    let mut engine = Engine::default();
    engine.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{shape}\nHello"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.draw(0, 2, 4.0, 1.0, 6.0, 2.5).unwrap();
    engine
}

#[test]
fn a_simple_drawing_keeps_its_relative_shape_through_drawio_and_excalidraw() {
    let first = simple_drawing();
    let drawio = first.export_drawio().expect("export draw.io");
    let mut from_drawio = Engine::default();
    from_drawio.import_drawio(drawio.as_bytes()).expect("the draw.io export imports");
    assert_eq!(relative_shapes(&first), relative_shapes(&from_drawio), "draw.io");

    let excalidraw = first.export_excalidraw(0).expect("export Excalidraw").to_string();
    let mut from_excalidraw = Engine::default();
    from_excalidraw.import_excalidraw(&excalidraw).expect("the Excalidraw export imports");
    assert_eq!(relative_shapes(&first), relative_shapes(&from_excalidraw), "Excalidraw");
}

fn model(engine: &Engine) -> serde_json::Value {
    serde_json::from_str(&engine.json().expect("a drawing")).expect("the model")
}

fn count(page: &serde_json::Value, key: &str) -> usize {
    page[key].as_array().map_or(0, Vec::len)
}

/// The export writes a connector's routed bends; reading them back must not turn the connector into a loose drawn line.
#[test]
fn a_routed_connector_of_our_drawio_export_stays_a_connector() {
    let mut first = Engine::default();
    first.new_blank(8.5, 11.0, false, "Page-1").unwrap();
    let from = first.draw(0, 0, 1.0, 8.0, 2.0, 9.0).unwrap();
    let to = first.draw(0, 0, 4.0, 5.0, 5.0, 6.0).unwrap();
    first.add_connector(0, &from, None, &to, None).unwrap();
    let exported = first.export_drawio().expect("export draw.io");
    assert!(exported.contains("as=\"points\""), "the connector has a bend to carry: {exported}");
    let mut second = Engine::default();
    let summary = second.import_drawio(exported.as_bytes()).expect("the export imports");
    let page = &model(&second)["pages"][0];
    assert_eq!((count(page, "shapes"), count(page, "connectors")), (2, 1), "{page}");
    assert!(summary.approximated.is_empty(), "the router gives the same bends: {:?}", summary.approximated);

    // a bend the router would not choose is not kept, and the summary says so
    let bend = exported.split("as=\"points\">").nth(1).and_then(|rest| rest.split("</Array>").next()).expect("the bends");
    let moved = exported.replace(bend, "<mxPoint x=\"700\" y=\"700\"/>");
    let summary = Engine::default().import_drawio(moved.as_bytes()).expect("imports");
    assert_eq!(summary.approximated.get("connector route"), Some(&1), "{:?}", summary.approximated);
}

/// The export keeps unlayered shapes on a catch-all cell, which is not a layer; a single layer is one.
#[test]
fn layers_of_our_drawio_export_come_back_as_they_were() {
    for visible in ["1", "0"] {
        let mut first = Engine::default();
        first.new_blank(8.5, 11.0, false, "Page-1").unwrap();
        let layered = first.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
        first.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
        first.page_op(7, 0, 0, "Notes").unwrap();
        first.edit(0, 16, &layered, 0.0, 0.0, 0.0, 0.0, 1).unwrap();
        first.page_op(8, 0, 0, &format!("|{}||", if visible == "0" { "0" } else { "" })).unwrap();
        let mut second = Engine::default();
        second.import_drawio(first.export_drawio().expect("export").as_bytes()).expect("the export imports");
        let (before, after) = (model(&first), model(&second));
        assert_eq!(before["pages"][0]["layers"], after["pages"][0]["layers"], "visible {visible}");
        let memberships = |page: &serde_json::Value| {
            let mut all: Vec<String> = page["shapes"].as_array().unwrap().iter().map(|shape| shape["layers"].to_string()).collect();
            all.sort();
            all
        };
        assert_eq!(memberships(&before["pages"][0]), memberships(&after["pages"][0]), "visible {visible}");
    }
}

#[cfg(private_fixtures)]
mod real_files {
    use super::*;

    fn file(folder: &str, name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test").join(folder).join(name)
    }

    #[test]
    fn basic_excalidraw_round_trips_exactly() {
        let text = std::fs::read_to_string(file("excalidraw", "basic.excalidraw")).expect("the fixture");
        let mut first = Engine::default();
        first.import_excalidraw(&text).expect("the fixture imports");
        let exported = first.export_excalidraw(0).expect("export").to_string();
        let mut second = Engine::default();
        second.import_excalidraw(&exported).expect("the export imports");
        assert_eq!(page_shapes(&first), page_shapes(&second), "basic.excalidraw changed on the round trip");
    }

    /// The export of these drawings must import again (a Background layer of an export used to collide with the page's own),
    /// and the labels must survive (a label that literally says "<tags>" used to lose them).
    #[test]
    fn the_drawio_exports_import_again_and_keep_their_labels() {
        for name in ["compressed.drawio", "edges.drawio", "layers-pages.drawio"] {
            let bytes = std::fs::read(file("drawio", name)).expect("the fixture");
            let mut first = Engine::default();
            first.import_drawio(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
            let exported = first.export_drawio().expect("export");
            let mut second = Engine::default();
            second.import_drawio(exported.as_bytes()).unwrap_or_else(|error| panic!("{name}: the export does not import: {error}"));
            assert_eq!(labels(&first), labels(&second), "{name}: the labels");
            assert_eq!(page_shapes(&first).len(), page_shapes(&second).len(), "{name}: the pages");
            let connectors = |engine: &Engine| model(engine)["pages"].as_array().unwrap().iter().map(|page| count(page, "connectors")).collect::<Vec<_>>();
            assert_eq!(connectors(&first), connectors(&second), "{name}: the connectors");
        }
    }
}
