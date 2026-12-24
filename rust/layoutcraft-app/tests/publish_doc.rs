//! `layoutcraft-app --publish-doc`: batch documentation publish without a window (docs/86-bpmn-model-docs.md). Good files are
//! published to `<out>/<name>.<ext>`, a failing input is logged and the rest continue, and `<out>/publish.log` records the run.
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/bpmn")
}

#[test]
fn publish_doc_publishes_good_files_logs_an_error_and_continues() {
    let root = std::env::temp_dir().join(format!("lc-publish-doc-continue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("in")).unwrap();
    std::fs::copy(fixtures().join("order-process.bpmn"), root.join("in/orders.bpmn")).unwrap();
    std::fs::copy(fixtures().join("order-process.bpmn"), root.join("in/shipping.bpmn")).unwrap();
    std::fs::write(root.join("in/broken.bpmn"), b"not a BPMN file").unwrap();
    let out = root.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--publish-doc")
        .arg(root.join("in/orders.bpmn"))
        .arg(root.join("in/broken.bpmn"))
        .arg(root.join("in/shipping.bpmn"))
        .arg("--out")
        .arg(&out)
        .args(["--format", "html", "--style", "classic", "--title", "Batch & Report"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "one input failed: {}", String::from_utf8_lossy(&result.stderr));
    let log = std::fs::read_to_string(out.join("publish.log")).unwrap();
    assert!(log.contains("Summary: 2 published, 1 failed"), "{log}");
    assert_eq!(log.lines().filter(|line| line.starts_with("OK\t")).count(), 2, "{log}");
    assert_eq!(log.lines().filter(|line| line.starts_with("ERROR\t")).count(), 1, "{log}");
    assert!(log.contains("orders.bpmn") && log.contains("shipping.bpmn") && log.contains("broken.bpmn"), "{log}");
    assert!(log.contains("orders.html") && log.contains("shipping.html"), "{log}");
    let html = std::fs::read_to_string(out.join("orders.html")).unwrap();
    assert!(html.starts_with("<!doctype html>") && html.contains("Batch &amp; Report") && html.contains("font-family:Georgia") && html.contains("id=\"doc-search\""), "{html:.300}");
    assert!(out.join("shipping.html").exists() && !out.join("broken.html").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn publish_doc_writes_the_chosen_format_and_exits_zero_when_all_succeed() {
    let root = std::env::temp_dir().join(format!("lc-publish-doc-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("in")).unwrap();
    std::fs::copy(fixtures().join("order-process.bpmn"), root.join("in/orders.bpmn")).unwrap();
    let out = root.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--publish-doc")
        .arg(root.join("in/orders.bpmn"))
        .args(["--out", out.to_str().unwrap(), "--format=pdf", "--title", "Orders PDF"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&result.stderr));
    let pdf = std::fs::read(out.join("orders.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && String::from_utf8_lossy(&pdf).contains("(Orders PDF) Tj"), "a PDF with the title");
    let log = std::fs::read_to_string(out.join("publish.log")).unwrap();
    assert!(log.contains("Summary: 1 published, 0 failed") && log.contains("orders.pdf"), "{log}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn publish_doc_uses_a_style_file_and_refuses_a_bad_one() {
    let root = std::env::temp_dir().join(format!("lc-publish-doc-style-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("in")).unwrap();
    std::fs::copy(fixtures().join("order-process.bpmn"), root.join("in/orders.bpmn")).unwrap();
    let style = root.join("brand.json");
    std::fs::write(&style, r##"{"name":"Brand","basedOn":"classic","serif":false,"heading":"#0B57A4","paper":"#FFFDF7"}"##).unwrap();
    let out = root.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--publish-doc")
        .arg(root.join("in/orders.bpmn"))
        .arg("--out")
        .arg(&out)
        .arg("--style-file")
        .arg(&style)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&result.stderr));
    let html = std::fs::read_to_string(out.join("orders.html")).unwrap();
    assert!(html.contains("color:#0b57a4") && html.contains("background:#fffdf7") && html.contains("font-family:system-ui,sans-serif") && !html.contains("font-family:Georgia"), "{html:.300}");
    let bad = root.join("bad-style.json");
    std::fs::write(&bad, r##"{"heading":"red"}"##).unwrap();
    let refused = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--publish-doc")
        .arg(root.join("in/orders.bpmn"))
        .arg("--out")
        .arg(root.join("out-bad"))
        .arg("--style-file")
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2), "a bad style file is a usage error");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("heading"), "{}", String::from_utf8_lossy(&refused.stderr));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn publish_doc_publishes_a_plain_xpdl_input() {
    let root = std::env::temp_dir().join(format!("lc-publish-doc-xpdl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("in")).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/xpdl/minimal.xpdl");
    std::fs::copy(fixture, root.join("in/model.xpdl")).unwrap();
    let out = root.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--publish-doc")
        .arg(root.join("in/model.xpdl"))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&result.stderr));
    let html = std::fs::read_to_string(out.join("model.html")).unwrap();
    assert!(html.contains("Fixture Pool") && html.contains("Do the work") && html.contains("id=\"doc-search\""), "{html:.300}");
    let log = std::fs::read_to_string(out.join("publish.log")).unwrap();
    assert!(log.contains("Summary: 1 published, 0 failed") && log.contains("model.html"), "{log}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn publish_doc_reports_usage_errors_with_exit_code_two() {
    let missing_out = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app")).args(["--publish-doc", "one.bpmn"]).output().unwrap();
    assert_eq!(missing_out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_out.stderr).contains("--out"), "{}", String::from_utf8_lossy(&missing_out.stderr));
    let bad_format = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .args(["--publish-doc", "one.bpmn", "--out", "out", "--format", "doc"])
        .output()
        .unwrap();
    assert_eq!(bad_format.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_format.stderr).contains("unknown documentation format"), "{}", String::from_utf8_lossy(&bad_format.stderr));
}
