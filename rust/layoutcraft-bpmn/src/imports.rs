//! The `import` elements of a file (docs/72): other BPMN files it builds on are read and put into one model, so that a pool or a
//! call activity that points into them finds what it names. The crate has no I/O: the caller says how a location is read, and only
//! locations that stay beside or below the opened file are asked for.
use std::collections::{HashSet, VecDeque};

use crate::model::*;

/// The most files one import chain may bring in.
const MAX_FILES: usize = 32;

/// `location` as written in a file that sits in `folder` (relative to the opened file's folder), as one relative path with `/`
/// between its parts; `None` for an address, an absolute path or a path that leaves the folder.
pub fn inside(folder: &str, location: &str) -> Option<String> {
    let location = location.trim().replace('\\', "/");
    if location.is_empty() || location.starts_with('/') || location.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in location.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn is_bpmn(import: &Import) -> bool {
    import.import_type.contains("BPMN") || import.location.to_ascii_lowercase().ends_with(".bpmn")
}

fn ids_of(content: &FlowContent, ids: &mut HashSet<String>) {
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                ids.insert(node.id.clone());
                if let NodeKind::SubProcess(sub) = &node.kind {
                    ids_of(&sub.content, ids);
                }
            }
            FlowItem::Flow(flow) => {
                ids.insert(flow.id.clone());
            }
            FlowItem::DataObject(object) => {
                ids.insert(object.id.clone());
            }
            FlowItem::DataObjectReference(data) | FlowItem::DataStoreReference(data) => {
                ids.insert(data.id.clone());
            }
            FlowItem::Artifact(artifact) => {
                ids.insert(artifact.id().to_string());
            }
            FlowItem::Other(_) => {}
        }
    }
}

/// Every id a root element brings with it.
fn root_ids(root: &Root) -> HashSet<String> {
    let mut ids = HashSet::new();
    match root {
        Root::Process(process) => {
            ids.insert(process.id.clone());
            ids_of(&process.content, &mut ids);
        }
        Root::Collaboration(collaboration) => {
            ids.insert(collaboration.id.clone());
            ids.extend(collaboration.participants.iter().map(|participant| participant.id.clone()));
            ids.extend(collaboration.message_flows.iter().map(|flow| flow.id.clone()));
        }
        Root::Simple(_, simple) => {
            ids.insert(simple.id.clone());
        }
        Root::Other(element) => {
            ids.extend(element.attr("id").map(str::to_string));
        }
    }
    ids
}

/// `prefix:Id` becomes `Id` where the prefix stands for one of the merged namespaces.
fn local(value: &mut String, prefixes: &HashSet<String>) {
    if let Some((prefix, id)) = value.split_once(':') {
        if prefixes.contains(prefix) {
            *value = id.to_string();
        }
    }
}

fn local_calls(content: &mut FlowContent, prefixes: &HashSet<String>) {
    for item in &mut content.items {
        if let FlowItem::Node(node) = item {
            match &mut node.kind {
                NodeKind::CallActivity { called_element: Some(called), .. } => local(called, prefixes),
                NodeKind::SubProcess(sub) => local_calls(&mut sub.content, prefixes),
                _ => {}
            }
        }
    }
}

/// The references of one file that carry a prefix of a merged namespace, without the prefix.
fn localise(defs: &mut Definitions, merged: &HashSet<String>) {
    let prefixes: HashSet<String> = defs.namespaces.iter().filter(|(prefix, address)| !prefix.is_empty() && merged.contains(address)).map(|(prefix, _)| prefix.clone()).collect();
    if prefixes.is_empty() {
        return;
    }
    for root in &mut defs.roots {
        match root {
            Root::Process(process) => local_calls(&mut process.content, &prefixes),
            Root::Collaboration(collaboration) => {
                for participant in &mut collaboration.participants {
                    if let Some(process) = &mut participant.process_ref {
                        local(process, &prefixes);
                    }
                }
            }
            _ => {}
        }
    }
    for diagram in &mut defs.diagrams {
        if let Some(element) = &mut diagram.plane.bpmn_element {
            local(element, &prefixes);
        }
        for item in &mut diagram.plane.items {
            match item {
                DiItem::Shape(Shape { bpmn_element: Some(element), .. }) | DiItem::Edge(Edge { bpmn_element: Some(element), .. }) => local(element, &prefixes),
                _ => {}
            }
        }
    }
}

