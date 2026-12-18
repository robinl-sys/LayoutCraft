//! Bizagi Process Modeler `.bpm` reader tests, against the private corpus (`test/bizagi-bpm/corpus`, never committed) when it is present.
#[cfg(private_fixtures)]
use std::collections::BTreeMap;
#[cfg(private_fixtures)]
use std::path::PathBuf;

use layoutcraft_bpmn::model::*;
use layoutcraft_bpmn::{bizagi, FindingKind};

#[cfg(private_fixtures)]
fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/bizagi-bpm/corpus")
}

#[cfg(private_fixtures)]
fn bpm_files() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(corpus()) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bpm")).collect();
    files.sort();
    files
}

#[cfg(private_fixtures)]
fn kind_name(node: &FlowNode) -> &'static str {
    match &node.kind {
        NodeKind::Task(kind, _) => kind.xml_name(),
        NodeKind::SubProcess(sub) => match sub.kind {
            SubProcessKind::Embedded => "subProcess",
            SubProcessKind::AdHoc => "adHocSubProcess",
            SubProcessKind::Transaction => "transaction",
        },
        NodeKind::CallActivity { .. } => "callActivity",
        NodeKind::Event(event) => event.position.xml_name(),
        NodeKind::Gateway(gateway) => gateway.kind.xml_name(),
    }
}

#[cfg(private_fixtures)]
fn collect_nodes(content: &FlowContent, out: &mut BTreeMap<String, (String, String)>) {
    for node in content.nodes() {
        out.insert(node.id.clone(), (kind_name(node).to_string(), node.name.clone().unwrap_or_default()));
        if let NodeKind::SubProcess(sub) = &node.kind {
            collect_nodes(&sub.content, out);
        }
    }
}

#[cfg(private_fixtures)]
fn nodes_of(defs: &Definitions) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    for process in defs.processes() {
        collect_nodes(&process.content, &mut out);
    }
    out
}

#[cfg(private_fixtures)]
fn flows_of(defs: &Definitions) -> BTreeMap<String, (String, String, Option<String>, Option<String>)> {
    fn walk(content: &FlowContent, out: &mut BTreeMap<String, (String, String, Option<String>, Option<String>)>, defaults: &mut std::collections::HashSet<String>) {
        for flow in content.flows() {
            out.insert(flow.id.clone(), (flow.source_ref.clone(), flow.target_ref.clone(), flow.condition.as_ref().map(|c| c.text.clone()), None));
            if flow.condition.is_none() {
                // remember defaults separately below
            }
        }
        for node in content.nodes() {
            let default = match &node.kind {
                NodeKind::Gateway(g) => g.default_flow.clone(),
                other => other.activity().and_then(|a| a.default_flow.clone()),
            };
            if let Some(default) = default {
                defaults.insert(default);
            }
            if let NodeKind::SubProcess(sub) = &node.kind {
                walk(&sub.content, out, defaults);
            }
        }
    }
    let mut out = BTreeMap::new();
    let mut defaults = std::collections::HashSet::new();
    for process in defs.processes() {
        walk(&process.content, &mut out, &mut defaults);
    }
    for (id, entry) in out.iter_mut() {
        if defaults.contains(id) {
            entry.3 = Some("default".to_string());
        }
    }
    out
}

#[test]
fn the_public_fixture_reads_without_the_private_corpus() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpm/minimal.bpm");
    let bytes = std::fs::read(&path).expect("the self-authored public .bpm fixture is in the repository");
    let (defs, report) = bizagi::read_bpm(&bytes).expect("the public fixture reads");
    assert_eq!(defs.diagrams.len(), 1);
    assert_eq!(defs.processes().count(), 2, "hidden default process and visible process");
    let visible = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    assert_eq!(visible.name.as_deref(), Some("Fixture Pool"));
    let names: Vec<&str> = visible.content.nodes().filter_map(|n| n.name.as_deref()).collect();
    assert!(names.contains(&"Do the work") && names.contains(&"Done"), "{names:?}");
    assert_eq!(visible.content.flows().count(), 2);
    let task = visible.content.nodes().find(|n| n.name.as_deref() == Some("Do the work")).unwrap();
    assert!(matches!(&task.kind, NodeKind::Task(TaskKind::User, _)));
    assert!(task.common.documentation.iter().any(|d| d.text == "Fixture ü task"));
    assert!(task.common.properties.iter().any(|(name, value)| name == "Owner" && value == "Team & Co"), "{:?}", task.common.properties);
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("4.3.0.008")));
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("hidden default pool")));
    assert_eq!(report.count(FindingKind::Dangling), 0);
    assert_eq!(report.count(FindingKind::Repaired), 0);
}

