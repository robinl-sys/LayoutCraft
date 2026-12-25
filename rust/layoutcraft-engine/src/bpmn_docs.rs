//! BPMN documentation and typed extended attributes (BP-75 and BP-76, docs/80-bpmn-documentation.md).
//!
//! This module holds the pure part (safe rich text, attribute definitions and values, the attribute exchange format) and, below it,
//! the Engine methods that store documentation and attributes on a drawing. Element documentation is the `BPMN_Documentation` Shape
//! Data row (an HTML subset without line breaks, or plain text); attribute values are rows named by the definition (`BPMN_Attr_<id>`,
//! or the row an imported file already uses). Process documentation and attribute definitions live in the document metadata part
//! (`layoutcraft/bpmn-metadata.json`), carried in the model JSON as `bpmnMetadata`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

pub const MAX_DOC_CHARS: usize = 32_000;
pub const MAX_ATTR_NAME: usize = 120;
pub const MAX_ATTR_DESCRIPTION: usize = 4_000;
pub const MAX_ATTR_OPTIONS: usize = 200;
pub const MAX_ATTR_COLUMNS: usize = 30;
pub const MAX_ATTR_ROWS: usize = 200;
pub const MAX_CELL_CHARS: usize = 4_000;
pub const DOC_ROW: &str = "BPMN_Documentation";
pub const META_NS: &str = "https://layoutcraft.invalid/bpmn/metadata";
pub const META_PREFIX: &str = "lcd";
pub const ATTR_XML_NS: &str = "https://layoutcraft.invalid/bpmn/attributes";

use crate::bpmn_performers::{PerformerDef, PERFORMERS_ROW};

fn is_false(value: &bool) -> bool {
    !*value
}

// -------------------------------------------------------------------------------------------------------------------------------
// Rich text: a safe subset (paragraphs, bullet and numbered lists, bold, italic, underline and http/https/mailto links)
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParagraphKind {
    #[default]
    Paragraph,
    Bullet,
    Numbered,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocRun {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocParagraph {
    #[serde(default)]
    pub kind: ParagraphKind,
    #[serde(default)]
    pub runs: Vec<DocRun>,
}

/// A documentation text: paragraphs of formatted runs. The same structure is used by the editor and by both stored forms (the
/// plain text and the HTML subset).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocText {
    #[serde(default)]
    pub paragraphs: Vec<DocParagraph>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    link: Option<String>,
}

impl DocText {
    pub fn from_plain(text: &str) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut paragraphs = Vec::new();
        for line in text.split('\n') {
            paragraphs.push(DocParagraph { kind: ParagraphKind::Paragraph, runs: if line.is_empty() { Vec::new() } else { vec![DocRun { text: line.to_string(), ..DocRun::default() }] } });
        }
        let mut out = Self { paragraphs };
        out.normalize();
        out
    }

    /// Parse the HTML subset (or plain text with no tags). Lenient mode strips unsupported markup and drops unsafe links; strict mode
    /// refuses an unsafe link and control characters.
    pub fn from_html(input: &str) -> Self {
        parse_rich(input, false).unwrap_or_default()
    }

    pub fn from_html_strict(input: &str) -> Result<Self, String> {
        parse_rich(input, true)
    }

    pub fn is_empty(&self) -> bool {
        self.paragraphs.iter().all(|paragraph| paragraph.runs.iter().all(|run| run.text.trim().is_empty()))
    }

    pub fn char_count(&self) -> usize {
        self.paragraphs.iter().flat_map(|paragraph| paragraph.runs.iter()).map(|run| run.text.chars().count()).sum()
    }

    pub fn plain_text(&self) -> String {
        let mut number = 0usize;
        let mut lines = Vec::new();
        for paragraph in &self.paragraphs {
            let text: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
            match paragraph.kind {
                ParagraphKind::Paragraph => {
                    number = 0;
                    lines.push(text);
                }
                ParagraphKind::Bullet => {
                    number = 0;
                    lines.push(format!("• {text}"));
                }
                ParagraphKind::Numbered => {
                    number += 1;
                    lines.push(format!("{number}. {text}"));
                }
            }
        }
        lines.join("\n")
    }

    pub fn to_html(&self) -> String {
        let mut out = String::new();
        let mut open_list: Option<ParagraphKind> = None;
        let close_list = |out: &mut String, list: &mut Option<ParagraphKind>| {
            if let Some(kind) = list.take() {
                out.push_str(if kind == ParagraphKind::Bullet { "</ul>" } else { "</ol>" });
            }
        };
        for paragraph in &self.paragraphs {
            if paragraph.runs.iter().all(|run| run.text.is_empty()) && paragraph.kind == ParagraphKind::Paragraph {
                if open_list.is_some() {
                    close_list(&mut out, &mut open_list);
                    out.push_str("<p></p>");
                } else {
                    out.push_str("<p></p>");
                }
                continue;
            }
            let list = matches!(paragraph.kind, ParagraphKind::Bullet | ParagraphKind::Numbered);
            if list {
                if open_list != Some(paragraph.kind) {
                    close_list(&mut out, &mut open_list);
                    out.push_str(if paragraph.kind == ParagraphKind::Bullet { "<ul>" } else { "<ol>" });
                    open_list = Some(paragraph.kind);
                }
                out.push_str("<li>");
            } else {
                close_list(&mut out, &mut open_list);
                out.push_str("<p>");
            }
            for run in &paragraph.runs {
                if run.text.is_empty() {
                    continue;
                }
                let mut text = escape_html(&run.text);
                if let Some(link) = run.link.as_deref().filter(|link| safe_link(link).is_some()) {
                    text = format!("<a href=\"{}\">{text}</a>", escape_attr(link));
                }
                if run.underline {
                    text = format!("<u>{text}</u>");
                }
                if run.italic {
                    text = format!("<em>{text}</em>");
                }
                if run.bold {
                    text = format!("<strong>{text}</strong>");
                }
                out.push_str(&text);
            }
            out.push_str(if list { "</li>" } else { "</p>" });
        }
        close_list(&mut out, &mut open_list);
        out
    }

    fn normalize(&mut self) {
        let mut paragraphs: Vec<DocParagraph> = Vec::new();
        for paragraph in std::mem::take(&mut self.paragraphs) {
            let mut runs: Vec<DocRun> = Vec::new();
            for mut run in paragraph.runs {
                if run.text.is_empty() {
                    continue;
                }
                if let Some(last) = runs.last_mut().filter(|last| last.bold == run.bold && last.italic == run.italic && last.underline == run.underline && last.link == run.link) {
                    last.text.push_str(&run.text);
                } else {
                    run.link = run.link.filter(|link| safe_link(link).is_some());
                    runs.push(run);
                }
            }
            // trim blank characters at the paragraph ends (the HTML subset collapses whitespace, as a browser does)
            while let Some(first) = runs.first_mut() {
                let trimmed = first.text.trim_start_matches([' ', '\t']).to_string();
                if trimmed.is_empty() {
                    runs.remove(0);
                } else {
                    first.text = trimmed;
                    break;
                }
            }
            while let Some(last) = runs.last_mut() {
                let trimmed = last.text.trim_end_matches([' ', '\t']).to_string();
                if trimmed.is_empty() {
                    runs.pop();
                } else {
                    last.text = trimmed;
                    break;
                }
            }
            if runs.is_empty() && paragraph.kind == ParagraphKind::Paragraph {
                // keep an internal blank line only between non-empty paragraphs
                if !paragraphs.is_empty() && paragraphs.last().is_some_and(|last| !last.runs.is_empty()) {
                    paragraphs.push(DocParagraph { kind: paragraph.kind, runs });
                }
            } else if !runs.is_empty() {
                paragraphs.push(DocParagraph { kind: paragraph.kind, runs });
            }
        }
        while paragraphs.last().is_some_and(|last| last.runs.is_empty()) {
            paragraphs.pop();
        }
        self.paragraphs = paragraphs;
    }
}

