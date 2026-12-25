//! BPSim 1.0/2.0 XML read/write and Bizagi `.bpm` BPSimData.xml import (docs/108-simulation-bpsim.md, SIM-42 first slice).
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

use layoutcraft_engine::bpsim::{parse_bpsim, BpsimVersion};
use layoutcraft_engine::simulation::SimulationOptions;
use layoutcraft_engine::Engine;

fn row(name: &str, value: &str) -> String {
    serde_json::json!({"name":name,"label":name,"value":value,"type":0,"invisible":true}).to_string()
}

fn shapes_by_bpmn(engine: &Engine) -> HashMap<String, (String, HashMap<String, String>)> {
    let mut out = HashMap::new();
    for shape in &engine.document().expect("a document").pages[0].shapes {
        let rows: HashMap<String, String> = shape.data.iter().map(|row| (row.name.clone(), row.value.clone())).collect();
        if let Some(id) = rows.get("BPMN_Id") {
            if let Some(visio) = &shape.visio_id {
                out.insert(id.clone(), (visio.clone(), rows));
            }
        }
    }
    out
}

fn connector_by_bpmn_id(engine: &Engine, id: &str) -> String {
    let list: serde_json::Value = serde_json::from_str(&engine.connectors_json(0).expect("the connectors")).expect("connector JSON");
    for item in list.as_array().into_iter().flatten() {
        let Some(visio) = item["id"].as_str() else { continue };
        let Ok(text) = engine.shape_sheet_json(0, visio) else { continue };
        let Ok(sheet) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        for section in sheet["sections"].as_array().into_iter().flatten() {
            if section["name"] != "Property" {
                continue;
            }
            for row in section["rows"].as_array().into_iter().flatten() {
                let value = row["cells"].as_array().and_then(|cells| cells.iter().find(|cell| cell["name"] == "Value")).and_then(|cell| cell["value"].as_str());
                if row["name"] == "BPMN_Id" && value == Some(id) {
                    return visio.to_string();
                }
            }
        }
    }
    panic!("no connector for BPMN id {id}");
}

fn inline_process() -> Vec<u8> {
    br#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/bpsim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="s"/>
    <bpmn:task id="a" name="Work"/>
    <bpmn:exclusiveGateway id="g"/>
    <bpmn:endEvent id="e1"/>
    <bpmn:endEvent id="e2"/>
    <bpmn:sequenceFlow id="f1" sourceRef="s" targetRef="a"/>
    <bpmn:sequenceFlow id="f2" sourceRef="a" targetRef="g"/>
    <bpmn:sequenceFlow id="f3" sourceRef="g" targetRef="e1"/>
    <bpmn:sequenceFlow id="f4" sourceRef="g" targetRef="e2"/>
  </bpmn:process>
</bpmn:definitions>
"#
    .to_vec()
}

fn set_row(engine: &mut Engine, shape: &str, name: &str, value: &str) {
    engine.edit(0, 17, &format!("{shape}\n{}", row(name, value)), 0.0, 0.0, 0.0, 0.0, 0).expect("the Shape Data row should be set");
}

