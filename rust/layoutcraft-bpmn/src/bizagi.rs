//! Read-only import of Bizagi Process Modeler `.bpm` files (docs/74-bizagi-bpm.md).
//!
//! A `.bpm` is a ZIP holding `ModelInfo.xml` and one or more `*.diag` entries; each `.diag` is itself a ZIP whose `Diagram.xml` is XPDL 2.2
//! with a thin Bizagi dialect. This module turns those bytes into the same [`Definitions`] the BPMN 2.0 reader builds (elements in the BPMN
//! vocabulary, diagram interchange with the bounds and waypoints Bizagi wrote), so the engine draws it with the same code as a `.bpmn` file.
//! It never writes a `.bpm`: `.bpm` files are imported and the document lives in LayoutCraft's own formats afterwards.
//!
//! Detection is by content, not extension: an outer ZIP, `ModelInfo.xml` whose root is `BizAgiModelInfo`, and at least one `.diag` ZIP whose
//! `Diagram.xml` is an XPDL 2.2 `Package`. Everything the reader cannot map is reported in the [`Report`] (never dropped silently) and
//! unresolved references are reported as dangling.
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

use crate::model::*;
use crate::xml::{self, Element, Node};
use crate::{Error, FindingKind, Report};

/// The XPDL 2.2 namespace of `Diagram.xml`.
pub const XPDL: &str = "http://www.wfmc.org/2009/XPDL2.2";
const MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;

/// Whether `bytes` start with the local file header of a ZIP archive.
pub fn looks_like_zip(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[..4] == [0x50, 0x4B, 0x03, 0x04]
}

/// One custom attribute definition read from the outer `Documentation/*.xml` parts of a `.bpm` file, as Bizagi wrote it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawAttributeDef {
    pub name: String,
    /// Bizagi's own type name (LongText, FileEmbedded, Combo, ...); the engine maps it to its supported types.
    pub kind: String,
    pub description: String,
    pub options: Vec<String>,
    pub columns: Vec<RawAttributeColumn>,
    /// Bizagi element type selectors (for example AbstractTask).
    pub applies_to: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawAttributeColumn {
    pub name: String,
    pub kind: String,
    pub options: Vec<String>,
}

/// Reads a Bizagi `.bpm` file into the BPMN model and its diagram interchange.
///
/// Refuses anything that is not a Bizagi Modeler file with a plain message; a file that opens is read leniently and every repair,
/// skipped part and unresolved reference is in the report.
pub fn read_bpm(bytes: &[u8]) -> Result<(Definitions, Report), Error> {
    let (defs, report, _) = read_bpm_with_attributes(bytes)?;
    Ok((defs, report))
}

/// `read_bpm`, also returning the custom attribute definitions from `Documentation/*.xml` in file order (dedup by id).
pub fn read_bpm_with_attributes(bytes: &[u8]) -> Result<(Definitions, Report, Vec<RawAttributeDef>), Error> {
    let (defs, report, raw, _) = read_bpm_full(bytes)?;
    Ok((defs, report, raw))
}

/// `read_bpm`, also returning the custom attribute definitions and the non-empty `BPSim*.xml` outer parts (name and bytes) in file
/// order, so the caller can map BPSim simulation data; empty Bizagi simulation scaffold parts are left out.
pub fn read_bpm_with_parts(bytes: &[u8]) -> Result<(Definitions, Report, Vec<RawAttributeDef>, Vec<(String, Vec<u8>)>), Error> {
    read_bpm_full(bytes)
}

