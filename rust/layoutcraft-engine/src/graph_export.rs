//! A page written as Graphviz DOT or GraphML (the graph shapes the DOT and GraphML readers of `dot.rs` and `graphml.rs` draw):
//! shapes as nodes (plain boxes, rounded boxes, ellipses and diamonds), glued connectors as directed edges with their text.
//! Anything that cannot be written is in `notes`, never dropped silently.
use serde_json::{json, Value};

use crate::excalidraw_export::Kind;
use crate::mermaid_export::{end_id, id_string, node_kind, note, text_of};
use crate::Engine;

/// The result of `Engine::export_dot` / `Engine::export_graphml`: the text and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphExport {
    pub text: String,
    pub nodes: usize,
    pub edges: usize,
    pub notes: Vec<String>,
}

impl GraphExport {
    pub fn to_json(&self) -> Value {
        json!({"text": self.text, "nodes": self.nodes, "edges": self.edges, "notes": self.notes})
    }
}

struct Node<'a> {
    shape_id: String,
    shape: &'a Value,
    kind: Kind,
    rounded: bool,
    label: String,
    cx: f64,
    cy: f64,
}

fn collect_nodes<'a>(shapes: &'a [Value], notes: &mut Vec<String>) -> Vec<Node<'a>> {
    let mut nodes: Vec<Node<'a>> = Vec::new();
    let mut skipped = 0usize;
    let mut seen: Vec<String> = Vec::new();
    for shape in shapes {
        if shape.get("layerHidden").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(kind) = node_kind(shape) else {
            skipped += 1;
            continue;
        };
        let shape_id = id_string(shape);
        if seen.contains(&shape_id) {
            continue;
        }
        seen.push(shape_id.clone());
        let (x, y, w, h) = (
            shape.get("x").and_then(Value::as_f64).unwrap_or(0.0),
            shape.get("y").and_then(Value::as_f64).unwrap_or(0.0),
            shape.get("w").and_then(Value::as_f64).unwrap_or(0.0),
            shape.get("h").and_then(Value::as_f64).unwrap_or(0.0),
        );
        nodes.push(Node {
            shape_id,
            shape,
            kind,
            rounded: shape.get("rounding").and_then(Value::as_f64).unwrap_or(0.0) > 0.0,
            label: text_of(shape, "label").to_string(),
            cx: x + w / 2.0,
            cy: y + h / 2.0,
        });
    }
    if skipped > 0 {
        note(notes, format!("{skipped} shape(s) that are not a plain box, ellipse or diamond are not written"));
    }
    nodes
}

/// A container or list written as a graph cluster: its shape (not a node of its own) and the nodes it holds, also through
/// nested containers or lists.
struct Cluster {
    root: String,
    root_at: Option<usize>,
    label: String,
    members: Vec<usize>,
}

/// The top-level containers and lists of a page with the nodes they hold, the node indices that are cluster roots (not nodes
/// of their own), and whether a nested container or list was flattened into its outer cluster.
fn clusters(page_value: &Value, nodes: &[Node]) -> (Vec<Cluster>, std::collections::HashSet<usize>, bool) {
    let records: &[Value] = page_value["containers"].as_array().map_or(&[][..], Vec::as_slice);
    let mut held: std::collections::HashMap<String, Vec<String>> = Default::default();
    let mut is_root: std::collections::HashSet<String> = Default::default();
    for record in records {
        let Some(root) = record["visioId"].as_str() else { continue };
        is_root.insert(root.to_string());
        let list = held.entry(root.to_string()).or_default();
        for key in ["members", "items"] {
            for id in record[key].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !list.iter().any(|known| known == id) {
                    list.push(id.to_string());
                }
            }
        }
    }
    let node_at: std::collections::HashMap<String, usize> = nodes.iter().enumerate().map(|(at, node)| (node.shape_id.clone(), at)).collect();
    let mut skip_roots: std::collections::HashSet<usize> = Default::default();
    let mut out: Vec<Cluster> = Vec::new();
    let mut nested = false;
    for record in records {
        let Some(root) = record["visioId"].as_str() else { continue };
        if is_root.iter().any(|other| other != root && held.get(other).is_some_and(|list| list.iter().any(|id| id == root))) {
            continue;
        }
        let mut members: Vec<usize> = Vec::new();
        let mut seen: Vec<String> = vec![root.to_string()];
        let mut queue: Vec<String> = held.get(root).cloned().unwrap_or_default();
        while let Some(id) = queue.pop() {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id.clone());
            if held.contains_key(&id) {
                nested = true;
                queue.extend(held.get(&id).cloned().unwrap_or_default());
            } else if let Some(&at) = node_at.get(&id) {
                members.push(at);
            }
        }
        members.sort_unstable();
        members.dedup();
        if members.is_empty() {
            continue;
        }
        let root_at = node_at.get(root).copied();
        if let Some(at) = root_at {
            skip_roots.insert(at);
        }
        let label = root_at.map_or_else(String::new, |at| nodes[at].label.trim().to_string());
        out.push(Cluster { root: root.to_string(), root_at, label, members });
    }
    (out, skip_roots, nested)
}