/// A link we will make clickable or accept in the HTML subset: http, https or mailto, with no control character or whitespace.
pub fn safe_link(link: &str) -> Option<String> {
    let trimmed = link.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn escape_attr(text: &str) -> String {
    escape_html(text).replace('"', "&quot;").replace('\'', "&#39;")
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(end) = after.find(';').filter(|end| *end <= 12) else {
            out.push('&');
            rest = &rest[at + 1..];
            continue;
        };
        let name = &after[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "uuml" => Some('ü'),
            "Uuml" => Some('Ü'),
            "ouml" => Some('ö'),
            "Ouml" => Some('Ö'),
            "auml" => Some('ä'),
            "Auml" => Some('Ä'),
            "szlig" => Some('ß'),
            "eacute" => Some('é'),
            "egrave" => Some('è'),
            "agrave" => Some('à'),
            "ccedil" => Some('ç'),
            "ntilde" => Some('ñ'),
            "oacute" => Some('ó'),
            "aacute" => Some('á'),
            "iacute" => Some('í'),
            "uacute" => Some('ú'),
            "copy" => Some('©'),
            "reg" => Some('®'),
            "mdash" => Some('—'),
            "ndash" => Some('–'),
            "hellip" => Some('…'),
            _ => None,
        };
        let decoded = decoded.or_else(|| {
            let number = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).and_then(|hex| u32::from_str_radix(hex, 16).ok()).or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse::<u32>().ok()))?;
            char::from_u32(number).filter(|c| *c != '\0')
        });
        match decoded {
            Some(ch) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

struct Tag {
    name: String,
    closing: bool,
    self_closing: bool,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

fn parse_tag(inner: &str) -> Tag {
    let inner = inner.trim();
    if let Some(rest) = inner.strip_prefix('!') {
        return Tag { name: format!("!{rest}"), closing: false, self_closing: true, attrs: Vec::new() };
    }
    let closing = inner.starts_with('/');
    let body = inner.trim_start_matches('/').trim_start();
    let mut chars = body.char_indices();
    let name_end = chars.find(|(_, c)| c.is_whitespace() || *c == '/' || *c == '>').map_or(body.len(), |(at, _)| at);
    let name = body[..name_end].to_ascii_lowercase();
    let rest = body[name_end..].trim_end();
    let self_closing = rest.ends_with('/');
    let rest = rest.trim_end_matches('/').trim();
    let mut attrs = Vec::new();
    let mut rest = rest;
    while !rest.is_empty() {
        let rest_start = rest.trim_start();
        if rest_start.is_empty() {
            break;
        }
        let key_end = rest_start.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest_start.len());
        let key = rest_start[..key_end].to_ascii_lowercase();
        rest = rest_start[key_end..].trim_start();
        let value = if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'');
            match quote {
                Some(quote) => {
                    let body = &after[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    rest = body.get(end + 1..).unwrap_or("");
                    decode_entities(&body[..end])
                }
                None => {
                    let end = after.find(char::is_whitespace).unwrap_or(after.len());
                    rest = &after[end..];
                    decode_entities(&after[..end])
                }
            }
        } else {
            String::new()
        };
        if !key.is_empty() {
            attrs.push((key, value));
        }
    }
    Tag { name, closing, self_closing, attrs }
}

fn style_from(tag: &Tag, base: &InlineStyle, strict: bool) -> Result<InlineStyle, String> {
    let mut style = base.clone();
    match tag.name.as_str() {
        "b" | "strong" => style.bold = true,
        "i" | "em" => style.italic = true,
        "u" | "ins" => style.underline = true,
        "a" => {
            if let Some(href) = tag.attr("href") {
                match safe_link(href) {
                    Some(link) => style.link = Some(link),
                    None => {
                        if strict {
                            return Err(format!("the link \"{href}\" is not allowed (only http, https and mailto links are)"));
                        }
                        style.link = None;
                    }
                }
            }
        }
        "span" => {
            if let Some(css) = tag.attr("style") {
                for part in css.split(';') {
                    let Some((key, value)) = part.split_once(':') else { continue };
                    let (key, value) = (key.trim().to_ascii_lowercase(), value.trim().to_ascii_lowercase());
                    match (key.as_str(), value.as_str()) {
                        ("font-weight", "bold") | ("font-weight", "600") | ("font-weight", "700") | ("font-weight", "800") | ("font-weight", "900") => style.bold = true,
                        ("font-style", "italic") | ("font-style", "oblique") => style.italic = true,
                        ("text-decoration", value) if value.contains("underline") => style.underline = true,
                        _ => {}
                    }
                }
            }
        }
        _ => {}
    }
    Ok(style)
}

struct RichBuilder {
    paragraphs: Vec<DocParagraph>,
    runs: Vec<DocRun>,
    kind: ParagraphKind,
    style: InlineStyle,
    stack: Vec<InlineStyle>,
    list_stack: Vec<ParagraphKind>,
    error: Option<String>,
    strict: bool,
}

impl RichBuilder {
    fn flush(&mut self, force: bool) {
        if self.runs.is_empty() && !force {
            return;
        }
        self.paragraphs.push(DocParagraph { kind: self.kind, runs: std::mem::take(&mut self.runs) });
    }

    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let decoded = decode_entities(text);
        let text = decoded.as_str();
        let mut collapsed = String::with_capacity(text.len());
        let mut last_space = false;
        for ch in text.chars() {
            if ch == '\u{a0}' || ch.is_whitespace() {
                if !last_space {
                    collapsed.push(' ');
                    last_space = true;
                }
            } else {
                collapsed.push(ch);
                last_space = false;
            }
        }
        if collapsed.is_empty() {
            return;
        }
        let run = DocRun { text: collapsed, bold: self.style.bold, italic: self.style.italic, underline: self.style.underline, link: self.style.link.clone() };
        if let Some(last) = self.runs.last_mut().filter(|last| last.bold == run.bold && last.italic == run.italic && last.underline == run.underline && last.link == run.link) {
            last.text.push_str(&run.text);
        } else {
            self.runs.push(run);
        }
    }

    fn handle(&mut self, tag: &Tag) {
        if tag.name.starts_with('!') {
            return;
        }
        let block = matches!(tag.name.as_str(), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "ul" | "ol" | "br" | "tr" | "td" | "th" | "table" | "thead" | "tbody");
        let inline = matches!(tag.name.as_str(), "b" | "strong" | "i" | "em" | "u" | "ins" | "a" | "span");
        if tag.closing {
            match tag.name.as_str() {
                "li" => self.flush(true),
                "ul" | "ol" => {
                    self.flush(false);
                    self.list_stack.pop();
                    self.kind = ParagraphKind::Paragraph;
                }
                "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    self.flush(false);
                    self.kind = ParagraphKind::Paragraph;
                }
                _ if inline => {
                    if let Some(previous) = self.stack.pop() {
                        self.style = previous;
                    } else {
                        self.style = InlineStyle::default();
                    }
                }
                _ => {}
            }
            return;
        }
        match tag.name.as_str() {
            "br" => {
                self.flush(true);
            }
            "ul" | "ol" => {
                self.flush(false);
                let list = if tag.name == "ul" { ParagraphKind::Bullet } else { ParagraphKind::Numbered };
                self.list_stack.push(list);
                self.kind = list;
            }
            "li" => {
                self.flush(false);
                self.kind = self.list_stack.last().copied().unwrap_or(ParagraphKind::Bullet);
            }
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush(false);
                self.kind = ParagraphKind::Paragraph;
            }
            "tr" => {
                self.flush(false);
            }
            "td" | "th" => {
                self.flush(false);
                self.push_text(" ");
            }
            _ if inline && !tag.self_closing => {
                self.stack.push(self.style.clone());
                match style_from(tag, &self.style, self.strict) {
                    Ok(style) => self.style = style,
                    Err(error) => {
                        if self.error.is_none() {
                            self.error = Some(error);
                        }
                    }
                }
            }
            _ if block => {}
            _ => {}
        }
    }
}