fn read_bpm_full(bytes: &[u8]) -> Result<(Definitions, Report, Vec<RawAttributeDef>, Vec<(String, Vec<u8>)>), Error> {
    if !looks_like_zip(bytes) {
        return Err(Error::new("This is not a Bizagi Process Modeler .bpm file: it is not a ZIP archive. Unrelated formats that use the .bpm extension (statistics, game or tempo data) are refused."));
    }
    let mut outer = zip_open(bytes, "The .bpm file")?;
    let names: Vec<String> = outer.file_names().filter_map(Result::ok).map(|name| name.into_owned()).collect();
    if names.len() > MAX_ENTRIES {
        return Err(Error::new(format!("The .bpm file has more than {MAX_ENTRIES} entries.")));
    }
    if !names.iter().any(|name| name == "ModelInfo.xml") {
        return Err(Error::new("This is not a Bizagi Process Modeler .bpm file: it has no ModelInfo.xml."));
    }
    let model_info = zip_entry(&mut outer, "ModelInfo.xml", "ModelInfo.xml")?;
    let (info_root, _) = xml::parse(&model_info)?;
    if info_root.name.local != "BizAgiModelInfo" {
        return Err(Error::new(format!(
            "This is not a Bizagi Process Modeler .bpm file: the root of ModelInfo.xml is {}, not BizAgiModelInfo.",
            info_root.name.local
        )));
    }
    let creation = info_root.attr("CreationVersion");
    let persistence = info_root.attr("FilePersistenceVersion");
    let modifications = info_root.attr("ModifiedVersion");
    let diag_names: Vec<String> = names.iter().filter(|name| name.ends_with(".diag")).cloned().collect();
    if diag_names.is_empty() {
        return Err(Error::new("This is not a Bizagi Process Modeler .bpm file: it has no .diag entry holding a diagram."));
    }

    let mut report = Report::default();
    // Version information is shown in the import report (docs/74-bizagi-bpm.md).
    let mut version = String::from("Bizagi Process Modeler");
    if let Some(v) = creation {
        version.push_str(&format!(" {v}"));
    }
    if let Some(p) = persistence {
        version.push_str(&format!(" (file persistence {p})"));
    }
    if let Some(m) = modifications.filter(|m| Some(*m) != creation) {
        version.push_str(&format!(", latest writer {m}"));
    }
    report.add(FindingKind::Note, "", format!("The file was written by {version}."));
    if creation.is_some_and(|v| !v.starts_with("4.3") && !v.starts_with("3.2")) {
        report.add(FindingKind::Note, "", format!("The .bpm reader was built from files written by Modeler 4.3 and 3.2; this file says {}.", creation.unwrap_or("")));
    }

    let mut defs = Definitions {
        id: None,
        name: None,
        target_namespace: "https://layoutcraft.invalid/bpmn/bizagi".into(),
        exporter: Some("LayoutCraft".into()),
        exporter_version: Some(env!("CARGO_PKG_VERSION").into()),
        ..Definitions::default()
    };
    let mut first_diagram = true;
    let mut ignored_users = false;
    let mut ignored_prefs = false;
    let mut bpsim_parts: Vec<(String, Vec<u8>)> = Vec::new();
    let mut empty_bpsim = false;
    for name in &names {
        if name.starts_with("Users/") {
            ignored_users = true;
        } else if name == "Preferences.bpp" || name == "Participants.xml" || name == "Actions.xml" {
            ignored_prefs = true;
        } else if name.starts_with("BPSim") && name.ends_with(".xml") {
            let part = zip_entry(&mut outer, name, name)?;
            if part.iter().all(|byte| byte.is_ascii_whitespace()) {
                empty_bpsim = true;
            } else {
                bpsim_parts.push((name.clone(), part));
            }
        }
    }
    if ignored_users {
        report.add(FindingKind::Extension, "", "The Bizagi user profiles and their preferences (Users/) were ignored; they are not part of the process.".to_string());
    }
    if ignored_prefs {
        report.add(FindingKind::Extension, "", "Bizagi's preferences and empty participants/actions parts were ignored; they are not part of the process.".to_string());
    }
    if empty_bpsim {
        report.add(FindingKind::Extension, "", "Bizagi's empty simulation scaffold parts (BPSim*.xml) were ignored; they hold no simulation data.".to_string());
    }

    // Custom attribute definitions live in Documentation/<attrId>.xml of the outer archive (c08).
    let mut attr_defs: HashMap<String, AttrDef> = HashMap::new();
    let mut raw_attrs: Vec<RawAttributeDef> = Vec::new();
    let mut seen_attr_ids: HashSet<String> = HashSet::new();
    for name in names.iter().filter(|name| name.starts_with("Documentation/") && name.ends_with(".xml")) {
        let Ok(bytes) = zip_entry(&mut outer, name, name) else { continue };
        let Ok((root, _)) = xml::parse(&bytes) else { continue };
        if root.name.local != "ExtendedAttribute" {
            continue;
        }
        let id = root.attr("Id").unwrap_or("");
        let attr_name = root.elements().find(|c| c.name.local == "Name").map(|c| c.text().trim().to_string()).unwrap_or_default();
        if !id.is_empty() && !attr_name.is_empty() {
            let kind = root.attr("Type").unwrap_or("").to_string();
            attr_defs.insert(id.to_string(), AttrDef { name: attr_name.clone(), kind: kind.clone() });
            if seen_attr_ids.insert(id.to_string()) {
                let description = root.elements().find(|c| c.name.local == "Description").map(|c| c.text().trim().to_string()).unwrap_or_default();
                let options: Vec<String> = root
                    .elements()
                    .find(|c| c.name.local == "Options")
                    .map(|c| {
                        c.elements()
                            .filter_map(|option| {
                                let text = option.text().trim().to_string();
                                if !text.is_empty() { Some(text) } else { option.attr("Value").or_else(|| option.attr("Name")).map(str::to_string) }
                            })
                            .filter(|text| !text.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let columns: Vec<RawAttributeColumn> = root
                    .elements()
                    .find(|c| c.name.local == "TableColumns")
                    .map(|c| {
                        c.elements()
                            .map(|column| {
                                let name = column.attr("Name").map(str::to_string).or_else(|| column.elements().find(|x| x.name.local == "Name").map(|x| x.text().trim().to_string())).unwrap_or_default();
                                let kind = column.attr("Type").map(str::to_string).or_else(|| column.elements().find(|x| x.name.local == "Type").map(|x| x.text().trim().to_string())).unwrap_or_default();
                                let options: Vec<String> = column
                                    .elements()
                                    .find(|x| x.name.local == "Options")
                                    .map(|o| o.elements().filter_map(|option| { let t = option.text().trim().to_string(); if !t.is_empty() { Some(t) } else { option.attr("Value").or_else(|| option.attr("Name")).map(str::to_string) } }).filter(|t| !t.is_empty()).collect())
                                    .unwrap_or_default();
                                RawAttributeColumn { name, kind, options }
                            })
                            .filter(|column| !column.name.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let applies_to: Vec<String> = root
                    .elements()
                    .find(|c| c.name.local == "ElementTypes")
                    .map(|c| c.elements().filter_map(|item| item.attr("Type").map(str::to_string).or_else(|| { let t = item.text().trim().to_string(); (!t.is_empty()).then_some(t) })).collect())
                    .unwrap_or_default();
                raw_attrs.push(RawAttributeDef { name: attr_name, kind, description, options, columns, applies_to });
            }
        }
    }

    for diag_name in &diag_names {
        let diag_bytes = zip_entry(&mut outer, diag_name, diag_name)?;
        let mut inner = zip_open(&diag_bytes, &format!("The diagram archive {diag_name}"))?;
        let inner_names: Vec<String> = inner.file_names().filter_map(Result::ok).map(|name| name.into_owned()).collect();
        if inner_names.len() > MAX_ENTRIES {
            return Err(Error::new(format!("The diagram archive {diag_name} has more than {MAX_ENTRIES} entries.")));
        }
        if !inner_names.iter().any(|name| name == "Diagram.xml") {
            return Err(Error::new(format!("This is not a Bizagi Process Modeler .bpm file: {diag_name} has no Diagram.xml.")));
        }
        let diagram_xml = zip_entry(&mut inner, "Diagram.xml", "Diagram.xml")?;
        let (root, _) = xml::parse(&diagram_xml)?;
        if !root.name.is(XPDL, "Package") {
            let found = match &root.name.ns {
                Some(ns) => format!("{{{ns}}}{}", root.name.local),
                None => root.name.local.clone(),
            };
            return Err(Error::new(format!("This is not a Bizagi Process Modeler .bpm file: the root of {diag_name}/Diagram.xml is {found}, not Package in {XPDL}.")));
        }
        // Custom attribute values (c08) and attachment names; payload bytes and source paths never enter the model.
        let mut ext_values: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let mut attachment_notes: Vec<String> = Vec::new();
        if inner_names.iter().any(|name| name == "ExtendedAttributeValues.xml") {
            let values_xml = zip_entry(&mut inner, "ExtendedAttributeValues.xml", "ExtendedAttributeValues.xml")?;
            let (values_root, _) = xml::parse(&values_xml)?;
            for element_values in values_root.elements().filter(|c| c.name.local == "ElementAttributeValues") {
                let elem_raw = element_values.attr("ElementId").unwrap_or("").to_string();
                let mut rows = Vec::new();
                for values in element_values.elements().filter(|c| c.name.local == "Values") {
                    for value in values.elements().filter(|c| c.name.local == "ExtendedAttributeValue") {
                        let attr_id = value.attr("Id").unwrap_or("");
                        let Some(def) = attr_defs.get(attr_id) else { continue };
                        let embedded = def.kind.eq_ignore_ascii_case("FileEmbedded")
                            || value.attrs.iter().any(|a| a.name.local == "type" && a.value.contains("AttachmentAttributeValue"));
                        if embedded {
                            let display = value
                                .elements()
                                .find(|c| c.name.local == "DisplayName")
                                .map(|c| c.text().trim().to_string())
                                .filter(|t| !t.is_empty())
                                .unwrap_or_else(|| "attachment".to_string());
                            let prefix = format!("Files/{elem_raw}/");
                            let payload = inner_names.iter().find(|n| n.starts_with(&prefix));
                            let size = payload.and_then(|entry| zip_entry_size(&mut inner, entry));
                            rows.push((def.name.clone(), display.clone()));
                            let size_text = size.map_or_else(|| "size unknown".to_string(), |bytes| format!("{bytes} bytes"));
                            attachment_notes.push(format!(
                                "The embedded attachment \"{display}\" of {} ({size_text}) is not imported; only its name is recorded as the shape's {name:?} value. Its source path is not shown.",
                                bpmn_id(&elem_raw),
                                name = def.name
                            ));
                        } else {
                            let content = value.elements().find(|c| c.name.local == "Content").map(|c| c.text()).unwrap_or_default();
                            let plain = plain_text_from_html(&content);
                            if !plain.is_empty() {
                                rows.push((def.name.clone(), plain));
                            }
                        }
                    }
                }
                if !rows.is_empty() {
                    ext_values.insert(elem_raw, rows);
                }
            }
        }
        let (roots, collaboration, diagram, doc, simple_roots) = {
            let mut builder = Builder {
                report: &mut report,
                simple_roots: Vec::new(),
                used_ids: HashSet::new(),
                next_id: 0,
                ext_values,
                input_owner: HashMap::new(),
                output_owner: HashMap::new(),
            };
            let (roots, collaboration, diagram, doc) = builder.read_package(&root, diag_name)?;
            (roots, collaboration, diagram, doc, std::mem::take(&mut builder.simple_roots))
        };
        if first_diagram {
            defs.id = root.attr("Id").map(|id| format!("Definitions_{id}"));
            defs.name = root.attr("Name").map(str::to_string);
            first_diagram = false;
        }
        for simple in simple_roots {
            let exists = defs.roots.iter().any(|r| match (r, &simple) {
                (Root::Simple(k1, s1), Root::Simple(k2, s2)) => k1 == k2 && s1.id == s2.id,
                _ => false,
            });
            if !exists {
                defs.roots.push(simple);
            }
        }
        for root_item in roots {
            defs.roots.push(root_item);
        }
        if let Some(collab) = collaboration {
            defs.roots.push(Root::Collaboration(collab));
        }
        defs.diagrams.push(diagram);
        if let Some(text) = doc {
            report.add(FindingKind::Note, "", format!("Documentation of {diag_name}: {text}"));
        }
        for note in attachment_notes {
            report.add(FindingKind::Note, "", note);
        }
    }
    if defs.diagrams.len() > 1 {
        report.add(FindingKind::Note, "", format!("The .bpm file has {} diagram page(s); each is kept as a diagram of the model.", defs.diagrams.len()));
    }
    Ok((defs, report, raw_attrs, bpsim_parts))
}

/// Whether `bytes` is a plain XPDL 2.2 file: not a ZIP and its XML root is `{http://www.wfmc.org/2009/XPDL2.2}Package`.
pub(crate) fn looks_like_xpdl_plain(bytes: &[u8]) -> bool {
    !looks_like_zip(bytes) && xml::parse(bytes).map(|(root, _)| root.name.is(XPDL, "Package")).unwrap_or(false)
}

/// Whether an extended attribute value looks like an absolute file path (Bizagi's `.xpdl` attachment form) and, if so, its file name.
fn attachment_name(value: &str) -> Option<String> {
    let text = value.trim();
    if text.is_empty() || text.contains("://") {
        return None;
    }
    let drive = text.len() >= 3 && text.as_bytes()[0].is_ascii_alphabetic() && text.as_bytes()[1] == b':' && matches!(text.as_bytes()[2], b'\\' | b'/');
    if !drive && !text.contains("\\Files\\") && !text.contains("/Files/") {
        return None;
    }
    Some(text.rsplit(|c| c == '\\' || c == '/').find(|part| !part.is_empty()).unwrap_or("attachment").to_string())
}

fn count_nonempty(root: &Element, local: &str) -> usize {
    let mut total = 0usize;
    for element in root.elements() {
        if xpdl(element, local) && (element.elements().next().is_some() || !element.text().trim().is_empty()) {
            total += 1;
        }
        total += count_nonempty(element, local);
    }
    total
}

/// Collects inline `ExtendedAttributes` on elements with an Id (packages, pools, lanes, processes, activities, transitions, data and
/// artifacts). Attachment paths become their file name only and are reported; `RuntimeProperties` is skipped and counted.
fn collect_inline_attributes(element: &Element, rows: &mut HashMap<String, Vec<(String, String)>>, notes: &mut Vec<String>, runtime: &mut usize) {
    let mut own = Vec::new();
    for container in element.elements().filter(|child| xpdl(child, "ExtendedAttributes")) {
        for attribute in container.elements().filter(|child| xpdl(child, "ExtendedAttribute")) {
            let name = attribute.attr("Name").unwrap_or("").trim().to_string();
            if name.is_empty() {
                continue;
            }
            let value = attribute.attr("Value").unwrap_or("");
            if name.eq_ignore_ascii_case("RuntimeProperties") {
                *runtime += 1;
                continue;
            }
            if let Some(display) = attachment_name(value) {
                own.push((name.clone(), display.clone()));
                notes.push(format!("The attachment extended attribute \"{name}\" is recorded by its file name \"{display}\" only; its source path is not shown."));
                continue;
            }
            let plain = plain_text_from_html(value).trim().to_string();
            if !plain.is_empty() {
                own.push((name, plain));
            }
        }
    }
    if let Some(id) = element.attr("Id").filter(|id| !id.trim().is_empty()) {
        if !own.is_empty() {
            rows.entry(id.to_string()).or_default().extend(own);
        }
    }
    for child in element.elements() {
        collect_inline_attributes(child, rows, notes, runtime);
    }
}

/// Reads a plain XPDL 2.2 file (one XML `Package`, not a `.bpm` ZIP) into the BPMN model and its diagram interchange.
///
/// The root must be `{http://www.wfmc.org/2009/XPDL2.2}Package`; XPDL 1.x/2.0/2.1 namespaces, BPMN 2.0 files, ZIP archives and other
/// XML are refused in words. The XPDL mapping is the one the `.bpm` reader uses; inline `ExtendedAttributes` become Shape Data,
/// attachment paths are reduced to their file name, and XPDL-only workflow parts (performers, deadlines, simulation information,
/// applications, type declarations, external packages) are reported as not imported. Read-only: nothing writes XPDL.
pub(crate) fn read_xpdl_plain(bytes: &[u8]) -> Result<(Definitions, Report), Error> {
    if looks_like_zip(bytes) {
        return Err(Error::new("This is a Bizagi Process Modeler .bpm archive, not a plain XPDL file; open it as .bpm instead."));
    }
    let (root, _) = xml::parse(bytes)?;
    if !root.name.is(XPDL, "Package") {
        let found = match &root.name.ns {
            Some(ns) => format!("{{{ns}}}{}", root.name.local),
            None => root.name.local.clone(),
        };
        if root.name.local == "definitions" && root.name.ns.as_deref() == Some("http://www.omg.org/spec/BPMN/20100524/MODEL") {
            return Err(Error::new("This is a BPMN 2.0 XML file, not an XPDL file; open it as .bpmn instead."));
        }
        if let Some(ns) = &root.name.ns {
            if ns.to_ascii_lowercase().contains("xpdl") {
                return Err(Error::new(format!("This file uses the XPDL namespace {ns}; only XPDL 2.2 ({XPDL}) is read.")));
            }
        }
        return Err(Error::new(format!("This is not an XPDL 2.2 file: the root is {found}, not Package in {XPDL}.")));
    }
    let mut report = Report::default();
    if let Some(version) = child(&root, "PackageHeader").and_then(|header| child(header, "XPDLVersion")).map(|element| element.text().trim().to_string()).filter(|version| !version.is_empty()) {
        if version != "2.2" {
            report.add(FindingKind::Note, "", format!("The PackageHeader says XPDLVersion \"{version}\"; the file uses the XPDL 2.2 namespace and is read as XPDL 2.2."));
        }
    }
    let mut inline: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut attribute_notes = Vec::new();
    let mut runtime = 0usize;
    collect_inline_attributes(&root, &mut inline, &mut attribute_notes, &mut runtime);
    for note in attribute_notes {
        report.add(FindingKind::Note, "", note);
    }
    if runtime > 0 {
        report.add(FindingKind::Note, "", format!("{runtime} RuntimeProperties extended attribute(s) are workflow-engine settings and are not imported."));
    }
    let unsupported = [
        ("Performers", count_nonempty(&root, "Performers"), "performer assignment block(s)"),
        ("Deadline", count_nonempty(&root, "Deadline"), "deadline(s)"),
        ("SimulationInformation", count_nonempty(&root, "SimulationInformation"), "simulation information block(s)"),
    ];
    for (tag, count, what) in unsupported {
        if count > 0 {
            report.add(FindingKind::Note, "", format!("The file has {count} XPDL {what} ({tag}); they are not imported."));
        }
    }
    for (tag, what) in [("Applications", "application definition(s)"), ("TypeDeclarations", "type declaration(s)"), ("ExternalPackages", "external package reference(s)")] {
        let count = child(&root, tag).map(|container| container.elements().filter(|item| !xpdl(item, "ExtendedAttributes")).count()).unwrap_or(0);
        if count > 0 {
            report.add(FindingKind::Note, "", format!("The file has {count} XPDL {what} ({tag}); they are not imported."));
        }
    }
    if let Some(participants) = child(&root, "Participants") {
        let count = children(participants, "Participant").count();
        if count > 0 {
            report.add(FindingKind::Note, "", format!("The file has {count} XPDL participant definition(s); they are not imported."));
        }
    }
    let package_name = root.attr("Name").filter(|name| !name.trim().is_empty()).map(str::to_string).unwrap_or_else(|| "XPDL".to_string());
    let (roots, collaboration, diagram, doc, simple_roots) = {
        let mut builder = Builder {
            report: &mut report,
            simple_roots: Vec::new(),
            used_ids: HashSet::new(),
            next_id: 0,
            ext_values: inline,
            input_owner: HashMap::new(),
            output_owner: HashMap::new(),
        };
        let (roots, collaboration, diagram, doc) = builder.read_package(&root, &package_name)?;
        (roots, collaboration, diagram, doc, std::mem::take(&mut builder.simple_roots))
    };
    let mut defs = Definitions {
        id: root.attr("Id").map(|id| format!("Definitions_{id}")),
        name: root.attr("Name").map(str::to_string),
        target_namespace: "https://layoutcraft.invalid/bpmn/xpdl".into(),
        exporter: Some("LayoutCraft".into()),
        exporter_version: Some(env!("CARGO_PKG_VERSION").into()),
        ..Definitions::default()
    };
    for simple in simple_roots {
        let exists = defs.roots.iter().any(|item| match (item, &simple) {
            (Root::Simple(k1, s1), Root::Simple(k2, s2)) => k1 == k2 && s1.id == s2.id,
            _ => false,
        });
        if !exists {
            defs.roots.push(simple);
        }
    }
    for item in roots {
        defs.roots.push(item);
    }
    if let Some(collab) = collaboration {
        defs.roots.push(Root::Collaboration(collab));
    }
    defs.diagrams.push(diagram);
    if let Some(text) = doc {
        report.add(FindingKind::Note, "", format!("Documentation of {package_name}: {text}"));
    }
    Ok((defs, report))
}

fn zip_open<'a>(bytes: &'a [u8], what: &str) -> Result<zip::ZipArchive<Cursor<&'a [u8]>>, Error> {
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| Error::new(format!("{what} is not a readable ZIP archive: {error}")))
}

fn zip_entry<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, name: &str, shown: &str) -> Result<Vec<u8>, Error> {
    let file = archive.by_name(name).map_err(|error| Error::new(format!("The archive entry {shown} cannot be read: {error}")))?;
    if file.size() > MAX_ENTRY_BYTES as u64 {
        return Err(Error::new(format!("The archive entry {shown} is larger than {} MB.", MAX_ENTRY_BYTES / (1024 * 1024))));
    }
    let mut data = Vec::new();
    file.take(MAX_ENTRY_BYTES as u64 + 1).read_to_end(&mut data).map_err(|error| Error::new(format!("The archive entry {shown} cannot be read: {error}")))?;
    if data.len() > MAX_ENTRY_BYTES {
        return Err(Error::new(format!("The archive entry {shown} is larger than {} MB.", MAX_ENTRY_BYTES / (1024 * 1024))));
    }
    Ok(data)
}

fn zip_entry_size<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, name: &str) -> Option<usize> {
    archive.by_name(name).ok().map(|file| file.size() as usize)
}

#[derive(Clone, Debug)]
struct AttrDef {
    name: String,
    kind: String,
}

/// Plain text of the small HTML fragments Bizagi writes in descriptions and custom attributes (tags stripped, entities decoded).
fn plain_text_from_html(html: &str) -> String {
    let mut without_tags = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => without_tags.push(ch),
            _ => {}
        }
    }
    let decoded = decode_html_entities(&without_tags);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_html_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(end) = rest.find(';') {
            let name = &rest[..end];
            let expanded = match name {
                "amp" => Some("&"),
                "lt" => Some("<"),
                "gt" => Some(">"),
                "quot" => Some("\""),
                "apos" | "#39" => Some("'"),
                "nbsp" => Some(" "),
                "uuml" => Some("ü"),
                "ouml" => Some("ö"),
                "auml" => Some("ä"),
                "Uuml" => Some("Ü"),
                "Ouml" => Some("Ö"),
                "Auml" => Some("Ä"),
                "szlig" => Some("ß"),
                _ => None,
            };
            if let Some(value) = expanded {
                out.push_str(value);
                rest = &rest[end + 1..];
                continue;
            }
            if let Some(number) = name.strip_prefix('#').filter(|n| !n.starts_with(['x', 'X'])).and_then(|n| n.parse::<u32>().ok()).and_then(char::from_u32) {
                out.push(number);
                rest = &rest[end + 1..];
                continue;
            }
            if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).and_then(|n| u32::from_str_radix(n, 16).ok()).and_then(char::from_u32) {
                out.push(hex);
                rest = &rest[end + 1..];
                continue;
            }
        }
        out.push('&');
    }
    out.push_str(rest);
    out
}

