//! Document-level BPMN metadata (process documentation and extended attribute definitions), stored as one small JSON part
//! `layoutcraft/bpmn-metadata.json` of the drawing. The document model carries the same value in its `extra` map when a model JSON
//! file is written, so `.vsdx` and `.layoutcraft.json` keep it.
//!
//! The part is not a Visio part. Visio ignores it when it is referenced from `_rels/.rels` by a type it does not know; LayoutCraft
//! patches the package, so the part survives its own saves. A reader that does not know the part ignores it.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::writer::write_package_edit;
use crate::{Error, Package, Result};

pub const PART: &str = "layoutcraft/bpmn-metadata.json";
pub const EXTRA_KEY: &str = "bpmnMetadata";
pub const CONTENT_TYPE: &str = "application/json";
pub const REL_TYPE: &str = "https://layoutcraft.invalid/relationships/bpmn-metadata";
const ROOT_RELS: &str = "_rels/.rels";
const TYPES: &str = "[Content_Types].xml";

/// The BPMN metadata stored in `package`, if the part is there and is valid JSON.
pub fn read(package: &Package) -> Option<Value> {
    let text = package.text(PART).ok()?;
    serde_json::from_str(text).ok()
}

fn insert_override(types: &str) -> String {
    let marker = format!("<Override PartName='/{PART}' ContentType='{CONTENT_TYPE}'/>");
    if types.contains(&marker) {
        return types.to_string();
    }
    match types.rfind("</Types>") {
        Some(at) => {
            let mut out = types.to_string();
            out.insert_str(at, &marker);
            out
        }
        None => types.to_string(),
    }
}

fn remove_override(types: &str) -> String {
    for quote in ["'", "\""] {
        let marker = format!("<Override PartName={quote}/{PART}{quote} ContentType={quote}{CONTENT_TYPE}{quote}/>");
        if let Some(at) = types.find(&marker) {
            return format!("{}{}", &types[..at], &types[at + marker.len()..]);
        }
    }
    types.to_string()
}

fn relationship(rels: &str) -> Option<String> {
    let at = rels.find(REL_TYPE)?;
    let start = rels[..at].rfind("<Relationship ")?;
    let end = rels[at..].find("/>").map(|n| at + n + 2)?;
    Some(rels[start..end].to_string())
}

fn insert_relationship(rels: &str) -> String {
    if relationship(rels).is_some() {
        return rels.to_string();
    }
    let mut n = 1usize;
    while rels.contains(&format!("Id='rId{n}'")) || rels.contains(&format!("Id=\"rId{n}\"")) {
        n += 1;
    }
    let rel = format!("<Relationship Id='rId{n}' Type='{REL_TYPE}' Target='{PART}'/>");
    match rels.rfind("</Relationships>") {
        Some(at) => {
            let mut out = rels.to_string();
            out.insert_str(at, &rel);
            out
        }
        None => rels.to_string(),
    }
}

fn remove_relationship(rels: &str) -> String {
    match relationship(rels) {
        Some(rel) => rels.replacen(&rel, "", 1),
        None => rels.to_string(),
    }
}

/// Write `value` as the document's BPMN metadata part, or remove the part when `value` is `None`. One package rewrite: the caller
/// turns the bytes into one undo step.
pub fn write(package: &Package, value: Option<&Value>) -> Result<Vec<u8>> {
    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let types = package.text(TYPES).map_err(|error| Error(format!("[Content_Types].xml: {error}")))?;
    let rels = package.text(ROOT_RELS).map_err(|error| Error(format!("{ROOT_RELS}: {error}")))?;
    match value {
        Some(value) => {
            let text = serde_json::to_vec(value).map_err(|error| Error(error.to_string()))?;
            extras.insert(PART.to_string(), text);
            let types = insert_override(types);
            extras.insert(TYPES.to_string(), types.into_bytes());
            let rels = insert_relationship(rels);
            extras.insert(ROOT_RELS.to_string(), rels.into_bytes());
            write_package_edit(package, extras, &[])
        }
        None => {
            let types = remove_override(types);
            if types != package.text(TYPES).unwrap_or("") {
                extras.insert(TYPES.to_string(), types.into_bytes());
            }
            let rels = remove_relationship(rels);
            if rels != package.text(ROOT_RELS).unwrap_or("") {
                extras.insert(ROOT_RELS.to_string(), rels.into_bytes());
            }
            write_package_edit(package, extras, &[PART.to_string()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{write_blank_document, BlankOptions, Package};

    #[test]
    fn metadata_part_round_trips_with_a_valid_package_and_can_be_removed() {
        let blank = write_blank_document(&BlankOptions { width_in: 8.5, height_in: 11.0, metric: false, name: "Page-1".into() }).unwrap();
        let package = Package::from_reader(std::io::Cursor::new(blank)).unwrap();
        assert!(read(&package).is_none());
        let value = serde_json::json!({"version": 1, "processes": {"P": "<p>Scope</p>"}});
        let bytes = write(&package, Some(&value)).unwrap();
        let saved = Package::from_reader(std::io::Cursor::new(bytes.clone())).unwrap();
        assert_eq!(read(&saved), Some(value.clone()));
        let report = crate::validate::validate_bytes(&bytes);
        assert!(!report.has_errors(), "{}", report.to_text());
        // a fresh writer keeps the extra field of the document model
        let mut document: layoutcraft_model::Document = serde_json::from_value(serde_json::json!({"pages":[{"name":"Page-1","shapes":[],"connectors":[]}]})).unwrap();
        document.extra.insert(EXTRA_KEY.to_string(), value.clone());
        let fresh = crate::write_fresh_document(&document).unwrap();
        let reopened = Package::from_reader(std::io::Cursor::new(fresh)).unwrap();
        assert_eq!(read(&reopened), Some(value));
        // removing the metadata removes the part, the override and the relationship
        let removed = write(&saved, None).unwrap();
        let clean = Package::from_reader(std::io::Cursor::new(removed.clone())).unwrap();
        assert!(read(&clean).is_none());
        assert!(!clean.contains(PART));
        let report = crate::validate::validate_bytes(&removed);
        assert!(!report.has_errors(), "{}", report.to_text());
    }
}