#[test]
fn bpsim_round_trip_keeps_parameters_and_results() {
    let mut source = Engine::new();
    source.import_bpmn(&inline_process(), "BPSim source").expect("the inline process imports");
    source
        .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role"}))
        .expect("the performer is defined");
    let shapes = shapes_by_bpmn(&source);
    let start = shapes["s"].0.clone();
    let task = shapes["a"].0.clone();
    let flow3 = connector_by_bpmn_id(&source, "f3");
    let flow4 = connector_by_bpmn_id(&source, "f4");
    set_row(&mut source, &start, "SIM_TriggerCount", "3");
    set_row(&mut source, &start, "SIM_InterArrival", "normal(5, 1)");
    set_row(&mut source, &task, "SIM_Duration", "uniform(2, 4)");
    set_row(&mut source, &task, "SIM_ActivityCost", "2");
    set_row(&mut source, &task, "SIM_Resource", "Doctor");
    set_row(&mut source, &flow3, "SIM_Probability", "30");
    set_row(&mut source, &flow4, "SIM_Probability", "70");

    for version in [BpsimVersion::V1, BpsimVersion::V2] {
        let exported = source.export_bpsim(0, version).expect("the page has simulation parameters");
        assert!(exported.xml.contains(&format!("xmlns=\"{}\"", version.namespace())), "{}", exported.xml);
        assert!(exported.notes.is_empty(), "all rows mapped: {:?}", exported.notes);
        let parsed = parse_bpsim(exported.xml.as_bytes()).expect("our own BPSim text reads back");
        assert_eq!(parsed.version, version);
        let scenario = &parsed.scenarios[0];
        assert_eq!((scenario.id.as_str(), scenario.name.as_str()), ("scenario_1", "BPSim source"));
        assert!(scenario.notes.is_empty(), "our exported subset maps cleanly: {:?}", scenario.notes);
        let rows = |element: &str| -> HashMap<String, String> { scenario.rows[element].iter().cloned().collect() };
        assert_eq!(rows("s").get("SIM_TriggerCount").map(String::as_str), Some("3"));
        assert_eq!(rows("s").get("SIM_InterArrival").map(String::as_str), Some("normal(5, 1)"));
        assert_eq!(rows("a").get("SIM_Duration").map(String::as_str), Some("uniform(2, 4)"));
        assert_eq!(rows("a").get("SIM_ActivityCost").map(String::as_str), Some("2"));
        assert_eq!(rows("a").get("SIM_Resource").map(String::as_str), Some("Doctor"));
        assert_eq!(rows("f3").get("SIM_Probability").map(String::as_str), Some("30"));
        assert_eq!(rows("f4").get("SIM_Probability").map(String::as_str), Some("70"));
        if version == BpsimVersion::V1 {
            assert!(exported.xml.contains("<Probability><FloatingParameter value=\"0.3\"/></Probability>"), "{}", exported.xml);
            assert!(exported.xml.contains("<UniformDistribution min=\"2\" max=\"4\" timeUnit=\"min\"/>"), "{}", exported.xml);
            assert!(exported.xml.contains("<NormalDistribution mean=\"5\" standardDeviation=\"1\" timeUnit=\"min\"/>"), "{}", exported.xml);
        }

        // Apply the mapped rows to a second drawing of the same process and compare simulation results.
        let mut target = Engine::new();
        target.import_bpmn(&inline_process(), "BPSim target").expect("the inline process imports");
        target
            .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role"}))
            .expect("the performer is defined");
        let target_shapes = shapes_by_bpmn(&target);
        for (element, element_rows) in &scenario.rows {
            let shape = match target_shapes.get(element) {
                Some((visio, _)) => visio.clone(),
                None => connector_by_bpmn_id(&target, element),
            };
            for (name, value) in element_rows {
                set_row(&mut target, &shape, name, value);
            }
        }
        let before = source.simulate_page(0, &SimulationOptions::resources()).expect("the source simulates");
        let after = target.simulate_page(0, &SimulationOptions::resources()).expect("the target simulates");
        assert!(before.error().is_none() && after.error().is_none(), "{:?} {:?}", before.issues, after.issues);
        assert_eq!(before.to_json(), after.to_json(), "parameters and results survive the BPSim round trip");
    }
}

#[test]
fn bpsim_export_reports_what_it_cannot_write() {
    let mut engine = Engine::new();
    engine.import_bpmn(&inline_process(), "Notes").expect("the inline process imports");
    let shapes = shapes_by_bpmn(&engine);
    let start = shapes["s"].0.clone();
    let task = shapes["a"].0.clone();
    set_row(&mut engine, &start, "SIM_TriggerCount", "2");
    set_row(&mut engine, &start, "SIM_StartDate", "2024-01-05 16:00");
    set_row(&mut engine, &task, "SIM_Duration", "5 min");
    set_row(&mut engine, &task, "SIM_Resource", "Doctor | Nurse x2");
    engine.define_bpmn_scenario(&serde_json::json!({"name": "Fast", "description": "Quick path", "seed": 7, "replications": 3, "overrides": {"a": {"SIM_Duration": "2 min"}}})).expect("a named scenario is defined");
    let exported = engine.export_bpsim(0, BpsimVersion::V2).expect("the page exports what it can");
    assert!(exported.notes.iter().any(|note| note.contains("SIM_Resource") && note.contains("was not exported")), "{:?}", exported.notes);
    assert!(exported.notes.iter().any(|note| note.contains("SIM_StartDate")), "{:?}", exported.notes);
    assert!(!exported.notes.iter().any(|note| note.contains("Named scenarios")), "named scenarios are exported now: {:?}", exported.notes);
    assert!(exported.xml.contains("<Scenario id=\"scn_1\" name=\"Fast\" description=\"Quick path\" seed=\"7\" replication=\"3\">"), "{}", exported.xml);
    assert!(!exported.xml.contains("Role"), "the unmapped resource is not written: {}", exported.xml);
    assert!(exported.xml.contains("<ProcessingTime>"), "{}", exported.xml);
    let parsed = parse_bpsim(exported.xml.as_bytes()).expect("the scenario export reads back");
    assert_eq!(parsed.scenarios.len(), 1, "named scenarios replace the base scenario on export");
    assert_eq!(parsed.scenarios[0].name, "Fast");
    assert_eq!(parsed.scenarios[0].rows["a"].iter().cloned().collect::<HashMap<_, _>>().get("SIM_Duration").map(String::as_str), Some("2"));
}

