//! The stencils that ship with the product cover the checklist's built-in library needs: basic shapes, a flowchart
//! stencil, arrows and annotation shapes (`stencils/src`, `docs/62-open-stencils.md`).
use layoutcraft_engine::Engine;

fn masters(engine: &mut Engine, name: &str) -> Vec<String> {
    let json: serde_json::Value = serde_json::from_str(&engine.stencil_bundled(name).unwrap()).unwrap();
    json["masters"].as_array().unwrap().iter().map(|master| master["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_built_in_stencils_cover_basic_flowchart_arrows_and_annotation() {
    let mut engine = Engine::new();
    assert_eq!(engine.bundled_stencil_names(), ["Basic shapes", "BPMN", "Callouts", "Flowchart", "General", "Network", "Org chart", "UML"]);
    let basic = masters(&mut engine, "Basic shapes");
    for wanted in ["Rectangle", "Rounded rectangle", "Ellipse", "Triangle", "Decision", "Process", "Terminator"] {
        assert!(basic.iter().any(|name| name == wanted), "Basic shapes has {wanted}: {basic:?}");
    }
    let flowchart = masters(&mut engine, "Flowchart");
    for wanted in ["Terminator", "Process", "Decision", "Data", "Document", "Predefined process", "Connector"] {
        assert!(flowchart.iter().any(|name| name == wanted), "Flowchart has {wanted}: {flowchart:?}");
    }
    let general = masters(&mut engine, "General");
    for wanted in ["Right arrow", "Left arrow", "Up arrow", "Double arrow", "Callout", "Text box", "Cloud"] {
        assert!(general.iter().any(|name| name == wanted), "General has {wanted}: {general:?}");
    }
    let network = masters(&mut engine, "Network");
    for wanted in ["Server", "Router", "Switch", "Cloud", "Laptop"] {
        assert!(network.iter().any(|name| name == wanted), "Network has {wanted}: {network:?}");
    }
    let uml = masters(&mut engine, "UML");
    for wanted in ["Note", "Class", "Actor", "Use case"] {
        assert!(uml.iter().any(|name| name == wanted), "UML has {wanted}: {uml:?}");
    }
    let bpmn = masters(&mut engine, "BPMN");
    assert!(bpmn.len() >= 100, "the BPMN stencil ships its own notation shapes: {}", bpmn.len());
    // opening the same stencil again gives the same slot, and an unknown name is refused in words
    let first: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("Flowchart").unwrap()).unwrap();
    let again: serde_json::Value = serde_json::from_str(&engine.stencil_bundled("Flowchart").unwrap()).unwrap();
    assert_eq!(first["index"], again["index"], "the stencil is opened once");
    assert!(engine.stencil_bundled("No such stencil").unwrap_err().contains("no shipped stencil"));
}
