//! Graphviz DOT text to shapes and connectors on a new page (todo T4-07). Written from the public description of the DOT language (the grammar
//! on graphviz.org); no Graphviz code is used. A subset: `graph` / `digraph`, node statements with `label` and `shape`, edge statements (chains
//! `a -> b -> c`, groups `a -> {b c}`) with `label`, `rankdir`, quoted and unquoted ids, comments. Whatever is read but not drawn is reported in
//! `Import::losses`. The drawing is the layered one of the Mermaid reader (`Engine::draw_flowchart`).
use crate::mermaid::{Edge, Flowchart, Import, Node, Shape, Subgraph, MAX_BYTES, MAX_NODES};
use crate::Engine;
use std::collections::{HashMap, HashSet};

/// The deepest nesting of clusters that is read.
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Id(String),
    Punct(char),
    Arrow,
}

/// The words of an HTML-like label: a line per `<br/>` and per table row, cells apart by a space, every other tag dropped.
fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            rest = &rest[open..];
            break;
        };
        let tag = rest[open + 1..open + close].trim().to_ascii_lowercase();
        let name = tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        if name == "br" || (name == "tr" && tag.starts_with('/')) {
            out.push('\n');
        } else if name == "td" && tag.starts_with('/') {
            out.push(' ');
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    let out = out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&nbsp;", " ").replace("&amp;", "&");
    lines_of(&out)
}

/// The non-empty lines of `text`, their runs of white space as one space.
fn lines_of(text: &str) -> String {
    text.split('\n').map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The fields of a `record` label (`a|{b|<port> c}`) one below the other, without the braces and port names.
fn record_text(label: &str) -> String {
    let mut out = String::new();
    let mut chars = label.chars();
    let mut port = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            '<' => port = true,
            '>' if port => port = false,
            _ if port => {}
            '{' | '}' => {}
            '|' => out.push('\n'),
            other => out.push(other),
        }
    }
    lines_of(&out)
}

fn lex(text: &str) -> Result<Vec<(Tok, usize)>, String> {
    let chars: Vec<char> = text.chars().collect();
    let (mut i, mut line) = (0usize, 1usize);
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '#' && (i == 0 || chars[i - 1] == '\n') || (c == '/' && chars.get(i + 1) == Some(&'/')) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
        } else if c == '"' {
            let start_line = line;
            i += 1;
            let mut value = String::new();
            loop {
                match chars.get(i) {
                    None => return Err(format!("line {start_line}: a quoted text is not closed")),
                    Some('"') => break,
                    Some('\\') if chars.get(i + 1) == Some(&'"') => {
                        value.push('"');
                        i += 2;
                    }
                    // a backslash and a newline continue the text
                    Some('\\') if chars.get(i + 1) == Some(&'\n') => {
                        line += 1;
                        i += 2;
                    }
                    Some('\\') if chars.get(i + 1) == Some(&'n') => {
                        value.push('\n');
                        i += 2;
                    }
                    Some(&other) => {
                        if other == '\n' {
                            line += 1;
                        }
                        value.push(other);
                        i += 1;
                    }
                }
            }
            i += 1;
            out.push((Tok::Id(value), start_line));
        } else if c == '<' {
            // an HTML-like string runs to the `>` that matches this `<`
            let (start_line, start) = (line, i + 1);
            let mut depth = 1usize;
            while depth > 0 {
                i += 1;
                match chars.get(i) {
                    None => return Err(format!("line {start_line}: an HTML label is not closed")),
                    Some('<') => depth += 1,
                    Some('>') => depth -= 1,
                    Some('\n') => line += 1,
                    Some(_) => {}
                }
            }
            // the line breaks of the source are only spaces in HTML
            let inner: String = chars[start..i].iter().map(|&c| if c == '\n' { ' ' } else { c }).collect();
            i += 1;
            out.push((Tok::Id(plain_text(&inner)), start_line));
        } else if c == '-' && matches!(chars.get(i + 1), Some('>') | Some('-')) {
            out.push((Tok::Arrow, line));
            i += 2;
        } else if "{}[];,=:".contains(c) {
            out.push((Tok::Punct(c), line));
            i += 1;
        } else if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' || !c.is_ascii() {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.' || chars[i] == '-' && chars.get(i + 1) != Some(&'>') && chars.get(i + 1) != Some(&'-') || !chars[i].is_ascii()) {
                i += 1;
            }
            if i == start {
                return Err(format!("line {line}: unexpected {c:?}"));
            }
            out.push((Tok::Id(chars[start..i].iter().collect()), line));
        } else {
            return Err(format!("line {line}: unexpected {c:?}"));
        }
    }
    Ok(out)
}

