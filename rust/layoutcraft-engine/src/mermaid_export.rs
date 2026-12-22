//! A page written as Mermaid flowchart text (todo T2-03: export as Mermaid). The subset is the one the Mermaid reader of
//! `mermaid.rs` draws: shapes as nodes (rectangles, rounded boxes, ellipses, diamonds), glued connectors as arrows with their
//! text, frames as `subgraph ... end`, and node/link styles as `style` / `linkStyle` lines. Whatever cannot be said in that
//! subset is reported in `notes`, never dropped silently.
use serde_json::{json, Value};

use crate::excalidraw_export::{classify, Kind};
use crate::Engine;

/// The result of `Engine::export_mermaid`: the text and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct MermaidExport {
    pub text: String,
    pub nodes: usize,
    pub links: usize,
    pub subgraphs: usize,
    pub notes: Vec<String>,
}

impl MermaidExport {
    pub fn to_json(&self) -> Value {
        json!({"text": self.text, "nodes": self.nodes, "links": self.links, "subgraphs": self.subgraphs, "notes": self.notes})
    }
}

pub(crate) fn text_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn id_string(v: &Value) -> String {
    match v.get("visioId") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => match v.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => "undefined".to_string(),
        },
    }
}

pub(crate) fn end_id(e: Option<&Value>) -> String {
    let raw = match e.and_then(|e| e.get("shapeId")) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    raw.replacen("shape:visio:", "", 1)
}

/// The label in a Mermaid node: quotes become Mermaid's `#quot;`, line breaks `<br/>`.
fn node_text(label: &str) -> String {
    label.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "<br/>").replace('"', "#quot;").trim().to_string()
}

pub(crate) fn note(notes: &mut Vec<String>, text: String) {
    if !notes.contains(&text) {
        notes.push(text);
    }
}

fn num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 { format!("{}", value.round() as i64) } else { format!("{value:.2}").trim_end_matches('0').trim_end_matches('.').to_string() }
}

/// The kind of a node, or None for a shape that is not a plain closed outline.
pub(crate) fn node_kind(shape: &Value) -> Option<Kind> {
    match text_of(shape, "type") {
        "rect" => Some(Kind::Rectangle),
        "custom" => {
            let parts = shape.get("parts").and_then(Value::as_array)?;
            if parts.is_empty() {
                return None;
            }
            let w = shape.get("w").and_then(Value::as_f64).unwrap_or(0.0);
            let h = shape.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            match classify(parts, w, h).0 {
                Kind::Polyline => None,
                kind => Some(kind),
            }
        }
        _ => None,
    }
}

/// The `style` properties of a shape in Mermaid's `key:value` list: fill, line colour, width and dash, text colour and font
/// size. Empty when the shape carries none of them.
fn shape_style(shape: &Value) -> String {
    let mut props: Vec<String> = Vec::new();
    let fill = text_of(shape, "fill");
    if fill == "none" {
        props.push("fill:none".to_string());
    } else if fill.starts_with('#') {
        props.push(format!("fill:{fill}"));
    }
    let stroke = text_of(shape, "stroke");
    if stroke.starts_with('#') {
        props.push(format!("stroke:{stroke}"));
        if let Some(width) = shape.get("strokeWidth").and_then(Value::as_f64).filter(|width| *width > 0.0) {
            props.push(format!("stroke-width:{}px", num(width)));
        }
    }
    match text_of(shape, "strokeStyle") {
        "dashed" => props.push("stroke-dasharray:5 5".to_string()),
        "dotted" => props.push("stroke-dasharray:2 3".to_string()),
        _ => {}
    }
    let color = text_of(shape, "textColor");
    if color.starts_with('#') {
        props.push(format!("color:{color}"));
    }
    if let Some(size) = shape.get("fontSize").and_then(Value::as_f64).filter(|size| *size > 0.0) {
        props.push(format!("font-size:{}px", num(size)));
    }
    props.join(",")
}