#[test]
fn a_non_bizagi_zip_is_refused_in_words() {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer.start_file("hello.txt", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut writer, b"not a model").unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    let error = bizagi::read_bpm(&bytes).unwrap_err().to_string();
    assert!(error.contains("not a Bizagi Process Modeler .bpm file"), "{error}");
    let html = b"<!DOCTYPE html><html><body>a saved page</body></html>";
    let error = bizagi::read_bpm(html).unwrap_err().to_string();
    assert!(error.contains("not a Bizagi Process Modeler .bpm file"), "{error}");
}

#[test]
#[cfg(private_fixtures)]
fn the_corpus_reads_and_matches_the_paired_bpmn_exports() {
    let files = bpm_files();
    if files.is_empty() {
        return;
    }
    let mut problems = Vec::new();
    let mut table = String::new();
    for file in &files {
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        let bytes = std::fs::read(file).unwrap();
        assert!(bizagi::looks_like_zip(&bytes), "{name} is a ZIP container");
        let (defs, report) = match bizagi::read_bpm(&bytes) {
            Ok(read) => read,
            Err(error) => {
                problems.push(format!("{name}: did not read: {error}"));
                continue;
            }
        };
        let nodes = nodes_of(&defs);
        let flows = flows_of(&defs);
        let shape_count = defs.diagrams.first().map(|d| d.plane.items.iter().filter(|i| matches!(i, DiItem::Shape(_))).count()).unwrap_or(0);
        let edge_count = defs.diagrams.first().map(|d| d.plane.items.iter().filter(|i| matches!(i, DiItem::Edge(_))).count()).unwrap_or(0);
        table.push_str(&format!(
            "{name}: {} process(es), {} nodes, {} flows, {} shapes, {} edges on first diagram; {} notes, {} dangling, {} repaired, {} not understood\n",
            defs.processes().count(),
            nodes.len(),
            flows.len(),
            shape_count,
            edge_count,
            report.count(FindingKind::Note),
            report.count(FindingKind::Dangling),
            report.count(FindingKind::Repaired),
            report.count(FindingKind::NotUnderstood)
        ));
        if report.count(FindingKind::Repaired) != 0 {
            problems.push(format!("{name}: repairs: {:?}", report.findings.iter().filter(|f| f.kind == FindingKind::Repaired).map(|f| &f.message).collect::<Vec<_>>()));
        }
        let paired = file.with_extension("bpmn");
        if paired.exists() {
            let (expected, _) = layoutcraft_bpmn::read(&std::fs::read(&paired).unwrap()).unwrap();
            let expected_nodes = nodes_of(&expected);
            if expected_nodes != nodes {
                let missing: Vec<_> = expected_nodes.iter().filter(|(id, _)| !nodes.contains_key(*id)).collect();
                let extra: Vec<_> = nodes.iter().filter(|(id, _)| !expected_nodes.contains_key(*id)).collect();
                let changed: Vec<_> = expected_nodes.iter().filter(|(id, v)| nodes.get(*id).is_some_and(|got| got != *v)).collect();
                problems.push(format!("{name}: nodes differ from paired .bpmn: missing {missing:?}, extra {extra:?}, changed {changed:?}"));
            }
            let expected_flows = flows_of(&expected);
            if expected_flows != flows {
                let missing: Vec<_> = expected_flows.iter().filter(|(id, _)| !flows.contains_key(*id)).collect();
                let extra: Vec<_> = flows.iter().filter(|(id, _)| !expected_flows.contains_key(*id)).collect();
                let changed: Vec<_> = expected_flows.iter().filter(|(id, v)| flows.get(*id).is_some_and(|got| got != *v)).collect();
                problems.push(format!("{name}: flows differ from paired .bpmn: missing {missing:?}, extra {extra:?}, changed {changed:?}"));
            }
        }
    }
    println!("{table}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[cfg(private_fixtures)]
fn read_one(name: &str) -> (Definitions, layoutcraft_bpmn::Report) {
    let path = corpus().join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    bizagi::read_bpm(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[cfg(private_fixtures)]
fn node<'a>(defs: &'a Definitions, id: &str) -> &'a FlowNode {
    fn find<'a>(content: &'a FlowContent, id: &str) -> Option<&'a FlowNode> {
        for node in content.nodes() {
            if node.id == id {
                return Some(node);
            }
            if let NodeKind::SubProcess(sub) = &node.kind {
                if let Some(found) = find(&sub.content, id) {
                    return Some(found);
                }
            }
        }
        None
    }
    defs.processes().find_map(|p| find(&p.content, id)).unwrap_or_else(|| panic!("no node {id}"))
}