// ---- XPDL to BPMN ---------------------------------------------------------------------------------------------------------------------

fn xpdl(element: &Element, local: &str) -> bool {
    element.name.is(XPDL, local)
}

fn child<'a>(element: &'a Element, local: &str) -> Option<&'a Element> {
    element.elements().find(|c| xpdl(c, local))
}

fn children<'a>(element: &'a Element, local: &'a str) -> impl Iterator<Item = &'a Element> {
    element.elements().filter(move |c| xpdl(c, local))
}

fn attr<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element.attr(name).filter(|value| !value.is_empty())
}

fn number(element: &Element, name: &str) -> f64 {
    element.attr(name).and_then(|value| value.trim().parse::<f64>().ok()).filter(|value| value.is_finite()).unwrap_or(0.0)
}

fn parse_bool(value: Option<&str>) -> Option<bool> {
    match value?.trim() {
        "true" | "True" | "TRUE" | "1" => Some(true),
        "false" | "False" | "FALSE" | "0" => Some(false),
        _ => None,
    }
}

/// `Id_<guid>`: the convention of the BPMN export Bizagi writes for the same model, so ids line up 1:1 with the paired `.bpmn` file.
fn bpmn_id(raw: &str) -> String {
    if raw.is_empty() {
        String::new()
    } else if raw.starts_with("Id_") {
        raw.to_string()
    } else {
        format!("Id_{raw}")
    }
}

fn diagram_shape_id(element_id: &str) -> String {
    format!("DiagramElement_{}", element_id.trim_start_matches("Id_"))
}

fn diagram_edge_id(element_id: &str) -> String {
    format!("DiagramElementEdge_{}", element_id.trim_start_matches("Id_"))
}

#[derive(Clone, Debug)]
struct Geometry {
    rect: Bounds,
    label: Option<Bounds>,
    expanded: Option<bool>,
    expanded_size: Option<(f64, f64)>,
}

