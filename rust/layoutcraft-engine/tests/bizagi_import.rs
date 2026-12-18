//! Bizagi `.bpm` files drawn as pages and written back as `.bpmn` (private corpus `test/bizagi-bpm/corpus`; nothing runs when it is absent).
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;

#[cfg(private_fixtures)]
fn corpus() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/bizagi-bpm/corpus")
}

#[cfg(private_fixtures)]
fn node_ids(defs: &Definitions) -> Vec<String> {
    all_items(defs).into_iter().filter(|(kind, _)| kind == "node").map(|(_, id)| id).collect()
}

/// The data associations of the activities of every process (id, kind, sources, target), sorted.
#[cfg(private_fixtures)]
fn data_associations(defs: &Definitions) -> Vec<(String, String, Vec<String>, Option<String>)> {
    fn walk(content: &FlowContent, out: &mut Vec<(String, String, Vec<String>, Option<String>)>) {
        for node in content.nodes() {
            if let Some(activity) = node.kind.activity() {
                for association in &activity.data_inputs {
                    out.push((association.id.clone().unwrap_or_default(), "dataInputAssociation".to_string(), association.sources.clone(), association.target.clone()));
                }
                for association in &activity.data_outputs {
                    out.push((association.id.clone().unwrap_or_default(), "dataOutputAssociation".to_string(), association.sources.clone(), association.target.clone()));
                }
            }
            if let NodeKind::SubProcess(sub) = &node.kind {
                walk(&sub.content, out);
            }
        }
    }
    let mut out = Vec::new();
    for process in defs.processes() {
        walk(&process.content, &mut out);
    }
    out.sort();
    out
}