#[test]
#[cfg(private_fixtures)]
fn events_carry_their_position_trigger_and_boundary_host() {
    let (defs, report) = read_one("c04-events.bpm");
    let mut counts = std::collections::BTreeMap::new();
    for process in defs.processes() {
        for node in process.content.nodes() {
            if let NodeKind::Event(event) = &node.kind {
                *counts.entry(event.position.xml_name()).or_insert(0usize) += 1;
            }
        }
    }
    assert_eq!(counts["startEvent"], 7);
    assert_eq!(counts["intermediateCatchEvent"], 3);
    assert_eq!(counts["intermediateThrowEvent"], 7);
    assert_eq!(counts["boundaryEvent"], 8);
    assert_eq!(counts["endEvent"], 11);
    // catch vs throw follows the native flags and Bizagi's own export: a plain intermediate event is a throw
    let NodeKind::Event(plain) = &node(&defs, "Id_978451c9-e70b-4c7d-838f-536d243050bc").kind else { panic!("an intermediate event") };
    assert_eq!(plain.position, EventPosition::IntermediateThrow);
    // the boundary event with IsAttached but no Target is reported and stays unattached
    let loose = "Id_6cc1a88b-d72a-4410-b41c-7947f9a53a7a";
    let NodeKind::Event(event) = &node(&defs, loose).kind else { panic!("a boundary event") };
    assert_eq!(event.position, EventPosition::Boundary);
    assert_eq!(event.attached_to, None, "the host is not guessed");
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Dangling && f.subject == loose), "{:?}", report.findings);
    // a boundary event with a Target keeps the reference
    let attached = "Id_665655b6-5a6f-445b-a05a-cbc35dab3c68";
    let NodeKind::Event(event) = &node(&defs, attached).kind else { panic!("a boundary event") };
    assert_eq!(event.attached_to.as_deref(), Some("Id_663fb6e7-94da-4e9a-85f7-e3e46fb1d5ab"));
}

#[test]
#[cfg(private_fixtures)]
fn event_definitions_cover_triggers_results_and_multiple_events() {
    let (defs, _) = read_one("c04-events.bpm");
    let signs: Vec<Vec<std::mem::Discriminant<EventDefinitionKind>>> = defs
        .processes()
        .flat_map(|p| p.content.nodes())
        .filter_map(|n| if let NodeKind::Event(e) = &n.kind { Some(e.definitions.iter().map(|d| std::mem::discriminant(&d.kind)).collect()) } else { None })
        .collect();
    assert!(signs.iter().any(|d| d.len() == 4), "a multiple event has its four definitions");
    assert!(signs.iter().any(|d| d.len() == 1), "a single trigger has one definition");
    // a parallel multiple start event says so
    assert!(defs.processes().flat_map(|p| p.content.nodes()).any(|n| matches!(&n.kind, NodeKind::Event(e) if e.parallel_multiple == Some(true) && e.position == EventPosition::Start)));
    // a conditional event keeps its (empty) condition expression, as the export does
    assert!(defs.processes().flat_map(|p| p.content.nodes()).any(|n| matches!(&n.kind, NodeKind::Event(e) if matches!(e.definitions.first().map(|d| &d.kind), Some(EventDefinitionKind::Conditional { condition: Some(_) })))));
}

