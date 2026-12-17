//! Bizagi `.bpm` files drawn as pages and written back as `.bpmn` (private corpus `test/bizagi-bpm/corpus`; nothing runs when it is absent).
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;

fn corpus() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/bizagi-bpm/corpus")
}

fn node_ids(defs: &Definitions) -> Vec<String> {
    all_items(defs).into_iter().filter(|(kind, _)| kind == "node").map(|(_, id)| id).collect()
}

/// Every flow element of every process (nested content included), as (kind, id), sorted.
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
        let exported = match engine.export_bpmn(0) {
            Ok(exported) => exported,
            Err(error) => {
                problems.push(format!("{name}: export failed: {error}"));
                continue;
            }
        };
        let (written, report) = match layoutcraft_bpmn::read(exported.text.as_bytes()) {
            Ok(read) => read,
            Err(error) => {
                problems.push(format!("{name}: written file does not read: {error}"));
                continue;
            }
        };
        let (original, _) = layoutcraft_bpmn::bizagi::read_bpm(&bytes).unwrap();
        let before = all_items(&original);
        let after = all_items(&written);
        let lost: Vec<&(String, String)> = before.iter().filter(|item| !after.contains(item)).collect();
        let extra: Vec<&(String, String)> = after.iter().filter(|item| !before.contains(item)).collect();
        if !lost.is_empty() {
            problems.push(format!("{name}: elements lost or changed type in written file: {lost:?}"));
        }
        if !extra.is_empty() {
            problems.push(format!("{name}: elements appear in written file: {extra:?}"));
        }
        let _ = node_ids(&original);
        if report.count(layoutcraft_bpmn::FindingKind::Dangling) > 0 {
            problems.push(format!("{name}: written file has dangling references: {:?}", report.findings.iter().filter(|f| f.kind == layoutcraft_bpmn::FindingKind::Dangling).map(|f| &f.message).collect::<Vec<_>>()));
        }
        let issues = engine.check_bpmn(0).map(|v| v.len()).unwrap_or(0);
        table.push_str(&format!("{name}: {} shapes, {} connections drawn; {} notes; {issues} check findings\n", made.shapes, made.connectors, made.losses.len()));
        if made.shapes == 0 {
            problems.push(format!("{name}: nothing drawn"));
        }
    }
    println!("{table}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