#[test]
fn bpsim_import_maps_the_subset_and_reports_unmapped_items() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/2.0">
  <Scenario id="sc1" name="From elsewhere" description="Described" seed="7" replication="3">
    <ScenarioParameters baseTimeUnit="hour" baseCurrencyUnit="EUR">
      <Start><DateTimeParameter value="2024-01-05T16:00:00"/></Start>
    </ScenarioParameters>
    <ElementParameters elementRef="ns1:a">
      <TimeParameters>
        <ProcessingTime><NormalDistribution mean="1" standardDeviation="0.5"/></ProcessingTime>
        <WaitTime><FloatingParameter value="2"/></WaitTime>
      </TimeParameters>
      <ControlParameters>
        <TriggerCount><NumericParameter value="4"/></TriggerCount>
        <Probability><FloatingParameter value="0.25"/></Probability>
        <InterTriggerTimer><NegativeExponentialDistribution mean="2"/></InterTriggerTimer>
      </ControlParameters>
      <ResourceParameters>
        <Role><StringParameter value="Doctor"/></Role>
        <Role><StringParameter value="Nurse"/></Role>
        <Quantity><NumericParameter value="2"/></Quantity>
      </ResourceParameters>
      <CostParameters>
        <FixedCost><FloatingParameter value="3.5" currencyUnit="USD"/></FixedCost>
        <UnitCost><FloatingParameter value="10"/></UnitCost>
      </CostParameters>
    </ElementParameters>
    <ElementParameters elementRef="s">
      <TimeParameters><ProcessingTime><GammaDistribution shape="2" scale="1"/></ProcessingTime></TimeParameters>
    </ElementParameters>
    <Calendar id="cal1" name="Day shift">Mo-Fr 08:00-17:00</Calendar>
    <VendorExtension name="x"/>
  </Scenario>
</BPSimData>
"#;
    let document = parse_bpsim(xml).expect("the BPSim 2.0 document reads");
    assert_eq!(document.version, BpsimVersion::V2);
    let scenario = &document.scenarios[0];
    assert_eq!((scenario.id.as_str(), scenario.name.as_str(), scenario.description.as_deref()), ("sc1", "From elsewhere", Some("Described")));
    let rows: HashMap<String, String> = scenario.rows["a"].iter().cloned().collect();
    assert_eq!(rows.get("SIM_Duration").map(String::as_str), Some("normal(60, 30)"), "hours are converted to minutes");
    assert_eq!(rows.get("SIM_InterArrival").map(String::as_str), Some("exp(120)"), "the base time unit applies when timeUnit is omitted");
    assert_eq!(rows.get("SIM_TriggerCount").map(String::as_str), Some("4"));
    assert_eq!(rows.get("SIM_Probability").map(String::as_str), Some("25"), "a fraction becomes a percentage");
    assert_eq!(rows.get("SIM_Resource").map(String::as_str), Some("Doctor; Nurse"));
    assert_eq!(rows.get("SIM_ActivityCost").map(String::as_str), Some("3.5"));
    assert!(!scenario.rows.contains_key("s"), "an unsupported distribution maps no row");
    assert_eq!((scenario.seed, scenario.replications), (Some(7), Some(3)));
    for expected in [
        "Scenario attribute \"baseCurrencyUnit\" is not mapped",
        "ScenarioParameters/Start is not mapped",
        "TimeParameters/WaitTime is not mapped",
        "ResourceParameters/Quantity is not mapped",
        "CostParameters/UnitCost is not mapped",
        "currencyUnit \"USD\" is not mapped",
        "Calendar \"Day shift\" is not mapped",
        "VendorExtension is not mapped",
        "the distribution GammaDistribution is not mapped",
    ] {
        assert!(scenario.notes.iter().any(|note| note.contains(expected)), "missing note {expected:?}: {:?}", scenario.notes);
    }
    assert!(parse_bpsim(br#"<BPSimData xmlns="http://example.invalid/other"><Scenario id="x"/></BPSimData>"#).unwrap_err().contains("namespace"));
    assert!(parse_bpsim(br#"<BPSimData xmlns="http://www.bpsim.org/schemas/1.0"></BPSimData>"#).unwrap_err().contains("no Scenario"));
    assert!(parse_bpsim(b"not xml").is_err());
}

fn bpm_with_part(part_name: &str, text: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpm/minimal.bpm");
    let bytes = std::fs::read(path).expect("the public .bpm fixture");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip archive");
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut out));
        let options = zip::write::SimpleFileOptions::default();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).expect("an entry");
            let name = entry.name().expect("an entry name").to_string();
            zip.start_file(name.as_str(), options).expect("copy entry");
            if name == "ModelInfo.xml" || name.ends_with(".diag") || name.starts_with("Documentation/") {
                std::io::copy(&mut entry, &mut zip).expect("copy bytes");
            } else {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).expect("read entry");
                zip.write_all(&bytes).expect("write entry");
            }
        }
        zip.start_file(part_name, options).expect("start BPSim part");
        zip.write_all(text.as_bytes()).expect("write BPSim part");
        zip.finish().expect("finish zip");
    }
    out
}

