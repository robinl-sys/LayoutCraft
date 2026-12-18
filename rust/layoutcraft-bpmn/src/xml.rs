//! A small owned XML tree: what the reader makes of a file and the writer turns back into text.
//!
//! It exists so that everything the BPMN model does not understand (extension elements, attributes of other vocabularies) is kept as it was
//! read and written back. Parsing is bounded (size, node count, depth), refuses a DTD (so no entity tricks) and reads UTF-8, UTF-16 and the two
//! 8-bit encodings BPMN tools still declare (ISO-8859-1 and Windows-1252). Comments and processing instructions are not kept.
use std::collections::BTreeMap;

use crate::Error;

/// The biggest file read (bytes).
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The most nodes a file may have.
pub const MAX_NODES: u32 = 4_000_000;
/// The deepest element nesting accepted (the parser has its own, higher limit).
pub const MAX_DEPTH: usize = 256;
/// The XML Schema instance namespace (`xsi:type`).
/// The namespace of `xml:space`, `xml:lang`: its prefix is fixed and never declared.
pub const XML: &str = "http://www.w3.org/XML/1998/namespace";
pub const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// A qualified name. The prefix is only a hint for writing: two names are equal when namespace and local name are.
#[derive(Clone, Debug)]
pub struct Name {
    pub ns: Option<String>,
    pub local: String,
    pub prefix: Option<String>,
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.ns == other.ns && self.local == other.local
    }
}
impl Eq for Name {}

impl Name {
    /// A name in `ns` (or in no namespace when `ns` is empty).
    pub fn new(ns: &str, local: &str) -> Self {
        Self { ns: if ns.is_empty() { None } else { Some(ns.to_string()) }, local: local.to_string(), prefix: None }
    }
    /// Whether this is `local` in `ns`.
    pub fn is(&self, ns: &str, local: &str) -> bool {
        self.local == local && self.ns.as_deref() == Some(ns)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attr {
    pub name: Name,
    /// The value. For `xsi:type` it is `{namespace}local` when the prefix could be resolved (the writer picks the prefix again).
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: Name,
    pub attrs: Vec<Attr>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(ns: &str, local: &str) -> Self {
        Self { name: Name::new(ns, local), attrs: Vec::new(), children: Vec::new() }
    }
    /// The value of the attribute `local` that is in no namespace.
    pub fn attr(&self, local: &str) -> Option<&str> {
        self.attrs.iter().find(|attr| attr.name.ns.is_none() && attr.name.local == local).map(|attr| attr.value.as_str())
    }
    /// Sets (or adds) the attribute `local` that is in no namespace.
    pub fn set_attr(&mut self, local: &str, value: &str) {
        match self.attrs.iter_mut().find(|attr| attr.name.ns.is_none() && attr.name.local == local) {
            Some(attr) => attr.value = value.to_string(),
            None => self.attrs.push(Attr { name: Name::new("", local), value: value.to_string() }),
        }
    }
    /// The child elements.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| if let Node::Element(element) = node { Some(element) } else { None })
    }
    /// The text of the element: its text children joined.
    pub fn text(&self) -> String {
        self.children.iter().filter_map(|node| if let Node::Text(text) = node { Some(text.as_str()) } else { None }).collect()
    }
    /// A leaf element holding `text` (nothing when `text` is empty).
    pub fn with_text(ns: &str, local: &str, text: &str) -> Self {
        let mut element = Self::new(ns, local);
        if !text.is_empty() {
            element.children.push(Node::Text(text.to_string()));
        }
        element
    }
}

/// Decodes the bytes of an XML file to text: a byte order mark, else the encoding the declaration names (default UTF-8).
pub fn decode(bytes: &[u8]) -> Result<String, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::new(format!("The file is {} MB; at most {} MB are read.", bytes.len() / (1024 * 1024), MAX_BYTES / (1024 * 1024))));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).map_err(|_| Error::new("The file says it is UTF-8 but is not valid UTF-8 text."));
    }
    let utf16 = |rest: &[u8], big: bool| -> Result<String, Error> {
        if !rest.len().is_multiple_of(2) {
            return Err(Error::new("The UTF-16 file ends in the middle of a character."));
        }
        let units = rest.chunks(2).map(|pair| if big { u16::from_be_bytes([pair[0], pair[1]]) } else { u16::from_le_bytes([pair[0], pair[1]]) });
        char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| Error::new("The UTF-16 file has an invalid character."))
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, true);
    }
    let head: String = bytes.iter().take(256).map(|&b| if b.is_ascii() { b as char } else { '?' }).collect();
    let declared = head
        .find("encoding")
        .and_then(|at| {
            let rest = &head[at + "encoding".len()..];
            let rest = rest.trim_start().strip_prefix('=')?.trim_start();
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let inner = &rest[1..];
            inner.find(quote).map(|end| inner[..end].to_string())
        })
        .unwrap_or_else(|| "utf-8".to_string());
    match declared.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" | "us-ascii" | "ascii" => String::from_utf8(bytes.to_vec()).map_err(|_| Error::new("The file says it is UTF-8 but is not valid UTF-8 text.")),
        "iso-8859-1" | "latin1" | "latin-1" | "iso_8859-1" => Ok(bytes.iter().map(|&b| b as char).collect()),
        "windows-1252" | "cp1252" => Ok(bytes.iter().map(|&b| craft_codepage::cp1252(b)).collect()),
        "utf-16" | "utf-16le" | "utf-16be" => Err(Error::new("The file declares UTF-16 but has no byte order mark.")),
        _ => Err(Error::new(format!("The file declares the text encoding \"{declared}\", which is not supported (UTF-8, UTF-16, ISO-8859-1 and Windows-1252 are)."))),
    }
}