fn direction(nodes: &[Node]) -> bool {
    let (min_x, max_x) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cx), b.max(n.cx)));
    let (min_y, max_y) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cy), b.max(n.cy)));
    (max_x - min_x) > (max_y - min_y) * 1.2
}

fn arrows(c: &Value) -> (bool, bool) {
    let end = c.get("arrowEnd").and_then(Value::as_str).unwrap_or("filled");
    let start = c.get("arrowStart").and_then(Value::as_str).unwrap_or("none");
    (start != "none", end != "none")
}

/// The label escaped for a DOT double-quoted string.
fn dot_text(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\\n")
}

/// The XML text of a value, escaping `&`, `<` and `>`.
fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn has_unwritten_style(v: &Value) -> bool {
    v.get("bold").and_then(Value::as_bool) == Some(true)
        || v.get("italic").and_then(Value::as_bool) == Some(true)
        || v.get("underline").and_then(Value::as_bool) == Some(true)
        || v.get("fontFamily").and_then(Value::as_str).is_some_and(|family| !family.trim().is_empty())
        || v.get("fillOpacity").and_then(Value::as_f64).is_some_and(|opacity| opacity < 0.999)
        || v.get("strokeOpacity").and_then(Value::as_f64).is_some_and(|opacity| opacity < 0.999)
        || v.get("fillGradient").is_some()
        || v.get("fillPattern").is_some()
}

fn style_list(parts: &[&str]) -> String {
    parts.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(",")
}