#[test]
fn bpm_import_applies_bpsim_data_and_reports_unmapped_parts() {
    let bpsim = r#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/1.0">
  <Scenario id="biz1" name="Bizagi scenario" description="From Bizagi" seed="7" replication="3">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555551">
      <ControlParameters><TriggerCount><NumericParameter value="2"/></TriggerCount></ControlParameters>
    </ElementParameters>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555552">
      <TimeParameters>
        <ProcessingTime><TriangularDistribution min="4" mode="6" max="10"/></ProcessingTime>
        <WaitTime><FloatingParameter value="1"/></WaitTime>
      </TimeParameters>
      <ResourceParameters><Role><StringParameter value="Doctor"/></Role></ResourceParameters>
      <CostParameters><FixedCost><FloatingParameter value="3"/></FixedCost></CostParameters>
    </ElementParameters>
    <ElementParameters elementRef="Id_missing">
      <ControlParameters><TriggerCount><NumericParameter value="1"/></TriggerCount></ControlParameters>
    </ElementParameters>
    <ElementParameters elementRef="Doctor">
      <ResourceParameters><Quantity><NumericParameter value="2"/></Quantity></ResourceParameters>
      <CostParameters><FixedCost><FloatingParameter value="15"/></FixedCost></CostParameters>
    </ElementParameters>
    <Calendar id="cal" name="Shift">Mo-Fr 09:00-17:00</Calendar>
  </Scenario>
</BPSimData>"#;
    let mut engine = Engine::new();
    let imported = engine.import_bpmn(&bpm_with_part("BPSimData.xml", bpsim), "Bizagi simulation").expect("the .bpm with BPSim data imports");
    let text = imported.losses.join("\n");
    assert!(text.contains("BPSim 1.0 data: scenario \"Bizagi scenario\" (biz1) mapped 4 parameter(s)."), "{text}");
    assert!(text.contains("BPSim parameters for \"Id_missing\" were not applied (no element with this id)."), "{text}");
    assert!(text.contains("TimeParameters/WaitTime is not mapped"), "{text}");
    assert!(text.contains("Calendar \"Shift\" is not mapped"), "{text}");
    let shapes = shapes_by_bpmn(&engine);
    let start = &shapes["Id_55555555-5555-4555-8555-555555555551"].1;
    let task = &shapes["Id_55555555-5555-4555-8555-555555555552"].1;
    assert_eq!(start.get("SIM_TriggerCount").map(String::as_str), Some("2"));
    assert_eq!(task.get("SIM_Duration").map(String::as_str), Some("tri(4, 6, 10)"));
    assert_eq!(task.get("SIM_Resource").map(String::as_str), Some("Doctor"));
    assert_eq!(task.get("SIM_ActivityCost").map(String::as_str), Some("3"));
    let performers = engine.bpmn_performers_page(0).unwrap().definitions;
    assert_eq!(performers.len(), 1, "the BPSim resource settings create a performer: {performers:?}");
    assert_eq!((performers[0].name.as_str(), performers[0].resource_count, performers[0].resource_fixed_cost), ("Doctor", Some(2), Some(15.0)));
    assert!(text.contains("Created performer \"Doctor\" from BPSim resource settings."), "{text}");
    let scenarios = engine.bpmn_scenarios_page().definitions;
    assert_eq!(scenarios.len(), 1, "the single BPSim Scenario is also kept as a named scenario: {scenarios:?}");
    assert_eq!((scenarios[0].name.as_str(), scenarios[0].description.as_str(), scenarios[0].seed, scenarios[0].replications), ("Bizagi scenario", "From Bizagi", Some(7), Some(3)));
    assert!(scenarios[0].overrides.is_empty(), "the single scenario's rows are on the base drawing: {:?}", scenarios[0].overrides);

    // An empty BPSim scaffold is reported as ignored, not mapped.
    let mut empty = Engine::new();
    let imported = empty.import_bpmn(&bpm_with_part("BPSimData.xml", "  \n"), "Bizagi empty").expect("the .bpm with an empty scaffold imports");
    assert!(imported.losses.iter().any(|line| line.contains("empty simulation scaffold parts")), "{:?}", imported.losses);
}