/// Parses an XML file. Returns the root element and the namespace declarations of the root (prefix, address; the default namespace has the prefix "").
pub fn parse(bytes: &[u8]) -> Result<(Element, Vec<(String, String)>), Error> {
    let text = decode(bytes)?;
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: MAX_NODES, ..roxmltree::ParsingOptions::default() };
    let document = roxmltree::Document::parse_with_options(&text, options).map_err(|error| match error {
        roxmltree::Error::DtdDetected => Error::new("The file has a DOCTYPE declaration, which is not read (BPMN files have none)."),
        roxmltree::Error::NodesLimitReached => Error::new("The file has too many elements."),
        other => Error::new(format!("The file is not well-formed XML: {other}")),
    })?;
    let root = document.root_element();
    // the declarations of the root, then those of elements below it whose prefix is not taken yet: the writer declares every prefix once, on
    // the root, so a declaration that sat deeper in the source is part of the model from the first reading
    let mut declarations: Vec<(String, String)> = Vec::new();
    for node in std::iter::once(root).chain(root.descendants().filter(|node| node.is_element())) {
        for ns in node.namespaces().filter(|ns| ns.name() != Some("xml")) {
            let prefix = ns.name().unwrap_or("").to_string();
            if !declarations.iter().any(|(known, _)| *known == prefix) {
                declarations.push((prefix, ns.uri().to_string()));
            }
        }
    }
    let tree = convert(root, 0)?;
    // add the prefixes the writer will have to choose for names that are in no declaration of the root (a default namespace redeclared deeper)
    let mut prefixes = Prefixes::new(&declarations);
    prefixes.collect(&tree);
    Ok((tree, prefixes.declarations().to_vec()))
}