impl Engine {
    /// Page `page` as Graphviz DOT text (`digraph` with `rankdir`, nodes with their label, shape and look, glued connectors as
    /// directed edges with their label and line look). What is not written is in `notes`.
    pub fn export_dot(&self, page: usize) -> Result<GraphExport, String> {
        let document = self.document().ok_or("no document")?;
        let model = serde_json::to_value(document).map_err(|e| e.to_string())?;
        let page_value = model["pages"].get(page).ok_or("There is no such page to export")?;
        let shapes: &[Value] = page_value["shapes"].as_array().map_or(&[], Vec::as_slice);
        let connectors: &[Value] = page_value["connectors"].as_array().map_or(&[], Vec::as_slice);
        let mut notes: Vec<String> = Vec::new();
        let nodes = collect_nodes(shapes, &mut notes);
        if nodes.is_empty() {
            return Err("the page has no shapes that can be written as DOT nodes".to_string());
        }
        // containers and lists become DOT clusters: their shape is the cluster's label, not a node, and the shapes they
        // hold (through nested ones too) are written inside the subgraph
        let (clusters, skip_roots, nested) = clusters(page_value, &nodes);
        let mut clustered: std::collections::HashSet<usize> = Default::default();
        for cluster in &clusters {
            clustered.extend(cluster.members.iter().copied());
        }
        let mut by_shape: std::collections::HashMap<String, usize> = Default::default();
        for (at, node) in nodes.iter().enumerate() {
            if !skip_roots.contains(&at) {
                by_shape.insert(node.shape_id.clone(), at);
            }
        }
        let mut text = String::from("digraph G {\n");
        text.push_str(&format!("  rankdir={};\n", if direction(&nodes) { "LR" } else { "TB" }));
        let mut unwritten = false;
        let node_line = |at: usize, unwritten: &mut bool| -> String {
            let node = &nodes[at];
            let shape = node.shape;
            let mut attrs: Vec<String> = vec![format!("label=\"{}\"", dot_text(&node.label))];
            let shape_name = match node.kind {
                Kind::Ellipse => "ellipse",
                Kind::Diamond => "diamond",
                _ => "box",
            };
            attrs.push(format!("shape={shape_name}"));
            let fill = text_of(shape, "fill");
            let stroke = text_of(shape, "stroke");
            let dash = match text_of(shape, "strokeStyle") {
                "dashed" => "dashed",
                "dotted" => "dotted",
                _ => "",
            };
            let filled = fill.starts_with('#');
            let rounded_style = if node.rounded { "rounded" } else { "" };
            let style = style_list(&[if filled { "filled" } else { "" }, rounded_style, dash]);
            if !style.is_empty() {
                attrs.push(format!("style=\"{style}\""));
            }
            if filled {
                attrs.push(format!("fillcolor=\"{fill}\""));
            }
            if stroke.starts_with('#') {
                attrs.push(format!("color=\"{stroke}\""));
                if let Some(width) = shape.get("strokeWidth").and_then(Value::as_f64).filter(|width| *width > 0.0) {
                    attrs.push(format!("penwidth={width}"));
                }
            }
            let color = text_of(shape, "textColor");
            if color.starts_with('#') {
                attrs.push(format!("fontcolor=\"{color}\""));
            }
            if let Some(size) = shape.get("fontSize").and_then(Value::as_f64).filter(|size| *size > 0.0) {
                // the model keeps text sizes in pixels; Graphviz counts points (72 per inch against 96 pixels)
                attrs.push(format!("fontsize={:.1}", size * 0.75));
            }
            *unwritten |= has_unwritten_style(shape);
            format!("n{} [{}];\n", at + 1, attrs.join(", "))
        };
        let cluster_id = |root: &str| root.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>();
        for cluster in &clusters {
            text.push_str(&format!("  subgraph cluster_{} {{\n", cluster_id(&cluster.root)));
            if !cluster.label.is_empty() {
                text.push_str(&format!("    label=\"{}\";\n", dot_text(&cluster.label)));
            }
            for &at in &cluster.members {
                text.push_str("    ");
                text.push_str(&node_line(at, &mut unwritten));
            }
            text.push_str("  }\n");
        }
        for at in 0..nodes.len() {
            if clustered.contains(&at) || skip_roots.contains(&at) {
                continue;
            }
            text.push_str("  ");
            text.push_str(&node_line(at, &mut unwritten));
        }
        let mut edges = 0usize;
        let mut loose = 0usize;
        for c in connectors {
            let (Some(&from), Some(&to)) = (by_shape.get(&end_id(c.get("from"))), by_shape.get(&end_id(c.get("to")))) else {
                loose += 1;
                continue;
            };
            let mut attrs: Vec<String> = Vec::new();
            let label = text_of(c, "label").trim();
            if !label.is_empty() {
                attrs.push(format!("label=\"{}\"", dot_text(label)));
            }
            let (start_arrow, end_arrow) = arrows(c);
            match (start_arrow, end_arrow) {
                (true, true) => attrs.push("dir=both".to_string()),
                (false, false) => attrs.push("dir=none".to_string()),
                (true, false) => attrs.push("dir=back".to_string()),
                (false, true) => {}
            }
            let stroke = text_of(c, "stroke");
            if stroke.starts_with('#') {
                attrs.push(format!("color=\"{stroke}\""));
            }
            if let Some(width) = c.get("strokeWidth").and_then(Value::as_f64).filter(|width| *width > 0.0) {
                attrs.push(format!("penwidth={width}"));
            }
            match text_of(c, "strokeStyle") {
                "dashed" => attrs.push("style=dashed".to_string()),
                "dotted" => attrs.push("style=dotted".to_string()),
                _ => {}
            }
            unwritten |= has_unwritten_style(c);
            if attrs.is_empty() {
                text.push_str(&format!("  n{} -> n{};\n", from + 1, to + 1));
            } else {
                text.push_str(&format!("  n{} -> n{} [{}];\n", from + 1, to + 1, attrs.join(", ")));
            }
            edges += 1;
        }
        text.push_str("}\n");
        if loose > 0 {
            note(&mut notes, format!("{loose} connector(s) without two glued shape ends are not written"));
        }
        if unwritten {
            note(&mut notes, "bold, italic, underline, font family, opacity, gradients and patterns are not written".to_string());
        }
        if nested {
            note(&mut notes, "nested containers or lists are written inside their outer cluster".to_string());
        }
        note(&mut notes, "positions are not written: Graphviz stores no layout".to_string());
        Ok(GraphExport { text, nodes: nodes.len() - skip_roots.len(), edges, notes })
    }

