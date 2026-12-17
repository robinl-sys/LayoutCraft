//! Todo T3-12 step 2: the read-only share file is one self-contained page that shows the drawing, its shape data and its comments.
use layoutcraft_engine::Engine;

const NOW: &str = "2026-12-16T21:00:00";

fn drawing() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "First </script><b>").unwrap();
    engine.page_op(1, 0, 0, "Second").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{shape}\nBox <one> & \"two\""), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    engine.page_op(20, 0, 0, &format!("{shape}|Ann|A|{NOW}|Is this </script> right?")).unwrap();
    let first = serde_json::from_str::<serde_json::Value>(&engine.comments_json().unwrap()).unwrap()[0]["id"].as_str().unwrap().to_string();
    engine.page_op(47, 0, 0, &format!("{first}|Bob|B|{NOW}|Yes")).unwrap();
    (engine, shape)
}

#[test]
fn the_file_is_one_page_with_a_tab_per_page_the_shape_text_and_the_comments() {
    let (engine, shape) = drawing();
    let made = engine.export_share_file().unwrap();
    assert_eq!((made.pages, made.comments), (2, 2));
    let html = &made.html;
    assert_eq!(html.matches("role=\"tab\"").count(), 2, "a tab per page");
    assert_eq!(html.matches("class=\"share-page\"").count(), 2, "an svg per page");
    assert!(html.contains("id=\"zin\"") && html.contains("id=\"zfit\""), "zoom controls");
    // the shape data and the comments are in the file, as JSON the script reads
    let start = html.find("<script type=\"application/json\" id=\"share-data\">").unwrap() + "<script type=\"application/json\" id=\"share-data\">".len();
    let data: serde_json::Value = serde_json::from_str(&html[start..start + html[start..].find("</script>").unwrap()]).unwrap();
    assert_eq!(data["pages"][0]["shapes"][&shape]["text"], "Box <one> & \"two\"");
    let comments = data["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[1]["parent"], comments[0]["id"], "a reply names its parent");
    assert_eq!(comments[0]["text"], "Is this </script> right?");
}

#[test]
fn text_that_looks_like_markup_cannot_break_out_of_the_page() {
    let (engine, _) = drawing();
    let html = engine.export_share_file().unwrap().html;
    // the only script ends are the two the file writes itself
    assert_eq!(html.matches("</script>").count(), 2, "{}", html.matches("</script>").count());
    assert!(!html.contains("<b>"), "the page name is escaped in the title and the tab");
    // the engine itself takes < and > out of a page name; what is left is still escaped where it is written
    assert!(html.contains("<title>First /scriptb</title>"));
}

#[test]
fn the_file_reads_nothing_from_anywhere_and_changes_nothing() {
    let (engine, _) = drawing();
    let html = engine.export_share_file().unwrap().html;
    assert!(html.contains("Content-Security-Policy") && html.contains("default-src 'none'"), "the browser is told to allow no connection");
    for forbidden in ["src=\"http", "href=\"http", "@import", "<link", "<iframe", "<form", "fetch(", "XMLHttpRequest", "WebSocket", "localStorage", "eval("] {
        assert!(!html.contains(forbidden), "{forbidden} must not be in the share file");
    }
}

#[test]
fn the_script_is_valid_javascript() {
    // checked with node when it is installed; a machine without node skips this check
    let Ok(node) = std::process::Command::new("node").arg("--version").output() else { return };
    if !node.status.success() {
        return;
    }
    let (engine, _) = drawing();
    let html = engine.export_share_file().unwrap().html;
    let from = html.rfind("<script>").unwrap() + "<script>".len();
    let code = &html[from..from + html[from..].find("</script>").unwrap()];
    let file = std::env::temp_dir().join(format!("lc-share-check-{}.js", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let checked = std::process::Command::new("node").arg("--check").arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));
}