/// True when the shape or connector carries a look this writer cannot put in Mermaid's `style` line (bold, italic, underline,
/// font family, opacity, gradients, patterns).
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

fn connector_style(c: &Value) -> String {
    let mut props: Vec<String> = Vec::new();
    let stroke = text_of(c, "stroke");
    if stroke.starts_with('#') {
        props.push(format!("stroke:{stroke}"));
    }
    if let Some(width) = c.get("strokeWidth").and_then(Value::as_f64).filter(|width| *width > 0.0) {
        props.push(format!("stroke-width:{}px", num(width)));
    }
    match text_of(c, "strokeStyle") {
        "dashed" => props.push("stroke-dasharray:5 5".to_string()),
        "dotted" => props.push("stroke-dasharray:2 3".to_string()),
        _ => {}
    }
    props.join(",")
}

/// A shape that can become a Mermaid node (or a subgraph frame), with the look kept for the `style` lines.
struct RawNode {
    shape_index: usize,
    id: String,
    kind: Kind,
    rounded: bool,
    label: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    style: String,
    unwritten_style: bool,
}

struct Node {
    mermaid_id: String,
    text: String,
    open: &'static str,
    close: &'static str,
    cx: f64,
    cy: f64,
    order: usize,
    style: String,
    /// The subgraph frame this node is inside, by index in `frames`.
    parent: Option<usize>,
}

/// A plain rectangle with text, drawn behind other shapes and holding no connector, written as `subgraph ... end`.
struct Frame {
    mermaid_id: String,
    title: String,
    order: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    style: String,
    parent: Option<usize>,
}

enum Item {
    Node(usize),
    Frame(usize),
}

fn emit_item(item: Item, depth: usize, nodes: &[Node], frames: &[Frame], lines: &mut Vec<String>) {
    let pad = "  ".repeat(depth + 1);
    match item {
        Item::Node(index) => {
            let n = &nodes[index];
            lines.push(format!("{pad}{}{}\"{}\"{}", n.mermaid_id, n.open, n.text, n.close));
        }
        Item::Frame(index) => {
            let frame = &frames[index];
            lines.push(format!("{pad}subgraph {}[\"{}\"]", frame.mermaid_id, frame.title));
            let mut children: Vec<(usize, Item)> = nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.parent == Some(index))
                .map(|(at, node)| (node.order, Item::Node(at)))
                .chain(frames.iter().enumerate().filter(|(_, child)| child.parent == Some(index)).map(|(at, child)| (child.order, Item::Frame(at))))
                .collect();
            children.sort_by_key(|(order, _)| *order);
            for (_, child) in children {
                emit_item(child, depth + 1, nodes, frames, lines);
            }
            lines.push(format!("{pad}end"));
        }
    }
}

