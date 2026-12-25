//! `cargo xtask bpmn-miwg [--dir <path>] [--write <file>]`: draws, renders, checks and writes back every `.bpmn` file of the BPMN Model
//! Interchange Working Group reference set and prints the pass, partial and fail table for docs/77-bpmn-miwg.md. The reference files are
//! third-party data (CC BY 3.0) and are never committed (AGENTS.md rule 17); they are read from `.cache/miwg-bpmn` unless `--dir` says
//! otherwise, and only the test ids and counts go into the table.
//!
//! What the verdicts mean:
//! - **pass**: the file is drawn, a PNG is rendered, and after export and reading the written file back every flow node is there, nothing
//!   new appeared, there are no dangling references, and the import reported no loss beyond the routes being routed again (content kept
//!   as written is not a loss, and process-check findings have their own column because the reference files are not all meant to pass a
//!   modelling rule set).
//! - **partial**: the round trip keeps every flow node and writes a readable file, but some flow nodes are lost or the import reported
//!   something it could not draw beyond the re-routed connections.
//! - **fail**: the file or the written file cannot be read, the import or export failed, the PNG is not drawn, the written file has a
//!   dangling reference, or flow nodes appear that the source file does not have.
//!
//! The tolerance is the same as the test `bpmn_miwg.rs`: a flow node is compared by its BPMN id (inside expanded sub-processes too); a
//! connection's route is not compared, because every connection is routed again and the import says so; the PNG is checked to be a PNG,
//! not compared pixel by pixel; passing is not a claim of BPMN 2.0 conformance.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use layoutcraft_bpmn::model::{Definitions, FlowContent, NodeKind};
use layoutcraft_bpmn::FindingKind;
use layoutcraft_engine::Engine;

use crate::Outcome;

const USAGE: &str = "usage: cargo xtask bpmn-miwg [--dir <path>] [--write <file>]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Pass,
    Partial,
    Fail,
}

impl Verdict {
    fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Partial => "partial",
            Verdict::Fail => "fail",
        }
    }
}

/// What one reference file did. Counts are zero where the step that fills them did not run.
#[derive(Debug, Clone, Default)]
struct Row {
    name: String,
    verdict: Option<Verdict>,
    shapes: usize,
    connectors: usize,
    nodes_before: usize,
    nodes_after: usize,
    lost: usize,
    /// Import notes that something was not drawn (not the re-routed connections and not content kept as written).
    loss_notes: usize,
    /// Import notes that foreign or unknown content is kept as written; it is not lost.
    kept_notes: usize,
    dangling: usize,
    check_findings: usize,
    png_bytes: usize,
    detail: String,
}

impl Row {
    fn new(name: &str) -> Row {
        Row { name: name.to_string(), ..Row::default() }
    }

    fn fail(&mut self, why: String) -> Row {
        self.verdict = Some(Verdict::Fail);
        self.detail = why;
        self.clone()
    }
}

/// The BPMN ids of the flow nodes of all processes, nested sub-processes included, sorted.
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