struct Reader {
    toks: Vec<(Tok, usize)>,
    at: usize,
    nodes: Vec<Node>,
    index: HashMap<String, usize>,
    edges: Vec<Edge>,
    losses: Vec<String>,
    direction: String,
    /// The nodes of a `record` shape: their labels are split into fields at the end.
    records: HashSet<usize>,
    /// The clusters, and the ones whose `{ }` is being read (innermost last).
    clusters: Vec<Subgraph>,
    open: Vec<usize>,
}

impl Reader {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at).map(|t| &t.0)
    }
    fn line(&self) -> usize {
        self.toks.get(self.at.min(self.toks.len().saturating_sub(1))).map_or(1, |t| t.1)
    }
    fn lose(&mut self, text: String) {
        if !self.losses.contains(&text) {
            self.losses.push(text);
        }
    }
    fn node(&mut self, id: &str) -> Result<usize, String> {
        if let Some(at) = self.index.get(id) {
            return Ok(*at);
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(format!("more than {MAX_NODES} nodes: draw a smaller part"));
        }
        self.nodes.push(Node { id: id.to_string(), label: id.to_string(), shape: Shape::Rect });
        self.index.insert(id.to_string(), self.nodes.len() - 1);
        Ok(self.nodes.len() - 1)
    }
    /// A node named inside a cluster belongs to it (to the first one, when several name it).
    fn joins(&mut self, node: usize) {
        if let Some(&cluster) = self.open.last() {
            if !self.clusters.iter().any(|c| c.members.contains(&node)) {
                self.clusters[cluster].members.push(node);
            }
        }
    }
    /// `[a=b, c=d]` lists (more than one in a row are joined).
    fn attributes(&mut self) -> Result<Vec<(String, String)>, String> {
        let mut out = Vec::new();
        while self.peek() == Some(&Tok::Punct('[')) {
            self.at += 1;
            loop {
                match self.peek().cloned() {
                    Some(Tok::Punct(']')) => {
                        self.at += 1;
                        break;
                    }
                    Some(Tok::Punct(',' | ';')) => self.at += 1,
                    Some(Tok::Id(key)) => {
                        self.at += 1;
                        if self.peek() == Some(&Tok::Punct('=')) {
                            self.at += 1;
                            match self.peek().cloned() {
                                Some(Tok::Id(value)) => {
                                    self.at += 1;
                                    out.push((key, value));
                                }
                                _ => return Err(format!("line {}: a value is missing after {key}=", self.line())),
                            }
                        } else {
                            out.push((key, "true".to_string()));
                        }
                    }
                    _ => return Err(format!("line {}: a [ ] list is not closed", self.line())),
                }
            }
        }
        Ok(out)
    }
    fn apply(&mut self, node: usize, attrs: &[(String, String)]) {
        for (key, value) in attrs {
            match key.as_str() {
                "label" => self.nodes[node].label = value.replace("\\n", "\n").replace("\\l", "\n").replace("\\r", "\n"),
                "shape" => {
                    if matches!(value.as_str(), "record" | "Mrecord") {
                        self.records.insert(node);
                    } else {
                        self.records.remove(&node);
                    }
                    self.nodes[node].shape = match value.as_str() {
                        "box" | "rect" | "rectangle" | "square" | "plaintext" | "plain" | "none" | "note" | "tab" | "folder" | "box3d" | "component" => Shape::Rect,
                        "ellipse" | "oval" | "circle" | "doublecircle" | "egg" | "point" => Shape::Circle,
                        "diamond" | "Mdiamond" => Shape::Diamond,
                        "Mrecord" | "record" | "roundedbox" => Shape::Round,
                        other => {
                            let note = format!("the shape {other} is drawn as a box");
                            self.lose(note);
                            Shape::Rect
                        }
                    }
                }
                "style" if value.contains("rounded") => self.nodes[node].shape = Shape::Round,
                "color" | "fillcolor" | "fontname" | "fontsize" | "fontcolor" | "penwidth" | "width" | "height" | "fixedsize" | "style" | "peripheries" | "margin" => {
                    self.lose("colours, fonts, sizes and line styles are not read".to_string());
                }
                _ => {}
            }
        }
    }
    /// A node name, or `{ a b c }` (a group), or a subgraph, as the list of nodes it stands for.
    fn endpoint(&mut self) -> Result<Vec<usize>, String> {
        match self.peek().cloned() {
            Some(Tok::Id(word)) if word == "subgraph" => {
                self.at += 1;
                let mut cluster = false;
                if let Some(Tok::Id(name)) = self.peek() {
                    // Graphviz frames only the subgraphs whose name starts with "cluster"
                    cluster = name.starts_with("cluster");
                    self.at += 1;
                }
                if self.peek() != Some(&Tok::Punct('{')) {
                    return Ok(Vec::new());
                }
                if !cluster {
                    return self.group();
                }
                if self.open.len() >= MAX_DEPTH {
                    return Err(format!("line {}: clusters are nested more than {MAX_DEPTH} deep", self.line()));
                }
                let at = self.clusters.len();
                let parent = self.open.last().copied();
                self.clusters.push(Subgraph { title: String::new(), parent, members: Vec::new(), children: Vec::new() });
                if let Some(parent) = parent {
                    self.clusters[parent].children.push(at);
                }
                self.open.push(at);
                let members = self.group();
                self.open.pop();
                members
            }
            Some(Tok::Punct('{')) => self.group(),
            Some(Tok::Id(id)) => {
                self.at += 1;
                // a port `a:b:c` is read as the node
                while self.peek() == Some(&Tok::Punct(':')) {
                    self.at += 2;
                    self.lose("ports are not read; the whole node is joined".to_string());
                }
                let node = self.node(&id)?;
                self.joins(node);
                Ok(vec![node])
            }
            _ => Err(format!("line {}: a node name is expected", self.line())),
        }
    }
    fn group(&mut self) -> Result<Vec<usize>, String> {
        self.at += 1; // {
        let mut members = Vec::new();
        loop {
            match self.peek() {
                Some(Tok::Punct('}')) => {
                    self.at += 1;
                    break;
                }
                Some(Tok::Punct(';' | ',')) => self.at += 1,
                None => return Err(format!("line {}: a {{ is not closed", self.line())),
                _ => {
                    // inside a group: statements as at the top, the nodes they name are members
                    let before = self.nodes.len();
                    let named = self.statement()?;
                    members.extend(named);
                    let _ = before;
                }
            }
        }
        members.sort_unstable();
        members.dedup();
        Ok(members)
    }
    /// One statement; returns the nodes it named first (for a group).
    fn statement(&mut self) -> Result<Vec<usize>, String> {
        // `rankdir=LR`, `node [..]`, `edge [..]`, `graph [..]` and other `key=value` lines
        if let Some(Tok::Id(word)) = self.peek().cloned() {
            if matches!(word.as_str(), "node" | "edge" | "graph") && self.toks.get(self.at + 1).map(|t| &t.0) == Some(&Tok::Punct('[')) {
                self.at += 1;
                let attrs = self.attributes()?;
                if word == "graph" {
                    self.graph_attrs(&attrs);
                } else {
                    self.lose(format!("the default settings of `{word}` are not applied"));
                }
                return Ok(Vec::new());
            }
            if self.toks.get(self.at + 1).map(|t| &t.0) == Some(&Tok::Punct('=')) {
                self.at += 2;
                let value = match self.peek().cloned() {
                    Some(Tok::Id(value)) => value,
                    _ => return Err(format!("line {}: a value is missing after {word}=", self.line())),
                };
                self.at += 1;
                self.graph_attrs(&[(word, value)]);
                return Ok(Vec::new());
            }
        }
        let first = self.endpoint()?;
        let mut named = first.clone();
        let mut chain = vec![first];
        while self.peek() == Some(&Tok::Arrow) {
            self.at += 1;
            let next = self.endpoint()?;
            named.extend(next.iter().copied());
            chain.push(next);
        }
        let attrs = self.attributes()?;
        if chain.len() == 1 {
            for node in chain[0].clone() {
                self.apply(node, &attrs);
            }
        } else {
            let label = attrs.iter().find(|(k, _)| k == "label").map(|(_, v)| v.replace("\\n", "\n")).unwrap_or_default();
            for pair in chain.windows(2) {
                for &a in &pair[0] {
                    for &b in &pair[1] {
                        self.edges.push(Edge { from: a, to: b, label: label.clone() });
                    }
                }
            }
            if attrs.iter().any(|(k, _)| matches!(k.as_str(), "dir" | "arrowhead" | "arrowtail" | "style" | "color" | "penwidth")) {
                self.lose("arrow heads, edge colours and line styles are not read".to_string());
            }
        }
        Ok(named)
    }
    fn graph_attrs(&mut self, attrs: &[(String, String)]) {
        for (key, value) in attrs {
            // inside a cluster these belong to it
            if let Some(&cluster) = self.open.last() {
                if key == "label" {
                    self.clusters[cluster].title = value.replace("\\n", "\n");
                }
                continue;
            }
            if key == "rankdir" {
                self.direction = match value.as_str() {
                    "LR" => "LR",
                    "RL" => "RL",
                    "BT" => "BT",
                    _ => "TD",
                }
                .to_string();
            }
        }
    }
}