#[test]
fn bpm_import_maps_multiple_bpsim_scenarios_to_named_scenarios() {
    let bpsim = r#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/1.0">
  <Scenario id="one" name="One" description="First" seed="5" replication="2">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555551">
      <ControlParameters><TriggerCount><NumericParameter value="1"/></TriggerCount></ControlParameters>
    </ElementParameters>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555552">
      <TimeParameters><ProcessingTime><FloatingParameter value="5" timeUnit="min"/></ProcessingTime></TimeParameters>
    </ElementParameters>
  </Scenario>
  <Scenario id="two" name="Two">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555551">
      <ControlParameters><TriggerCount><NumericParameter value="1"/></TriggerCount></ControlParameters>
    </ElementParameters>
    <ElementParameters elementRef="Id_55555555-5555-4555-8555-555555555552">
      <TimeParameters><ProcessingTime><FloatingParameter value="8" timeUnit="min"/></ProcessingTime></TimeParameters>
    </ElementParameters>
  </Scenario>
</BPSimData>"#;
    let mut engine = Engine::new();
    let imported = engine.import_bpmn(&bpm_with_part("BPSimData.xml", bpsim), "Bizagi two scenarios").expect("the .bpm imports");
    let text = imported.losses.join("\n");
    assert!(text.contains("scenario \"One\" (one) mapped 2 parameter(s) as named scenario \"One\" (scn_1)"), "{text}");
    assert!(text.contains("scenario \"Two\" (two) mapped 2 parameter(s) as named scenario \"Two\" (scn_2)"), "{text}");
    assert!(text.contains("2 BPSim scenarios were mapped as named scenarios; the base drawing has no BPSim rows."), "{text}");
    let shapes = shapes_by_bpmn(&engine);
    assert!(!shapes["Id_55555555-5555-4555-8555-555555555552"].1.contains_key("SIM_Duration"), "the base drawing stays empty with several scenarios");
    let scenarios = engine.bpmn_scenarios_page().definitions;
    assert_eq!(scenarios.len(), 2, "{scenarios:?}");
    assert_eq!((scenarios[0].id.as_str(), scenarios[0].name.as_str(), scenarios[0].description.as_str(), scenarios[0].seed, scenarios[0].replications), ("scn_1", "One", "First", Some(5), Some(2)));
    assert_eq!(scenarios[1].overrides["Id_55555555-5555-4555-8555-555555555552"]["SIM_Duration"], "8");
    let one = engine.simulate_page_scenario(0, "One", &SimulationOptions::time()).expect("scenario One simulates");
    let two = engine.simulate_page_scenario(0, "Two", &SimulationOptions::time()).expect("scenario Two simulates");
    let makespan = |run: &layoutcraft_engine::simulation::SimulationRun| match &run.results {
        Some(layoutcraft_engine::simulation::SimulationResults::Time(results)) => results.makespan,
        other => panic!("expected time results, got {other:?} ({:?})", run.issues),
    };
    assert_eq!((makespan(&one), makespan(&two)), (Some(5.0), Some(8.0)));
}

#[test]
fn standalone_bpsim_import_applies_rows_and_scenarios_in_one_undo_step() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/2.0">
  <Scenario id="sc" name="Imported" description="From a BPSim file" seed="5" replication="2">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="s"><ControlParameters><TriggerCount><NumericParameter value="2"/></TriggerCount></ControlParameters></ElementParameters>
    <ElementParameters elementRef="a"><TimeParameters><ProcessingTime><FloatingParameter value="4" timeUnit="min"/></ProcessingTime></TimeParameters></ElementParameters>
  </Scenario>
</BPSimData>"#;
    let mut engine = Engine::new();
    engine.import_bpmn(&inline_process(), "Import source").expect("the inline process imports");
    let depth = engine.undo_depth();
    let summary: serde_json::Value = serde_json::from_str(&engine.import_bpsim_xml(0, xml).expect("the BPSim imports")).unwrap();
    assert_eq!((summary["page"].as_u64(), summary["pageName"].as_str(), summary["version"].as_str()), (Some(0), Some("Import source"), Some("BPSim 2.0")));
    assert_eq!(summary["rows"].as_u64(), Some(2), "{summary}");
    assert_eq!(summary["elements"], serde_json::json!(["a", "s"]), "{summary}");
    assert_eq!(summary["scenarios"], serde_json::json!(["Imported (scn_1)"]), "{summary}");
    let shapes = shapes_by_bpmn(&engine);
    assert_eq!(shapes["s"].1.get("SIM_TriggerCount").map(String::as_str), Some("2"));
    assert_eq!(shapes["a"].1.get("SIM_Duration").map(String::as_str), Some("4"));
    let scenarios = engine.bpmn_scenarios_page().definitions;
    assert_eq!((scenarios.len(), scenarios[0].name.as_str(), scenarios[0].description.as_str(), scenarios[0].seed, scenarios[0].replications), (1, "Imported", "From a BPSim file", Some(5), Some(2)));
    assert_eq!(engine.undo_depth(), depth + 1, "rows and scenario metadata are one undo step");
    assert!(engine.undo().expect("undo"), "one undo takes the import back");
    let shapes = shapes_by_bpmn(&engine);
    assert!(!shapes["s"].1.contains_key("SIM_TriggerCount") && !shapes["a"].1.contains_key("SIM_Duration"), "the rows are undone");
    assert!(engine.bpmn_scenarios_page().definitions.is_empty(), "the imported scenario is undone");
    assert!(engine.redo().expect("redo"), "redo applies the import again");
    assert_eq!(shapes_by_bpmn(&engine)["a"].1.get("SIM_Duration").map(String::as_str), Some("4"));

    assert!(engine.import_bpsim_xml(0, b"not xml").is_err(), "unreadable XML is refused");
    assert_eq!(engine.undo_depth(), depth + 1, "a refused import changes nothing");
}