#[test]
#[cfg(private_fixtures)]
fn gateways_conditions_and_default_flows_are_read() {
    let (defs, report) = read_one("c03-gateways.bpm");
    let process = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    let default_flow = process
        .content
        .nodes()
        .find_map(|n| match &n.kind {
            NodeKind::Gateway(g) => g.default_flow.clone(),
            _ => None,
        })
        .expect("one gateway has a default flow");
    let NodeKind::Gateway(gateway) = &node(&defs, &default_flow_source(&defs, &default_flow)).kind else { panic!() };
    assert_eq!(gateway.default_flow.as_deref(), Some(default_flow.as_str()));
    assert!(process.content.flows().any(|f| f.condition.as_ref().is_some_and(|c| c.text == "betrag > 100")));
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("empty expression")), "{:?}", report.findings);
    assert_eq!(process.content.flows().filter(|f| f.condition.is_some()).count(), 1, "empty CONDITION flows are unconditional");
}

#[cfg(private_fixtures)]
fn default_flow_source(defs: &Definitions, flow_id: &str) -> String {
    for process in defs.processes() {
        for node in process.content.nodes() {
            let default = match &node.kind {
                NodeKind::Gateway(g) => g.default_flow.as_deref(),
                other => other.activity().and_then(|a| a.default_flow.as_deref()),
            };
            if default == Some(flow_id) {
                return node.id.clone();
            }
        }
    }
    panic!("no source for {flow_id}")
}

#[test]
#[cfg(private_fixtures)]
fn pools_lanes_multiplicity_and_message_flows_are_read() {
    let (defs, report) = read_one("c05-pools-lanes.bpm");
    let collaboration = defs.collaborations().next().expect("a collaboration");
    let names: Vec<&str> = collaboration.participants.iter().filter_map(|p| p.name.as_deref()).collect();
    assert_eq!(names, ["Hauptprozess", "Auftragsabwicklung", "Lieferant", "Kunden (Sammlung)"]);
    let pool = collaboration.participants.iter().find(|p| p.name.as_deref() == Some("Auftragsabwicklung")).unwrap();
    assert!(collaboration.participants.iter().any(|p| p.common.children.iter().any(|c| c.name.local == "participantMultiplicity" && c.attr("maximum") == Some("2"))), "the collection pool keeps its multiplicity");
    assert_eq!(collaboration.message_flows.len(), 2);
    let process = defs.processes().find(|p| Some(p.id.as_str()) == pool.process_ref.as_deref()).unwrap();
    assert_eq!(process.content.lane_sets.len(), 1);
    assert_eq!(process.content.lane_sets[0].lanes.len(), 4);
    assert!(process.content.lane_sets[0].lanes.iter().any(|lane| !lane.flow_node_refs.is_empty()), "geometry places the task in its lane");
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("hidden default pool")), "{:?}", report.findings);
}

#[test]
#[cfg(private_fixtures)]
fn subprocesses_keep_their_kind_content_and_malformed_references_are_reported() {
    let (defs, report) = read_one("c06-subprocess.bpm");
    let process = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    let mut kinds = Vec::new();
    for node in process.content.nodes() {
        if let NodeKind::SubProcess(sub) = &node.kind {
            let kind = match sub.kind {
                SubProcessKind::Embedded => "embedded",
                SubProcessKind::AdHoc => "adHoc",
                SubProcessKind::Transaction => "transaction",
            };
            kinds.push((kind, sub.triggered_by_event, sub.activity.loop_characteristics.as_ref().map(|l| l.kind), sub.content.nodes().count()));
        }
    }
    assert!(kinds.iter().any(|(k, _, _, n)| *k == "transaction" && *n == 0), "{kinds:?}");
    assert!(kinds.iter().any(|(k, _, _, _)| *k == "adHoc"), "{kinds:?}");
    assert!(kinds.iter().any(|(_, triggered, _, _)| *triggered), "{kinds:?}");
    assert!(kinds.iter().any(|(_, _, loop_kind, _)| *loop_kind == Some(LoopKind::Standard)), "{kinds:?}");
    assert!(kinds.iter().any(|(_, _, loop_kind, _)| *loop_kind == Some(LoopKind::MultiInstanceParallel)), "{kinds:?}");
    assert!(kinds.iter().any(|(_, _, _, n)| *n == 3), "the expanded sub-process holds its three nodes");
    // the call activity has no reference: reported and kept without a target
    let call = node(&defs, "Id_9e8d0a6e-1a47-40b7-917f-2fbcfc0a7fb6");
    assert!(matches!(&call.kind, NodeKind::CallActivity { called_element: None, .. }));
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Dangling && f.subject == call.id), "{:?}", report.findings);
    // the transition without From is kept without a source and reported
    let bad_flow = "Id_6cd5c1bf-d454-43a3-8d78-1dba7efb9524";
    let flow = process.content.nodes().filter_map(|n| if let NodeKind::SubProcess(sub) = &n.kind { sub.content.flows().find(|f| f.id == bad_flow) } else { None }).next().expect("the malformed transition is kept");
    assert_eq!(flow.source_ref, "");
    assert_eq!(flow.target_ref, "Id_06f8098b-3b7f-4a47-9ed5-67c9a4e0798b");
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Dangling && f.subject == bad_flow), "{:?}", report.findings);
}

