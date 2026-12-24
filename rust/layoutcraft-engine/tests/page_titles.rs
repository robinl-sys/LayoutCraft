//! `docProps/app.xml` lists the pages; the list follows the page operations.
use layoutcraft_engine::Engine;
use std::io::{Cursor, Read, Write};

/// A two-page drawing whose `app.xml` lists its pages the way other programs write it.
fn listed() -> Engine {
    let mut engine = Engine::new();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let mut source = zip::ZipArchive::new(Cursor::new(engine.export().unwrap().to_vec())).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "docProps/app.xml" {
            let lists = "<HeadingPairs><vt:vector size='4' baseType='variant'><vt:variant><vt:lpstr>Pages</vt:lpstr></vt:variant><vt:variant><vt:i4>1</vt:i4></vt:variant><vt:variant><vt:lpstr>Masters</vt:lpstr></vt:variant><vt:variant><vt:i4>1</vt:i4></vt:variant></vt:vector></HeadingPairs><TitlesOfParts><vt:vector size='2' baseType='lpstr'><vt:lpstr>Page-1</vt:lpstr><vt:lpstr>Box</vt:lpstr></vt:vector></TitlesOfParts></Properties>";
            bytes = String::from_utf8(bytes).unwrap().replace("</Properties>", lists).into_bytes();
        }
        out.start_file(name, options).unwrap();
        out.write_all(&bytes).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let mut again = Engine::new();
    again.open(bytes).unwrap();
    again
}

fn app(engine: &Engine) -> String {
    engine.package.as_ref().unwrap().text("docProps/app.xml").unwrap().to_string()
}

#[test]
fn added_renamed_and_deleted_pages_are_listed_and_the_other_sections_stay() {
    let mut engine = listed();
    engine.page_op(1, 0, 0, "Second").unwrap();
    let xml = app(&engine);
    assert!(xml.contains("<vt:lpstr>Page-1</vt:lpstr><vt:lpstr>Second</vt:lpstr><vt:lpstr>Box</vt:lpstr>"), "{xml}");
    assert!(xml.contains("<vt:vector size='3' baseType='lpstr'>") && xml.contains("<vt:i4>2</vt:i4>"), "{xml}");
    engine.page_op(3, 0, 0, "First").unwrap();
    assert!(app(&engine).contains("<vt:lpstr>First</vt:lpstr><vt:lpstr>Second</vt:lpstr>"), "{}", app(&engine));
    engine.page_op(2, 1, 0, "").unwrap();
    let xml = app(&engine);
    assert!(xml.contains("<vt:lpstr>First</vt:lpstr><vt:lpstr>Box</vt:lpstr>") && !xml.contains("Second"), "{xml}");
}
