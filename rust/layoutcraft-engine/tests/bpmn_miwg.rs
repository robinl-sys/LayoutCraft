//! The reference files of the interchange working group (kept locally in `.cache/miwg-bpmn`, never committed; docs/72-bpmn.md): each is drawn
//! as a page and written back. Without the folder the test has nothing to do. Run with `-- --nocapture` for the table.
use layoutcraft_bpmn::model::*;
use layoutcraft_engine::Engine;

fn node_ids(defs: &Definitions) -> Vec<String> {
    fn walk(content: &FlowContent, out: &mut Vec<String>) {
        for node in content.nodes() {
            out.push(node.id.clone());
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

#[test]
fn the_reference_files_are_drawn_and_written_back_without_losing_an_element() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/miwg-bpmn");
    let Ok(entries) = std::fs::read_dir(&folder) else { return };
    let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bpmn")).collect();
    files.sort();
    let mut table = String::new();
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        let bytes = std::fs::read(file).unwrap();
        let (original, _) = layoutcraft_bpmn::read(&bytes).unwrap();
        let mut engine = Engine::new();
        let made = match engine.import_bpmn(&bytes, &name) {
            Ok(made) => made,
            Err(error) => {
                table.push_str(&format!("{name}: not drawn ({error})\n"));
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
        if let Ok(dir) = std::env::var("LAYOUTCRAFT_BPMN_DUMP") {
            std::fs::write(format!("{dir}/page-{name}"), &exported.text).unwrap();
        }
        let (written, report) = layoutcraft_bpmn::read(exported.text.as_bytes()).unwrap();
        let (before, after) = (node_ids(&original), node_ids(&written));
        let missing: Vec<&String> = after.iter().filter(|id| !before.contains(id)).collect();
        let lost: Vec<&String> = before.iter().filter(|id| !after.contains(id)).collect();
        let dropped = lost.len();
        if dropped > 0 {
            table.push_str(&format!("  lost in {name}: {:?}\n", lost.iter().take(6).collect::<Vec<_>>()));
        }
        if !missing.is_empty() {
            problems.push(format!("{name}: elements appear that the file does not have: {missing:?}"));
        }
        if report.count(layoutcraft_bpmn::FindingKind::Dangling) > 0 {
            problems.push(format!("{name}: the written file has dangling references: {:?}", report.findings));
        }
        let kept = engine.check_bpmn(0).map(|issues| issues.len()).unwrap_or(0);
        table.push_str(&format!("{name}: {} shapes, {} connections drawn; elements {} -> {} ({dropped} not in the written file); {} loss notes; {kept} check findings\n", made.shapes, made.connectors, before.len(), after.len(), made.losses.len()));
        // an element of the file is either drawn or reported
        if dropped > 0 {
            problems.push(format!("{name}: {dropped} element(s) of the file are not in the written file: {:?}", lost.iter().take(6).collect::<Vec<_>>()));
        }
    }
    println!("{table}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