fn convert(node: roxmltree::Node, depth: usize) -> Result<Element, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::new(format!("The elements are nested more than {MAX_DEPTH} levels deep.")));
    }
    let tag = node.tag_name();
    let ns = tag.namespace().map(str::to_string);
    let prefix = ns.as_deref().and_then(|uri| node.lookup_prefix(uri)).map(str::to_string);
    let mut element = Element { name: Name { ns, local: tag.name().to_string(), prefix }, attrs: Vec::new(), children: Vec::new() };
    for attr in node.attributes() {
        let ns = attr.namespace().map(str::to_string);
        let prefix = ns.as_deref().and_then(|uri| node.lookup_prefix(uri)).filter(|prefix| !prefix.is_empty()).map(str::to_string);
        let mut value = attr.value().to_string();
        if ns.as_deref() == Some(XSI) && attr.name() == "type" {
            let (prefix_part, local) = value.split_once(':').map_or(("", value.as_str()), |(p, l)| (p, l));
            let uri = if prefix_part.is_empty() { node.lookup_namespace_uri(None) } else { node.lookup_namespace_uri(Some(prefix_part)) };
            if let Some(uri) = uri {
                value = format!("{{{uri}}}{local}");
            }
        }
        element.attrs.push(Attr { name: Name { ns, local: attr.name().to_string(), prefix }, value });
    }
    let has_elements = node.children().any(|child| child.is_element());
    for child in node.children() {
        if child.is_element() {
            element.children.push(Node::Element(convert(child, depth + 1)?));
        } else if child.is_text() {
            let text = child.text().unwrap_or("");
            if !(has_elements && text.trim().is_empty()) && !text.is_empty() {
                element.children.push(Node::Text(text.to_string()));
            }
        }
    }
    Ok(element)
}

/// The prefixes a file is written with: the namespaces of the source first (so QName-valued text keeps its meaning), then new ones in the
/// order they are met.
#[derive(Clone, Debug, Default)]
pub struct Prefixes {
    by_ns: BTreeMap<String, String>,
    used: Vec<String>,
    declared: Vec<(String, String)>,
}

impl Prefixes {
    /// Starts from declarations (prefix, address).
    pub fn new(initial: &[(String, String)]) -> Self {
        let mut prefixes = Self::default();
        for (prefix, uri) in initial {
            if prefixes.used.contains(prefix) || prefix == "xml" || prefix == "xmlns" {
                continue;
            }
            prefixes.used.push(prefix.clone());
            prefixes.by_ns.entry(uri.clone()).or_insert_with(|| prefix.clone());
            prefixes.declared.push((prefix.clone(), uri.clone()));
        }
        prefixes
    }
    /// The prefix for `ns` ("" for the default namespace), choosing one from `hint` when the namespace is new.
    pub fn prefix(&mut self, ns: &str, hint: Option<&str>) -> String {
        if let Some(prefix) = self.by_ns.get(ns) {
            return prefix.clone();
        }
        let valid = |p: &str| !p.is_empty() && p != "xml" && p != "xmlns" && !p.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.');
        let mut chosen = hint.filter(|h| valid(h) && !self.used.iter().any(|u| u == h)).map(str::to_string);
        let mut n = 1;
        while chosen.is_none() {
            let candidate = format!("ns{n}");
            if !self.used.contains(&candidate) {
                chosen = Some(candidate);
            }
            n += 1;
        }
        let prefix = chosen.unwrap_or_default();
        self.used.push(prefix.clone());
        self.by_ns.insert(ns.to_string(), prefix.clone());
        self.declared.push((prefix.clone(), ns.to_string()));
        prefix
    }
    /// Registers every namespace of `element` and below.
    pub fn collect(&mut self, element: &Element) {
        if let Some(ns) = &element.name.ns {
            self.prefix(ns, element.name.prefix.as_deref());
        }
        for attr in &element.attrs {
            if let Some(ns) = attr.name.ns.as_ref().filter(|ns| ns.as_str() != XML) {
                self.prefix(ns, attr.name.prefix.as_deref());
            }
            if attr.name.ns.as_deref() == Some(XSI) && attr.name.local == "type" {
                if let Some((ns, _)) = attr.value.strip_prefix('{').and_then(|rest| rest.split_once('}')) {
                    self.prefix(ns, None);
                }
            }
        }
        for child in element.elements() {
            self.collect(child);
        }
    }
    /// The declarations to write on the root element, in order.
    pub fn declarations(&self) -> &[(String, String)] {
        &self.declared
    }
}

