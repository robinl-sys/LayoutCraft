//! A reflected text-only title: Visio mirrors the whole shape, its words included, below the box, and its picture reaches the box's bottom
//! plus the gap plus the reflection's share of the box height (measured on PNG exports of middle and bottom aligned titles).
use std::io::{Cursor, Write};

use layoutcraft_render::{scene_from_document, to_svg};
use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// The picture of a 24 pt Calibri title, middle aligned in a 0.75 in box whose bottom is 5.375 in below the page's top, with `reflection` cells.
fn picture(reflection: &str) -> String {
    let shape = format!("<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='6'/><Cell N='Height' V='0.75'/><Cell N='LocPinX' V='3'/><Cell N='LocPinY' V='0.375'/><Cell N='LinePattern' V='0'/><Cell N='FillPattern' V='0'/>{reflection}<Section N='Character'><Row IX='0'><Cell N='Font' V='Calibri'/><Cell N='Size' V='0.3333'/></Row></Section><Text><cp IX='0'/>Title</Text></Shape>");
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
    to_svg(&scene_from_document(&document, 0).unwrap())
}

/// The bottom of the picture, in pixels from the page's top.
fn bottom(svg: &str) -> f64 {
    let numbers: Vec<f64> = svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect();
    numbers[1] + numbers[3]
}

#[test]
fn a_reflected_title_shows_its_words_mirrored_and_reaches_below_its_box() {
    let plain = picture("");
    let reflected = picture("<Cell N='ReflectionSize' V='1'/><Cell N='ReflectionDist' V='0'/><Cell N='ReflectionTrans' V='0.5'/>");
    let box_bottom = 5.375 * 96.0;
    assert!(bottom(&plain) < box_bottom + 10.0, "the plain title ends about at its box: {}", bottom(&plain));
    assert!(bottom(&reflected) > box_bottom + 0.9 * 72.0, "the reflection adds a box height below it: {}", bottom(&reflected));
    let mirrored = reflected.split("scale(1 -1)").nth(1).unwrap_or("");
    assert!(mirrored.contains(">Title<"), "the words are in the mirrored copy");
}
