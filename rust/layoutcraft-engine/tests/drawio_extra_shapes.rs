//! draw.io's module, curly bracket and UML frame shapes: each is drawn as itself on import (not approximated by a plain box) and
//! the drawing the export writes from them imports again. The file is our own, written by hand.
use layoutcraft_engine::Engine;

const FILE: &str = r#"<mxfile><diagram name="Extra" id="x"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="m" value="Module" style="shape=module;align=left;spacingLeft=20;html=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="140" height="80" as="geometry"/></mxCell>
<mxCell id="c" value="" style="shape=curlyBracket;rounded=1;html=1;" vertex="1" parent="1"><mxGeometry x="240" y="40" width="30" height="120" as="geometry"/></mxCell>
<mxCell id="f" value="frame" style="shape=umlFrame;whiteSpace=wrap;html=1;width=90;height=30;" vertex="1" parent="1"><mxGeometry x="320" y="40" width="220" height="140" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>"#;

#[test]
fn module_curly_bracket_and_uml_frame_are_drawn_as_themselves() {
    let mut engine = Engine::default();
    let summary = engine.import_drawio(FILE.as_bytes()).expect("imports");
    assert!(summary.approximated.is_empty(), "no shape is approximated by a box: {:?}", summary.approximated);
    let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
    let shapes = model["pages"][0]["shapes"].as_array().unwrap();
    // the module is more than its box: the two tabs are shapes of their own; the frame has its tab; the bracket is a line shape
    assert!(shapes.len() >= 3 + 2 + 1 + 1, "a box, two tabs, the bracket's path, the frame and its tab: {}", shapes.len());
    // label placement: the module's label starts to the right of its tabs (spacingLeft=20 in the style), and the frame's
    // label sits inside its 90 x 30 tab at the top left, not centred across the whole 220 x 140 box.
    let labelled = |text: &str| shapes.iter().find(|s| s["label"].as_str() == Some(text)).unwrap_or_else(|| panic!("no shape labelled {text}"));
    let module_box = &labelled("Module")["textBox"];
    let module_x = module_box["x"].as_f64().unwrap();
    assert!(module_x >= 19.5 && module_x < 30.0, "the module label starts after its 20 px tabs: {module_box}");
    let frame = labelled("frame");
    let tab = &frame["textBox"];
    let (x, y, w, h) = (tab["x"].as_f64().unwrap(), tab["y"].as_f64().unwrap(), tab["w"].as_f64().unwrap(), tab["h"].as_f64().unwrap());
    assert!(x >= -0.5 && y >= -0.5 && x + w <= 90.5 && y + h <= 30.5, "the frame label is inside its 90 x 30 tab: {tab}");
    assert!(w >= 60.0 && h >= 20.0, "the frame label block keeps the tab's room: {tab}");
    assert_eq!(frame["vAlign"].as_str(), Some("middle"), "{frame}");
}

#[test]
fn what_the_import_drew_goes_out_as_draw_io_and_comes_back_with_its_bracket_visible() {
    let mut engine = Engine::default();
    engine.import_drawio(FILE.as_bytes()).unwrap();
    let shapes_of = |engine: &Engine| -> usize {
        let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
        model["pages"][0]["shapes"].as_array().unwrap().len()
    };
    let exported = engine.export_drawio().expect("exports");
    // the bracket is only a line: naming the shape would give draw.io its invisible box
    assert!(!exported.contains("shape=curlyBracket"), "{exported}");
    let mut again = Engine::default();
    let summary = again.import_drawio(exported.as_bytes()).expect("the export imports");
    assert!(summary.approximated.is_empty(), "{:?}", summary.approximated);
    assert_eq!(shapes_of(&engine), shapes_of(&again), "every part of the three shapes survives the round trip");
}