/// Measures one `.bpmn` file: import, PNG, check, export, read back, compare the flow nodes.
fn measure(name: &str, bytes: &[u8]) -> Row {
    let mut row = Row::new(name);
    let original = match layoutcraft_bpmn::read(bytes) {
        Ok((defs, _report)) => defs,
        Err(error) => return row.fail(format!("the file is not read: {error}")),
    };
    let before = node_ids(&original);
    row.nodes_before = before.len();
    let mut engine = Engine::new();
    let made = match engine.import_bpmn(bytes, name) {
        Ok(made) => made,
        Err(error) => return row.fail(format!("not drawn: {error}")),
    };
    row.shapes = made.shapes;
    row.connectors = made.connectors;
    let kept: Vec<&String> = made.losses.iter().filter(|line| line.contains("kept as written")).collect();
    let others: Vec<&String> = made.losses.iter().filter(|line| !line.contains("routed again") && !line.contains("kept as written") && !line.contains("each was drawn on its own page")).collect();
    row.kept_notes = kept.len();
    row.loss_notes = others.len();
    let png = match engine.png(0, 1.0) {
        Some(Ok(png)) => png,
        Some(Err(error)) => return row.fail(format!("the PNG is not drawn: {error}")),
        None => return row.fail("the PNG is not drawn: no page".to_string()),
    };
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return row.fail("the rendered picture is not a PNG".to_string());
    }
    row.png_bytes = png.len();
    let exported = match engine.export_bpmn(0) {
        Ok(exported) => exported,
        Err(error) => return row.fail(format!("the page is not written: {error}")),
    };
    let written = match layoutcraft_bpmn::read(exported.text.as_bytes()) {
        Ok((defs, report)) => (defs, report),
        Err(error) => return row.fail(format!("the written file is not read: {error}")),
    };
    let (written, report) = written;
    let after = node_ids(&written);
    row.nodes_after = after.len();
    row.lost = before.iter().filter(|id| !after.contains(id)).count();
    let appeared = after.iter().filter(|id| !before.contains(id)).count();
    row.dangling = report.count(FindingKind::Dangling);
    row.check_findings = match engine.check_bpmn(0) {
        Ok(issues) => issues.len(),
        Err(error) => return row.fail(format!("the process checks did not run: {error}")),
    };
    if appeared > 0 {
        return row.fail(format!("{appeared} flow node(s) of the written file are not in the source file"));
    }
    if row.dangling > 0 {
        return row.fail(format!("{} dangling reference(s) in the written file", row.dangling));
    }
    if row.lost > 0 || row.loss_notes > 0 {
        row.verdict = Some(Verdict::Partial);
        let mut parts = Vec::new();
        if row.lost > 0 {
            parts.push(format!("{} flow node(s) not in the written file", row.lost));
        }
        if row.loss_notes > 0 {
            // only counts by kind: the notes name shapes and edges of the reference files, and those ids stay out of the repository
            let shapes = others.iter().filter(|line| line.contains("diagram shape")).count();
            let edges = others.iter().filter(|line| line.contains("diagram edge")).count();
            let rest = row.loss_notes.saturating_sub(shapes + edges);
            let mut kinds = Vec::new();
            if shapes > 0 {
                kinds.push(format!("{shapes} diagram shape(s)"));
            }
            if edges > 0 {
                kinds.push(format!("{edges} diagram edge(s)"));
            }
            if rest > 0 {
                kinds.push(format!("{rest} other"));
            }
            parts.push(format!("{} import note(s) of something not drawn ({})", row.loss_notes, kinds.join(", ")));
        }
        row.detail = parts.join("; ");
    } else {
        row.verdict = Some(Verdict::Pass);
    }
    row
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The Markdown table and its summary.
fn markdown(rows: &[Row]) -> String {
    let mut pass = 0usize;
    let mut partial = 0usize;
    let mut fail = 0usize;
    let mut out = String::new();
    out.push_str("| Test | Verdict | Shapes | Connections | Flow nodes (file -> written) | Lost | Loss notes | Kept as written | Check findings | PNG bytes |\n");
    out.push_str("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for row in rows {
        let verdict = row.verdict.unwrap_or(Verdict::Fail);
        match verdict {
            Verdict::Pass => pass += 1,
            Verdict::Partial => partial += 1,
            Verdict::Fail => fail += 1,
        }
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} -> {} | {} | {} | {} | {} | {} |\n",
            cell(&row.name),
            verdict.label(),
            row.shapes,
            row.connectors,
            row.nodes_before,
            row.nodes_after,
            row.lost,
            row.loss_notes,
            row.kept_notes,
            row.check_findings,
            row.png_bytes
        ));
    }
    out.push_str(&format!("\n{} file(s): {pass} pass, {partial} partial, {fail} fail.\n", rows.len()));
    let mut notes = String::new();
    for row in rows {
        if !row.detail.is_empty() {
            notes.push_str(&format!("- {} ({}): {}\n", row.name, row.verdict.unwrap_or(Verdict::Fail).label(), row.detail));
        }
    }
    if !notes.is_empty() {
        out.push_str("\nWhat was not clean:\n\n");
        out.push_str(&notes);
    }
    out
}