    /// Page `page` as GraphML text: nodes with their label and shape (`box`, `rounded`, `ellipse`, `diamond`), glued
    /// connectors as directed edges with their label. What is not written is in `notes`.
    pub fn export_graphml(&self, page: usize) -> Result<GraphExport, String> {
        let document = self.document().ok_or("no document")?;
        let model = serde_json::to_value(document).map_err(|e| e.to_string())?;
        let page_value = model["pages"].get(page).ok_or("There is no such page to export")?;
        let shapes: &[Value] = page_value["shapes"].as_array().map_or(&[], Vec::as_slice);
        let connectors: &[Value] = page_value["connectors"].as_array().map_or(&[], Vec::as_slice);
        let mut notes: Vec<String> = Vec::new();
        let nodes = collect_nodes(shapes, &mut notes);
        if nodes.is_empty() {
            return Err("the page has no shapes that can be written as GraphML nodes".to_string());
        }
        let mut by_shape: std::collections::HashMap<String, usize> = Default::default();
        for (at, node) in nodes.iter().enumerate() {
            by_shape.insert(node.shape_id.clone(), at);
        }
        // containers and lists keep their shape as the node that holds a nested <graph> with the shapes they contain
        let (clusters, skip_roots, nested) = clusters(page_value, &nodes);
        let mut clustered: std::collections::HashSet<usize> = Default::default();
        for cluster in &clusters {
            clustered.extend(cluster.members.iter().copied());
        }
        let shape_name = |node: &Node| match node.kind {
            Kind::Ellipse => "ellipse",
            Kind::Diamond => "diamond",
            _ if node.rounded => "rounded",
            _ => "box",
        };
        let node_xml = |at: usize, indent: &str| -> String {
            format!(
                "{indent}<node id=\"n{}\">\n{indent}  <data key=\"d0\">{}</data>\n{indent}  <data key=\"d1\">{}</data>\n{indent}</node>\n",
                at + 1,
                xml_text(&nodes[at].label),
                shape_name(&nodes[at])
            )
        };
        let mut text = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n  <key id=\"d0\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n  <key id=\"d1\" for=\"node\" attr.name=\"shape\" attr.type=\"string\"/>\n  <key id=\"d2\" for=\"edge\" attr.name=\"label\" attr.type=\"string\"/>\n  <graph id=\"G\" edgedefault=\"directed\">\n",
        );
        for cluster in &clusters {
            let Some(root_at) = cluster.root_at else { continue };
            text.push_str(&format!(
                "    <node id=\"n{}\">\n      <data key=\"d0\">{}</data>\n      <data key=\"d1\">{}</data>\n      <graph id=\"g{}\" edgedefault=\"directed\">\n",
                root_at + 1,
                xml_text(&nodes[root_at].label),
                shape_name(&nodes[root_at]),
                root_at + 1
            ));
            for &at in &cluster.members {
                text.push_str(&node_xml(at, "        "));
            }
            text.push_str("      </graph>\n    </node>\n");
        }
        for at in 0..nodes.len() {
            if clustered.contains(&at) || skip_roots.contains(&at) {
                continue;
            }
            text.push_str(&node_xml(at, "    "));
        }
        let mut edges = 0usize;
        let mut loose = 0usize;
        for c in connectors {
            let (Some(&from), Some(&to)) = (by_shape.get(&end_id(c.get("from"))), by_shape.get(&end_id(c.get("to")))) else {
                loose += 1;
                continue;
            };
            let label = text_of(c, "label").trim();
            if label.is_empty() {
                text.push_str(&format!("    <edge id=\"e{}\" source=\"n{}\" target=\"n{}\"/>\n", edges + 1, from + 1, to + 1));
            } else {
                text.push_str(&format!("    <edge id=\"e{}\" source=\"n{}\" target=\"n{}\">\n      <data key=\"d2\">{}</data>\n    </edge>\n", edges + 1, from + 1, to + 1, xml_text(label)));
            }
            edges += 1;
        }
        text.push_str("  </graph>\n</graphml>\n");
        if loose > 0 {
            note(&mut notes, format!("{loose} connector(s) without two glued shape ends are not written"));
        }
        if nested {
            note(&mut notes, "nested containers or lists are written inside their outer node's graph".to_string());
        }
        note(&mut notes, "positions, colours and styles are not written: GraphML stores them in tool-specific data".to_string());
        Ok(GraphExport { text, nodes: nodes.len(), edges, notes })
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn dot_writes_nodes_edges_and_their_look_with_notes_for_what_it_cannot_say() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let rounded = engine.draw(0, 1, 1.0, 1.0, 3.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{rounded}\nStart"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let diamond = engine.draw(0, 3, 5.0, 1.0, 7.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{diamond}\nOk?"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let line = engine.add_connector(0, &rounded, None, &diamond, None).unwrap();
        engine.edit(0, 8, &format!("{line}\nyes"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.add_connector_between(0, &crate::EndTarget::Glue(rounded.clone(), None), &crate::EndTarget::Free(9.0, 7.0)).unwrap();
        engine.draw(0, 4, 1.0, 5.0, 2.0, 6.0).unwrap(); // a triangle: not written
        let made = engine.export_dot(0).unwrap();
        assert_eq!((made.nodes, made.edges), (2, 1), "{}", made.text);
        assert!(made.text.starts_with("digraph G {\n"), "{}", made.text);
        assert!(made.text.contains("rankdir=LR;"), "{}", made.text);
        assert!(made.text.contains("n1 [label=\"Start\", shape=box"), "{}", made.text);
        assert!(made.text.contains("style=\"filled,rounded\""), "{}", made.text);
        assert!(made.text.contains("n2 [label=\"Ok?\", shape=diamond"), "{}", made.text);
        assert!(made.text.contains("n1 -> n2 [label=\"yes\""), "{}", made.text);
        let said = made.notes.join(" | ");
        assert!(said.contains("not a plain box") && said.contains("without two glued shape ends") && said.contains("positions"), "{said}");
    }

    #[test]
    fn graphml_writes_containers_and_lists_as_nested_graphs() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 5.0, 2.5, 5.8).unwrap();
        engine.edit(0, 8, &format!("{a}\nA"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 0, 1.0, 3.0, 2.5, 3.8).unwrap();
        engine.edit(0, 8, &format!("{b}\nB"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let list = engine.list_create(0, &[a.clone(), b.clone()], 2).unwrap();
        engine.edit(0, 8, &format!("{list}\nGroup"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.draw(0, 0, 7.0, 4.0, 8.5, 4.8).unwrap();
        engine.edit(0, 8, &format!("{c}\nC"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.add_connector(0, &a, None, &c, None).unwrap();
        let made = engine.export_graphml(0).unwrap();
        let nested = made.text.find("<graph id=\"g").expect("a nested graph");
        let close = made.text[nested..].find("</graph>").expect("the nested graph closes") + nested;
        let inner = &made.text[nested..close];
        assert!(inner.contains(">A<") && inner.contains(">B<"), "{inner}");
        assert!(!inner.contains(">C<"), "outside shapes are not in the nested graph");
        assert!(made.text.contains(">Group<") && made.text.contains("<data key=\"d1\">box</data>"), "the list shape is the node that holds the nested graph: {}", made.text);
        // reading it back gives the shapes and connector, the list as a titled frame round what it holds
        let mut again = Engine::default();
        again.new_blank(8.0, 6.0, false, "P").unwrap();
        let imported = again.import_graphml(&made.text, "Back").unwrap();
        assert_eq!((imported.nodes, imported.connectors), (3, 1), "{:?}", imported.losses);
        let shapes = &again.document().unwrap().pages[imported.page].shapes;
        let named = |label: &str| shapes.iter().find(|shape| shape.label == label).expect("a shape with the label");
        let (frame, inside) = (named("Group"), named("A"));
        assert!(frame.w > inside.w && frame.h > inside.h, "the frame holds more than one shape");
    }

    #[test]
    fn dot_writes_containers_and_lists_as_cluster_subgraphs() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 5.0, 2.5, 5.8).unwrap();
        engine.edit(0, 8, &format!("{a}\nA"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 0, 1.0, 3.0, 2.5, 3.8).unwrap();
        engine.edit(0, 8, &format!("{b}\nB"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let list = engine.list_create(0, &[a.clone(), b.clone()], 2).unwrap();
        engine.edit(0, 8, &format!("{list}\nGroup"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.draw(0, 0, 7.0, 4.0, 8.5, 4.8).unwrap();
        engine.edit(0, 8, &format!("{c}\nC"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.add_connector(0, &a, None, &c, None).unwrap();
        let made = engine.export_dot(0).unwrap();
        assert_eq!((made.nodes, made.edges), (3, 1), "the list is a cluster label, not a node: {}", made.text);
        let open = made.text.find("subgraph cluster_").expect("a cluster subgraph");
        let close = made.text[open..].find("  }\n").expect("the cluster closes") + open;
        let cluster = &made.text[open..close];
        assert!(cluster.contains("label=\"Group\""), "{cluster}");
        assert!(cluster.contains("label=\"A\"") && cluster.contains("label=\"B\""), "{cluster}");
        assert!(!cluster.contains("label=\"C\""), "outside shapes are not in the cluster");
        assert!(!made.text.lines().any(|line| line.trim_start().starts_with('n') && line.contains("label=\"Group\"")), "the list shape has no node line of its own: {}", made.text);
        // the DOT reader draws the nodes inside the cluster (the cluster frame itself is reported as not drawn)
        let mut again = Engine::default();
        again.new_blank(8.0, 6.0, false, "P").unwrap();
        let imported = again.import_dot(&made.text, "Back").unwrap();
        assert_eq!((imported.nodes, imported.connectors), (3, 1), "{:?}", imported.losses);
    }

    #[test]
    fn graphml_writes_nodes_shapes_and_edges_and_reads_back() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{a}\nStart & <go>"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 1, 5.0, 1.0, 7.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{b}\nNext"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.draw(0, 3, 3.0, 4.0, 5.0, 5.5).unwrap();
        engine.edit(0, 8, &format!("{c}\nChoose"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let line = engine.add_connector(0, &a, None, &b, None).unwrap();
        engine.edit(0, 8, &format!("{line}\nyes"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let made = engine.export_graphml(0).unwrap();
        assert_eq!((made.nodes, made.edges), (3, 1));
        assert!(made.text.contains("<data key=\"d0\">Start &amp; &lt;go&gt;</data>"), "{}", made.text);
        assert!(made.text.contains("<data key=\"d1\">box</data>") && made.text.contains("<data key=\"d1\">rounded</data>") && made.text.contains("<data key=\"d1\">diamond</data>"), "{}", made.text);
        assert!(made.text.contains("<data key=\"d2\">yes</data>"), "{}", made.text);
        assert!(made.notes.iter().any(|note| note.contains("positions")), "{:?}", made.notes);
        // reading it back gives the same nodes, shapes, labels and edges
        let mut again = Engine::default();
        again.new_blank(8.0, 6.0, false, "P").unwrap();
        let imported = again.import_graphml(&made.text, "Back").unwrap();
        assert_eq!((imported.nodes, imported.connectors), (3, 1), "{:?}", imported.losses);
    }
}