#[test]
fn a_label_on_a_vertical_connector_is_read_upright() {
    let file = r#"<mxfile><diagram name="E" id="x"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="a" value="A" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="100" y="40" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="b" value="B" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="100" y="240" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="e" value="yes" style="edgeStyle=orthogonalEdgeStyle;html=1;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>"#;
    let mut engine = Engine::default();
    engine.import_drawio(file.as_bytes()).unwrap();
    let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
    let connector = &model["pages"][0]["connectors"][0];
    assert_eq!(connector["label"].as_str(), Some("yes"), "{connector}");
    // an upright label: no turned text, whatever the direction of the line
    for key in ["labelAngle", "textAngle", "rotation", "rot"] {
        assert!(connector.get(key).map_or(true, |v| v.as_f64().unwrap_or(0.0) == 0.0), "{key}: {connector}");
    }
}

#[test]
fn draw_io_flowchart_annotation_stencils_are_drawn_as_themselves() {
    let file = r#"<mxfile><diagram name="A" id="x"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="n1" value="Note" style="shape=mxgraph.flowchart.annotation_1;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="160" height="80" as="geometry"/></mxCell>
<mxCell id="n2" value="Label" style="shape=mxgraph.flowchart.annotation_2;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="260" y="40" width="200" height="80" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>"#;
    let mut engine = Engine::default();
    let summary = engine.import_drawio(file.as_bytes()).expect("imports");
    assert!(summary.approximated.is_empty(), "no annotation stencil is approximated by a box: {:?}", summary.approximated);
    let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
    let shapes = model["pages"][0]["shapes"].as_array().unwrap();
    // each stencil keeps its label and is more than its invisible box: one bracket line for annotation_1, two for annotation_2
    for text in ["Note", "Label"] {
        let found: Vec<&serde_json::Value> = shapes.iter().filter(|s| s["label"].as_str() == Some(text)).collect();
        assert_eq!(found.len(), 1, "{text} keeps its label once: {shapes:?}");
    }
    assert!(shapes.len() >= 2 + 3, "two invisible boxes and their lines: {}", shapes.len());
    // no fill is painted: the annotation paths have no fill of their own
    let paths: Vec<&str> = shapes.iter().filter(|s| s["label"].as_str() == Some("")).filter_map(|s| s["parts"][0]["d"].as_str()).collect();
    assert!(paths.len() >= 3, "three line paths: {paths:?}");
}

#[test]
fn labels_stay_upright_on_horizontal_vertical_and_diagonal_connectors_and_survive_export() {
    let file = r#"<mxfile><diagram name="E" id="x"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="a" value="A" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="100" y="40" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="b" value="B" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="300" y="40" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="c" value="C" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="100" y="240" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="d" value="D" style="rounded=0;" vertex="1" parent="1"><mxGeometry x="300" y="240" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="h" value="across" style="html=1;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="v" value="upright" style="html=1;" edge="1" parent="1" source="b" target="d"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="g" value="diagonal" style="html=1;" edge="1" parent="1" source="a" target="d"><mxGeometry relative="1" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>"#;
    let mut engine = Engine::default();
    engine.import_drawio(file.as_bytes()).expect("imports");
    let read = |engine: &Engine| -> Vec<(String, serde_json::Value)> {
        let model: serde_json::Value = serde_json::from_str(&engine.json().unwrap()).unwrap();
        model["pages"][0]["connectors"].as_array().unwrap().iter().map(|c| (c["label"].as_str().unwrap_or("").to_string(), c.clone())).collect()
    };
    let connectors = read(&engine);
    for expected in ["across", "upright", "diagonal"] {
        let (_, c) = connectors.iter().find(|(label, _)| label == expected).unwrap_or_else(|| panic!("the {expected} connector keeps its label: {connectors:?}"));
        for key in ["labelAngle", "textAngle", "rotation", "rot"] {
            assert!(c.get(key).map_or(true, |v| v.as_f64().unwrap_or(0.0) == 0.0), "{expected}: {key} must not turn the label: {c}");
        }
    }
    // the labels go out with the edges and come back the same way
    let exported = engine.export_drawio().expect("exports");
    let mut again = Engine::default();
    again.import_drawio(exported.as_bytes()).expect("re-imports");
    let labels: Vec<String> = read(&again).into_iter().map(|(l, _)| l).collect();
    for expected in ["across", "upright", "diagonal"] {
        assert!(labels.iter().any(|l| l == expected), "{expected} survives the export: {labels:?}");
    }
}