#[test]
fn standalone_bpsim_import_maps_several_scenarios_and_avoids_name_and_id_clashes() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/1.0">
  <Scenario id="one" name="One" seed="5" replication="2">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="s"><ControlParameters><TriggerCount><NumericParameter value="1"/></TriggerCount></ControlParameters></ElementParameters>
    <ElementParameters elementRef="a"><TimeParameters><ProcessingTime><FloatingParameter value="5" timeUnit="min"/></ProcessingTime></TimeParameters></ElementParameters>
  </Scenario>
  <Scenario id="two" name="Two">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="s"><ControlParameters><TriggerCount><NumericParameter value="1"/></TriggerCount></ControlParameters></ElementParameters>
    <ElementParameters elementRef="a"><TimeParameters><ProcessingTime><FloatingParameter value="8" timeUnit="min"/></ProcessingTime></TimeParameters></ElementParameters>
  </Scenario>
</BPSimData>"#;
    let mut engine = Engine::new();
    engine.import_bpmn(&inline_process(), "Multi import").expect("the inline process imports");
    let task = shapes_by_bpmn(&engine)["a"].0.clone();
    set_row(&mut engine, &task, "SIM_Duration", "9 min");
    engine.define_bpmn_scenario(&serde_json::json!({"name": "One"})).expect("an existing scenario named One");
    let depth = engine.undo_depth();
    let summary: serde_json::Value = serde_json::from_str(&engine.import_bpsim_xml(0, xml).expect("the multi-scenario BPSim imports")).unwrap();
    assert_eq!(summary["rows"].as_u64(), Some(0), "no base rows for several scenarios: {summary}");
    assert_eq!(summary["scenarios"], serde_json::json!(["One (2) (scn_2)", "Two (scn_3)"]), "{summary}");
    assert!(summary["notes"].as_array().unwrap().iter().any(|note| note.as_str().unwrap_or("").contains("base drawing keeps its existing Shape Data rows")), "{summary}");
    let shapes = shapes_by_bpmn(&engine);
    assert_eq!(shapes["a"].1.get("SIM_Duration").map(String::as_str), Some("9 min"), "the existing base row stays");
    let scenarios = engine.bpmn_scenarios_page().definitions;
    assert_eq!(scenarios.len(), 3, "{scenarios:?}");
    assert_eq!((scenarios[0].name.as_str(), scenarios[0].id.as_str()), ("One", "scn_1"));
    assert_eq!((scenarios[1].name.as_str(), scenarios[1].id.as_str(), scenarios[1].overrides["a"]["SIM_Duration"].as_str()), ("One (2)", "scn_2", "5"));
    assert_eq!((scenarios[2].name.as_str(), scenarios[2].id.as_str(), scenarios[2].overrides["a"]["SIM_Duration"].as_str()), ("Two", "scn_3", "8"));
    assert_eq!(engine.undo_depth(), depth + 1, "the import is one undo step");
    let one = engine.simulate_page_scenario(0, "One (2)", &SimulationOptions::time()).expect("scenario One (2) simulates");
    let two = engine.simulate_page_scenario(0, "Two", &SimulationOptions::time()).expect("scenario Two simulates");
    let makespan = |run: &layoutcraft_engine::simulation::SimulationRun| match &run.results {
        Some(layoutcraft_engine::simulation::SimulationResults::Time(results)) => results.makespan,
        other => panic!("expected time results, got {other:?} ({:?})", run.issues),
    };
    assert_eq!((makespan(&one), makespan(&two)), (Some(5.0), Some(8.0)));
    assert!(engine.undo().expect("undo"));
    assert_eq!(engine.bpmn_scenarios_page().definitions.len(), 1, "the imported scenarios are undone together");
    assert_eq!(shapes_by_bpmn(&engine)["a"].1.get("SIM_Duration").map(String::as_str), Some("9 min"), "the base row was already there before the import");
}