fn parse_rich(input: &str, strict: bool) -> Result<DocText, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.chars().count() > MAX_DOC_CHARS {
        return Err(format!("the documentation is {} characters long; at most {MAX_DOC_CHARS} are allowed", normalized.chars().count()));
    }
    if let Some(bad) = normalized.chars().find(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(format!("the documentation has the control character U+{:04X}", u32::from(bad)));
    }
    let mut builder = RichBuilder { paragraphs: Vec::new(), runs: Vec::new(), kind: ParagraphKind::Paragraph, style: InlineStyle::default(), stack: Vec::new(), list_stack: Vec::new(), error: None, strict };
    let mut rest = normalized.as_str();
    while let Some(at) = rest.find('<') {
        let before = &rest[..at];
        if !before.is_empty() {
            builder.push_text(&before);
        }
        let after = &rest[at + 1..];
        if after.starts_with("!--") {
            match after.find("-->") {
                Some(end) => rest = &after[end + 3..],
                None => {
                    rest = "";
                }
            }
            continue;
        }
        // a '<' that does not open a tag (for example "a < b") is text
        let looks_tag = after.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?');
        let Some(end) = after.find('>') else {
            builder.push_text(&rest[at..]);
            rest = "";
            break;
        };
        if !looks_tag {
            builder.push_text("<");
            rest = &rest[at + 1..];
            continue;
        }
        let inner = &after[..end];
        let lower = inner.to_ascii_lowercase();
        // script and style content is never shown
        if !lower.starts_with('/') && (lower.starts_with("script") || lower.starts_with("style")) {
            let close = format!("</{}", if lower.starts_with("script") { "script" } else { "style" });
            let tail = &rest[at..];
            let lower_tail = tail.to_ascii_lowercase();
            if let Some(found) = lower_tail.find(&close) {
                if let Some(close_end) = tail[found..].find('>') {
                    rest = &tail[found + close_end + 1..];
                    continue;
                }
            }
            rest = "";
            break;
        }
        let tag = parse_tag(inner);
        builder.handle(&tag);
        rest = &after[end + 1..];
    }
    if !rest.is_empty() {
        builder.push_text(rest);
    }
    builder.flush(false);
    if let Some(error) = builder.error {
        if strict {
            return Err(error);
        }
    }
    let mut doc = DocText { paragraphs: builder.paragraphs };
    doc.normalize();
    Ok(doc)
}

/// The stored form of a documentation text: no line breaks (a Shape Data row value keeps them badly), HTML for formatted or
/// multi-line text, plain text for one unformatted line.
pub fn documentation_storage(input: &str, format: &str) -> Result<String, String> {
    let format = format.trim().to_ascii_lowercase();
    if !matches!(format.as_str(), "plain" | "text" | "html" | "rich") {
        return Err(format!("format must be \"plain\" or \"html\", not {format}"));
    }
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.chars().count() > MAX_DOC_CHARS {
        return Err(format!("the documentation is {} characters long; at most {MAX_DOC_CHARS} are allowed", normalized.chars().count()));
    }
    if let Some(bad) = normalized.chars().find(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(format!("the documentation has the control character U+{:04X}", u32::from(bad)));
    }
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if format == "html" || format == "rich" {
        let doc = DocText::from_html_strict(trimmed)?;
        let html = doc.to_html();
        if html.chars().count() > MAX_DOC_CHARS {
            return Err(format!("the documentation is longer than {MAX_DOC_CHARS} characters once formatted"));
        }
        return Ok(html);
    }
    if !trimmed.contains('\n') && !trimmed.contains('\t') {
        return Ok(trimmed.to_string());
    }
    Ok(DocText::from_plain(trimmed).to_html())
}

/// Stored form of documentation read from a file: preserved as it is when it is one safe line, otherwise parsed into the HTML subset.
pub fn documentation_storage_imported(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let no_breaks = !trimmed.contains('\n') && !trimmed.contains('\t');
    let clean = trimmed.chars().count() <= MAX_DOC_CHARS && !trimmed.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'));
    if no_breaks && clean {
        return trimmed.to_string();
    }
    let doc = DocText::from_html(trimmed);
    doc.to_html().chars().take(MAX_DOC_CHARS).collect()
}

/// Whether a stored text was written as our HTML subset (or Bizagi's HTML) rather than as plain text that may contain a
/// literal angle bracket such as `<doc>`.
pub fn looks_like_html(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["<p>", "<p ", "<div", "<br", "<strong", "<b>", "<b ", "<em", "<i>", "<i ", "<u>", "<u ", "<ul", "<ol", "<li", "<a ", "<span", "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<table", "<tr", "<td"]
        .iter()
        .any(|tag| lower.contains(tag))
}

fn stored_doc(stored: &str) -> DocText {
    if looks_like_html(stored) {
        DocText::from_html(stored)
    } else {
        DocText::from_plain(stored)
    }
}

/// Safe HTML for a stored documentation value (for the process documentation page), and its plain text for the tables.
pub fn render_documentation_html(stored: &str) -> String {
    if stored.trim().is_empty() {
        return String::new();
    }
    stored_doc(stored).to_html()
}

pub fn documentation_plain(stored: &str) -> String {
    if stored.trim().is_empty() {
        return String::new();
    }
    stored_doc(stored).plain_text()
}

// -------------------------------------------------------------------------------------------------------------------------------
// Typed extended attributes: definitions, values and their exchange
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AttrType {
    #[default]
    Text,
    LongText,
    Number,
    Date,
    Choice,
    MultiChoice,
    Url,
    File,
    Table,
}

