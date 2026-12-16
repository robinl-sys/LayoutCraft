//! A master instance drawn bigger than its master stretches the geometry (cells written in `Width` and `Height`) but not the line weight or
//! the text size (todo T1-06 item 2). Drawings made here.
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

/// (box width, box height, stroke width) in model pixels of an instance of a 2 x 2 master drawn `width` x `height` inches.
fn stretched(width: f64, height: f64) -> (f64, f64, f64, f64) {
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
        put("visio/_rels/document.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{visio}/masters' Target='masters/masters.xml'/></Relationships>"));
        put("visio/masters/masters.xml", &format!("<?xml version='1.0'?><Masters {NS}><Master ID='1' NameU='Sq' Name='Sq'><Rel r:id='rId1'/></Master></Masters>"));
        put("visio/masters/_rels/masters.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/master' Target='master1.xml'/></Relationships>"));
        let geometry = "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width*1'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'><Cell N='X' V='2' F='Width*1'/><Cell N='Y' V='2' F='Height*1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='2' F='Height*1'/></Row><Row T='LineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section>";
        let master_frame = "<Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='1' F='Height*0.5'/><Cell N='LineWeight' V='0.05'/><Cell N='LineColor' V='#000000'/><Cell N='FillPattern' V='0'/>";
        put("visio/masters/master1.xml", &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Shape'>{master_frame}{geometry}</Shape></Shapes></MasterContents>"));
        put("visio/pages/pages.xml", &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"));
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        let cells = format!("<Cell N='PinX' V='4'/><Cell N='PinY' V='3'/><Cell N='Width' V='{width}'/><Cell N='Height' V='{height}'/><Cell N='LocPinX' V='{}'/><Cell N='LocPinY' V='{}'/>", width / 2.0, height / 2.0);
        put("visio/pages/page1.xml", &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Shape' Master='1'>{cells}</Shape></Shapes></PageContents>"));
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).expect("imports");
    let shape = &document.pages[0].shapes[0];
    let weight = shape.parts.iter().filter_map(|part| part.stroke_width).fold(0.0, f64::max).max(shape.stroke_width.unwrap_or(0.0));
    // the horizontal and vertical extent of the first part's path
    let numbers: Vec<f64> = shape.parts.iter().flat_map(|part| part.d.split(|c: char| c.is_ascii_alphabetic() || c == ' ' || c == ',').filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>()).collect();
    let xs: Vec<f64> = numbers.iter().step_by(2).copied().collect();
    let ys: Vec<f64> = numbers.iter().skip(1).step_by(2).copied().collect();
    let span = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    (shape.w, shape.h, weight, span(&xs).max(span(&ys)))
}

#[test]
fn a_stretched_instance_gets_a_bigger_box_but_keeps_the_master_line_weight() {
    let (w1, h1, weight1, _) = stretched(2.0, 2.0);
    let (w2, h2, weight2, _) = stretched(6.0, 1.0);
    assert!(w2 > w1 * 2.5 && h2 < h1, "the box follows the size: {w1}x{h1} then {w2}x{h2}");
    assert!(weight1 > 0.0 && (weight1 - weight2).abs() < 1e-6, "the line weight does not scale: {weight1} then {weight2}");
}
