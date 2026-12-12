//! The drawing's glue settings: what a connector end dropped with the pointer glues to.
//!
//! Evidence: the `GlueSettings` element of `DocumentSettings` in `document.xml` and of each `Window` in `windows.xml`
//! ([MS-VSDX]); the meaning of its bits is the public `VisGlueSettings` enumeration of the Visio automation reference
//! (`Document.GlueSettings`): 0x1 guides, 0x2 shape handles, 0x4 shape vertices, 0x8 connection points, 0x20 shape
//! geometry, 0x8000 glue off. A new drawing Visio saves has 9 (guides and connection points), in both parts.

use std::collections::BTreeMap;

use crate::writer::write_package_edit;
use crate::{Error, Package, Result};

const DOCUMENT: &str = "visio/document.xml";
const WINDOWS: &str = "visio/windows.xml";

/// The value a drawing has when its files do not say: what Visio writes for a new drawing.
pub const DEFAULT_GLUE: u32 = 9;
/// Glue to guides.
pub const GLUE_TO_GUIDES: u32 = 0x1;
/// Glue to shape handles.
pub const GLUE_TO_HANDLES: u32 = 0x2;
/// Glue to shape vertices.
pub const GLUE_TO_VERTICES: u32 = 0x4;
/// Glue to connection points.
pub const GLUE_TO_CONNECTION_POINTS: u32 = 0x8;
/// Glue to shape geometry.
pub const GLUE_TO_GEOMETRY: u32 = 0x20;
/// Glue is off.
pub const GLUE_OFF: u32 = 0x8000;
/// Every bit the setting knows.
const KNOWN: u32 = GLUE_TO_GUIDES | GLUE_TO_HANDLES | GLUE_TO_VERTICES | GLUE_TO_CONNECTION_POINTS | GLUE_TO_GEOMETRY | GLUE_OFF;

/// The text of the first `<GlueSettings>` element in `xml` after `from`, with its range.
fn element(xml: &str, from: usize) -> Option<(usize, usize, &str)> {
    let start = xml[from..].find("<GlueSettings>")? + from;
    let inner = start + "<GlueSettings>".len();
    let end = xml[inner..].find("</GlueSettings>")? + inner;
    Some((start, end + "</GlueSettings>".len(), &xml[inner..end]))
}

/// The glue settings of the drawing (`DocumentSettings`), or `DEFAULT_GLUE` when the file has none.
pub fn glue_settings(package: &Package) -> u32 {
    let Ok(document) = package.text(DOCUMENT) else { return DEFAULT_GLUE };
    let Some(settings) = document.find("<DocumentSettings") else { return DEFAULT_GLUE };
    let close = document[settings..].find("</DocumentSettings>").map_or(document.len(), |at| settings + at);
    match element(&document, settings).filter(|(start, ..)| *start < close) {
        Some((.., text)) => text.trim().parse().unwrap_or(DEFAULT_GLUE),
        None => DEFAULT_GLUE,
    }
}

/// `xml` with every `GlueSettings` element set to `bits`; `insert_into` names an element (`DocumentSettings`) that gets one
/// as its first child when it has none.
fn with_glue(xml: &str, bits: u32, insert_into: Option<&str>) -> Result<String> {
    let mut out = xml.to_string();
    let mut from = 0;
    let mut found = false;
    while let Some((start, end, _)) = element(&out, from) {
        let new = format!("<GlueSettings>{bits}</GlueSettings>");
        out.replace_range(start..end, &new);
        from = start + new.len();
        found = true;
    }
    if let (false, Some(name)) = (found, insert_into) {
        let open = out.find(&format!("<{name}")).ok_or_else(|| Error(format!("the drawing has no {name}")))?;
        let tag_end = out[open..].find('>').map(|at| open + at).ok_or_else(|| Error(format!("{name} has no end")))?;
        let element = format!("<GlueSettings>{bits}</GlueSettings>");
        if out[..tag_end].ends_with('/') {
            // `<DocumentSettings .../>` becomes an element with that one child
            out.replace_range(tag_end - 1..tag_end + 1, &format!(">{element}</{name}>"));
        } else {
            out.insert_str(tag_end + 1, &element);
        }
    }
    Ok(out)
}

/// The package with the glue settings `bits` in the document's settings and in each window's.
pub fn set_glue_settings(package: &Package, bits: u32) -> Result<Vec<u8>> {
    if bits & !KNOWN != 0 {
        return Err(Error(format!("{bits:#x} holds glue settings that do not exist")));
    }
    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let document = package.text(DOCUMENT)?;
    extras.insert(DOCUMENT.to_string(), with_glue(&document, bits, Some("DocumentSettings"))?.into_bytes());
    if package.contains(WINDOWS) {
        let windows = package.text(WINDOWS)?;
        extras.insert(WINDOWS.to_string(), with_glue(&windows, bits, None)?.into_bytes());
    }
    write_package_edit(package, extras, &[])
}

#[cfg(test)]
mod tests {
    use super::with_glue;

    #[test]
    fn the_setting_is_replaced_or_added_as_the_first_child() {
        let full = "<VisioDocument><DocumentSettings TopPage='0'><GlueSettings>9</GlueSettings><SnapSettings>1</SnapSettings></DocumentSettings></VisioDocument>";
        assert_eq!(with_glue(full, 0x8000, Some("DocumentSettings")).unwrap(), full.replace(">9<", ">32768<"));
        let empty = "<VisioDocument><DocumentSettings TopPage='0'/></VisioDocument>";
        assert_eq!(with_glue(empty, 8, Some("DocumentSettings")).unwrap(), "<VisioDocument><DocumentSettings TopPage='0'><GlueSettings>8</GlueSettings></DocumentSettings></VisioDocument>");
        let open = "<VisioDocument><DocumentSettings TopPage='0'><SnapSettings>1</SnapSettings></DocumentSettings></VisioDocument>";
        assert!(with_glue(open, 8, Some("DocumentSettings")).unwrap().contains("<DocumentSettings TopPage='0'><GlueSettings>8</GlueSettings><SnapSettings>"));
        // the windows part has one per window and gets nothing new
        let windows = "<Windows><Window ID='0'><GlueSettings>9</GlueSettings></Window><Window ID='1'><GlueSettings>9</GlueSettings></Window></Windows>";
        assert_eq!(with_glue(windows, 1, None).unwrap().matches("<GlueSettings>1</GlueSettings>").count(), 2);
        assert_eq!(with_glue("<Windows/>", 1, None).unwrap(), "<Windows/>");
    }
}