impl Engine {
    /// Page `page` as Mermaid `flowchart` text: shapes as nodes, glued connectors between them as links, plain boxes with text
    /// that sit behind other shapes and hold no connector as `subgraph ... end` frames, and the fills, lines and text colours
    /// and sizes as `style` / `linkStyle` lines. What is not written is in `notes`.
    pub fn export_mermaid(&self, page: usize) -> Result<MermaidExport, String> {
        let document = self.document().ok_or("no document")?;
        let model = serde_json::to_value(document).map_err(|e| e.to_string())?;
        let page_value = model["pages"].get(page).ok_or("There is no such page to export")?;
        let shapes: &[Value] = page_value["shapes"].as_array().map_or(&[], Vec::as_slice);
        let connectors: &[Value] = page_value["connectors"].as_array().map_or(&[], Vec::as_slice);

        let mut notes: Vec<String> = Vec::new();
        let mut skipped_shapes = 0usize;
        let mut raw: Vec<RawNode> = Vec::new();
        let mut seen_ids: Vec<String> = Vec::new();
        let mut unwritten_node_style = false;
        for (shape_index, shape) in shapes.iter().enumerate() {
            if shape.get("layerHidden").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(kind) = node_kind(shape) else {
                skipped_shapes += 1;
                continue;
            };
            let id = id_string(shape);
            if seen_ids.contains(&id) {
                continue;
            }
            seen_ids.push(id.clone());
            let rounded = shape.get("rounding").and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
            let (x, y, w, h) = (
                shape.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("w").and_then(Value::as_f64).unwrap_or(0.0),
                shape.get("h").and_then(Value::as_f64).unwrap_or(0.0),
            );
            unwritten_node_style |= has_unwritten_style(shape);
            raw.push(RawNode {
                shape_index,
                id,
                kind,
                rounded,
                label: text_of(shape, "label").to_string(),
                x,
                y,
                w,
                h,
                style: shape_style(shape),
                unwritten_style: has_unwritten_style(shape),
            });
        }
        if raw.is_empty() {
            return Err("the page has no shapes that can be written as Mermaid nodes".to_string());
        }
        if skipped_shapes > 0 {
            note(&mut notes, format!("{skipped_shapes} shape(s) that are not a plain box, ellipse or diamond are not written"));
        }

        // shapes a connector is glued to: they are nodes, never subgraph frames
        let glued: Vec<String> = connectors.iter().flat_map(|c| [end_id(c.get("from")), end_id(c.get("to"))]).filter(|id| !id.is_empty()).collect();
        let inside = |frame: &RawNode, cx: f64, cy: f64| cx > frame.x && cx < frame.x + frame.w && cy > frame.y && cy < frame.y + frame.h;
        // A frame: a plain rectangle with text, holding no connector, drawn before at least one other shape whose centre it holds.
        let is_frame: Vec<bool> = raw
            .iter()
            .enumerate()
            .map(|(at, shape)| {
                shape.kind == Kind::Rectangle
                    && !shape.label.trim().is_empty()
                    && !glued.contains(&shape.id)
                    && raw.iter().enumerate().any(|(other_at, other)| other_at != at && other.shape_index > shape.shape_index && inside(shape, other.x + other.w / 2.0, other.y + other.h / 2.0))
            })
            .collect();

        let mut nodes: Vec<Node> = Vec::new();
        let mut frames: Vec<Frame> = Vec::new();
        let mut by_shape: std::collections::HashMap<String, usize> = Default::default();
        for (at, shape) in raw.iter().enumerate() {
            if is_frame[at] {
                frames.push(Frame { mermaid_id: format!("s{}", frames.len() + 1), title: node_text(&shape.label), order: shape.shape_index, x: shape.x, y: shape.y, w: shape.w, h: shape.h, style: shape.style.clone(), parent: None });
            } else {
                let (open, close) = match shape.kind {
                    Kind::Ellipse => ("((", "))"),
                    Kind::Diamond => ("{", "}"),
                    Kind::Rectangle if shape.rounded => ("(", ")"),
                    _ => ("[", "]"),
                };
                by_shape.insert(shape.id.clone(), nodes.len());
                nodes.push(Node {
                    mermaid_id: format!("n{}", nodes.len() + 1),
                    text: node_text(&shape.label),
                    open,
                    close,
                    cx: shape.x + shape.w / 2.0,
                    cy: shape.y + shape.h / 2.0,
                    order: shape.shape_index,
                    style: shape.style.clone(),
                    parent: None,
                });
            }
        }
        if nodes.is_empty() {
            return Err("the page has no shapes that can be written as Mermaid nodes".to_string());
        }
        let empty_labels = nodes.iter().filter(|node| node.text.is_empty()).count();
        if empty_labels > 0 {
            note(&mut notes, "a shape without text comes back with its node id as text".to_string());
        }
        if raw.iter().any(|shape| shape.unwritten_style) || unwritten_node_style {
            note(&mut notes, "bold, italic, underline, font family, opacity, gradients and patterns are not written (fill, line colour and width, dash, text colour and size are)".to_string());
        }

        // innermost frame around each node and each frame (a frame around a shape drawn before it is not its frame)
        for node in &mut nodes {
            let mut best: Option<(f64, usize)> = None;
            for (at, frame) in frames.iter().enumerate() {
                if frame.order < node.order && node.cx > frame.x && node.cx < frame.x + frame.w && node.cy > frame.y && node.cy < frame.y + frame.h {
                    let area = frame.w * frame.h;
                    if best.is_none_or(|(smallest, _)| area < smallest) {
                        best = Some((area, at));
                    }
                }
            }
            node.parent = best.map(|(_, at)| at);
        }
        for at in 0..frames.len() {
            let (cx, cy, order) = (frames[at].x + frames[at].w / 2.0, frames[at].y + frames[at].h / 2.0, frames[at].order);
            let mut best: Option<(f64, usize)> = None;
            for (other, frame) in frames.iter().enumerate() {
                if other != at && frame.order < order && cx > frame.x && cx < frame.x + frame.w && cy > frame.y && cy < frame.y + frame.h {
                    let area = frame.w * frame.h;
                    if best.is_none_or(|(smallest, _)| area < smallest) {
                        best = Some((area, other));
                    }
                }
            }
            frames[at].parent = best.map(|(_, other)| other);
        }

        // the direction follows the spread of the nodes: left to right when they lie wider than tall
        let (min_x, max_x) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cx), b.max(n.cx)));
        let (min_y, max_y) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n.cy), b.max(n.cy)));
        let direction = if (max_x - min_x) > (max_y - min_y) * 1.2 { "LR" } else { "TD" };

        let mut lines: Vec<String> = Vec::new();
        let mut top: Vec<(usize, Item)> = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.parent.is_none())
            .map(|(at, node)| (node.order, Item::Node(at)))
            .chain(frames.iter().enumerate().filter(|(_, frame)| frame.parent.is_none()).map(|(at, frame)| (frame.order, Item::Frame(at))))
            .collect();
        top.sort_by_key(|(order, _)| *order);
        for (_, item) in top {
            emit_item(item, 0, &nodes, &frames, &mut lines);
        }
        let mut links = 0usize;
        let mut loose = 0usize;
        let mut link_styles: Vec<String> = Vec::new();
        let mut start_only = 0usize;
        let mut fancy_arrows = 0usize;
        let mut unwritten_link_style = false;
        for c in connectors {
            let (from_key, to_key) = (end_id(c.get("from")), end_id(c.get("to")));
            let (Some(&from), Some(&to)) = (by_shape.get(&from_key), by_shape.get(&to_key)) else {
                loose += 1;
                continue;
            };
            let mut label = node_text(text_of(c, "label"));
            if label.contains('|') {
                label = label.replace('|', "/");
                note(&mut notes, "a | in a link's text is written as /".to_string());
            }
            let arrow_end = c.get("arrowEnd").and_then(Value::as_str).unwrap_or("filled");
            let arrow_start = c.get("arrowStart").and_then(Value::as_str).unwrap_or("none");
            for arrow in [arrow_start, arrow_end] {
                if !matches!(arrow, "none" | "arrow" | "filled") {
                    fancy_arrows += 1;
                }
            }
            let (start_arrow, end_arrow) = (arrow_start != "none", arrow_end != "none");
            let link = match (start_arrow, end_arrow) {
                (true, true) => "<-->",
                (false, true) => "-->",
                (false, false) => "---",
                (true, false) => {
                    start_only += 1;
                    "---"
                }
            };
            if label.is_empty() {
                lines.push(format!("  {} {link} {}", nodes[from].mermaid_id, nodes[to].mermaid_id));
            } else {
                lines.push(format!("  {} {link}|{label}| {}", nodes[from].mermaid_id, nodes[to].mermaid_id));
            }
            let style = connector_style(c);
            if !style.is_empty() {
                link_styles.push(format!("  linkStyle {links} {style}"));
            }
            unwritten_link_style |= has_unwritten_style(c);
            links += 1;
        }
        if loose > 0 {
            note(&mut notes, format!("{loose} connector(s) without two glued shape ends are not written"));
        }
        if start_only > 0 {
            note(&mut notes, format!("{start_only} connector(s) with a start arrowhead and no end arrowhead are written as a plain line"));
        }
        if fancy_arrows > 0 {
            note(&mut notes, format!("{fancy_arrows} arrowhead(s) of a hollow or diamond kind are written as plain arrowheads"));
        }
        if unwritten_link_style {
            note(&mut notes, "connector opacity, gradients and patterns are not written (line colour and width and dash are)".to_string());
        }
        lines.extend(link_styles);
        for node in &nodes {
            if !node.style.is_empty() {
                lines.push(format!("  style {} {}", node.mermaid_id, node.style));
            }
        }
        for frame in &frames {
            if !frame.style.is_empty() {
                lines.push(format!("  style {} {}", frame.mermaid_id, frame.style));
            }
        }
        note(&mut notes, "positions are not written: Mermaid stores no layout".to_string());
        let mut text = format!("flowchart {direction}\n");
        for line in lines {
            text.push_str(&line);
            text.push('\n');
        }
        Ok(MermaidExport { text, nodes: nodes.len(), links, subgraphs: frames.len(), notes })
    }
}