fn parse_geometry(owner: &Element) -> Option<Geometry> {
    let ngi = owner.elements().find(|c| xpdl(c, "NodeGraphicsInfos"))?.elements().find(|c| xpdl(c, "NodeGraphicsInfo"))?;
    let coords = child(ngi, "Coordinates");
    let x = coords.map(|c| number(c, "XCoordinate")).unwrap_or(0.0);
    let y = coords.map(|c| number(c, "YCoordinate")).unwrap_or(0.0);
    let width = number(ngi, "Width");
    let height = number(ngi, "Height");
    let label = label_bounds(ngi);
    let expanded = parse_bool(ngi.attr("Expanded"));
    let ew = number(ngi, "ExpandedWidth");
    let eh = number(ngi, "ExpandedHeight");
    let expanded_size = (ew > 0.0 && eh > 0.0).then_some((ew, eh));
    Some(Geometry { rect: Bounds { x, y, width, height }, label, expanded, expanded_size })
}

fn label_bounds(ngi: &Element) -> Option<Bounds> {
    let x = ngi.attr("TextX")?.parse::<f64>().ok()?;
    let y = ngi.attr("TextY")?.parse::<f64>().ok()?;
    let width = ngi.attr("TextWidth").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let height = ngi.attr("TextHeight").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (width > 0.0 && height > 0.0).then_some(Bounds { x, y, width, height })
}

fn parse_waypoints(owner: &Element) -> (Vec<Point>, Option<Bounds>) {
    let Some(infos) = owner.elements().find(|c| xpdl(c, "ConnectorGraphicsInfos")) else { return (Vec::new(), None) };
    let Some(info) = infos.elements().find(|c| xpdl(c, "ConnectorGraphicsInfo")) else { return (Vec::new(), None) };
    let points = info
        .elements()
        .filter(|c| xpdl(c, "Coordinates"))
        .map(|c| Point { x: number(c, "XCoordinate"), y: number(c, "YCoordinate") })
        .collect();
    (points, label_bounds(info))
}

struct PendingShape {
    group: u8,
    element_id: String,
    bounds: Bounds,
    label: Option<Bounds>,
    is_horizontal: Option<bool>,
    is_expanded: Option<bool>,
    is_marker_visible: Option<bool>,
}

struct PendingEdge {
    element_id: String,
    source_element: Option<String>,
    target_element: Option<String>,
    waypoints: Vec<Point>,
    label: Option<Bounds>,
}

struct PoolInfo {
    raw_id: String,
    bpmn_id: String,
    name: Option<String>,
    process_raw: Option<String>,
    visible: bool,
    geometry: Option<Geometry>,
    lanes: Vec<LaneInfo>,
    multi_instance: Option<(String, String)>,
}

struct LaneInfo {
    raw_id: String,
    bpmn_id: String,
    name: Option<String>,
    geometry: Option<Geometry>,
}

struct ScopeResult {
    content: FlowContent,
    /// The bounds of the top-level nodes (for lane membership).
    top_nodes: Vec<(String, Bounds)>,
    shapes: Vec<PendingShape>,
    edges: Vec<PendingEdge>,
}

struct ActivityRead {
    node: FlowNode,
    geometry: Option<Geometry>,
    expanded: Option<bool>,
    child_scope: Option<ScopeResult>,
}

struct Builder<'r> {
    report: &'r mut Report,
    simple_roots: Vec<Root>,
    used_ids: HashSet<String>,
    next_id: u32,
    /// Custom Shape Data rows of the custom attributes, by native element id (without the `Id_` prefix).
    ext_values: HashMap<String, Vec<(String, String)>>,
    /// The activity that owns each data input/output (`InputSets`/`OutputSets` of an activity), by BPMN id.
    input_owner: HashMap<String, String>,
    output_owner: HashMap<String, String>,
}

impl<'r> Builder<'r> {
    fn rows_for(&self, raw_id: &str) -> Vec<(String, String)> {
        self.ext_values.get(raw_id).cloned().unwrap_or_default()
    }

    fn note(&mut self, subject: &str, message: impl Into<String>) {
        self.report.add(FindingKind::Note, subject, message);
    }

    fn repaired(&mut self, subject: &str, message: impl Into<String>) {
        self.report.add(FindingKind::Repaired, subject, message);
    }

    fn dangling(&mut self, subject: &str, message: impl Into<String>) {
        self.report.add(FindingKind::Dangling, subject, message);
    }

    fn not_understood(&mut self, subject: &str, message: impl Into<String>) {
        self.report.add(FindingKind::NotUnderstood, subject, message);
    }

    fn fresh_id(&mut self, prefix: &str) -> String {
        loop {
            self.next_id += 1;
            let id = format!("{prefix}_{}", self.next_id);
            if self.used_ids.insert(id.clone()) {
                return id;
            }
        }
    }