/// Read DOT text into a diagram.
pub fn parse(text: &str) -> Result<Flowchart, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("the text is larger than {} KB", MAX_BYTES / 1000));
    }
    let head: String = text.trim_start().chars().take(16).collect::<String>().to_lowercase();
    if !["digraph", "graph", "strict", "/*", "//", "#"].iter().any(|start| head.starts_with(start)) {
        return Err("the text does not start with digraph or graph: this is not DOT".to_string());
    }
    let toks = lex(text)?;
    let mut reader = Reader { toks, at: 0, nodes: Vec::new(), index: HashMap::new(), edges: Vec::new(), losses: Vec::new(), direction: "TD".to_string(), clusters: Vec::new(), open: Vec::new(), records: HashSet::new() };
    let mut directed = true;
    if matches!(reader.peek(), Some(Tok::Id(word)) if word == "strict") {
        reader.at += 1;
    }
    match reader.peek().cloned() {
        Some(Tok::Id(word)) if word == "digraph" || word == "graph" => {
            directed = word == "digraph";
            reader.at += 1;
        }
        _ => return Err("the text does not start with digraph or graph: this is not DOT".to_string()),
    }
    if matches!(reader.peek(), Some(Tok::Id(_))) {
        reader.at += 1;
    }
    if reader.peek() != Some(&Tok::Punct('{')) {
        return Err(format!("line {}: a {{ is expected", reader.line()));
    }
    reader.at += 1;
    loop {
        match reader.peek() {
            Some(Tok::Punct('}')) => break,
            Some(Tok::Punct(';' | ',')) => reader.at += 1,
            None => return Err("the graph is not closed with }".to_string()),
            _ => {
                reader.statement()?;
            }
        }
    }
    if reader.nodes.is_empty() {
        return Err("the graph has no nodes".to_string());
    }
    if !directed {
        reader.lose("an undirected graph is drawn with arrows from the first node to the second".to_string());
    }
    for &node in &reader.records {
        // a record without a label of its own shows its name
        if reader.nodes[node].label != reader.nodes[node].id {
            reader.nodes[node].label = record_text(&reader.nodes[node].label);
        }
    }
    let mut chart = Flowchart::from_parts(&reader.direction, reader.nodes, reader.edges, reader.losses);
    chart.subgraphs = reader.clusters;
    Ok(chart)
}