/// A Mermaid `sequenceDiagram` line's text: one line, without what would end it early.
fn sequence_text(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ").replace('#', "#35;").replace(';', "#59;")
}

impl Engine {
    /// The shapes of `page` made from a master whose name starts with one of `names`: (root shape, the sheets it is made of,
    /// which of `names`).
    fn shapes_from_masters(&self, page: usize, names: &[&str]) -> Result<Vec<(String, Vec<String>, usize)>, String> {
        let masters: Vec<Value> = serde_json::from_str(&self.page_masters_json(page)?).map_err(|e| e.to_string())?;
        let editor = layoutcraft_vsdx::groupedit::GroupEditor::open(self.package_ref()?, page).map_err(|e| e.to_string())?;
        let mut found = Vec::new();
        for master in &masters {
            let Some(kind) = names.iter().position(|name| text_of(master, "name").starts_with(name)) else { continue };
            for root in self.shapes_by(page, Some(text_of(master, "id")), None)? {
                let sheets = editor.subtree_ids(&root).map_err(|e| e.to_string())?;
                found.push((root, sheets, kind));
            }
        }
        Ok(found)
    }

    /// Page `page` as Mermaid `classDiagram` text: the shapes made from the Class and Interface masters are the classes (the first
    /// line of a shape's text is its name, each further line a member), and the connectors between them are the relations, by
    /// their arrowheads and dashes. What is left out is in `notes`; an error when the page has no class.
    pub fn export_mermaid_classes(&self, page: usize) -> Result<MermaidExport, String> {
        let document = self.document().ok_or("no document")?;
        let shown = document.pages.get(page).ok_or("There is no such page to export")?;
        let mut found = self.shapes_from_masters(page, &["Class", "Interface"])?;
        if found.is_empty() {
            return Err("the page has no classes: a class diagram is written from shapes made from the Class or Interface shape".to_string());
        }
        let boxes = self.boxes(page);
        let place = |root: &str| boxes.get(root).map_or((0.0, 0.0), |b| (b.1, b.0));
        found.sort_by(|x, y| place(&x.0).0.total_cmp(&place(&y.0).0).then(place(&x.0).1.total_cmp(&place(&y.0).1)));
        let clean = |line: &str| line.trim().replace(['{', '}', '`', '"'], "'");
        let mut lines = vec!["classDiagram".to_string()];
        let mut of_sheet: std::collections::HashMap<String, usize> = Default::default();
        for (at, (_, sheets, kind)) in found.iter().enumerate() {
            let text: Vec<String> = shown.shapes.iter().filter(|shape| shape.visio_id.as_ref().is_some_and(|id| sheets.contains(id))).flat_map(|shape| shape.label.lines().map(clean)).filter(|line| !line.chars().all(|c| matches!(c, '-' | '_' | ' '))).collect();
            let number = at + 1;
            let title = text.first().cloned().unwrap_or_else(|| format!("C{number}"));
            lines.push(format!("  class C{number}[\"{title}\"]"));
            if *kind == 1 {
                lines.push(format!("  <<interface>> C{number}"));
            }
            lines.extend(text.iter().skip(1).map(|member| format!("  C{number} : {member}")));
            for sheet in sheets {
                of_sheet.insert(sheet.clone(), number);
            }
        }
        let model = serde_json::to_value(shown).map_err(|e| e.to_string())?;
        let connectors: &[Value] = model["connectors"].as_array().map_or(&[], Vec::as_slice);
        let (mut links, mut skipped) = (0usize, 0usize);
        for connector in connectors {
            let (Some(from), Some(to)) = (of_sheet.get(&end_id(connector.get("from"))), of_sheet.get(&end_id(connector.get("to")))) else {
                skipped += 1;
                continue;
            };
            let head = |key: &str, left: bool| match connector.get(key).and_then(Value::as_str).unwrap_or("none") {
                "none" => "",
                "hollowTriangle" => if left { "<|" } else { "|>" },
                "hollowDiamond" => "o",
                "filledDiamond" => "*",
                _ => if left { "<" } else { ">" },
            };
            let line = if matches!(text_of(connector, "strokeStyle"), "dashed" | "dotted") { ".." } else { "--" };
            let label = clean(&text_of(connector, "label").replace('\n', " "));
            let label = if label.is_empty() { label } else { format!(" : {label}") };
            lines.push(format!("  C{from} {}{line}{} C{to}{label}", head("arrowStart", true), head("arrowEnd", false)));
            links += 1;
        }
        let mut notes = Vec::new();
        if skipped > 0 {
            note(&mut notes, format!("{skipped} connector(s) that do not join two classes are not written"));
        }
        note(&mut notes, "multiplicities, packages and notes are not written".to_string());
        Ok(MermaidExport { text: lines.join("\n") + "\n", nodes: found.len(), links, subgraphs: 0, notes })
    }