pub fn run(root: &Path, rest: &[&str]) -> Outcome {
    let mut dir: Option<PathBuf> = None;
    let mut write: Option<PathBuf> = None;
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--dir" => {
                i += 1;
                let path = rest.get(i).filter(|p| !p.is_empty()).ok_or_else(|| format!("--dir needs a path\n\n{USAGE}"))?;
                dir = Some(PathBuf::from(path));
            }
            "--write" => {
                i += 1;
                let path = rest.get(i).filter(|p| !p.is_empty()).ok_or_else(|| format!("--write needs a file path\n\n{USAGE}"))?;
                write = Some(if Path::new(path).is_absolute() { PathBuf::from(path) } else { root.join(path) });
            }
            other => return Err(format!("unexpected argument `{other}`\n\n{USAGE}")),
        }
        i += 1;
    }
    let dir = dir.unwrap_or_else(|| root.join(".cache/miwg-bpmn"));
    let entries = fs::read_dir(&dir).map_err(|_| format!("no reference folder at {}: put the BPMN MIWG reference `.bpmn` files there (they are not committed; docs/72-bpmn.md, docs/77-bpmn-miwg.md)", dir.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "bpmn"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no `.bpmn` files in {} (the reference files are not committed; docs/77-bpmn-miwg.md)", dir.display()));
    }
    let mut rows = Vec::new();
    for file in &files {
        let name = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("unknown").to_string();
        let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
        rows.push(measure(&name, &bytes));
    }
    let table = markdown(&rows);
    if let Some(path) = write {
        fs::write(&path, &table).map_err(|error| format!("{}: {error}", path.display()))?;
        println!("wrote {} ({} file(s))", path.display(), rows.len());
    } else {
        print!("{table}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_lists_each_verdict_and_counts_them_and_names_what_was_not_clean() {
        let mut passed = Row::new("A.1.0");
        passed.verdict = Some(Verdict::Pass);
        passed.shapes = 5;
        passed.connectors = 4;
        passed.nodes_before = 3;
        passed.nodes_after = 3;
        passed.png_bytes = 1234;
        passed.kept_notes = 2;
        passed.check_findings = 1;
        let mut partial = Row::new("C.10.0");
        partial.verdict = Some(Verdict::Partial);
        partial.nodes_before = 20;
        partial.nodes_after = 14;
        partial.lost = 6;
        partial.detail = "6 flow node(s) not in the written file".to_string();
        let mut failed = Row::new("C.4.0");
        failed.fail("the file is not read: bad XML".to_string());
        let text = markdown(&[passed, partial, failed]);
        assert!(text.contains("| A.1.0 | pass | 5 | 4 | 3 -> 3 | 0 | 0 | 2 | 1 | 1234 |"), "{text}");
        assert!(text.contains("| C.10.0 | partial | 0 | 0 | 20 -> 14 | 6 |"), "{text}");
        assert!(text.contains("| C.4.0 | fail |"), "{text}");
        assert!(text.contains("3 file(s): 1 pass, 1 partial, 1 fail."), "{text}");
        assert!(text.contains("- C.10.0 (partial): 6 flow node(s) not in the written file"), "{text}");
        assert!(text.contains("- C.4.0 (fail): the file is not read: bad XML"), "{text}");
    }

    #[test]
    fn flow_nodes_inside_sub_processes_are_counted_and_sorted() {
        let xml = br#"<?xml version="1.0"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" targetNamespace="urn:t">
  <process id="P">
    <startEvent id="S"/>
    <subProcess id="Sub">
      <startEvent id="SubStart"/>
      <task id="SubTask"/>
    </subProcess>
    <endEvent id="E"/>
  </process>
</definitions>"#;
        let (defs, _) = layoutcraft_bpmn::read(xml).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(node_ids(&defs), vec!["E", "S", "Sub", "SubStart", "SubTask"]);
    }

    #[test]
    fn a_file_that_is_not_bpmn_is_a_fail_row_not_a_crash() {
        let row = measure("Bad", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
        assert_eq!(row.verdict, Some(Verdict::Fail));
        assert!(row.detail.contains("not read"), "{}", row.detail);
    }
}