#[test]
fn bpsim_round_trip_keeps_performer_resource_settings() {
    let mut source = Engine::new();
    source.import_bpmn(&inline_process(), "BPSim resources").expect("the inline process imports");
    let doctor: serde_json::Value = serde_json::from_str(
        &source
            .define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role", "resourceCount": 2, "resourceFixedCost": 10, "resourceHourlyCost": 60}))
            .expect("the performer is defined"),
    )
    .unwrap();
    assert_eq!(doctor["resourceCount"], 2);
    let shapes = shapes_by_bpmn(&source);
    let start = shapes["s"].0.clone();
    let task = shapes["a"].0.clone();
    set_row(&mut source, &start, "SIM_TriggerCount", "1");
    set_row(&mut source, &task, "SIM_Duration", "5 min");
    set_row(&mut source, &task, "SIM_Resource", "Doctor");
    let exported = source.export_bpsim(0, BpsimVersion::V2).expect("the page exports");
    assert!(exported.xml.contains("<ElementParameters elementRef=\"Doctor\"><ResourceParameters><Quantity><NumericParameter value=\"2\"/></Quantity></ResourceParameters><CostParameters><FixedCost><FloatingParameter value=\"10\"/></FixedCost><UnitCost><FloatingParameter value=\"60\"/></UnitCost></CostParameters></ElementParameters>"), "{}", exported.xml);
    assert!(exported.notes.iter().any(|note| note.contains("kinds, descriptions and per-performer calendar references are not represented")), "{:?}", exported.notes);
    let parsed = parse_bpsim(exported.xml.as_bytes()).expect("the exported resources read back");
    let settings = &parsed.scenarios[0].resources["Doctor"];
    assert_eq!((settings.count, settings.fixed_cost, settings.hourly_cost), (Some(2), Some(10.0), Some(60.0)));
    assert!(!parsed.scenarios[0].notes.iter().any(|note| note.contains("UnitCost")), "resource UnitCost is mapped: {:?}", parsed.scenarios[0].notes);

    // Import into a drawing that already has a performer with the same name: the performer is updated, not duplicated.
    let mut target = Engine::new();
    target.import_bpmn(&inline_process(), "BPSim resources target").expect("the inline process imports");
    let existing: serde_json::Value = serde_json::from_str(&target.define_bpmn_performer(&serde_json::json!({"name": "Doctor", "kind": "role"})).unwrap()).unwrap();
    let existing_id = existing["id"].as_str().unwrap().to_string();
    let summary: serde_json::Value = serde_json::from_str(&target.import_bpsim_xml(0, exported.xml.as_bytes()).expect("the resources import")).unwrap();
    assert_eq!(summary["resources"], serde_json::json!(["Doctor"]), "{summary}");
    let performers = target.bpmn_performers_page(0).unwrap().definitions;
    assert_eq!(performers.len(), 1, "the existing performer is updated, not duplicated");
    assert_eq!((performers[0].id.as_str(), performers[0].resource_count, performers[0].resource_fixed_cost, performers[0].resource_hourly_cost), (existing_id.as_str(), Some(2), Some(10.0), Some(60.0)));
    let before = source.simulate_page(0, &SimulationOptions::resources()).expect("the source simulates");
    let after = target.simulate_page(0, &SimulationOptions::resources()).expect("the target simulates");
    assert!(before.error().is_none() && after.error().is_none(), "{:?} {:?}", before.issues, after.issues);
    assert_eq!(before.to_json(), after.to_json(), "resource settings and page rows survive the round trip");
}

#[test]
fn bpsim_resource_settings_create_a_performer_when_none_matches() {
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/2.0">
  <Scenario id="r" name="Resources">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="Nurse">
      <ResourceParameters><Quantity><NumericParameter value="3"/></Quantity></ResourceParameters>
      <CostParameters><FixedCost><FloatingParameter value="12.5"/></FixedCost><UnitCost><FloatingParameter value="20"/></UnitCost></CostParameters>
    </ElementParameters>
  </Scenario>
</BPSimData>"#;
    let mut engine = Engine::new();
    engine.import_bpmn(&inline_process(), "BPSim create performer").expect("the inline process imports");
    let summary: serde_json::Value = serde_json::from_str(&engine.import_bpsim_xml(0, xml).expect("the resource settings import")).unwrap();
    assert_eq!(summary["resources"], serde_json::json!(["Nurse"]), "{summary}");
    assert_eq!(summary["rows"].as_u64(), Some(0), "{summary}");
    assert!(summary["notes"].as_array().unwrap().iter().any(|note| note.as_str().unwrap_or("").contains("Created performer \"Nurse\"")), "{summary}");
    let performers = engine.bpmn_performers_page(0).unwrap().definitions;
    assert_eq!(performers.len(), 1);
    assert_eq!(performers[0].id, "Nurse");
    assert_eq!((performers[0].resource_count, performers[0].resource_fixed_cost, performers[0].resource_hourly_cost), (Some(3), Some(12.5), Some(20.0)));
}


