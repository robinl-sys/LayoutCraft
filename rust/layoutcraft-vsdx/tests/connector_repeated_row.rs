//! A straight connector whose stored path repeats a row (the same point twice) keeps its arrowhead and its end. Drawing made here.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// The connector JSON of a straight vertical connector with an end arrow whose geometry has `rows` (a LineTo to (0, 1) written that many times).
fn connector(rows: usize) -> serde_json::Value {
    let lines: String = (0..rows).map(|n| format!("<Row T='LineTo' IX='{}'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row>", n + 2)).collect();
    let shape = format!("<Shape ID='1' NameU='Dynamic connector' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='5'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0'/><Cell N='LocPinY' V='0'/><Cell N='BeginX' V='2'/><Cell N='BeginY' V='5'/><Cell N='EndX' V='2'/><Cell N='EndY' V='6'/><Cell N='ObjType' V='2'/><Cell N='EndArrow' V='4'/><Cell N='LineWeight' V='0.01'/><Section N='Geometry' IX='0'><Cell N='NoFill' V='1'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>{lines}</Section></Shape>");
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
        let options = SimpleFileOptions::default();
        let mut put = |name: &str, body: &str| {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        let rels = "http://schemas.openxmlformats.org/package/2006/relationships";
        let visio = "http://schemas.microsoft.com/visio/2010/relationships";
        put("[Content_Types].xml", "<?xml version='1.0'?><Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'/>");
        put("_rels/.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'/>"));
        put("visio/document.xml", &format!("<?xml version='1.0'?><VisioDocument {NS}/>"));
        put("visio/_rels/document.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/></Relationships>"));
        put("visio/pages/pages.xml", &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='10'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"));
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put("visio/pages/page1.xml", &format!("<?xml version='1.0'?><PageContents {NS}><Shapes>{shape}</Shapes></PageContents>"));
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).expect("imports");
    serde_json::to_value(&document.pages[0].connectors[0]).unwrap()
}

#[test]
fn a_repeated_geometry_row_does_not_cost_the_arrowhead_or_the_end() {
    let (once, twice) = (connector(1), connector(2));
    assert!(once["arrowEnd"].as_str().is_some_and(|name| name != "none"), "the control has an arrowhead: {once}");
    for key in ["arrowEnd", "endArrow", "arrowStart"] {
        assert_eq!(once.get(key), twice.get(key), "{key} is the same with a repeated row: {once} / {twice}");
    }
    assert_eq!(once["to"]["point"], twice["to"]["point"], "the end stays where it was");
}
