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