impl AttrType {
    pub fn as_str(self) -> &'static str {
        match self {
            AttrType::Text => "text",
            AttrType::LongText => "longText",
            AttrType::Number => "number",
            AttrType::Date => "date",
            AttrType::Choice => "choice",
            AttrType::MultiChoice => "multiChoice",
            AttrType::Url => "url",
            AttrType::File => "file",
            AttrType::Table => "table",
        }
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let key = text.trim().to_ascii_lowercase().replace(['_', '-', ' '], "");
        Ok(match key.as_str() {
            "text" | "textbox" | "string" => AttrType::Text,
            "longtext" | "textarea" => AttrType::LongText,
            "number" | "numeric" | "integer" | "int" | "double" | "float" | "decimal" | "currency" => AttrType::Number,
            "date" | "datetime" => AttrType::Date,
            "choice" | "combo" | "radio" | "singleselection" | "select" => AttrType::Choice,
            "multichoice" | "multipleselection" | "checkbox" | "checkboxes" => AttrType::MultiChoice,
            "url" | "link" | "uri" => AttrType::Url,
            "file" | "filelinked" | "fileembedded" | "filelink" => AttrType::File,
            "table" | "grid" => AttrType::Table,
            other => return Err(format!("unknown attribute type \"{other}\" (text, longText, number, date, choice, multiChoice, url, file or table)")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColumnType {
    #[default]
    Text,
    Number,
    Date,
    Choice,
}

impl ColumnType {
    pub fn as_str(self) -> &'static str {
        match self {
            ColumnType::Text => "text",
            ColumnType::Number => "number",
            ColumnType::Date => "date",
            ColumnType::Choice => "choice",
        }
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let key = text.trim().to_ascii_lowercase().replace(['_', '-', ' '], "");
        Ok(match key.as_str() {
            "text" | "textbox" | "string" | "longtext" | "textarea" => ColumnType::Text,
            "number" | "numeric" | "integer" | "int" | "double" | "float" | "decimal" | "currency" => ColumnType::Number,
            "date" | "datetime" => ColumnType::Date,
            "choice" | "combo" | "radio" | "singleselection" | "select" => ColumnType::Choice,
            other => return Err(format!("unknown table column type \"{other}\" (text, number, date or choice)")),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AttrColumn {
    pub name: String,
    #[serde(default)]
    pub kind: ColumnType,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AttributeDef {
    pub id: String,
    pub name: String,
    /// The Shape Data row that holds the value on a shape or connector. Generated as `BPMN_Attr_<id>` for new attributes;
    /// an imported file keeps the row it wrote.
    pub row: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(rename = "type", default)]
    pub kind: AttrType,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<AttrColumn>,
    /// Element type selectors: a BPMN local name (task, userTask, sequenceFlow, ...) or a group (`anyTask`, `anyActivity`,
    /// `anyEvent`, `anyGateway`, `anyFlow`, `anyData`, `anyArtifact`, `pool`, `lane`, `all`).
    #[serde(default)]
    pub applies_to: Vec<String>,
}

pub const SELECTORS: [&str; 10] = ["anyTask", "anyActivity", "anyEvent", "anyGateway", "anyFlow", "anyData", "anyArtifact", "pool", "lane", "all"];
pub const CONCRETE_TYPES: [&str; 35] = [
    "task", "userTask", "serviceTask", "sendTask", "receiveTask", "manualTask", "scriptTask", "businessRuleTask", "subProcess", "adHocSubProcess", "transaction", "callActivity",
    "startEvent", "endEvent", "intermediateCatchEvent", "intermediateThrowEvent", "boundaryEvent", "exclusiveGateway", "inclusiveGateway", "parallelGateway", "eventBasedGateway", "complexGateway",
    "sequenceFlow", "messageFlow", "association", "dataAssociation", "dataObject", "dataObjectReference", "dataStoreReference", "textAnnotation", "group", "participant", "lane", "process", "collaboration",
];

pub fn selector_matches(selector: &str, kind: &str) -> bool {
    match selector {
        "all" => true,
        "anyTask" => matches!(kind, "task" | "userTask" | "serviceTask" | "sendTask" | "receiveTask" | "manualTask" | "scriptTask" | "businessRuleTask"),
        "anyActivity" => matches!(kind, "task" | "userTask" | "serviceTask" | "sendTask" | "receiveTask" | "manualTask" | "scriptTask" | "businessRuleTask" | "subProcess" | "adHocSubProcess" | "transaction" | "callActivity"),
        "anyEvent" => matches!(kind, "startEvent" | "endEvent" | "intermediateCatchEvent" | "intermediateThrowEvent" | "boundaryEvent"),
        "anyGateway" => matches!(kind, "exclusiveGateway" | "inclusiveGateway" | "parallelGateway" | "eventBasedGateway" | "complexGateway"),
        "anyFlow" => matches!(kind, "sequenceFlow" | "messageFlow" | "association" | "dataAssociation"),
        "anyData" => matches!(kind, "dataObject" | "dataObjectReference" | "dataStoreReference"),
        "anyArtifact" => matches!(kind, "textAnnotation" | "group" | "association"),
        "pool" => kind == "participant",
        "lane" => kind == "lane",
        other => other == kind,
    }
}

pub fn valid_selector(selector: &str) -> bool {
    SELECTORS.contains(&selector) || CONCRETE_TYPES.contains(&selector)
}

impl AttributeDef {
    pub fn applies_to(&self, kind: &str) -> bool {
        self.applies_to.iter().any(|selector| selector_matches(selector, kind))
    }

    pub fn validate(&self) -> Result<(), String> {
        layoutcraft_vsdx::writer::valid_data_name(&self.id).then_some(()).ok_or_else(|| "the attribute id must be letters, digits and underscore, not starting with a digit, at most 64 characters".to_string())?;
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_ATTR_NAME {
            return Err(format!("the attribute name must be 1 to {MAX_ATTR_NAME} characters"));
        }
        if name.chars().any(char::is_control) {
            return Err("the attribute name has a control character".to_string());
        }
        if !layoutcraft_vsdx::writer::valid_data_name(&self.row) {
            return Err(format!("the attribute's row name \"{}\" is not a valid Shape Data row name", self.row));
        }
        if reserved_row(&self.row) {
            return Err(format!("the row name \"{}\" is reserved for BPMN details", self.row));
        }
        if self.description.chars().count() > MAX_ATTR_DESCRIPTION || self.description.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
            return Err(format!("the description may have at most {MAX_ATTR_DESCRIPTION} characters and no control characters"));
        }
        if self.applies_to.is_empty() {
            return Err("an attribute needs at least one element type (appliesTo)".to_string());
        }
        for selector in &self.applies_to {
            if !valid_selector(selector) {
                return Err(format!("unknown element type \"{selector}\" in appliesTo"));
            }
        }
        let validate_options = |options: &[String], what: &str| -> Result<(), String> {
            if options.is_empty() {
                return Err(format!("{what} needs at least one option"));
            }
            if options.len() > MAX_ATTR_OPTIONS {
                return Err(format!("{what} has more than {MAX_ATTR_OPTIONS} options"));
            }
            let mut seen = BTreeSet::new();
            for option in options {
                let trimmed = option.trim();
                if trimmed.is_empty() || trimmed.chars().count() > 200 || trimmed.chars().any(char::is_control) {
                    return Err(format!("{what} has an empty, too long or control-character option"));
                }
                if !seen.insert(trimmed.to_string()) {
                    return Err(format!("{what} repeats the option \"{trimmed}\""));
                }
            }
            Ok(())
        };
        match self.kind {
            AttrType::Choice | AttrType::MultiChoice => {
                validate_options(&self.options, "a choice attribute")?;
                if !self.columns.is_empty() || self.min.is_some() || self.max.is_some() {
                    return Err("only a number or table attribute has a range or columns".to_string());
                }
            }
            AttrType::Number => {
                if !self.options.is_empty() || !self.columns.is_empty() {
                    return Err("only a choice or table attribute has options or columns".to_string());
                }
                if let Some(min) = self.min {
                    if !min.is_finite() {
                        return Err("the minimum must be a number".to_string());
                    }
                }
                if let Some(max) = self.max {
                    if !max.is_finite() {
                        return Err("the maximum must be a number".to_string());
                    }
                }
                if let (Some(min), Some(max)) = (self.min, self.max) {
                    if min > max {
                        return Err("the minimum is larger than the maximum".to_string());
                    }
                }
            }
            AttrType::Table => {
                if !self.options.is_empty() || self.min.is_some() || self.max.is_some() {
                    return Err("only a number or choice attribute has a range or options".to_string());
                }
                if self.columns.is_empty() || self.columns.len() > MAX_ATTR_COLUMNS {
                    return Err(format!("a table attribute needs 1 to {MAX_ATTR_COLUMNS} columns"));
                }
                let mut names = BTreeSet::new();
                for column in &self.columns {
                    let column_name = column.name.trim();
                    if column_name.is_empty() || column_name.chars().count() > MAX_ATTR_NAME || column_name.chars().any(char::is_control) {
                        return Err(format!("a table column needs a name of 1 to {MAX_ATTR_NAME} characters"));
                    }
                    if !names.insert(column_name.to_ascii_lowercase()) {
                        return Err(format!("two table columns are named \"{column_name}\""));
                    }
                    if column.kind == ColumnType::Choice {
                        validate_options(&column.options, &format!("the column \"{column_name}\""))?;
                    } else if !column.options.is_empty() {
                        return Err(format!("the column \"{column_name}\" is not a choice column and cannot have options"));
                    }
                }
            }
            AttrType::Text | AttrType::LongText | AttrType::Date | AttrType::Url | AttrType::File => {
                if !self.options.is_empty() || !self.columns.is_empty() || self.min.is_some() || self.max.is_some() {
                    return Err("this attribute type has no options, columns or range".to_string());
                }
            }
        }
        Ok(())
    }
}

pub fn reserved_row(row: &str) -> bool {
    matches!(
        row,
        "BPMN_Id" | "BPMN_Type" | "BPMN_LabelOf" | "BPMN_ProcessId" | "BPMN_Condition" | "BPMN_Default" | "BPMN_Timer" | "BPMN_TimerKind" | "BPMN_Ref" | "BPMN_Calls" | DOC_ROW | PERFORMERS_ROW
    ) || row.starts_with("SIM_")
}

fn valid_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 || !parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (parts[0].parse::<i32>(), parts[1].parse::<u32>(), parts[2].parse::<u32>()) else { return false };
    if !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(month - 1) as usize];
    day <= days
}

pub(crate) fn number_text(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn plain_text_check(text: &str, what: &str, allow_breaks: bool, max: usize) -> Result<String, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.chars().count() > max {
        return Err(format!("{what} is longer than {max} characters"));
    }
    if let Some(bad) = text.chars().find(|c| c.is_control() && !(allow_breaks && matches!(c, '\n' | '\t'))) {
        return Err(format!("{what} has the control character U+{:04X}", u32::from(bad)));
    }
    Ok(text)
}

/// Validate a value for `def` and return the string stored in its Shape Data row. `Null`, an empty string and an empty list mean
/// "no value" and store an empty string.
pub fn validate_attribute_value(def: &AttributeDef, value: &Value) -> Result<String, String> {
    let as_text = |value: &Value| -> Result<String, String> {
        match value {
            Value::Null => Ok(String::new()),
            Value::String(text) => Ok(text.clone()),
            Value::Number(number) => Ok(number.to_string()),
            Value::Bool(flag) => Ok(flag.to_string()),
            _ => Err(format!("the value of \"{}\" must be text or a simple value", def.name)),
        }
    };
    match def.kind {
        AttrType::Text => {
            let text = as_text(value)?;
            let text = plain_text_check(&text, &format!("the value of \"{}\"", def.name), false, MAX_CELL_CHARS)?;
            let text = text.trim().to_string();
            if text.chars().count() > MAX_CELL_CHARS {
                return Err(format!("the value of \"{}\" is too long", def.name));
            }
            Ok(text)
        }
        AttrType::LongText => {
            let text = as_text(value)?;
            if text.trim().is_empty() {
                return Ok(String::new());
            }
            let stored = documentation_storage(&text, if text.contains('<') { "html" } else { "plain" }).map_err(|error| format!("the value of \"{}\": {error}", def.name))?;
            Ok(stored)
        }
        AttrType::Number => match value {
            Value::Null => Ok(String::new()),
            _ => {
                let text = as_text(value)?;
                let text = text.trim();
                if text.is_empty() {
                    return Ok(String::new());
                }
                let number: f64 = text.parse().map_err(|_| format!("the value of \"{}\" (\"{text}\") is not a number", def.name))?;
                if !number.is_finite() {
                    return Err(format!("the value of \"{}\" is not a finite number", def.name));
                }
                if let Some(min) = def.min {
                    if number < min {
                        return Err(format!("the value of \"{}\" ({text}) is below the minimum {min}", def.name));
                    }
                }
                if let Some(max) = def.max {
                    if number > max {
                        return Err(format!("the value of \"{}\" ({text}) is above the maximum {max}", def.name));
                    }
                }
                Ok(number_text(number))
            }
        },
        AttrType::Date => {
            let text = as_text(value)?;
            let text = text.trim();
            if text.is_empty() {
                return Ok(String::new());
            }
            if !valid_date(text) {
                return Err(format!("the value of \"{}\" (\"{text}\") is not a date (YYYY-MM-DD)", def.name));
            }
            Ok(text.to_string())
        }
        AttrType::Choice => {
            let text = as_text(value)?;
            let text = text.trim();
            if text.is_empty() {
                return Ok(String::new());
            }
            if !def.options.iter().any(|option| option.trim() == text) {
                return Err(format!("the value \"{text}\" of \"{}\" is not one of its options ({})", def.name, def.options.join(", ")));
            }
            Ok(text.to_string())
        }
        AttrType::MultiChoice => {
            let chosen: Vec<String> = match value {
                Value::Null => Vec::new(),
                Value::Array(list) => list.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| format!("the values of \"{}\" must be text", def.name))).collect::<Result<_, _>>()?,
                Value::String(text) if text.trim().is_empty() => Vec::new(),
                Value::String(text) => text.split(';').map(|part| part.trim().to_string()).filter(|part| !part.is_empty()).collect(),
                _ => return Err(format!("the value of \"{}\" must be a list of option names", def.name)),
            };
            let mut seen = BTreeSet::new();
            for item in &chosen {
                if !def.options.iter().any(|option| option.trim() == item) {
                    return Err(format!("the value \"{item}\" of \"{}\" is not one of its options ({})", def.name, def.options.join(", ")));
                }
                if !seen.insert(item.clone()) {
                    return Err(format!("the value \"{item}\" of \"{}\" is chosen twice", def.name));
                }
            }
            if chosen.is_empty() {
                Ok(String::new())
            } else {
                Ok(Value::Array(chosen.into_iter().map(Value::String).collect()).to_string())
            }
        }
        AttrType::Url => {
            let text = as_text(value)?;
            let text = text.trim();
            if text.is_empty() {
                return Ok(String::new());
            }
            safe_link(text).ok_or_else(|| format!("the value \"{text}\" of \"{}\" is not an http, https or mailto link", def.name))
        }
        AttrType::File => {
            let text = as_text(value)?;
            let text = plain_text_check(&text, &format!("the value of \"{}\"", def.name), false, 1024)?;
            Ok(text.trim().to_string())
        }
        AttrType::Table => {
            let rows: Vec<Value> = match value {
                Value::Null => Vec::new(),
                Value::Array(rows) => rows.clone(),
                Value::String(text) if text.trim().is_empty() => Vec::new(),
                Value::String(text) => serde_json::from_str(text).map_err(|_| format!("the value of \"{}\" is not a table (a list of rows)", def.name))?,
                _ => return Err(format!("the value of \"{}\" must be a list of rows", def.name)),
            };
            if rows.len() > MAX_ATTR_ROWS {
                return Err(format!("the table \"{}\" has more than {MAX_ATTR_ROWS} rows", def.name));
            }
            let mut out = Vec::new();
            for (index, row) in rows.iter().enumerate() {
                let object = row.as_object().ok_or_else(|| format!("row {} of \"{}\" is not an object with the column names", index + 1, def.name))?;
                for key in object.keys() {
                    if !def.columns.iter().any(|column| column.name.trim() == key) {
                        return Err(format!("row {} of \"{}\" has the unknown column \"{key}\"", index + 1, def.name));
                    }
                }
                // Sorted keys keep the stored JSON text the same whether or not another crate in the build enables
                // serde_json's preserve_order feature (layoutcraft-mcp does), which would otherwise keep column order.
                let mut clean = BTreeMap::new();
                for column in &def.columns {
                    let raw = object.get(column.name.trim()).cloned().unwrap_or(Value::Null);
                    let cell = match raw {
                        Value::Null => String::new(),
                        Value::String(text) => text,
                        Value::Number(number) => number.to_string(),
                        _ => return Err(format!("cell \"{}\" in row {} of \"{}\" must be text or empty", column.name, index + 1, def.name)),
                    };
                    let cell = plain_text_check(&cell, &format!("cell \"{}\" in row {} of \"{}\"", column.name, index + 1, def.name), false, MAX_CELL_CHARS)?;
                    let cell = cell.trim().to_string();
                    let canonical = match column.kind {
                        ColumnType::Text => cell,
                        ColumnType::Number => {
                            if cell.is_empty() {
                                String::new()
                            } else {
                                let number: f64 = cell.parse().map_err(|_| format!("cell \"{}\" in row {} of \"{}\" is not a number", column.name, index + 1, def.name))?;
                                if !number.is_finite() {
                                    return Err(format!("cell \"{}\" in row {} of \"{}\" is not a finite number", column.name, index + 1, def.name));
                                }
                                number_text(number)
                            }
                        }
                        ColumnType::Date => {
                            if cell.is_empty() || valid_date(&cell) {
                                cell
                            } else {
                                return Err(format!("cell \"{}\" in row {} of \"{}\" is not a date (YYYY-MM-DD)", column.name, index + 1, def.name));
                            }
                        }
                        ColumnType::Choice => {
                            if cell.is_empty() || column.options.iter().any(|option| option.trim() == cell) {
                                cell
                            } else {
                                return Err(format!("cell \"{}\" in row {} of \"{}\" (\"{cell}\") is not one of the column's options", column.name, index + 1, def.name));
                            }
                        }
                    };
                    clean.insert(column.name.trim().to_string(), Value::String(canonical));
                }
                // keep every row even when it is empty (a row of empty cells)
                out.push(Value::Object(clean.into_iter().collect()));
            }
            if out.is_empty() {
                Ok(String::new())
            } else {
                Ok(Value::Array(out).to_string())
            }
        }
    }
}

/// A stored value as plain text for the documentation tables.
pub fn attribute_plain_text(def: &AttributeDef, stored: &str) -> String {
    if stored.trim().is_empty() {
        return String::new();
    }
    match def.kind {
        AttrType::LongText => documentation_plain(stored),
        AttrType::MultiChoice => serde_json::from_str::<Vec<String>>(stored).map(|items| items.join(", ")).unwrap_or_else(|_| stored.to_string()),
        AttrType::Table => serde_json::from_str::<Vec<Value>>(stored).map(|rows| {
            rows.iter()
                .map(|row| def.columns.iter().filter_map(|column| Some(format!("{}: {}", column.name.trim(), row.get(column.name.trim())?.as_str().unwrap_or("")))).collect::<Vec<_>>().join("; "))
                .collect::<Vec<_>>()
                .join("\n")
        }).unwrap_or_else(|_| stored.to_string()),
        _ => stored.to_string(),
    }
}

/// A stored value as safe HTML for the process documentation page.
pub fn attribute_html(def: &AttributeDef, stored: &str) -> String {
    if stored.trim().is_empty() {
        return String::new();
    }
    match def.kind {
        AttrType::LongText => render_documentation_html(stored),
        AttrType::Url => match safe_link(stored) {
            Some(link) => format!("<a href=\"{}\">{}</a>", escape_attr(&link), escape_html(&link)),
            None => escape_html(stored),
        },
        AttrType::MultiChoice => escape_html(&attribute_plain_text(def, stored)),
        AttrType::Table => {
            let rows: Vec<Value> = serde_json::from_str(stored).unwrap_or_default();
            let mut out = String::from("<table><thead><tr>");
            for column in &def.columns {
                out.push_str(&format!("<th>{}</th>", escape_html(column.name.trim())));
            }
            out.push_str("</tr></thead><tbody>");
            for row in rows {
                out.push_str("<tr>");
                for column in &def.columns {
                    let cell = row.get(column.name.trim()).and_then(Value::as_str).unwrap_or("");
                    out.push_str(&format!("<td>{}</td>", escape_html(cell)));
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table>");
            out
        }
        _ => escape_html(stored),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeSchema {
    #[serde(default)]
    pub attributes: Vec<AttributeDef>,
}

impl AttributeSchema {
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut rows = BTreeSet::new();
        for def in &self.attributes {
            def.validate()?;
            if !ids.insert(def.id.clone()) {
                return Err(format!("the attribute id \"{}\" is used twice", def.id));
            }
            let lower = def.name.trim().to_ascii_lowercase();
            if !names.insert(lower.clone()) {
                return Err(format!("two attributes are named \"{}\"", def.name.trim()));
            }
            if !rows.insert(def.row.clone()) {
                return Err(format!("two attributes use the Shape Data row \"{}\"", def.row));
            }
        }
        Ok(())
    }

    pub fn find(&self, key: &str) -> Option<&AttributeDef> {
        self.attributes.iter().find(|def| def.id == key || def.name.eq_ignore_ascii_case(key) || def.row == key)
    }

    fn fresh_id(&self) -> String {
        for number in 1..100_000 {
            let id = format!("attr_{number}");
            if !self.attributes.iter().any(|def| def.id == id) {
                return id;
            }
        }
        "attr".to_string()
    }

    fn fresh_row(&self, id: &str) -> String {
        let base = format!("BPMN_Attr_{id}");
        if !reserved_row(&base) && !self.attributes.iter().any(|def| def.row == base) {
            return base;
        }
        for number in 2..100_000 {
            let row = format!("{base}_{number}");
            if !reserved_row(&row) && !self.attributes.iter().any(|def| def.row == row) {
                return row;
            }
        }
        base
    }

    /// Add or update a definition from JSON (`id` updates; without `id` a new one is added). Returns the stored definition.
    pub fn define(&mut self, value: &Value) -> Result<AttributeDef, String> {
        let input = value.as_object().ok_or("an attribute definition must be a JSON object")?;
        let existing_at = input.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()).and_then(|id| self.attributes.iter().position(|def| def.id == id));
        let mut def = match existing_at {
            Some(at) => self.attributes[at].clone(),
            None => {
                let id = self.fresh_id();
                let row = self.fresh_row(&id);
                AttributeDef { id, row, kind: AttrType::Text, applies_to: Vec::new(), ..AttributeDef::default() }
            }
        };
        if let Some(name) = input.get("name").and_then(Value::as_str) {
            def.name = name.trim().to_string();
        }
        if let Some(description) = input.get("description").and_then(Value::as_str) {
            def.description = description.to_string();
        }
        if let Some(kind) = input.get("type") {
            let text = kind.as_str().ok_or("the attribute type must be a string")?;
            def.kind = AttrType::parse(text)?;
        }
        let list = |key: &str| -> Result<Option<Vec<String>>, String> {
            match input.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Array(items)) => items.iter().map(|item| item.as_str().map(|s| s.trim().to_string()).ok_or_else(|| format!("{key} must be a list of strings"))).collect::<Result<Vec<_>, _>>().map(Some),
                Some(Value::String(text)) if text.trim().is_empty() => Ok(Some(Vec::new())),
                Some(Value::String(text)) => Ok(Some(text.split('\n').map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect())),
                _ => Err(format!("{key} must be a list of strings")),
            }
        };
        if let Some(options) = list("options")? {
            def.options = options;
        }
        if let Some(applies) = list("appliesTo")? {
            def.applies_to = applies;
        }
        if let Some(columns) = input.get("columns").filter(|v| !v.is_null()) {
            let array = columns.as_array().ok_or("columns must be a list")?;
            let mut parsed = Vec::new();
            for column in array {
                let object = column.as_object().ok_or("each column must be an object with name and type")?;
                let name = object.get("name").and_then(Value::as_str).ok_or("each column needs a name")?.trim().to_string();
                let kind = object.get("type").and_then(Value::as_str).map(ColumnType::parse).transpose()?.unwrap_or(ColumnType::Text);
                let options = match object.get("options") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(items)) => items.iter().map(|item| item.as_str().map(|s| s.trim().to_string()).ok_or("column options must be strings")).collect::<Result<Vec<_>, _>>()?,
                    Some(Value::String(text)) => text.split('\n').map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect(),
                    _ => return Err("column options must be a list of strings".to_string()),
                };
                parsed.push(AttrColumn { name, kind, options });
            }
            def.columns = parsed;
        }
        if let Some(min) = input.get("min") {
            def.min = if min.is_null() { None } else { Some(min.as_f64().filter(|v| v.is_finite()).ok_or("min must be a number")?) };
        }
        if let Some(max) = input.get("max") {
            def.max = if max.is_null() { None } else { Some(max.as_f64().filter(|v| v.is_finite()).ok_or("max must be a number")?) };
        }
        def.validate()?;
        if self.attributes.iter().enumerate().any(|(at, other)| Some(at) != existing_at && other.name.trim().eq_ignore_ascii_case(def.name.trim())) {
            return Err(format!("an attribute named \"{}\" already exists", def.name.trim()));
        }
        if self.attributes.iter().enumerate().any(|(at, other)| Some(at) != existing_at && other.row == def.row) {
            return Err(format!("the Shape Data row \"{}\" is already used by another attribute", def.row));
        }
        match existing_at {
            Some(at) => self.attributes[at] = def.clone(),
            None => self.attributes.push(def.clone()),
        }
        Ok(def)
    }