    fn read_package(&mut self, root: &Element, diag_name: &str) -> Result<(Vec<Root>, Option<Collaboration>, Diagram, Option<String>), Error> {
        let package_id = attr(root, "Id").map(bpmn_id).unwrap_or_else(|| self.fresh_id("Package"));
        let package_name = attr(root, "Name").map(str::to_string);
        let header = child(root, "PackageHeader");
        let vendor = header.and_then(|h| child(h, "Vendor")).map(|e| e.text()).filter(|t| !t.trim().is_empty());
        if let Some(vendor) = &vendor {
            if !vendor.to_ascii_lowercase().contains("bizagi") {
                self.note("", format!("The PackageHeader names the vendor \"{vendor}\"; the file is read by its XPDL structure."));
            }
        }
        let mut package_common = Common::default();
        if let Some(desc) = header.and_then(|h| child(h, "Description")).map(|e| plain_text_from_html(&e.text())).filter(|t| !t.is_empty()) {
            package_common.documentation.push(Documentation { id: None, text_format: None, text: desc });
        }

        // Pools and their lanes
        let mut pools = Vec::new();
        if let Some(pools_el) = child(root, "Pools") {
            for pool in children(pools_el, "Pool") {
                let raw_id = attr(pool, "Id").unwrap_or("").to_string();
                let id = if raw_id.is_empty() {
                    let made = self.fresh_id("Pool");
                    self.repaired("", format!("A pool has no Id; \"{made}\" was made up for it."));
                    made
                } else {
                    bpmn_id(&raw_id)
                };
                self.used_ids.insert(id.clone());
                let name = attr(pool, "Name").map(str::to_string);
                let process_raw = attr(pool, "Process").map(str::to_string);
                let boundary_visible = parse_bool(pool.attr("BoundaryVisible")).unwrap_or(true);
                let geometry = parse_geometry(pool);
                let zero_size = geometry.as_ref().is_some_and(|g| g.rect.width <= 0.0 && g.rect.height <= 0.0);
                let visible = boundary_visible && !zero_size;
                let multi_instance = parse_bool(pool.attr("MultiInstance")).unwrap_or(false).then(|| (pool.attr("MaximumMultiInstance").unwrap_or("2").to_string(), format!("{}_multiplicity", id)));
                let mut lanes = Vec::new();
                if let Some(lanes_el) = child(pool, "Lanes") {
                    for lane in children(lanes_el, "Lane") {
                        let lane_raw = attr(lane, "Id").unwrap_or("").to_string();
                        let lane_id = if lane_raw.is_empty() {
                            let made = self.fresh_id("Lane");
                            self.repaired(&id, format!("A lane has no Id; \"{made}\" was made up for it."));
                            made
                        } else {
                            bpmn_id(&lane_raw)
                        };
                        self.used_ids.insert(lane_id.clone());
                        lanes.push(LaneInfo { raw_id: lane_raw, bpmn_id: lane_id, name: attr(lane, "Name").map(str::to_string), geometry: parse_geometry(lane) });
                    }
                }
                if !visible {
                    if let Some(name) = &name {
                        self.note(&id, format!("The hidden default pool \"{name}\" is skipped when drawing."));
                    }
                }
                pools.push(PoolInfo { raw_id, bpmn_id: id, name, process_raw, visible, geometry, lanes, multi_instance });
            }
        }

        // Package-level definitions: data stores, artifacts, associations, message flows
        let mut store_names: HashMap<String, String> = HashMap::new();
        if let Some(stores) = child(root, "DataStores") {
            for store in children(stores, "DataStore") {
                let raw = attr(store, "Id").unwrap_or("").to_string();
                let id = bpmn_id(&raw);
                self.used_ids.insert(id.clone());
                let name = attr(store, "Name").map(str::to_string);
                if let Some(text) = &name {
                    store_names.insert(id.clone(), text.clone());
                }
                let mut common = Common::default();
                common.properties = self.rows_for(&raw);
                self.simple_roots.push(Root::Simple(SimpleKind::DataStore, Simple { id, name, common }));
            }
        }

        let mut package_artifacts: Vec<(FlowItem, Option<Geometry>)> = Vec::new();
        if let Some(artifacts) = child(root, "Artifacts") {
            for artifact in children(artifacts, "Artifact") {
                let raw = attr(artifact, "Id").unwrap_or("").to_string();
                let id = bpmn_id(&raw);
                self.used_ids.insert(id.clone());
                let kind = artifact.attr("ArtifactType").unwrap_or("");
                let mut common = Common::default();
                common.properties = self.rows_for(&raw);
                let item = if kind == "Group" {
                    let name = child(artifact, "Group").and_then(|g| attr(g, "Name")).filter(|n| !(*n).is_empty());
                    if let Some(name) = name {
                        common.set_attr("name", name);
                    }
                    FlowItem::Artifact(Artifact::Group { id: id.clone(), category_value_ref: None, common })
                } else {
                    let text = artifact.attr("TextAnnotation").map(str::to_string).or_else(|| child(artifact, "TextAnnotation").map(|t| t.text())).unwrap_or_default();
                    FlowItem::Artifact(Artifact::TextAnnotation { id: id.clone(), text_format: None, text, common })
                };
                package_artifacts.push((item, parse_geometry(artifact)));
            }
        }

        // message flows
        let mut message_flows = Vec::new();
        let mut message_edges = Vec::new();
        if let Some(flows) = child(root, "MessageFlows") {
            for flow in children(flows, "MessageFlow") {
                let raw = attr(flow, "Id").unwrap_or("").to_string();
                let id = if raw.is_empty() {
                    let made = self.fresh_id("MessageFlow");
                    self.repaired("", format!("A message flow has no Id; \"{made}\" was made up for it."));
                    made
                } else {
                    bpmn_id(&raw)
                };
                self.used_ids.insert(id.clone());
                let source = attr(flow, "Source").map(bpmn_id).unwrap_or_default();
                let target = attr(flow, "Target").map(bpmn_id).unwrap_or_default();
                if source.is_empty() || target.is_empty() {
                    self.dangling(&id, format!("The message flow {id} lacks its source or target; it is kept as written."));
                }
                let (points, label) = parse_waypoints(flow);
                message_edges.push(PendingEdge { element_id: id.clone(), source_element: Some(diagram_shape_id(&source)), target_element: Some(diagram_shape_id(&target)), waypoints: points, label });
                let mut common = Common::default();
                common.properties = self.rows_for(&raw);
                message_flows.push(MessageFlow { id: id.clone(), name: attr(flow, "Name").map(str::to_string), source_ref: source, target_ref: target, message_ref: None, common });
            }
        }

        // processes and their activities, flows and data
        let mut processes: Vec<Process> = Vec::new();
        let mut process_shapes: Vec<PendingShape> = Vec::new();
        let mut process_edges: Vec<PendingEdge> = Vec::new();
        let mut process_associations: Vec<(String, String, String)> = Vec::new();
        let mut process_descriptions: HashMap<String, String> = HashMap::new();
        let mut data_inputs_outputs = 0usize;

        if let Some(workflows_el) = child(root, "WorkflowProcesses") {
            for workflow in children(workflows_el, "WorkflowProcess") {
                let raw_wp = attr(workflow, "Id").unwrap_or("").to_string();
                let process_id = if raw_wp.is_empty() {
                    let made = self.fresh_id("Process");
                    self.repaired("", format!("A workflow process has no Id; \"{made}\" was made up for it."));
                    made
                } else {
                    bpmn_id(&raw_wp)
                };
                self.used_ids.insert(process_id.clone());
                let name = attr(workflow, "Name").map(str::to_string);
                let mut common = Common::default();
                if let Some(desc) = child(workflow, "ProcessHeader").and_then(|h| child(h, "Description")).map(|e| plain_text_from_html(&e.text())).filter(|t| !t.is_empty()) {
                    common.documentation.push(Documentation { id: None, text_format: None, text: desc.clone() });
                    process_descriptions.insert(raw_wp.clone(), desc);
                }
                let mut sets: HashMap<String, &Element> = HashMap::new();
                if let Some(asets) = child(workflow, "ActivitySets") {
                    for set in children(asets, "ActivitySet") {
                        if let Some(id) = attr(set, "Id") {
                            sets.insert(id.to_string(), set);
                        }
                    }
                }
                let mut scope = self.read_scope(workflow, &sets, true, 0)?;
                let pool = pools.iter().find(|p| p.process_raw.as_deref() == Some(raw_wp.as_str()));
                let process_visible = pool.map_or(true, |p| p.visible);
                if let Some(pool) = pool {
                    if !pool.lanes.is_empty() {
                        let mut lane_set = LaneSet { id: Some(format!("{}_laneset", pool.bpmn_id)), name: None, lanes: Vec::new(), common: Common::default() };
                        for lane in &pool.lanes {
                            let mut lane_common = Common::default();
                            lane_common.properties = self.rows_for(&lane.raw_id);
                            lane_set.lanes.push(Lane { id: lane.bpmn_id.clone(), name: lane.name.clone(), flow_node_refs: Vec::new(), child_lane_set: None, common: lane_common });
                        }
                        for (lane, info) in lane_set.lanes.iter_mut().zip(&pool.lanes) {
                            let Some(g) = &info.geometry else { continue };
                            for (node_id, rect) in &scope.top_nodes {
                                let cx = rect.x + rect.width / 2.0;
                                let cy = rect.y + rect.height / 2.0;
                                if cx >= g.rect.x && cx <= g.rect.x + g.rect.width && cy >= g.rect.y && cy <= g.rect.y + g.rect.height {
                                    lane.flow_node_refs.push(node_id.clone());
                                }
                            }
                        }
                        scope.content.lane_sets.push(lane_set);
                    }
                }
                // WorkflowProcess-level data
                if let Some(objects) = child(workflow, "DataObjects") {
                    for object in children(objects, "DataObject") {
                        let raw = attr(object, "Id").unwrap_or("").to_string();
                        let id = bpmn_id(&raw);
                        self.used_ids.insert(id.clone());
                        let mut common = Common::default();
                        common.properties = self.rows_for(&raw);
                        if child(object, "DataField").and_then(|f| parse_bool(f.attr("IsArray"))).unwrap_or(false) {
                            common.set_attr("isCollection", "true");
                        }
                        if let Some(desc) = child(object, "Object").and_then(|o| child(o, "Documentation")).map(|d| plain_text_from_html(&d.text())).filter(|t| !t.is_empty()) {
                            common.documentation.push(Documentation { id: None, text_format: None, text: desc });
                        }
                        scope.content.items.push(FlowItem::DataObject(Simple { id: id.clone(), name: attr(object, "Name").map(str::to_string), common }));
                        if let Some(g) = parse_geometry(object) {
                            if process_visible {
                                scope.shapes.push(make_shape(&id, &g, None, None, 3));
                            }
                        }
                    }
                }
                if let Some(inputs_outputs) = child(workflow, "DataInputOutputs") {
                    data_inputs_outputs += inputs_outputs.elements().filter(|c| xpdl(c, "DataInput") || xpdl(c, "DataOutput")).count();
                }
                if let Some(refs) = child(workflow, "DataStoreReferences") {
                    for reference in children(refs, "DataStoreReference") {
                        let raw = attr(reference, "Id").unwrap_or("").to_string();
                        let id = bpmn_id(&raw);
                        self.used_ids.insert(id.clone());
                        let target = attr(reference, "DataStoreRef").map(bpmn_id);
                        let name = attr(reference, "Name").map(str::to_string).or_else(|| target.as_ref().and_then(|t| store_names.get(t).cloned()));
                        let mut common = Common::default();
                        common.properties = self.rows_for(&raw);
                        scope.content.items.push(FlowItem::DataStoreReference(DataReference { id: id.clone(), name, target_ref: target, common }));
                        if let Some(g) = parse_geometry(reference) {
                            if process_visible {
                                scope.shapes.push(make_shape(&id, &g, None, None, 3));
                            }
                        }
                    }
                }
                if let Some(associations) = child(workflow, "DataAssociations") {
                    for association in children(associations, "DataAssociation") {
                        let id = bpmn_id(attr(association, "Id").unwrap_or(""));
                        let from = attr(association, "From").map(bpmn_id).unwrap_or_default();
                        let to = attr(association, "To").map(bpmn_id).unwrap_or_default();
                        if from.is_empty() || to.is_empty() {
                            self.dangling(&id, format!("The data association {id} lacks its source or target."));
                        } else {
                            process_associations.push((id, from, to));
                        }
                    }
                }
                process_shapes.extend(scope.shapes);
                process_edges.extend(scope.edges);
                processes.push(Process { id: process_id, name, is_executable: None, content: scope.content, common });
            }
        }
        if data_inputs_outputs > 0 {
            self.note("", format!("{data_inputs_outputs} data input/output definition(s) have no diagram shape of their own in the file and are not drawn."));
        }
        // data associations become the input/output associations of the activity that owns the data input/output
        let mut attached_associations = 0usize;
        let mut unattached_associations = Vec::new();
        for (id, from, to) in process_associations {
            let as_input = self.input_owner.get(&to).cloned().map(|owner| (owner, DataAssociation { id: Some(id.clone()), sources: vec![from.clone()], target: Some(to.clone()), common: Common::default() }));
            let as_output = if as_input.is_none() {
                self.output_owner.get(&from).cloned().map(|owner| (owner, DataAssociation { id: Some(id.clone()), sources: vec![from.clone()], target: Some(to.clone()), common: Common::default() }))
            } else {
                None
            };
            if let Some((owner, association)) = as_input {
                if let Some(node) = processes.iter_mut().find_map(|process| find_node_mut(&mut process.content, &owner)) {
                    if let Some(activity) = node_activity_mut(&mut node.kind) {
                        activity.data_inputs.push(association);
                        attached_associations += 1;
                        continue;
                    }
                }
            } else if let Some((owner, association)) = as_output {
                if let Some(node) = processes.iter_mut().find_map(|process| find_node_mut(&mut process.content, &owner)) {
                    if let Some(activity) = node_activity_mut(&mut node.kind) {
                        activity.data_outputs.push(association);
                        attached_associations += 1;
                        continue;
                    }
                }
            }
            unattached_associations.push(id);
        }
        if attached_associations > 0 {
            self.note("", format!("{attached_associations} data association(s) are kept as input/output associations of their activities; no separate connector is drawn for them."));
        }
        if !unattached_associations.is_empty() {
            self.note("", format!("{} data association(s) could not be attached to an activity input/output and are not imported: {}.", unattached_associations.len(), unattached_associations.join(", ")));
        }

        // package artifacts and associations join the first process with activities (or the first process)
        let target_process = processes.iter().position(|p| p.content.nodes().next().is_some()).or(if processes.is_empty() { None } else { Some(0) });
        let mut package_edges = Vec::new();
        if let Some(at) = target_process {
            for (item, geometry) in package_artifacts {
                let id = match &item {
                    FlowItem::Artifact(a) => a.id().to_string(),
                    _ => continue,
                };
                if let Some(g) = geometry {
                    process_shapes.push(make_shape(&id, &g, None, None, 3));
                }
                processes[at].content.items.push(item);
            }
            if let Some(associations) = child(root, "Associations") {
                for association in children(associations, "Association") {
                    let raw = attr(association, "Id").unwrap_or("").to_string();
                    let id = if raw.is_empty() {
                        let made = self.fresh_id("Association");
                        self.repaired("", format!("An association has no Id; \"{made}\" was made up for it."));
                        made
                    } else {
                        bpmn_id(&raw)
                    };
                    self.used_ids.insert(id.clone());
                    let source = attr(association, "Source").map(bpmn_id).unwrap_or_default();
                    let target = attr(association, "Target").map(bpmn_id).unwrap_or_default();
                    if source.is_empty() || target.is_empty() {
                        self.dangling(&id, format!("The association {id} lacks its source or target; it is kept as written."));
                    }
                    let (points, label) = parse_waypoints(association);
                    package_edges.push(PendingEdge { element_id: id.clone(), source_element: Some(diagram_shape_id(&source)), target_element: Some(diagram_shape_id(&target)), waypoints: points, label });
                    let mut common = Common::default();
                    common.properties = self.rows_for(&raw);
                    processes[at].content.items.push(FlowItem::Artifact(Artifact::Association { id, source_ref: source, target_ref: target, direction: None, common }));
                }
            }
        }

        // collaboration with every pool as a participant (hidden pools stay in the model, not on the page)
        let collaboration = if !pools.is_empty() {
            let participants = pools
                .iter()
                .map(|pool| {
                    let mut common = Common::default();
                    common.properties = self.rows_for(&pool.raw_id);
                    if let Some(description) = pool.process_raw.as_ref().and_then(|p| process_descriptions.get(p)) {
                        if !common.properties.iter().any(|(name, _)| name.eq_ignore_ascii_case("Description")) {
                            common.properties.push(("Description".to_string(), description.clone()));
                        }
                    }
                    if let Some((max, id)) = &pool.multi_instance {
                        let mut child_el = Element::new(MODEL, "participantMultiplicity");
                        child_el.set_attr("id", id);
                        child_el.set_attr("maximum", max);
                        common.children.push(child_el);
                    }
                    Participant { id: pool.bpmn_id.clone(), name: pool.name.clone(), process_ref: pool.process_raw.as_ref().map(|p| bpmn_id(p)), common }
                })
                .collect();
            Some(Collaboration { id: package_id.clone(), name: package_name.clone(), participants, message_flows, artifacts: Vec::new(), rest: Vec::new(), common: package_common })
        } else {
            None
        };

        // diagram shapes: visible pools and lanes first, then activities, data and artifacts
        let mut pending: Vec<(u8, PendingShape)> = Vec::new();
        for pool in &pools {
            if !pool.visible {
                continue;
            }
            if let Some(g) = &pool.geometry {
                pending.push((0, make_shape(&pool.bpmn_id, g, Some(true), None, 0)));
            }
            for lane in &pool.lanes {
                if let Some(g) = &lane.geometry {
                    pending.push((1, make_shape(&lane.bpmn_id, g, Some(true), None, 1)));
                }
            }
        }
        pending.extend(process_shapes.into_iter().map(|s| (s.group, s)));
        pending.sort_by_key(|(group, _)| *group);
        let mut items: Vec<DiItem> = Vec::new();
        for (_, shape) in pending {
            items.push(DiItem::Shape(Shape {
                id: shape.element_id.clone(),
                bpmn_element: Some(shape.element_id.clone()),
                bounds: shape.bounds,
                label: shape.label.map(|bounds| Label { label_style: None, bounds: Some(bounds), common: Common::default() }),
                is_horizontal: shape.is_horizontal,
                is_expanded: shape.is_expanded,
                is_marker_visible: shape.is_marker_visible,
                common: Common::default(),
            }));
        }
        let mut all_edges = process_edges;
        all_edges.extend(package_edges);
        all_edges.extend(message_edges);
        for edge in &all_edges {
            items.push(DiItem::Edge(Edge {
                id: diagram_edge_id(&edge.element_id),
                bpmn_element: Some(edge.element_id.clone()),
                source_element: edge.source_element.clone(),
                target_element: edge.target_element.clone(),
                waypoints: edge.waypoints.clone(),
                label: edge.label.map(|bounds| Label { label_style: None, bounds: Some(bounds), common: Common::default() }),
                common: Common::default(),
            }));
        }
        let plane_element = collaboration.as_ref().map(|c| c.id.clone()).or_else(|| processes.first().map(|p| p.id.clone()));
        let diagram = Diagram {
            id: Some(format!("Diagram_{}", package_id.trim_start_matches("Id_"))),
            name: package_name.clone().or_else(|| Some(diag_name.to_string())),
            plane: Plane { id: Some(format!("DiagramPlane_{}", package_id.trim_start_matches("Id_"))), bpmn_element: plane_element, items, common: Common::default() },
            label_styles: Vec::new(),
            common: Common::default(),
        };
        let roots: Vec<Root> = processes.into_iter().map(Root::Process).collect();
        Ok((roots, collaboration, diagram, None))
    }