fn escape(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' if attribute => out.push_str("&#9;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => out.push(' '),
            c => out.push(c),
        }
    }
}

fn qualified(prefixes: &mut Prefixes, name: &Name, element: bool) -> String {
    match &name.ns {
        None => name.local.clone(),
        Some(ns) if ns == XML => format!("xml:{}", name.local),
        Some(ns) => {
            let prefix = prefixes.prefix(ns, name.prefix.as_deref());
            if prefix.is_empty() && element {
                name.local.clone()
            } else if prefix.is_empty() {
                // an attribute in a namespace cannot use the default namespace: it needs a real prefix
                let own = prefixes.prefix(&format!("{ns}#attribute"), Some("ns"));
                format!("{own}:{}", name.local)
            } else {
                format!("{prefix}:{}", name.local)
            }
        }
    }
}

/// Writes `element` (and below) with two-space indentation. `declarations` go on this element (the root).
pub fn write(element: &Element, prefixes: &mut Prefixes, depth: usize, out: &mut String, declarations: bool) {
    let indent = "  ".repeat(depth);
    let name = qualified(prefixes, &element.name, true);
    out.push_str(&indent);
    out.push('<');
    out.push_str(&name);
    let mut attrs = Vec::new();
    for attr in &element.attrs {
        let key = qualified(prefixes, &attr.name, false);
        let mut value = attr.value.clone();
        if attr.name.ns.as_deref() == Some(XSI) && attr.name.local == "type" {
            if let Some((ns, local)) = attr.value.strip_prefix('{').and_then(|rest| rest.split_once('}')) {
                let prefix = prefixes.prefix(ns, None);
                value = if prefix.is_empty() { local.to_string() } else { format!("{prefix}:{local}") };
            }
        }
        attrs.push((key, value));
    }
    let mut body = String::new();
    let has_elements = element.children.iter().any(|node| matches!(node, Node::Element(_)));
    for node in &element.children {
        match node {
            Node::Text(text) => escape(text, false, &mut body),
            Node::Element(child) => {
                if !body.is_empty() && !body.ends_with('\n') && !has_elements {
                    body.push('\n');
                }
                write(child, prefixes, depth + 1, &mut body, false);
            }
        }
    }
    if declarations {
        // the declarations are known only after the whole tree is written: the caller passes the finished list through `declare`
        out.push_str("\u{0}DECLARATIONS\u{0}");
    }
    for (key, value) in attrs {
        out.push(' ');
        out.push_str(&key);
        out.push_str("=\"");
        escape(&value, true, out);
        out.push('"');
    }
    if element.children.is_empty() {
        out.push_str("/>\n");
    } else if has_elements {
        out.push_str(">\n");
        out.push_str(&body);
        out.push_str(&indent);
        out.push_str("</");
        out.push_str(&name);
        out.push_str(">\n");
    } else {
        out.push('>');
        out.push_str(&body);
        out.push_str("</");
        out.push_str(&name);
        out.push_str(">\n");
    }
}

/// Writes a whole document: the XML declaration, then `root` with the namespace declarations on it.
pub fn write_document(root: &Element, initial: &[(String, String)]) -> String {
    let mut prefixes = Prefixes::new(initial);
    prefixes.collect(root);
    let mut body = String::new();
    write(root, &mut prefixes, 0, &mut body, true);
    let mut declarations = String::new();
    for (prefix, uri) in prefixes.declarations() {
        declarations.push_str(if prefix.is_empty() { " xmlns=\"" } else { " xmlns:" });
        if !prefix.is_empty() {
            declarations.push_str(prefix);
            declarations.push_str("=\"");
        }
        escape(uri, true, &mut declarations);
        declarations.push('"');
    }
    let body = body.replacen("\u{0}DECLARATIONS\u{0}", &declarations, 1);
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}")
}