    pub fn remove(&mut self, key: &str) -> Result<AttributeDef, String> {
        let at = self.attributes.iter().position(|def| def.id == key || def.name.eq_ignore_ascii_case(key)).ok_or_else(|| format!("no attribute \"{key}\""))?;
        Ok(self.attributes.remove(at))
    }

    pub fn move_def(&mut self, key: &str, delta: i32) -> Result<(), String> {
        let at = self.attributes.iter().position(|def| def.id == key || def.name.eq_ignore_ascii_case(key)).ok_or_else(|| format!("no attribute \"{key}\""))?;
        let to = at as i64 + i64::from(delta);
        if to < 0 || to >= self.attributes.len() as i64 || delta == 0 {
            return Ok(());
        }
        let def = self.attributes.remove(at);
        self.attributes.insert(to as usize, def);
        Ok(())
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str(&format!("<layoutcraftAttributes version=\"1\" xmlns=\"{ATTR_XML_NS}\">"));
        for def in &self.attributes {
            out.push_str(&format!("<attribute id=\"{}\" name=\"{}\" type=\"{}\" row=\"{}\"", escape_attr(&def.id), escape_attr(def.name.trim()), def.kind.as_str(), escape_attr(&def.row)));
            if let Some(min) = def.min {
                out.push_str(&format!(" min=\"{}\"", number_text(min)));
            }
            if let Some(max) = def.max {
                out.push_str(&format!(" max=\"{}\"", number_text(max)));
            }
            out.push('>');
            if !def.description.is_empty() {
                out.push_str(&format!("<description>{}</description>", escape_html(&def.description)));
            }
            if !def.options.is_empty() {
                out.push_str("<options>");
                for option in &def.options {
                    out.push_str(&format!("<option>{}</option>", escape_html(option.trim())));
                }
                out.push_str("</options>");
            }
            if !def.columns.is_empty() {
                out.push_str("<columns>");
                for column in &def.columns {
                    out.push_str(&format!("<column name=\"{}\" type=\"{}\"", escape_attr(column.name.trim()), column.kind.as_str()));
                    if column.options.is_empty() {
                        out.push_str("/>");
                    } else {
                        out.push('>');
                        out.push_str("<options>");
                        for option in &column.options {
                            out.push_str(&format!("<option>{}</option>", escape_html(option.trim())));
                        }
                        out.push_str("</options></column>");
                    }
                }
                out.push_str("</columns>");
            }
            out.push_str("<appliesTo>");
            for selector in &def.applies_to {
                out.push_str(&format!("<type>{}</type>", escape_html(selector)));
            }
            out.push_str("</appliesTo></attribute>");
        }
        out.push_str("</layoutcraftAttributes>\n");
        out
    }