#[test]
#[cfg(private_fixtures)]
fn data_objects_stores_and_artifacts_are_read() {
    let (defs, report) = read_one("c07-data.bpm");
    let process = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    let objects: Vec<&Simple> = process.content.items.iter().filter_map(|i| if let FlowItem::DataObject(o) = i { Some(o) } else { None }).collect();
    assert_eq!(objects.len(), 2);
    assert!(objects.iter().any(|o| o.name.as_deref() == Some("Sammlung") && o.common.attr("isCollection") == Some("true")));
    assert!(process.content.items.iter().any(|i| matches!(i, FlowItem::DataStoreReference(r) if r.target_ref.as_deref() == Some("Id_248e6148-9016-470c-9e62-babdbb67ccfe"))));
    assert!(defs.roots.iter().any(|r| matches!(r, Root::Simple(SimpleKind::DataStore, s) if s.id == "Id_248e6148-9016-470c-9e62-babdbb67ccfe")));
    let artifacts: Vec<&Artifact> = process.content.items.iter().filter_map(|i| if let FlowItem::Artifact(a) = i { Some(a) } else { None }).collect();
    assert!(artifacts.iter().any(|a| matches!(a, Artifact::TextAnnotation { text, .. } if text == "Anmerkung")));
    assert!(artifacts.iter().any(|a| matches!(a, Artifact::Group { .. })));
    assert_eq!(artifacts.iter().filter(|a| matches!(a, Artifact::Association { .. })).count(), 4);
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("data association")), "{:?}", report.findings);
    // the three data associations become input/output associations of the task that owns the data inputs/outputs
    let task = node(&defs, "Id_c0ae90f8-89d7-4ba3-b94e-daf9baadc501");
    let activity = task.kind.activity().expect("a task");
    assert_eq!(activity.io.len(), 1);
    assert_eq!(activity.io[0].name.local, "ioSpecification");
    let io_ids: Vec<(String, Option<String>)> = activity.io[0].elements().map(|c| (c.name.local.clone(), c.attr("id").map(str::to_string))).collect();
    assert!(io_ids.iter().any(|(tag, id)| tag == "dataInput" && id.as_deref() == Some("Id_6728d3c5-6115-4eb1-b1f1-11b55e5baef2")), "{io_ids:?}");
    assert_eq!(io_ids.iter().filter(|(tag, _)| tag == "dataOutput").count(), 2);
    assert_eq!(activity.data_inputs.len(), 1);
    let input = &activity.data_inputs[0];
    assert_eq!(input.id.as_deref(), Some("Id_a0f4c4d7-7b6d-47c9-a518-2c48838e502d"));
    assert_eq!(input.sources, ["Id_e9cc117d-2857-4d78-828a-79416753b97e"]);
    assert_eq!(input.target.as_deref(), Some("Id_6728d3c5-6115-4eb1-b1f1-11b55e5baef2"));
    assert_eq!(activity.data_outputs.len(), 2);
    let output = &activity.data_outputs[0];
    assert_eq!(output.id.as_deref(), Some("Id_3c6d3f93-771b-461f-a06b-c79c74426215"));
    assert_eq!(output.sources, ["Id_4362d4da-996d-4489-bede-14e29b386ebc"]);
    assert_eq!(output.target.as_deref(), Some("Id_777f82e6-83a6-45c6-b676-9b04c53edebe"));
    assert_eq!(activity.data_outputs[1].target.as_deref(), Some("Id_c38c84f7-49d8-4da3-a274-f40403dfa708"));
}