    /// Page `page` as Mermaid `sequenceDiagram` text: the shapes made from a Lifeline or Actor master are the participants (left to
    /// right), and the connectors between them are the messages (top to bottom), a dashed one as a reply. What is left out is in
    /// `notes`; an error when the page has no lifeline.
    pub fn export_mermaid_sequence(&self, page: usize) -> Result<MermaidExport, String> {
        let document = self.document().ok_or("no document")?;
        let shown = document.pages.get(page).ok_or("There is no such page to export")?;
        // (root shape, its sheets, whether it is an actor)
        let mut found = self.shapes_from_masters(page, &["Actor", "Lifeline"])?;
        if found.is_empty() {
            return Err("the page has no lifelines: a sequence diagram is written from shapes made from the Lifeline or Actor shape".to_string());
        }
        let mut boxes = self.boxes(page);
        let left = |boxes: &mut std::collections::BTreeMap<String, (f64, f64, f64, f64)>, root: &str| boxes.get(root).map_or(0.0, |b| b.0);
        found.sort_by(|x, y| left(&mut boxes, &x.0).total_cmp(&left(&mut boxes, &y.0)));
        let mut lines = vec!["sequenceDiagram".to_string()];
        let mut of_sheet: std::collections::HashMap<String, usize> = Default::default();
        for (at, (_, sheets, kind)) in found.iter().enumerate() {
            let actor = *kind == 0;
            let title = shown.shapes.iter().filter(|shape| shape.visio_id.as_ref().is_some_and(|id| sheets.contains(id))).map(|shape| sequence_text(&shape.label)).find(|text| !text.is_empty()).unwrap_or_else(|| format!("P{}", at + 1));
            lines.push(format!("  {} P{} as {title}", if actor { "actor" } else { "participant" }, at + 1));
            for sheet in sheets {
                of_sheet.insert(sheet.clone(), at + 1);
            }
        }
        let model = serde_json::to_value(shown).map_err(|e| e.to_string())?;
        let connectors: &[Value] = model["connectors"].as_array().map_or(&[], Vec::as_slice);
        // (height on the page in scene pixels, downwards; line)
        let mut messages: Vec<(f64, String)> = Vec::new();
        let mut skipped = 0usize;
        for connector in connectors {
            // an end glued to a lifeline is that lifeline; a loose end is the lifeline it stands on, by its place across
            let lifeline = |end: &str| {
                of_sheet.get(&end_id(connector.get(end))).copied().or_else(|| {
                    let x = connector.get(end)?.get("point")?.get("x")?.as_f64()?;
                    found.iter().position(|(root, ..)| boxes.get(root).is_some_and(|b| x >= b.0 && x <= b.2)).map(|at| at + 1)
                })
            };
            let (Some(from), Some(to)) = (lifeline("from"), lifeline("to")) else {
                skipped += 1;
                continue;
            };
            let at = |end: &str| connector.get(end).and_then(|e| e.get("point")).and_then(|p| p.get("y")).and_then(Value::as_f64);
            let height = match (at("from"), at("to")) {
                (Some(a), Some(b)) => (a + b) / 2.0,
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => boxes.get(&id_string(connector)).map_or(0.0, |b| (b.1 + b.3) / 2.0),
            };
            let arrow = if text_of(connector, "strokeStyle") == "dashed" { "-->>" } else { "->>" };
            messages.push((height, format!("  P{from}{arrow}P{to}: {}", sequence_text(text_of(connector, "label")))));
        }
        messages.sort_by(|x, y| x.0.total_cmp(&y.0));
        let links = messages.len();
        lines.extend(messages.into_iter().map(|(_, line)| line));
        let mut notes = Vec::new();
        if skipped > 0 {
            note(&mut notes, format!("{skipped} connector(s) that do not join two lifelines are not written"));
        }
        note(&mut notes, "activations, notes, loops and the difference between kinds of message other than dashed replies are not written".to_string());
        Ok(MermaidExport { text: lines.join("\n") + "\n", nodes: found.len(), links, subgraphs: 0, notes })
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn a_page_writes_nodes_links_and_dirties_into_mermaid_text() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 1, 1.0, 1.0, 3.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{a}\nStart"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 3, 5.0, 1.0, 7.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{b}\n\"Yes\"?"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.add_connector(0, &a, None, &b, None).unwrap();
        engine.edit(0, 8, &format!("{c}\nyes"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let made = engine.export_mermaid(0).unwrap();
        assert_eq!((made.nodes, made.links, made.subgraphs), (2, 1, 0));
        assert!(made.text.starts_with("flowchart LR"), "{}", made.text);
        assert!(made.text.contains("n1(\"Start\")"), "{}", made.text);
        assert!(made.text.contains("n2{\"#quot;Yes#quot;?\"}"), "{}", made.text);
        assert!(made.text.contains("n1 -->|yes| n2"), "{}", made.text);
        assert!(made.text.contains("style n1 fill:#"), "the node fill is a style line: {}", made.text);
        assert!(made.text.contains("linkStyle 0 stroke:#"), "the link line colour is a linkStyle: {}", made.text);
        assert!(made.notes.iter().any(|n| n.contains("positions")), "{:?}", made.notes);
        assert!(engine.export_mermaid(9).is_err());
        let mut empty = Engine::default();
        empty.new_blank(8.0, 6.0, false, "P").unwrap();
        assert!(empty.export_mermaid(0).is_err());
    }

    #[test]
    fn subgraph_frames_become_nested_subgraph_blocks_and_are_not_nodes() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        // an outer frame (drawn first), an inner frame, two nodes inside the inner one and one outside every frame
        let outer = engine.draw(0, 0, 0.5, 0.5, 7.5, 5.5).unwrap();
        engine.edit(0, 8, &format!("{outer}\nOuter"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let inner = engine.draw(0, 0, 1.0, 1.0, 4.0, 3.0).unwrap();
        engine.edit(0, 8, &format!("{inner}\nInner"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let a = engine.draw(0, 0, 1.2, 1.2, 2.0, 1.8).unwrap();
        engine.edit(0, 8, &format!("{a}\nA"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 2, 2.2, 1.2, 3.0, 1.8).unwrap();
        engine.edit(0, 8, &format!("{b}\nB"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let outside = engine.draw(0, 0, 9.0, 6.0, 10.0, 7.0).unwrap();
        engine.edit(0, 8, &format!("{outside}\nC"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.add_connector(0, &a, None, &b, None).unwrap();
        let made = engine.export_mermaid(0).unwrap();
        assert_eq!((made.nodes, made.links, made.subgraphs), (3, 1, 2), "{}", made.text);
        assert!(made.text.contains("subgraph s1[\"Outer\"]"), "{}", made.text);
        assert!(made.text.contains("subgraph s2[\"Inner\"]"), "{}", made.text);
        let outer_at = made.text.find("subgraph s1").unwrap();
        let inner_at = made.text.find("subgraph s2").unwrap();
        let a_at = made.text.find("n1[\"A\"]").unwrap();
        let c_at = made.text.find("n3[\"C\"]").unwrap();
        assert!(outer_at < inner_at && inner_at < a_at, "nested frames wrap their nodes: {}", made.text);
        let ends = made.text.matches("  end").count();
        assert_eq!(ends, 2, "one end per frame: {}", made.text);
        // the exported text reads back as the same two nested subgraphs with the same members
        let chart = crate::mermaid::parse(&made.text).unwrap();
        assert_eq!(chart.subgraphs.len(), 2, "{:?}", chart.subgraphs);
        assert_eq!(chart.subgraphs[0].title, "Outer");
        assert_eq!(chart.subgraphs[1].title, "Inner");
        assert_eq!(chart.subgraphs[0].children, vec![1], "the outer frame holds the inner one");
        assert_eq!(chart.subgraphs[1].parent, Some(0));
        assert_eq!(chart.subgraphs[1].members.len(), 2, "both nodes are in the inner frame");
        assert!(c_at > 0 && !made.text[a_at..c_at].contains("n3"), "{}", made.text);
    }

    #[test]
    fn the_look_is_written_as_style_lines_and_what_cannot_be_is_a_note() {
        let mut engine = Engine::default();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{a}\nA"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        engine.edit(0, 10, &format!("{a}\n{{\"fill\":\"#ff0000\",\"line\":\"#00aa00\",\"textColor\":\"#0000ff\",\"bold\":true}}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{b}\nB"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let c = engine.add_connector(0, &a, None, &b, None).unwrap();
        engine.edit(0, 10, &format!("{c}\n{{\"line\":\"#aa00aa\",\"weight\":2.0}}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let made = engine.export_mermaid(0).unwrap();
        assert!(made.text.contains("style n1 fill:#ff0000,stroke:#00aa00"), "the fill and line colours: {}", made.text);
        assert!(made.text.contains("color:#0000ff"), "the text colour: {}", made.text);
        assert!(made.text.contains("linkStyle 0 stroke:#aa00aa,stroke-width:2px"), "the link's colour and width: {}", made.text);
        assert!(made.notes.iter().any(|note| note.contains("bold")), "bold is reported, not dropped silently: {:?}", made.notes);
    }
}