/// Every flow element of every process (nested content included), as (kind, id), sorted.
#[cfg(private_fixtures)]
fn all_items(defs: &Definitions) -> Vec<(String, String)> {
    fn walk(content: &FlowContent, out: &mut Vec<(String, String)>) {
        for item in &content.items {
            match item {
                FlowItem::Node(node) => {
                    out.push(("node".to_string(), node.id.clone()));
                    if let NodeKind::SubProcess(sub) = &node.kind {
                        walk(&sub.content, out);
                    }
                }
                FlowItem::Flow(flow) => out.push(("flow".to_string(), flow.id.clone())),
                FlowItem::DataObject(object) => out.push(("dataObject".to_string(), object.id.clone())),
                FlowItem::DataObjectReference(reference) => out.push(("dataObjectReference".to_string(), reference.id.clone())),
                FlowItem::DataStoreReference(reference) => out.push(("dataStoreReference".to_string(), reference.id.clone())),
                FlowItem::Artifact(Artifact::TextAnnotation { id, .. }) => out.push(("textAnnotation".to_string(), id.clone())),
                FlowItem::Artifact(Artifact::Association { id, .. }) => out.push(("association".to_string(), id.clone())),
                FlowItem::Artifact(Artifact::Group { id, .. }) => out.push(("group".to_string(), id.clone())),
                FlowItem::Other(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    for process in defs.processes() {
        walk(&process.content, &mut out);
    }
    out.sort();
    out
}

#[test]
fn the_public_bpm_fixture_is_drawn_and_exported_without_the_private_corpus() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpm/minimal.bpm");
    let bytes = std::fs::read(&path).expect("the self-authored public .bpm fixture is in the repository");
    let mut engine = Engine::new();
    let made = engine.import_bpmn(&bytes, "Minimal BPM").expect("the public fixture imports");
    assert_eq!(made.pages, 1);
    assert_eq!(engine.page_count(), Some(1));
    assert!(made.shapes >= 4 && made.connectors == 2, "{made:?}");
    let task = engine.document().unwrap().pages[0].shapes.iter().find(|s| s.data.iter().any(|r| r.name == "BPMN_Id" && r.value == "Id_55555555-5555-4555-8555-555555555552")).expect("the task is drawn");
    assert!(task.data.iter().any(|r| r.name == "Owner" && r.value == "Team & Co"), "{:?}", task.data);
    assert!(task.data.iter().any(|r| r.name == "Description" && r.value == "Fixture ü task"), "{:?}", task.data);
    let exported = engine.export_bpmn(0).expect("exports as .bpmn");
    let (written, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).expect("the exported .bpmn reads");
    assert_eq!(report.count(layoutcraft_bpmn::FindingKind::Dangling), 0);
    assert!(written.processes().flat_map(|p| p.content.nodes()).any(|n| n.name.as_deref() == Some("Do the work")));
}

#[test]
#[cfg(private_fixtures)]
fn every_corpus_bpm_is_drawn_and_written_back_without_losing_an_element() {
    let Ok(entries) = std::fs::read_dir(corpus()) else { return };
    let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bpm")).collect();
    files.sort();
    let mut table = String::new();
    let mut problems = Vec::new();
    for file in &files {
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        let bytes = std::fs::read(file).unwrap();
        let mut engine = Engine::new();
        let made = match engine.import_bpmn(&bytes, &name) {
            Ok(made) => made,
            Err(error) => {
                problems.push(format!("{name}: import failed: {error}"));
                continue;
            }
        };
        let (original, _) = layoutcraft_bpmn::bizagi::read_bpm(&bytes).unwrap();
        let before = all_items(&original);
        let before_associations = data_associations(&original);
        let mut after: Vec<(String, String)> = Vec::new();
        let mut after_associations: Vec<(String, String, Vec<String>, Option<String>)> = Vec::new();
        for page in 0..made.pages {
            let exported = match engine.export_bpmn(page) {
                Ok(exported) => exported,
                Err(error) => {
                    problems.push(format!("{name}: export of page {page} failed: {error}"));
                    continue;
                }
            };
            let (written, report) = match layoutcraft_bpmn::read(exported.text.as_bytes()) {
                Ok(read) => read,
                Err(error) => {
                    problems.push(format!("{name}: written file of page {page} does not read: {error}"));
                    continue;
                }
            };
            if report.count(layoutcraft_bpmn::FindingKind::Dangling) > 0 {
                problems.push(format!("{name}: written file of page {page} has dangling references: {:?}", report.findings.iter().filter(|f| f.kind == layoutcraft_bpmn::FindingKind::Dangling).map(|f| &f.message).collect::<Vec<_>>()));
            }
            after.extend(all_items(&written));
            after_associations.extend(data_associations(&written));
        }
        after.sort();
        after.dedup();
        after_associations.sort();
        after_associations.dedup();
        if before_associations != after_associations {
            problems.push(format!("{name}: data associations differ in written pages: {:?} -> {:?}", before_associations, after_associations));
        }
        let lost: Vec<&(String, String)> = before.iter().filter(|item| !after.contains(item)).collect();
        let extra: Vec<&(String, String)> = after.iter().filter(|item| !before.contains(item)).collect();
        if !lost.is_empty() {
            problems.push(format!("{name}: elements lost or changed type in the written pages: {lost:?}"));
        }
        if !extra.is_empty() {
            problems.push(format!("{name}: elements appear in the written pages: {extra:?}"));
        }
        let _ = node_ids(&original);
        let issues = engine.check_bpmn(0).map(|v| v.len()).unwrap_or(0);
        table.push_str(&format!("{name}: {} page(s), {} shapes, {} connections drawn; {} notes; {issues} check findings\n", made.pages, made.shapes, made.connectors, made.losses.len()));
        if made.shapes == 0 {
            problems.push(format!("{name}: nothing drawn"));
        }
        if name == "external-expande-vendas.bpm" {
            if made.pages != 2 || engine.page_count() != Some(2) {
                problems.push(format!("{name}: expected 2 pages, got pages={} count={:?}", made.pages, engine.page_count()));
            }
            let names: Vec<String> = serde_json::from_str(&engine.page_names_json().unwrap()).unwrap();
            for wanted in ["Expande Vendas", "Vendas Agregadas"] {
                if !names.iter().any(|n| n == wanted) {
                    problems.push(format!("{name}: page \"{wanted}\" is missing: {names:?}"));
                }
            }
            let has = |page: usize, id: &str| engine.document().unwrap().pages[page].shapes.iter().any(|s| s.data.iter().any(|r| r.name == "BPMN_Id" && r.value == id));
            if !has(0, "Id_b83e3bcb-6fb0-4a58-8d03-2ee625d0df0e") {
                problems.push(format!("{name}: page 1 does not show the first page's task"));
            }
            if !has(1, "Id_653452b9-27c0-4240-8862-797f7b4c9b0e") {
                problems.push(format!("{name}: page 2 does not show \"Consultar Disponibilidade do Item\""));
            }
            if made.losses.iter().any(|l| l.contains("the first is drawn") || l.contains("first is drawn")) {
                problems.push(format!("{name}: the old single-page note is still present: {:?}", made.losses));
            }
        } else if made.pages != 1 {
            problems.push(format!("{name}: expected 1 page, got {}", made.pages));
        }
        if name == "c08-docs.bpm" {
            let row = |bpmn_id: &str, row: &str| {
                engine.document().unwrap().pages[0]
                    .shapes
                    .iter()
                    .find(|s| s.data.iter().any(|r| r.name == "BPMN_Id" && r.value == bpmn_id))
                    .and_then(|s| s.data.iter().find(|r| r.name == row).map(|r| r.value.clone()))
            };
            let task = "Id_0bde221e-42ff-4ec0-9592-4e672dd51a2e";
            if row(task, "KostenstelleX").as_deref() != Some("K-4711") {
                problems.push(format!("{name}: custom shape data row KostenstelleX is missing or wrong: {:?}", row(task, "KostenstelleX")));
            }
            if row(task, "Anhang").as_deref() != Some("README.md") {
                problems.push(format!("{name}: attachment name row is missing: {:?}", row(task, "Anhang")));
            }
            if !row(task, "Description").is_some_and(|v| v.contains("Prüfung größer 5 %") && !v.contains('<')) {
                problems.push(format!("{name}: description row is missing or still HTML: {:?}", row(task, "Description")));
            }
            let pool = "Id_0a21ea9a-8b2e-4132-a3da-a74222afdd79";
            if !row(pool, "Description").is_some_and(|v| v.contains("Prozessdokumentation")) {
                problems.push(format!("{name}: pool description row is missing: {:?}", row(pool, "Description")));
            }
            let said = made.losses.join(" | ");
            if !said.contains("README.md") || !said.contains("not imported") || said.contains("AppData") {
                problems.push(format!("{name}: attachment loss note is wrong: {said}"));
            }
        }
    }
    println!("{table}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