/// Read the BPMN files that `defs` imports (and those they import) with `load` and add their root elements and diagrams. Returns
/// what was done and what could not be, in words for the person. An import that was read is taken out of the list; one that was
/// not stays as written.
pub fn resolve(defs: &mut Definitions, load: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>) -> Vec<String> {
    let mut notes = Vec::new();
    let mut waiting: VecDeque<(String, Import)> = defs.imports.iter().filter(|import| is_bpmn(import)).map(|import| (String::new(), import.clone())).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut read: Vec<(String, Definitions)> = Vec::new();
    let mut resolved: HashSet<String> = HashSet::new();
    while let Some((folder, import)) = waiting.pop_front() {
        let Some(path) = inside(&folder, &import.location) else {
            notes.push(format!("The imported file \"{}\" was not read: only files beside or below the opened one are.", import.location));
            continue;
        };
        if !seen.insert(path.to_ascii_lowercase()) {
            continue;
        }
        if seen.len() > MAX_FILES {
            notes.push(format!("More than {MAX_FILES} files are imported; the rest were not read."));
            break;
        }
        let other = load(&path).and_then(|bytes| crate::read(&bytes).map_err(|error| error.to_string()));
        match other {
            Ok((other, _)) => {
                let folder = path.rsplit_once('/').map_or_else(String::new, |(folder, _)| folder.to_string());
                waiting.extend(other.imports.iter().filter(|import| is_bpmn(import)).map(|import| (folder.clone(), import.clone())));
                resolved.insert(path.clone());
                read.push((path, other));
            }
            Err(error) => notes.push(format!("The imported file \"{path}\" could not be read: {error}")),
        }
    }
    if read.is_empty() {
        return notes;
    }
    let merged: HashSet<String> = read.iter().map(|(_, other)| other.target_namespace.clone()).filter(|space| !space.is_empty()).collect();
    localise(defs, &merged);
    let mut taken: HashSet<String> = defs.roots.iter().flat_map(root_ids).collect();
    for (path, mut other) in read {
        localise(&mut other, &merged);
        let mut left_out: HashSet<String> = HashSet::new();
        for root in other.roots {
            let ids = root_ids(&root);
            if ids.iter().any(|id| taken.contains(id)) {
                notes.push(format!("A part of \"{path}\" was left out: it uses ids that the drawing already has."));
                left_out.extend(ids);
                continue;
            }
            taken.extend(ids);
            defs.roots.push(root);
        }
        defs.diagrams.extend(other.diagrams.into_iter().filter(|diagram| !diagram.plane.bpmn_element.as_ref().is_some_and(|element| left_out.contains(element))));
        for (prefix, address) in other.namespaces {
            if !defs.namespaces.iter().any(|(have, _)| *have == prefix) {
                defs.namespaces.push((prefix, address));
            }
        }
        notes.push(format!("The imported file \"{path}\" was read; a .bpmn export writes its content into the one file."));
    }
    defs.imports.retain(|import| !inside("", &import.location).is_some_and(|path| resolved.contains(&path)));
    notes
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn only_locations_below_the_opened_file_are_followed() {
        assert_eq!(inside("", "parts/a.bpmn").as_deref(), Some("parts/a.bpmn"));
        assert_eq!(inside("parts", ".\\b.bpmn").as_deref(), Some("parts/b.bpmn"));
        for outside in ["../a.bpmn", "parts/../../a.bpmn", "/etc/a.bpmn", "C:\\a.bpmn", "http://example.org/a.bpmn", "\\\\host\\share\\a.bpmn", ""] {
            assert_eq!(inside("", outside), None, "{outside}");
        }
    }
}