impl Engine {
    /// Draw the DOT graph `text` on a NEW page called `name` (one undo step); what was read but not drawn is in the answer's `losses`.
    pub fn import_dot(&mut self, text: &str, name: &str) -> Result<Import, String> {
        let chart = parse(text)?;
        self.draw_flowchart(&chart, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_edges_labels_shapes_and_direction_are_read() {
        let chart = parse("digraph G {\n rankdir=LR; // across\n a [label=\"Start\" shape=box];\n b [shape=diamond];\n a -> b -> c [label=\"go\"];\n /* x */ c -> {d e}\n}").unwrap();
        assert_eq!(chart.direction(), "LR");
        assert_eq!(chart.node_count(), 5);
        assert_eq!(chart.edge_count(), 2 + 2);
    }

    #[test]
    fn html_and_record_labels_are_read_as_lines_of_text() {
        let chart = parse("digraph { a [label=<<table><tr><td><b>Order</b></td></tr>\n <tr><td>id &amp; total</td></tr></table>>]; b [shape=record, label=\"{Name|<f1> size\\|max}\"]; a -> b [label=<x<br/>y>] }").unwrap();
        assert_eq!(chart.nodes()[0].label, "Order\nid & total");
        assert_eq!(chart.nodes()[1].label, "Name\nsize|max");
        assert_eq!(chart.edges()[0].label, "x\ny");
        assert!(parse("digraph { a [label=<b] }").unwrap_err().contains("not closed"));
    }

    #[test]
    fn clusters_become_titled_frames_and_other_subgraphs_do_not() {
        let chart = parse("digraph { subgraph cluster_a { label=\"Outer\"; x; subgraph cluster_b { graph [label=\"Inner\"]; y } } subgraph same { z; w } x -> z }").unwrap();
        let frames: Vec<_> = chart.subgraphs.iter().map(|s| (s.title.as_str(), s.members.clone(), s.parent)).collect();
        assert_eq!(frames, [("Outer", vec![0], None), ("Inner", vec![1], Some(0))]);
        assert_eq!(chart.node_count(), 4);
    }

    #[test]
    fn what_is_not_drawn_is_reported_and_bad_text_is_refused_with_the_line() {
        let chart = parse("graph { subgraph cluster_0 { a; b } a -- b [color=red]; node [shape=box] }").unwrap();
        let said = chart.losses.join(" | ");
        assert_eq!(chart.subgraphs.len(), 1, "the cluster is a frame");
        for wanted in ["undirected", "colours", "default"] {
            assert!(said.contains(wanted), "{wanted}: {said}");
        }
        assert!(parse("flowchart TD\nA-->B").unwrap_err().contains("not DOT"));
        assert!(parse("digraph { a -> }").unwrap_err().contains("line 1"));
        assert!(parse("digraph { a -> b").unwrap_err().contains("not closed"));
        assert!(parse("digraph { }").unwrap_err().contains("no nodes"));
        assert!(parse("digraph { a [label=\"x }").unwrap_err().contains("not closed"));
    }
}