    fn read_scope(&mut self, scope: &Element, sets: &HashMap<String, &Element>, emit_shapes: bool, depth: usize) -> Result<ScopeResult, Error> {
        if depth > 64 {
            return Err(Error::new("The sub-processes are nested more than 64 levels deep."));
        }
        let mut content = FlowContent::default();
        let mut shapes: Vec<PendingShape> = Vec::new();
        let mut edges: Vec<PendingEdge> = Vec::new();
        let mut top_nodes: Vec<(String, Bounds)> = Vec::new();
        if let Some(acts) = child(scope, "Activities") {
            for activity in children(acts, "Activity") {
                let read = self.read_activity(activity, sets, emit_shapes, depth)?;
                let id = read.node.id.clone();
                if let Some(g) = &read.geometry {
                    top_nodes.push((id.clone(), g.rect));
                }
                if emit_shapes {
                    let geometry = read.geometry.clone().unwrap_or_else(|| {
                        let rect = match &read.node.kind {
                            NodeKind::Event(_) => Bounds { x: 0.0, y: 0.0, width: 30.0, height: 30.0 },
                            NodeKind::Gateway(_) => Bounds { x: 0.0, y: 0.0, width: 40.0, height: 40.0 },
                            _ => Bounds { x: 0.0, y: 0.0, width: 90.0, height: 60.0 },
                        };
                        self.repaired(&id, format!("The activity {id} has no position in the file; a default box was used."));
                        Geometry { rect, label: None, expanded: None, expanded_size: None }
                    });
                    let mut parent = make_shape(&id, &geometry, None, read.expanded, 2);
                    let mut child_shapes = Vec::new();
                    let mut child_edges = Vec::new();
                    if let Some(child) = read.child_scope {
                        // the child scope was built with emit = true only when the parent is expanded
                        child_shapes = child.shapes;
                        child_edges = child.edges;
                    }
                    if read.expanded == Some(true) && !child_shapes.is_empty() {
                        let mut x0 = parent.bounds.x;
                        let mut y0 = parent.bounds.y;
                        let mut x1 = x0 + parent.bounds.width;
                        let mut y1 = y0 + parent.bounds.height;
                        for s in &child_shapes {
                            x0 = x0.min(s.bounds.x);
                            y0 = y0.min(s.bounds.y);
                            x1 = x1.max(s.bounds.x + s.bounds.width);
                            y1 = y1.max(s.bounds.y + s.bounds.height);
                        }
                        let pad = 12.0;
                        parent.bounds = Bounds { x: x0 - pad, y: y0 - pad, width: (x1 - x0) + 2.0 * pad, height: (y1 - y0) + 2.0 * pad };
                    }
                    if let Some((ew, eh)) = geometry.expanded_size {
                        if read.expanded == Some(true) {
                            parent.bounds.width = parent.bounds.width.max(ew);
                            parent.bounds.height = parent.bounds.height.max(eh);
                        }
                    }
                    shapes.push(parent);
                    shapes.extend(child_shapes);
                    edges.extend(child_edges);
                }
                content.items.push(FlowItem::Node(Box::new(read.node)));
            }
        }
        // transitions (flows and conditions/defaults)
        let mut flow_records: Vec<(String, String, String, Option<String>)> = Vec::new();
        let mut empty_conditions = 0usize;
        if let Some(transitions) = child(scope, "Transitions") {
            for transition in children(transitions, "Transition") {
                let raw = attr(transition, "Id").unwrap_or("").to_string();
                let id = if raw.is_empty() {
                    let made = self.fresh_id("SequenceFlow");
                    self.repaired("", format!("A transition has no Id; \"{made}\" was made up for it."));
                    made
                } else {
                    bpmn_id(&raw)
                };
                self.used_ids.insert(id.clone());
                let from = attr(transition, "From").map(bpmn_id).unwrap_or_default();
                let to = attr(transition, "To").map(bpmn_id).unwrap_or_default();
                if from.is_empty() {
                    self.dangling(&id, format!("The transition {id} has no source; it is imported without one."));
                }
                if to.is_empty() {
                    self.dangling(&id, format!("The transition {id} has no target; it is imported without one."));
                }
                let condition = child(transition, "Condition");
                let condition_type = condition.and_then(|c| c.attr("Type")).unwrap_or("");
                let mut expr = None;
                let mut default_of: Option<String> = None;
                if condition_type == "OTHERWISE" {
                    default_of = Some(id.clone());
                } else if condition_type.eq_ignore_ascii_case("CONDITION") {
                    let text = condition.and_then(|c| child(c, "Expression")).map(|e| e.text().trim().to_string()).unwrap_or_default();
                    if text.is_empty() {
                        empty_conditions += 1;
                    } else {
                        expr = Some(Expression { text, language: None, formal: true });
                    }
                }
                let name = attr(transition, "Name").map(str::to_string);
                flow_records.push((id.clone(), from.clone(), to.clone(), default_of.clone()));
                let mut flow_common = Common::default();
                flow_common.properties = self.rows_for(&raw);
                content.items.push(FlowItem::Flow(SequenceFlow { id: id.clone(), name, source_ref: from.clone(), target_ref: to.clone(), is_immediate: None, condition: expr, common: flow_common }));
                let (points, label) = parse_waypoints(transition);
                if emit_shapes && !from.is_empty() && !to.is_empty() {
                    edges.push(PendingEdge { element_id: id.clone(), source_element: Some(diagram_shape_id(&from)), target_element: Some(diagram_shape_id(&to)), waypoints: points, label });
                }
            }
        }
        // incoming/outgoing and default flows
        for (id, from, to, _) in &flow_records {
            if let Some(FlowItem::Node(n)) = content.items.iter_mut().find(|item| matches!(item, FlowItem::Node(n) if n.id == *from)) {
                n.outgoing.push(id.clone());
            }
            if let Some(FlowItem::Node(n)) = content.items.iter_mut().find(|item| matches!(item, FlowItem::Node(n) if n.id == *to)) {
                n.incoming.push(id.clone());
            }
        }
        for (flow_id, from, _, default_of) in &flow_records {
            if default_of.is_none() {
                continue;
            }
            if let Some(FlowItem::Node(n)) = content.items.iter_mut().find(|item| matches!(item, FlowItem::Node(n) if n.id == *from)) {
                match &mut n.kind {
                    NodeKind::Gateway(g) => g.default_flow = Some(flow_id.clone()),
                    NodeKind::Task(_, a) | NodeKind::CallActivity { activity: a, .. } => a.default_flow = Some(flow_id.clone()),
                    NodeKind::SubProcess(sub) => sub.activity.default_flow = Some(flow_id.clone()),
                    NodeKind::Event(_) => self.note(flow_id, format!("The transition {flow_id} is marked OTHERWISE but its source {from} is not a gateway or activity; it is imported without a default.")),
                }
            }
        }
        if empty_conditions > 0 {
            self.note("", format!("{empty_conditions} transition(s) are marked CONDITION with an empty expression; they are imported as unconditional flows (the BPMN export Bizagi writes leaves them without a condition too)."));
        }
        Ok(ScopeResult { content, top_nodes, shapes, edges })
    }