#[test]
#[cfg(private_fixtures)]
fn documentation_and_collapsed_pages_are_kept() {
    let (defs, report) = read_one("c08-docs.bpm");
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("4.3.0.008")));
    let process = defs.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    let process_doc = process.common.documentation.iter().find(|d| d.text.contains("Prozessdokumentation")).expect("process description");
    assert!(!process_doc.text.contains('<') && !process_doc.text.contains("&uuml;"), "the HTML is plain text: {}", process_doc.text);
    let task = process.content.nodes().next().unwrap();
    let task_doc = task.common.documentation.iter().find(|d| d.text.contains("Dokumentation der Aufgabe")).expect("task description");
    assert!(task_doc.text.contains("Prüfung größer 5 %"), "entities are decoded: {}", task_doc.text);
    assert!(!task_doc.text.contains('<') && !task_doc.text.contains("&ouml;"), "{}", task_doc.text);
    let property = |props: &[(String, String)], name: &str| props.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
    assert_eq!(property(&task.common.properties, "KostenstelleX").as_deref(), Some("K-4711"));
    assert_eq!(property(&task.common.properties, "Anhang").as_deref(), Some("README.md"));
    assert!(property(&task.common.properties, "Description").is_some_and(|v| v.contains("Prüfung größer 5 %")));
    let pool = defs.collaborations().next().unwrap().participants.iter().find(|p| p.name.as_deref() == Some("Prozess 1")).unwrap();
    assert!(property(&pool.common.properties, "Description").is_some_and(|v| v.contains("Prozessdokumentation")));
    let said = report.findings.iter().map(|f| f.message.as_str()).collect::<Vec<_>>().join(" | ");
    assert!(said.contains("README.md") && said.contains("3737 bytes") && said.contains("not imported"), "{said}");
    assert!(!said.contains("AppData") && !said.contains("C:\\Users"), "the attachment source path is not shown: {said}");
    assert!(!format!("{defs:?}").contains("AppData"), "the absolute attachment path never enters the model");
    let (pages, _) = read_one("c09-multi-page.bpm");
    let process = pages.processes().find(|p| p.content.nodes().next().is_some()).unwrap();
    assert_eq!(process.content.nodes().count(), 2);
    assert!(process.content.nodes().all(|n| matches!(&n.kind, NodeKind::SubProcess(sub) if sub.content.nodes().count() == 3)));
}

#[test]
#[cfg(private_fixtures)]
fn the_external_example_has_two_diagram_pages() {
    let (defs, report) = read_one("external-expande-vendas.bpm");
    assert_eq!(defs.diagrams.len(), 2);
    assert_eq!(defs.processes().count(), 4, "each page has its hidden default process and its visible process");
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("3.2.6")));
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Note && f.message.contains("diagram page")));
    assert!(report.findings.iter().any(|f| f.kind == FindingKind::Dangling && f.message.contains("call activity")), "{:?}", report.findings);
    let nodes: usize = nodes_of(&defs).len();
    assert_eq!(nodes, 23, "16 activities on page 1 and 7 on page 2");
    // the example's data associations attach to their tasks' outputs
    let finish = node(&defs, "Id_8012fdc9-025e-4be6-9bf3-39d51c7b2f29");
    let activity = finish.kind.activity().expect("a task");
    assert!(activity.data_outputs.iter().any(|a| a.id.as_deref() == Some("Id_33f9af4c-a732-469d-93e4-4909dc3b7297") && a.target.as_deref() == Some("Id_9b6d29b7-e168-4e03-8a7b-9f86cb1f22a4")), "{:?}", activity.data_outputs);
    let consult = node(&defs, "Id_653452b9-27c0-4240-8862-797f7b4c9b0e");
    assert!(consult.kind.activity().is_some_and(|a| a.data_outputs.iter().any(|d| d.id.as_deref() == Some("Id_951d30a5-d583-42eb-852c-0260f7738994"))));
}