    pub fn from_xml(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "the attributes file is not UTF-8 text".to_string())?;
        let (root, _) = layoutcraft_bpmn::xml::parse(text.as_bytes()).map_err(|e| format!("the attributes file is not valid XML: {e}"))?;
        if !matches!(root.name.local.as_str(), "layoutcraftAttributes" | "attributes" | "attributeSchema") {
            return Err(format!("the attributes file has the root element {}, not layoutcraftAttributes", root.name.local));
        }
        let mut schema = AttributeSchema::default();
        for child in root.elements() {
            if child.name.local != "attribute" {
                continue;
            }
            let attr = |name: &str| child.attr(name).map(str::to_string);
            let mut def = AttributeDef::default();
            def.id = attr("id").unwrap_or_default();
            def.name = attr("name").unwrap_or_default().trim().to_string();
            let type_name = attr("type").unwrap_or_else(|| "text".to_string());
            def.kind = AttrType::parse(&type_name)?;
            if def.id.is_empty() {
                def.id = schema.fresh_id();
            }
            // a row from a file is kept when it is safe and free, otherwise a fresh one is made
            let wanted_row = attr("row").filter(|row| layoutcraft_vsdx::writer::valid_data_name(row) && !reserved_row(row));
            def.row = match wanted_row {
                Some(row) if !schema.attributes.iter().any(|other| other.row == row) => row,
                _ => schema.fresh_row(&def.id),
            };
            if let Some(min) = attr("min").and_then(|v| v.parse::<f64>().ok()) {
                def.min = Some(min);
            }
            if let Some(max) = attr("max").and_then(|v| v.parse::<f64>().ok()) {
                def.max = Some(max);
            }
            for item in child.elements() {
                match item.name.local.as_str() {
                    "description" => def.description = item.text().trim().to_string(),
                    "options" => {
                        for option in item.elements() {
                            let text = option.text().trim().to_string();
                            if !text.is_empty() {
                                def.options.push(text);
                            }
                        }
                    }
                    "columns" => {
                        for column in item.elements() {
                            let name = column.attr("name").unwrap_or("").trim().to_string();
                            let kind = ColumnType::parse(column.attr("type").unwrap_or("text"))?;
                            let mut options = Vec::new();
                            for part in column.elements().filter(|part| part.name.local == "options") {
                                for option in part.elements() {
                                    let text = option.text().trim().to_string();
                                    if !text.is_empty() {
                                        options.push(text);
                                    }
                                }
                            }
                            def.columns.push(AttrColumn { name, kind, options });
                        }
                    }
                    "appliesTo" => {
                        for item in item.elements() {
                            let text = item.text().trim().to_string();
                            if !text.is_empty() {
                                def.applies_to.push(text);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if def.applies_to.is_empty() {
                def.applies_to.push("all".to_string());
            }
            def.validate()?;
            if schema.attributes.iter().any(|other| other.id == def.id || other.name.eq_ignore_ascii_case(&def.name) || other.row == def.row) {
                return Err(format!("the attributes file repeats the attribute \"{}\"", def.name));
            }
            schema.attributes.push(def);
        }
        schema.validate()?;
        Ok(schema)
    }
}

// -------------------------------------------------------------------------------------------------------------------------------
// The document metadata part
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BpmnMeta {
    #[serde(default = "meta_version")]
    pub version: u32,
    /// Process documentation by process id, stored as plain text or the HTML subset (no line breaks).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub processes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeDef>,
    /// Performer/resource definitions (roles and entities), model-wide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub performers: Vec<PerformerDef>,
    /// Process-level performer ids by process id (pools and processes without a pool).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub process_performers: BTreeMap<String, Vec<String>>,
    /// Named simulation calendar definitions, model-wide (Level 4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calendars: Vec<crate::bpmn_calendars::CalendarDef>,
    /// Id of the default calendar for performers whose calendar setting is blank (Level 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_calendar: Option<String>,
    /// Named simulation scenarios (what-if overrides, level, seed and replications), model-wide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<crate::bpmn_scenarios::ScenarioDef>,
}

fn meta_version() -> u32 {
    1
}

impl BpmnMeta {
    pub fn is_empty(&self) -> bool {
        self.processes.is_empty()
            && self.attributes.is_empty()
            && self.performers.is_empty()
            && self.process_performers.is_empty()
            && self.calendars.is_empty()
            && self.default_calendar.is_none()
            && self.scenarios.is_empty()
    }

    pub fn schema(&self) -> AttributeSchema {
        AttributeSchema { attributes: self.attributes.clone() }
    }

    pub fn validate(&self) -> Result<(), String> {
        self.schema().validate()?;
        let mut calendar_ids = BTreeSet::new();
        let mut calendar_names = BTreeSet::new();
        for def in &self.calendars {
            def.validate()?;
            if !calendar_ids.insert(def.id.clone()) {
                return Err(format!("the calendar id \"{}\" is defined more than once", def.id));
            }
            if !calendar_names.insert(def.name.trim().to_ascii_lowercase()) {
                return Err(format!("the calendar name \"{}\" is defined more than once", def.name.trim()));
            }
        }
        if let Some(default) = &self.default_calendar {
            if !calendar_ids.contains(default) {
                return Err(format!("the default calendar \"{default}\" is not defined"));
            }
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        for def in &self.performers {
            def.validate()?;
            if !ids.insert(def.id.clone()) {
                return Err(format!("the performer id \"{}\" is defined more than once", def.id));
            }
            if !names.insert(def.name.trim().to_ascii_lowercase()) {
                return Err(format!("the performer name \"{}\" is defined more than once", def.name.trim()));
            }
            if let Some(calendar) = def.calendar.as_deref().map(str::trim).filter(|calendar| !calendar.is_empty()) {
                let named = calendar_ids.contains(calendar) || calendar_names.contains(&calendar.to_ascii_lowercase());
                if !named {
                    layoutcraft_sim::Calendar::parse(calendar).map_err(|error| format!("the resource calendar is not valid: {error}"))?;
                }
            }
        }
        for (process, assigned) in &self.process_performers {
            let mut seen = BTreeSet::new();
            for id in assigned {
                if !ids.contains(id) {
                    return Err(format!("the process {process} names a performer \"{id}\" that is not defined"));
                }
                if !seen.insert(id.as_str()) {
                    return Err(format!("the performer \"{id}\" is assigned more than once to the process {process}"));
                }
            }
        }
        let mut scenario_ids = BTreeSet::new();
        let mut scenario_names = BTreeSet::new();
        for def in &self.scenarios {
            def.validate()?;
            if !scenario_ids.insert(def.id.clone()) {
                return Err(format!("the scenario id \"{}\" is defined more than once", def.id));
            }
            if !scenario_names.insert(def.name.trim().to_ascii_lowercase()) {
                return Err(format!("the scenario name \"{}\" is defined more than once", def.name.trim()));
            }
        }
        Ok(())
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn from_value(value: &Value) -> Result<Self, String> {
        let meta: BpmnMeta = serde_json::from_value(value.clone()).map_err(|e| format!("the BPMN metadata is not valid: {e}"))?;
        meta.validate()?;
        Ok(meta)
    }
}

/// One element of a page as the documentation window and MCP list it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsElement {
    pub id: String,
    pub shape: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub documentation: String,
    /// Attribute id to stored value, only for definitions that apply to the element's type.
    pub attributes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsProcess {
    pub id: String,
    pub name: String,
    pub shape: Option<String>,
    pub documentation: String,
}

/// The page's documentation and attribute picture, for the window and MCP `get_bpmn_docs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsPage {
    pub page: usize,
    pub page_name: String,
    pub processes: Vec<DocsProcess>,
    pub elements: Vec<DocsElement>,
    pub attributes: Vec<AttributeDef>,
}

// Engine glue is in `bpmn_docs_engine.rs` to keep the pure part above free of package and page code.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_text_round_trips_the_safe_subset_and_strips_other_markup() {
        let html = "<p>Hello <strong>bold</strong> and <em>italic</em> with <a href=\"https://example.test/a?b=1&amp;c=2\">a link</a>.</p><ul><li>One</li><li>Two</li></ul><p>a &lt; b &amp; c</p>";
        let doc = DocText::from_html(html);
        let back = doc.to_html();
        assert!(back.contains("<strong>bold</strong>") && back.contains("<em>italic</em>"), "{back}");
        assert!(back.contains("<a href=\"https://example.test/a?b=1&amp;c=2\">a link</a>"), "{back}");
        assert!(back.contains("<ul><li>One</li><li>Two</li></ul>"), "{back}");
        assert!(back.contains("<p>a &lt; b &amp; c</p>"), "{back}");
        // markup we do not allow is dropped, its text kept; a script body is not shown
        let dirty = DocText::from_html("<p>safe<script>alert(1)</script><span style='color:red;font-weight:bold'>bold</span><img src=x onerror=alert(1)><a href='javascript:alert(1)'>bad</a></p>");
        let clean = dirty.to_html();
        assert!(!clean.contains("script") && !clean.contains("alert") && !clean.contains("javascript") && !clean.contains("<img"), "{clean}");
        assert!(clean.contains("<strong>bold</strong>") && clean.contains("bad"), "{clean}");
        assert!(DocText::from_html_strict("<a href=\"javascript:alert(1)\">x</a>").is_err());
    }

    #[test]
    fn rich_text_plain_lists_and_storage_keep_one_line() {
        let doc = DocText::from_html("<ol><li>First</li><li>Second</li></ol>");
        assert_eq!(doc.plain_text(), "1. First\n2. Second");
        assert_eq!(documentation_storage("line one\nline two", "plain").unwrap(), "<p>line one</p><p>line two</p>");
        assert_eq!(documentation_storage("simple", "plain").unwrap(), "simple");
        assert!(documentation_storage("line one\nline two", "plain").unwrap().chars().all(|c| c != '\n'));
    }

    #[test]
    fn attribute_definitions_validate_types_and_values() {
        let mut schema = AttributeSchema::default();
        let def = schema
            .define(&json!({"name":"Cost centre","type":"choice","options":["A","B"],"appliesTo":["anyTask"],"description":"Where it is booked"}))
            .unwrap();
        assert_eq!(def.id, "attr_1");
        assert!(def.row.starts_with("BPMN_Attr_"));
        assert_eq!(validate_attribute_value(&def, &json!("B")).unwrap(), "B");
        assert!(validate_attribute_value(&def, &json!("C")).is_err());
        assert_eq!(validate_attribute_value(&def, &json!(null)).unwrap(), "");
        let number = schema.define(&json!({"name":"Days","type":"number","min":0,"max":10,"appliesTo":["all"]})).unwrap();
        assert_eq!(validate_attribute_value(&number, &json!("7.50")).unwrap(), "7.5");
        assert!(validate_attribute_value(&number, &json!(11)).is_err());
        assert!(validate_attribute_value(&number, &json!("x")).is_err());
        let table = schema
            .define(&json!({"name":"Performers","type":"table","appliesTo":["task"],"columns":[{"name":"Role","type":"text"},{"name":"Limit","type":"choice","options":["Low","High"]}]}))
            .unwrap();
        let stored = validate_attribute_value(&table, &json!([{"Role":"Buyer","Limit":"High"}])).unwrap();
        assert_eq!(stored, "[{\"Limit\":\"High\",\"Role\":\"Buyer\"}]");
        assert!(validate_attribute_value(&table, &json!([{"Role":"Buyer","Limit":"None"}])).is_err());
        assert!(schema.define(&json!({"name":"Cost centre","type":"text","appliesTo":["all"]})).is_err());
        assert!(schema.define(&json!({"name":"Bad","type":"text","appliesTo":["notAType"]})).is_err());
    }

    #[test]
    fn attribute_schema_exports_and_imports_its_xml() {
        let mut schema = AttributeSchema::default();
        schema.define(&json!({"name":"Cost centre","type":"choice","options":["A","B"],"appliesTo":["anyTask","lane"],"description":"Where <it> is booked"})).unwrap();
        schema.define(&json!({"name":"Rows","type":"table","appliesTo":["task"],"columns":[{"name":"Role","type":"text"},{"name":"Kind","type":"choice","options":["One","Two"]}]})).unwrap();
        let xml = schema.to_xml();
        let back = AttributeSchema::from_xml(xml.as_bytes()).unwrap();
        assert_eq!(back.attributes.len(), 2);
        assert_eq!(back.attributes[0].name, "Cost centre");
        assert_eq!(back.attributes[0].description, "Where <it> is booked");
        assert_eq!(back.attributes[0].options, vec!["A", "B"]);
        assert_eq!(back.attributes[1].columns.len(), 2);
        assert_eq!(back.attributes[1].columns[1].options, vec!["One", "Two"]);
        let bad = b"<layoutcraftAttributes xmlns='urn:x'><attribute name='X' type='choice'><appliesTo><type>all</type></appliesTo></attribute></layoutcraftAttributes>";
        assert!(AttributeSchema::from_xml(bad).is_err());
    }

    #[test]
    fn selectors_cover_abstract_and_concrete_types() {
        let mut schema = AttributeSchema::default();
        let def = schema.define(&json!({"name":"Owner","type":"text","appliesTo":["anyTask"]})).unwrap();
        assert!(def.applies_to("userTask") && def.applies_to("task") && def.applies_to("serviceTask") && !def.applies_to("sequenceFlow"));
        assert!(selector_matches("anyActivity", "callActivity") && selector_matches("anyEvent", "boundaryEvent") && selector_matches("anyData", "dataStoreReference"));
        assert!(selector_matches("pool", "participant") && !selector_matches("lane", "participant"));
    }
}