    fn read_activity(&mut self, activity: &Element, sets: &HashMap<String, &Element>, emit_shapes: bool, depth: usize) -> Result<ActivityRead, Error> {
        let raw = attr(activity, "Id").unwrap_or("").to_string();
        let id = if raw.is_empty() {
            let made = self.fresh_id("Activity");
            self.repaired("", format!("An activity has no Id; \"{made}\" was made up for it."));
            made
        } else {
            bpmn_id(&raw)
        };
        self.used_ids.insert(id.clone());
        let name = activity.attr("Name").map(str::to_string).filter(|n| !n.is_empty());
        let geometry = parse_geometry(activity);
        let mut common = Common::default();
        common.properties = self.rows_for(&raw);
        let description = child(activity, "Description")
            .map(|d| plain_text_from_html(&d.text()))
            .filter(|t| !t.is_empty())
            .or_else(|| child(activity, "Documentation").map(|d| plain_text_from_html(&d.text())).filter(|t| !t.is_empty()));
        if let Some(description) = description {
            common.documentation.push(Documentation { id: None, text_format: None, text: description.clone() });
            if !common.properties.iter().any(|(name, _)| name.eq_ignore_ascii_case("Description")) {
                common.properties.push(("Description".to_string(), description));
            }
        }
        let (input_ids, output_ids) = activity_sets(activity);
        for input in &input_ids {
            self.input_owner.insert(input.clone(), id.clone());
        }
        for output in &output_ids {
            self.output_owner.insert(output.clone(), id.clone());
        }
        let mut expanded_marker: Option<bool> = None;
        let mut child_scope: Option<ScopeResult> = None;
        let kind = if let Some(event_el) = child(activity, "Event") {
            NodeKind::Event(self.read_event(event_el, &id)?)
        } else if let Some(route) = child(activity, "Route") {
            let kind = match route.attr("GatewayType") {
                Some("Parallel") => GatewayKind::Parallel,
                Some("Inclusive") => GatewayKind::Inclusive,
                Some("Complex") => GatewayKind::Complex,
                _ if route.attr("ExclusiveType") == Some("Event") => GatewayKind::EventBased,
                _ => GatewayKind::Exclusive,
            };
            NodeKind::Gateway(Gateway { kind, default_flow: None, instantiate: None, event_gateway_type: None })
        } else if let Some(block) = child(activity, "BlockActivity") {
            let set_id = attr(block, "ActivitySetId").unwrap_or("");
            let set = sets.get(set_id).copied();
            if set.is_none() {
                self.dangling(&id, format!("The sub-process {id} points at ActivitySet {set_id}, which is not in the file; its content is empty."));
            }
            let ad_hoc = set.and_then(|s| parse_bool(s.attr("AdHoc"))).unwrap_or(false);
            let triggered = set.and_then(|s| parse_bool(s.attr("TriggeredByEvent"))).unwrap_or(false);
            let transaction = parse_bool(activity.attr("IsATransaction")).unwrap_or(false);
            let sub_kind = if ad_hoc { SubProcessKind::AdHoc } else if transaction { SubProcessKind::Transaction } else { SubProcessKind::Embedded };
            let view_expanded = block.attr("View").is_some_and(|v| v.eq_ignore_ascii_case("EXPANDED"));
            let expanded = geometry.as_ref().and_then(|g| g.expanded).unwrap_or(false) || view_expanded;
            expanded_marker = Some(expanded);
            let mut content = FlowContent::default();
            if let Some(set) = set {
                let child_emit = emit_shapes && expanded;
                let mut child = self.read_scope(set, sets, child_emit, depth + 1)?;
                content = std::mem::take(&mut child.content);
                child_scope = Some(child);
            }
            NodeKind::SubProcess(SubProcess { kind: sub_kind, triggered_by_event: triggered, activity: Activity::default(), content })
        } else if let Some(implementation) = child(activity, "Implementation") {
            if let Some(task_el) = child(implementation, "Task") {
                let task_kind = task_el
                    .elements()
                    .find_map(|c| {
                        if c.name.ns.as_deref() != Some(XPDL) {
                            return None;
                        }
                        match c.name.local.as_str() {
                            "TaskUser" => Some(TaskKind::User),
                            "TaskService" => Some(TaskKind::Service),
                            "TaskSend" => Some(TaskKind::Send),
                            "TaskReceive" => Some(TaskKind::Receive),
                            "TaskScript" => Some(TaskKind::Script),
                            "TaskManual" => Some(TaskKind::Manual),
                            "TaskBusinessRule" => Some(TaskKind::BusinessRule),
                            _ => None,
                        }
                    })
                    .unwrap_or(TaskKind::None);
                NodeKind::Task(task_kind, Activity::default())
            } else if let Some(subflow) = child(implementation, "SubFlow") {
                let called = subflow.attr("Ref").or_else(|| subflow.attr("ProcedureRef")).map(str::to_string);
                if called.is_none() {
                    self.dangling(&id, format!("The call activity {id} names no sub-flow to call; it is imported as a call activity without a target."));
                }
                NodeKind::CallActivity { called_element: called, activity: Activity::default() }
            } else {
                self.not_understood(&id, format!("The activity {id} has an Implementation the .bpm reader does not know; it is read as a generic task."));
                NodeKind::Task(TaskKind::None, Activity::default())
            }
        } else {
            self.not_understood(&id, format!("The activity {id} has no kind (event, task, gateway or sub-process); it is read as a generic task."));
            NodeKind::Task(TaskKind::None, Activity::default())
        };
        let loop_el = child(activity, "Loop");
        let mut node = FlowNode { id: id.clone(), name, kind, incoming: Vec::new(), outgoing: Vec::new(), common };
        if let Some(loop_el) = loop_el {
            match loop_el.attr("LoopType") {
                Some("Standard") => {
                    if let Some(act) = activity_mut(&mut node.kind) {
                        act.loop_characteristics = Some(Loop { kind: LoopKind::Standard, element: Element::new(MODEL, "standardLoopCharacteristics") });
                    }
                }
                Some("MultiInstance") | Some("MultiInstanceSequential") => {
                    let sequential = loop_el.attr("LoopType") == Some("MultiInstanceSequential");
                    let mut element = Element::new(MODEL, "multiInstanceLoopCharacteristics");
                    if sequential {
                        element.set_attr("isSequential", "true");
                    }
                    if let Some(act) = activity_mut(&mut node.kind) {
                        act.loop_characteristics = Some(Loop { kind: if sequential { LoopKind::MultiInstanceSequential } else { LoopKind::MultiInstanceParallel }, element });
                    }
                }
                _ => {}
            }
        }
        if !input_ids.is_empty() || !output_ids.is_empty() {
            match &mut node.kind {
                NodeKind::Event(event) => {
                    for input in &input_ids {
                        event.io.push(data_element("dataInput", input));
                    }
                    for output in &output_ids {
                        event.io.push(data_element("dataOutput", output));
                    }
                    if !input_ids.is_empty() {
                        event.io.push(set_element("inputSet", &format!("{id}_inputSet"), &input_ids, "dataInputRefs"));
                    }
                    if !output_ids.is_empty() {
                        event.io.push(set_element("outputSet", &format!("{id}_outputSet"), &output_ids, "dataOutputRefs"));
                    }
                }
                _ => {
                    if let Some(act) = activity_mut(&mut node.kind) {
                        let mut io = Element::new(MODEL, "ioSpecification");
                        io.set_attr("id", &format!("{id}_io"));
                        for input in &input_ids {
                            io.children.push(Node::Element(data_element("dataInput", input)));
                        }
                        for output in &output_ids {
                            io.children.push(Node::Element(data_element("dataOutput", output)));
                        }
                        if !input_ids.is_empty() {
                            io.children.push(Node::Element(set_element("inputSet", &format!("{id}_inputSet"), &input_ids, "dataInputRefs")));
                        }
                        if !output_ids.is_empty() {
                            io.children.push(Node::Element(set_element("outputSet", &format!("{id}_outputSet"), &output_ids, "dataOutputRefs")));
                        }
                        act.io.push(io);
                    }
                }
            }
        }
        Ok(ActivityRead { node, geometry, expanded: expanded_marker, child_scope })
    }