#[test]
fn bpsim_round_trip_keeps_calendar_definitions() {
    let mut source = Engine::new();
    source.import_bpmn(&inline_process(), "BPSim calendars").expect("the inline process imports");
    let made: serde_json::Value = serde_json::from_str(
        &source
            .define_bpmn_calendar(&serde_json::json!({"name": "Day shift", "description": "Office hours", "availability": "Mo-Fr 08:00-17:00; Holidays 2026-12-25"}))
            .expect("the calendar is defined"),
    )
    .unwrap();
    let calendar_id = made["id"].as_str().expect("calendar id").to_string();
    source.set_bpmn_default_calendar("Day shift").expect("the default calendar is set");
    let exported = source.export_bpsim(0, BpsimVersion::V2).expect("the page exports");
    assert!(exported.xml.contains(&format!("<Calendar id=\"{calendar_id}\" name=\"Day shift\">BEGIN:VCALENDAR")), "{}", exported.xml);
    assert!(exported.xml.contains("X-LAYOUTCRAFT-AVAILABILITY:Mo-Fr 08:00-17:00\\; Holidays 2026-12-25"), "{}", exported.xml);
    assert!(exported.notes.iter().any(|note| note.contains("Named calendar definitions are exported as Scenario Calendar entries")), "{:?}", exported.notes);
    assert!(exported.notes.iter().any(|note| note.contains("default calendar is a LayoutCraft setting")), "{:?}", exported.notes);
    let parsed = parse_bpsim(exported.xml.as_bytes()).expect("the calendar export reads back");
    assert_eq!(parsed.scenarios[0].calendars.len(), 1);
    let calendar = &parsed.scenarios[0].calendars[0];
    assert_eq!(calendar.id.as_deref(), Some(calendar_id.as_str()));
    assert_eq!(calendar.name, "Day shift");
    assert_eq!(calendar.description, "Office hours");
    assert_eq!(calendar.availability, "Mo-Fr 08:00-17:00; Holidays 2026-12-25");
    assert!(!parsed.scenarios[0].notes.iter().any(|note| note.contains("Calendar")), "no calendar is unmapped: {:?}", parsed.scenarios[0].notes);

    // Importing into a drawing that already has a calendar with that name updates it instead of duplicating.
    let mut target = Engine::new();
    target.import_bpmn(&inline_process(), "BPSim calendars target").expect("the inline process imports");
    let old: serde_json::Value = serde_json::from_str(
        &target
            .define_bpmn_calendar(&serde_json::json!({"name": "Day shift", "description": "Old", "availability": "Daily 09:00-12:00"}))
            .unwrap(),
    )
    .unwrap();
    let old_id = old["id"].as_str().unwrap().to_string();
    let summary: serde_json::Value = serde_json::from_str(&target.import_bpsim_xml(0, exported.xml.as_bytes()).expect("the calendars import")).unwrap();
    assert_eq!(summary["calendars"], serde_json::json!(["Day shift"]), "{summary}");
    let calendars = target.bpmn_calendars_page().definitions;
    assert_eq!(calendars.len(), 1, "the existing calendar is updated, not duplicated");
    assert_eq!((calendars[0].id.as_str(), calendars[0].description.as_str(), calendars[0].availability.as_str()), (old_id.as_str(), "Office hours", "Mo-Fr 08:00-17:00; Holidays 2026-12-25"));
    assert!(summary["notes"].as_array().unwrap().iter().all(|note| !note.as_str().unwrap_or("").contains("Created calendar")), "{summary}");

    // Into a drawing without the calendar it is created from the BPSim Calendar id, name, description and availability.
    let mut fresh = Engine::new();
    fresh.import_bpmn(&inline_process(), "BPSim calendars fresh").expect("the inline process imports");
    let summary: serde_json::Value = serde_json::from_str(&fresh.import_bpsim_xml(0, exported.xml.as_bytes()).expect("the calendars import")).unwrap();
    assert_eq!(summary["calendars"], serde_json::json!(["Day shift"]), "{summary}");
    let calendars = fresh.bpmn_calendars_page().definitions;
    assert_eq!(calendars.len(), 1);
    assert_eq!((calendars[0].id.as_str(), calendars[0].name.as_str(), calendars[0].description.as_str(), calendars[0].availability.as_str()), (calendar_id.as_str(), "Day shift", "Office hours", "Mo-Fr 08:00-17:00; Holidays 2026-12-25"));
    assert!(summary["notes"].as_array().unwrap().iter().any(|note| note.as_str().unwrap_or("").contains("Created calendar \"Day shift\" from BPSim Calendar data.")), "{summary}");
}
