//! A geometry row marked `Del='1'` is gone: in a master it stays gone on the instance, and in an instance it hides the master's row of
//! that index. Drawings made here; the expectation is the file format's (a deleted row is not part of the path).
use std::io::{Cursor, Write};

use layoutcraft_vsdx::{import_document, Package};
use zip::write::SimpleFileOptions;

const NS: &str = "xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships'";

fn frame() -> &'static str {
    "<Cell N='PinX' V='2'/><Cell N='PinY' V='2'/><Cell N='Width' V='2'/><Cell N='Height' V='2'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='1'/>"
}

/// A page with one instance of a master whose square has a `LineTo` row to the corner (2, 2) at index 3; `master_del` marks that row deleted
/// in the master, `instance_geometry` is the instance's own geometry section (empty: none).
fn path_of(master_del: bool, instance_geometry: &str) -> String {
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
        let del = if master_del { " Del='1'" } else { "" };
        let geometry = format!(
            "<Section N='Geometry' IX='0'><Cell N='NoFill' V='0'/><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2'/><Cell N='Y' V='0'/></Row>\
<Row T='LineTo' IX='3'{del}><Cell N='X' V='2'/><Cell N='Y' V='2'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='2'/></Row></Section>"
        );
        put("visio/masters/master1.xml", &format!("<?xml version='1.0'?><MasterContents {NS}><Shapes><Shape ID='5' Type='Shape'>{}{geometry}</Shape></Shapes></MasterContents>", frame()));
        put("visio/pages/pages.xml", &format!("<?xml version='1.0'?><Pages {NS}><Page ID='0' NameU='P'><PageSheet><Cell N='PageWidth' V='8'/><Cell N='PageHeight' V='6'/></PageSheet><Rel r:id='rId1'/></Page></Pages>"));
        put("visio/pages/_rels/pages.xml.rels", &format!("<?xml version='1.0'?><Relationships xmlns='{rels}'><Relationship Id='rId1' Type='{visio}/page' Target='page1.xml'/></Relationships>"));
        put("visio/pages/page1.xml", &format!("<?xml version='1.0'?><PageContents {NS}><Shapes><Shape ID='1' Type='Shape' Master='1'>{}{instance_geometry}</Shape></Shapes></PageContents>", frame()));
        zip.finish().unwrap();
    }
    let document = import_document(&Package::from_reader(Cursor::new(buffer)).unwrap()).expect("imports");
    let shape = &document.pages[0].shapes[0];
    shape.parts.iter().map(|part| part.d.clone()).collect::<Vec<_>>().join(" ")
}

/// The number of drawing commands in a path string.
fn commands(path: &str) -> usize {
    path.chars().filter(|c| c.is_ascii_alphabetic()).count()
}

#[test]
fn a_row_deleted_in_the_master_stays_deleted_on_the_instance() {
    let whole = path_of(false, "");
    let cut = path_of(true, "");
    assert!(commands(&whole) > 0, "the control draws a path: {whole:?}");
    assert!(commands(&cut) < commands(&whole), "the deleted row is not drawn: {whole:?} then {cut:?}");
}

#[test]
fn a_row_deleted_in_the_instance_hides_the_masters_row_of_that_index() {
    let whole = path_of(false, "");
    let cut = path_of(false, "<Section N='Geometry' IX='0'><Row T='LineTo' IX='3' Del='1'/></Section>");
    assert!(commands(&cut) < commands(&whole), "{whole:?} then {cut:?}");
}