    fn read_event(&mut self, event_el: &Element, activity_id: &str) -> Result<Event, Error> {
        let inner = event_el
            .elements()
            .find(|c| xpdl(c, "StartEvent") || xpdl(c, "EndEvent") || xpdl(c, "IntermediateEvent"))
            .ok_or_else(|| Error::new(format!("The event activity {activity_id} has no StartEvent, EndEvent or IntermediateEvent child.")))?;
        let attr_value;
        let position;
        if xpdl(inner, "StartEvent") {
            position = EventPosition::Start;
            attr_value = inner.attr("Trigger").unwrap_or("None");
        } else if xpdl(inner, "EndEvent") {
            position = EventPosition::End;
            attr_value = inner.attr("Result").unwrap_or("None");
        } else {
            let attached = parse_bool(inner.attr("IsAttached")).unwrap_or(false);
            let trigger = inner.attr("Trigger").unwrap_or("None");
            if attached {
                position = EventPosition::Boundary;
            } else {
                // Bizagi leaves catch implicit and marks throw; a plain intermediate event without a trigger is a throw (its BPMN export agrees).
                let mut throw = matches!(trigger, "None" | "Escalation" | "Compensation");
                if !throw {
                    for c in inner.elements() {
                        if c.attr("CatchThrow") == Some("THROW")
                            || parse_bool(c.attr("IsThrow")) == Some(true)
                            || matches!(c.name.local.as_str(), "TriggerEscalation" | "TriggerResultCompensation")
                        {
                            throw = true;
                            break;
                        }
                    }
                }
                position = if throw { EventPosition::IntermediateThrow } else { EventPosition::IntermediateCatch };
            }
            attr_value = trigger;
        }
        let mut definitions = Vec::new();
        for c in inner.elements() {
            self.collect_trigger(c, activity_id, &mut definitions)?;
        }
        if definitions.is_empty() {
            if let Some(def) = definition_from_name(attr_value, activity_id, 0) {
                definitions.push(def);
            }
        }
        let attached_to = if position == EventPosition::Boundary {
            let target = attr(inner, "Target").map(bpmn_id);
            if target.is_none() {
                self.dangling(activity_id, format!("The boundary event {activity_id} says it is attached but names no activity; it is drawn unattached."));
            }
            target
        } else {
            None
        };
        let parallel_multiple = (attr_value == "ParallelMultiple").then_some(true);
        Ok(Event { position, definitions, attached_to, cancel_activity: None, is_interrupting: None, parallel_multiple, io: Vec::new() })
    }

    fn collect_trigger(&mut self, c: &Element, activity_id: &str, out: &mut Vec<EventDefinition>) -> Result<(), Error> {
        if c.name.ns.as_deref() != Some(XPDL) {
            return Ok(());
        }
        let tag = c.name.local.as_str();
        let push = |kind: EventDefinitionKind, id: Option<String>, out: &mut Vec<EventDefinition>| {
            let generated = format!("{activity_id}_{}_{}", out.len() + 1, tag.to_ascii_lowercase());
            out.push(EventDefinition { id: Some(id.unwrap_or(generated)), kind, common: Common::default() });
        };
        match tag {
            "TriggerTimer" => {
                let value = c
                    .elements()
                    .find(|x| matches!(x.name.local.as_str(), "TimeDate" | "TimeCycle" | "TimeDuration" | "Expression"))
                    .map(|x| Expression { text: x.text().trim().to_string(), language: None, formal: true });
                let kind = c.elements().find(|x| matches!(x.name.local.as_str(), "TimeDate" | "TimeCycle" | "TimeDuration")).map(|x| match x.name.local.as_str() {
                    "TimeDate" => TimerKind::Date,
                    "TimeCycle" => TimerKind::Cycle,
                    _ => TimerKind::Duration,
                });
                push(EventDefinitionKind::Timer { kind, value }, None, out);
            }
            "TriggerResultMessage" => {
                let id = child(c, "Message").and_then(|m| attr(m, "Id")).map(bpmn_id);
                push(EventDefinitionKind::Message { message_ref: None }, id, out);
            }
            "TriggerResultSignal" => {
                let id = child(c, "Signal").and_then(|m| attr(m, "Id")).map(bpmn_id);
                push(EventDefinitionKind::Signal { signal_ref: None }, id, out);
            }
            "TriggerConditional" => {
                let condition = child(c, "Expression")
                    .map(|e| Expression { text: e.text().trim().to_string(), language: None, formal: true })
                    .or_else(|| Some(Expression { text: String::new(), language: None, formal: true }));
                push(EventDefinitionKind::Conditional { condition }, None, out);
            }
            "TriggerEscalation" => push(EventDefinitionKind::Escalation { escalation_ref: None }, None, out),
            "TriggerResultLink" => push(EventDefinitionKind::Link { name: attr(c, "Name").map(str::to_string) }, None, out),
            "TriggerResultCompensation" => push(
                EventDefinitionKind::Compensate { activity_ref: attr(c, "ActivityRef").map(bpmn_id), wait_for_completion: parse_bool(c.attr("WaitForCompletion")) },
                None,
                out,
            ),
            "ResultError" | "TriggerResultError" => push(EventDefinitionKind::Error { error_ref: None }, None, out),
            "ResultTerminate" | "TriggerResultTerminate" => push(EventDefinitionKind::Terminate, None, out),
            "ResultCancel" | "TriggerResultCancel" => push(EventDefinitionKind::Cancel, None, out),
            "ResultMultiple" | "TriggerIntermediateMultiple" | "TriggerMultiple" => {
                for nested in c.elements() {
                    self.collect_trigger(nested, activity_id, out)?;
                }
            }
            "Message" | "Signal" | "Error" | "Escalation" => {}
            _ => self.not_understood(activity_id, format!("The event trigger {tag} on {activity_id} is not understood and is not imported.")),
        }
        Ok(())
    }
}

fn definition_from_name(value: &str, activity_id: &str, index: usize) -> Option<EventDefinition> {
    let kind = match value {
        "None" | "" => return None,
        "Timer" => EventDefinitionKind::Timer { kind: None, value: None },
        "Message" => EventDefinitionKind::Message { message_ref: None },
        "Signal" => EventDefinitionKind::Signal { signal_ref: None },
        "Conditional" => EventDefinitionKind::Conditional { condition: Some(Expression { text: String::new(), language: None, formal: true }) },
        "Error" => EventDefinitionKind::Error { error_ref: None },
        "Escalation" => EventDefinitionKind::Escalation { escalation_ref: None },
        "Cancel" => EventDefinitionKind::Cancel,
        "Compensation" | "Compensate" => EventDefinitionKind::Compensate { activity_ref: None, wait_for_completion: None },
        "Terminate" => EventDefinitionKind::Terminate,
        "Link" => EventDefinitionKind::Link { name: None },
        _ => return None,
    };
    Some(EventDefinition { id: Some(format!("{activity_id}_{index}_{}", value.to_ascii_lowercase())), kind, common: Common::default() })
}

fn activity_mut(kind: &mut NodeKind) -> Option<&mut Activity> {
    match kind {
        NodeKind::Task(_, a) | NodeKind::CallActivity { activity: a, .. } => Some(a),
        NodeKind::SubProcess(sub) => Some(&mut sub.activity),
        _ => None,
    }
}

fn node_activity_mut(kind: &mut NodeKind) -> Option<&mut Activity> {
    activity_mut(kind)
}

fn find_node_mut<'a>(content: &'a mut FlowContent, id: &str) -> Option<&'a mut FlowNode> {
    for item in &mut content.items {
        if let FlowItem::Node(node) = item {
            if node.id == id {
                return Some(node);
            }
            if let NodeKind::SubProcess(sub) = &mut node.kind {
                if let Some(found) = find_node_mut(&mut sub.content, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// The data input and output ids an activity's `InputSets`/`OutputSets` name.
fn activity_sets(activity: &Element) -> (Vec<String>, Vec<String>) {
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    if let Some(sets) = child(activity, "InputSets") {
        for set in children(sets, "InputSet") {
            for input in children(set, "Input") {
                if let Some(id) = attr(input, "ArtifactId") {
                    inputs.push(bpmn_id(id));
                }
            }
        }
    }
    if let Some(sets) = child(activity, "OutputSets") {
        for set in children(sets, "OutputSet") {
            for output in children(set, "Output") {
                if let Some(id) = attr(output, "ArtifactId") {
                    outputs.push(bpmn_id(id));
                }
            }
        }
    }
    (inputs, outputs)
}

fn data_element(local: &str, id: &str) -> Element {
    let mut element = Element::new(MODEL, local);
    element.set_attr("id", id);
    element
}

fn set_element(local: &str, id: &str, refs: &[String], ref_local: &str) -> Element {
    let mut element = Element::new(MODEL, local);
    element.set_attr("id", id);
    for reference in refs {
        element.children.push(Node::Element(Element::with_text(MODEL, ref_local, reference)));
    }
    element
}

fn make_shape(element_id: &str, g: &Geometry, horizontal: Option<bool>, expanded: Option<bool>, group: u8) -> PendingShape {
    PendingShape {
        group,
        element_id: element_id.to_string(),
        bounds: g.rect,
        label: g.label,
        is_horizontal: horizontal,
        is_expanded: expanded,
        is_marker_visible: None,
    }
}
