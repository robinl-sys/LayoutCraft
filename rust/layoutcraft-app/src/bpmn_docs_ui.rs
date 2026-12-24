//! Process > Documentation (docs/80-bpmn-documentation.md, BP-75 and BP-76): the BPMN documentation and extended attribute window.
//!
//! Documentation is edited as a safe rich-text subset (paragraphs, bullet and numbered lists, bold, italic, underline and http/https/mailto
//! links) for processes and elements. Extended attributes are defined once for the drawing, shared across element types, and filled per
//! element with typed editors. Saving calls the engine's batch edits so that one Save is one undo step. It never changes the drawing unless
//! Save is pressed.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use layoutcraft_engine::bpmn_docs::{
    looks_like_html, AttrType, AttributeDef, ColumnType, DocsPage, DocParagraph, DocRun, DocText, ParagraphKind, CONCRETE_TYPES, SELECTORS,
};
use layoutcraft_engine::Engine;
use serde_json::{json, Value};

use crate::i18n;

// -------------------------------------------------------------------------------------------------------------------------------
// Rich text editor
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct RStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    link: Option<String>,
}

impl RStyle {
    fn is_default(&self) -> bool {
        !self.bold && !self.italic && !self.underline && self.link.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
    style: RStyle,
}

/// The editor state of one rich-text field: the plain text, a paragraph kind per line, and formatting spans in character offsets.
#[derive(Clone, Debug, Default)]
pub(crate) struct RichEditor {
    plain: String,
    kinds: Vec<ParagraphKind>,
    spans: Vec<Span>,
    selection: Option<(usize, usize)>,
    cursor: usize,
    link_url: String,
    changed: bool,
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

fn byte_at(text: &str, char_pos: usize) -> usize {
    text.char_indices().nth(char_pos).map_or(text.len(), |(byte, _)| byte)
}

fn slice_chars(text: &str, start: usize, end: usize) -> &str {
    let a = byte_at(text, start);
    let b = byte_at(text, end);
    &text[a..b]
}

impl RichEditor {
    pub(crate) fn load(stored: &str) -> Self {
        let doc = if stored.trim().is_empty() {
            DocText::default()
        } else if looks_like_html(stored) {
            DocText::from_html(stored)
        } else {
            DocText::from_plain(stored)
        };
        let mut plain = String::new();
        let mut kinds = Vec::new();
        let mut spans = Vec::new();
        let mut pos = 0usize;
        for (index, paragraph) in doc.paragraphs.iter().enumerate() {
            if index > 0 {
                plain.push('\n');
                pos += 1;
            }
            kinds.push(paragraph.kind);
            for run in &paragraph.runs {
                let len = char_count(&run.text);
                if len == 0 {
                    continue;
                }
                let style = RStyle { bold: run.bold, italic: run.italic, underline: run.underline, link: run.link.clone() };
                if !style.is_default() {
                    if let Some(last) = spans.last_mut().filter(|last: &&mut Span| last.end == pos && last.style == style) {
                        last.end = pos + len;
                    } else {
                        spans.push(Span { start: pos, end: pos + len, style });
                    }
                }
                plain.push_str(&run.text);
                pos += len;
            }
        }
        if kinds.is_empty() {
            kinds.push(ParagraphKind::Paragraph);
        }
        Self { plain, kinds, spans, selection: None, cursor: 0, link_url: String::new(), changed: false }
    }

    /// The stored form: plain text for one unformatted line, the canonical safe HTML for anything formatted, listed or multi-line, empty
    /// when nothing is written.
    pub(crate) fn to_stored(&self) -> String {
        if self.plain.trim().is_empty() {
            return String::new();
        }
        let has_style = !self.spans.is_empty();
        let has_list = self.kinds.iter().any(|kind| *kind != ParagraphKind::Paragraph);
        if !has_style && !has_list && !self.plain.contains('\n') {
            return self.plain.trim().to_string();
        }
        let text = self.plain.as_str();
        let len = char_count(text);
        let mut line_starts = vec![0usize];
        for (at, ch) in text.char_indices() {
            if ch == '\n' {
                line_starts.push(char_count(&text[..=at]));
            }
        }
        let mut paragraphs = Vec::new();
        for (line, start) in line_starts.iter().copied().enumerate() {
            let end = line_starts.get(line + 1).map_or(len, |next| next.saturating_sub(1));
            let kind = self.kinds.get(line).copied().unwrap_or(ParagraphKind::Paragraph);
            let mut runs: Vec<DocRun> = Vec::new();
            let mut at = start;
            while at < end {
                let style = self.style_at(at);
                let mut next = at + 1;
                while next < end && self.style_at(next) == style {
                    next += 1;
                }
                let text = slice_chars(text, at, next).to_string();
                if let Some(last) = runs.last_mut().filter(|last| last.bold == style.bold && last.italic == style.italic && last.underline == style.underline && last.link == style.link) {
                    last.text.push_str(&text);
                } else {
                    runs.push(DocRun { text, bold: style.bold, italic: style.italic, underline: style.underline, link: style.link.clone() });
                }
                at = next;
            }
            paragraphs.push(DocParagraph { kind, runs });
        }
        DocText { paragraphs }.to_html()
    }

    fn style_at(&self, char_pos: usize) -> RStyle {
        self.spans.iter().find(|span| span.start <= char_pos && char_pos < span.end).map(|span| span.style.clone()).unwrap_or_default()
    }

    fn merge_spans(&mut self) {
        let mut sorted: Vec<Span> = std::mem::take(&mut self.spans).into_iter().filter(|span| span.start < span.end).collect();
        sorted.sort_by_key(|span| span.start);
        let mut out: Vec<Span> = Vec::new();
        for span in sorted {
            if let Some(last) = out.last_mut().filter(|last| last.end == span.start && last.style == span.style) {
                last.end = span.end;
            } else {
                out.push(span);
            }
        }
        self.spans = out;
    }

    fn set_range_style(&mut self, start: usize, end: usize, change: impl Fn(&RStyle, &mut RStyle)) {
        if start >= end {
            return;
        }
        let len = char_count(&self.plain);
        let (start, end) = (start.min(len), end.min(len));
        let mut boundaries: Vec<usize> = vec![0, len, start, end];
        for span in &self.spans {
            boundaries.push(span.start.min(len));
            boundaries.push(span.end.min(len));
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let old = std::mem::take(&mut self.spans);
        let style_at = |pos: usize| old.iter().find(|span| span.start <= pos && pos < span.end).map(|span| span.style.clone()).unwrap_or_default();
        let mut out: Vec<Span> = Vec::new();
        for pair in boundaries.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a >= b {
                continue;
            }
            let mut style = style_at(a);
            if a >= start && b <= end {
                let before = style.clone();
                change(&before, &mut style);
            }
            if !style.is_default() {
                if let Some(last) = out.last_mut().filter(|last: &&mut Span| last.end == a && last.style == style) {
                    last.end = b;
                } else {
                    out.push(Span { start: a, end: b, style });
                }
            }
        }
        self.spans = out;
        self.merge_spans();
        self.changed = true;
    }

    fn toggle_flag(&mut self, range: (usize, usize), flag: fn(&mut RStyle) -> &mut bool) {
        let len = char_count(&self.plain);
        let (start, end) = (range.0.min(len), range.1.min(len));
        if start >= end {
            return;
        }
        let mut all = true;
        let mut pos = start;
        while pos < end {
            let mut style = self.style_at(pos);
            if !*flag(&mut style) {
                all = false;
                break;
            }
            pos += 1;
        }
        self.set_range_style(start, end, |_, style| *flag(style) = !all);
    }

    fn set_link(&mut self, range: (usize, usize), link: Option<String>) {
        let link = link.map(|link| link.trim().to_string()).filter(|link| !link.is_empty());
        if link.as_deref().is_some_and(|link| layoutcraft_engine::bpmn_docs::safe_link(link).is_none()) {
            return;
        }
        self.set_range_style(range.0, range.1, |_, style| style.link = link.clone());
    }

    fn line_range_of(&self, start: usize, end: usize) -> (usize, usize) {
        let text = self.plain.as_str();
        let len = char_count(text);
        let line_of = |pos: usize| -> usize {
            let pos = pos.min(len);
            text.chars().take(pos).filter(|ch| *ch == '\n').count()
        };
        let first = line_of(start);
        let last = line_of(end.saturating_sub(1).max(start));
        (first, last)
    }

    fn toggle_list(&mut self, kind: ParagraphKind) {
        let (start, end) = self.selection.unwrap_or((self.cursor, self.cursor));
        let (first, last) = self.line_range_of(start, end);
        let lines = char_count(&self.plain) + 1;
        while self.kinds.len() < lines {
            self.kinds.push(ParagraphKind::Paragraph);
        }
        let all = (first..=last).all(|line| self.kinds.get(line).copied().unwrap_or(ParagraphKind::Paragraph) == kind);
        let to = if all { ParagraphKind::Paragraph } else { kind };
        for line in first..=last {
            if line < self.kinds.len() {
                self.kinds[line] = to;
            }
        }
        self.changed = true;
    }

    fn reconcile(&mut self, old_plain: &str, old_kinds: &[ParagraphKind]) {
        let old: Vec<char> = old_plain.chars().collect();
        let new: Vec<char> = self.plain.chars().collect();
        let mut prefix = 0usize;
        while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
            prefix += 1;
        }
        let mut suffix = 0usize;
        while suffix < old.len() - prefix && suffix < new.len() - prefix && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix] {
            suffix += 1;
        }
        let delta = new.len() as isize - old.len() as isize;
        let map_pos = |pos: usize| -> usize {
            if pos <= prefix {
                pos
            } else if pos >= old.len() - suffix {
                ((pos as isize + delta).max(0) as usize).min(new.len())
            } else {
                prefix
            }
        };
        let mut spans: Vec<Span> = self
            .spans
            .drain(..)
            .filter_map(|span| {
                let (start, end) = (map_pos(span.start), map_pos(span.end));
                (start < end).then_some(Span { start, end, style: span.style })
            })
            .collect();
        spans.sort_by_key(|span| span.start);
        self.spans = spans;
        self.merge_spans();
        let new_lines = new.iter().filter(|ch| **ch == '\n').count() + 1;
        let mut kinds = vec![ParagraphKind::Paragraph; new_lines];
        let mut old_starts = vec![0usize];
        for (at, ch) in old.iter().enumerate() {
            if *ch == '\n' {
                old_starts.push(at + 1);
            }
        }
        for (line, old_start) in old_starts.iter().copied().enumerate() {
            let mapped = map_pos(old_start);
            let new_line = new.iter().take(mapped).filter(|ch| **ch == '\n').count();
            if let Some(slot) = kinds.get_mut(new_line) {
                *slot = old_kinds.get(line).copied().unwrap_or(ParagraphKind::Paragraph);
            }
        }
        self.kinds = kinds;
        self.cursor = map_pos(self.cursor);
        self.selection = None;
        self.changed = true;
    }

    fn show(&mut self, ui: &mut egui::Ui, id: &str, label_text: &str) {
        ui.push_id(id, |ui| {
            let label = ui.label(label_text);
            let old_plain = self.plain.clone();
            let old_kinds = self.kinds.clone();
            let spans = self.spans.clone();
            let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, wrap_width: f32| {
                let text = buffer.as_str();
                let font_id = egui::TextStyle::Body.resolve(ui.style());
                let colour = ui.visuals().text_color();
                let link_colour = ui.visuals().hyperlink_color;
                let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font_id));
                let line_height = row_height + ui.spacing().extra_text_line_spacing;
                let style_at = |index: usize| spans.iter().find(|span| span.start <= index && index < span.end).map(|span| span.style.clone()).unwrap_or_default();
                let format_of = |style: RStyle| {
                    let mut format = egui::text::TextFormat::simple(font_id.clone(), if style.link.is_some() { link_colour } else { colour });
                    format.line_height = Some(line_height);
                    if style.bold {
                        format.font_id.family = crate::fonts::bold_family();
                    }
                    format.italics = style.italic;
                    if style.underline || style.link.is_some() {
                        format.underline = egui::Stroke::new(1.0, format.color);
                    }
                    format
                };
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = wrap_width;
                job.halign = egui::Align::LEFT;
                job.keep_trailing_whitespace = true;
                let mut run: Option<(usize, RStyle)> = None;
                for (index, (at, _)) in text.char_indices().enumerate() {
                    let style = style_at(index);
                    match &run {
                        Some((_, current)) if *current == style => {}
                        _ => {
                            if let Some((from, current)) = run.take() {
                                job.append(&text[from..at], 0.0, format_of(current));
                            }
                            run = Some((at, style));
                        }
                    }
                }
                match run {
                    Some((from, style)) => job.append(&text[from..], 0.0, format_of(style)),
                    None => job.append("", 0.0, format_of(RStyle::default())),
                }
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            let width = ui.available_width().clamp(220.0, 640.0);
            let output = egui::TextEdit::multiline(&mut self.plain).desired_rows(4).desired_width(width).layouter(&mut layouter).show(ui);
            let cursor_range = output.cursor_range;
            output.response.response.labelled_by(label.id);
            if let Some(range) = cursor_range {
                let chars = range.as_sorted_char_range();
                if chars.is_empty() {
                    self.selection = None;
                    self.cursor = chars.start.into();
                } else {
                    self.selection = Some((chars.start.into(), chars.end.into()));
                    self.cursor = chars.end.into();
                }
            }
            if self.plain != old_plain {
                self.reconcile(&old_plain, &old_kinds);
            }
            let chosen = self.selection;
            let mut toggle: Option<fn(&mut RStyle) -> &mut bool> = None;
            let mut link_action: Option<Option<String>> = None;
            let mut list_action: Option<ParagraphKind> = None;
            ui.horizontal_wrapped(|ui| {
                let status = ui.label(match chosen {
                    Some((start, end)) => i18n::trf("bpmndocs.selected", &[("count", &(end - start).to_string())]),
                    None => i18n::tr("bpmndocs.select_text"),
                });
                ui.add_enabled_ui(chosen.is_some(), |ui| {
                    if ui.button(crate::fonts::bold("B")).on_hover_text(i18n::tr("bpmndocs.bold")).clicked() {
                        toggle = Some(|style| &mut style.bold);
                    }
                    if ui.button(egui::RichText::new("I").italics()).on_hover_text(i18n::tr("bpmndocs.italic")).clicked() {
                        toggle = Some(|style| &mut style.italic);
                    }
                    if ui.button(egui::RichText::new("U").underline()).on_hover_text(i18n::tr("bpmndocs.underline")).clicked() {
                        toggle = Some(|style| &mut style.underline);
                    }
                    let url_hint = i18n::tr("bpmndocs.url_hint");
                    let url_field = ui.add(egui::TextEdit::singleline(&mut self.link_url).hint_text(url_hint).desired_width(150.0));
                    url_field.labelled_by(status.id);
                    if ui.button(i18n::tr("bpmndocs.link")).clicked() {
                        link_action = Some(Some(self.link_url.trim().to_string()));
                    }
                    if ui.button(i18n::tr("bpmndocs.unlink")).clicked() {
                        link_action = Some(None);
                    }
                });
                if ui.button(i18n::tr("bpmndocs.bullet")).clicked() {
                    list_action = Some(ParagraphKind::Bullet);
                }
                if ui.button(i18n::tr("bpmndocs.numbered")).clicked() {
                    list_action = Some(ParagraphKind::Numbered);
                }
                ui.label(egui::RichText::new(i18n::trf("bpmndocs.char_count", &[("count", &char_count(&self.plain).to_string()), ("max", &layoutcraft_engine::bpmn_docs::MAX_DOC_CHARS.to_string())])).small().weak());
            });
            if let (Some(flag), Some(range)) = (toggle, chosen) {
                self.toggle_flag(range, flag);
            }
            if let (Some(link), Some(range)) = (link_action, chosen) {
                self.set_link(range, link);
            }
            if let Some(kind) = list_action {
                self.toggle_list(kind);
            }
        });
    }
}

// -------------------------------------------------------------------------------------------------------------------------------
// Attribute value drafts
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) enum ValueDraft {
    Text(String),
    Rich(RichEditor),
    Choice(String),
    Multi(BTreeSet<String>),
    Table(Vec<BTreeMap<String, String>>),
}

fn draft_from_stored(def: &AttributeDef, stored: &str) -> ValueDraft {
    match def.kind {
        AttrType::LongText => ValueDraft::Rich(RichEditor::load(stored)),
        AttrType::Choice => ValueDraft::Choice(stored.to_string()),
        AttrType::MultiChoice => {
            let items: Vec<String> = serde_json::from_str(stored).unwrap_or_default();
            ValueDraft::Multi(items.into_iter().collect())
        }
        AttrType::Table => {
            let rows: Vec<Value> = serde_json::from_str(stored).unwrap_or_default();
            let rows = rows
                .iter()
                .map(|row| {
                    let mut out = BTreeMap::new();
                    for column in &def.columns {
                        out.insert(column.name.clone(), row.get(column.name.trim()).and_then(Value::as_str).unwrap_or("").to_string());
                    }
                    out
                })
                .collect();
            ValueDraft::Table(rows)
        }
        _ => ValueDraft::Text(stored.to_string()),
    }
}

fn draft_to_value(draft: &ValueDraft) -> Value {
    match draft {
        ValueDraft::Text(text) => json!(text),
        ValueDraft::Rich(editor) => json!(editor.to_stored()),
        ValueDraft::Choice(choice) => json!(choice),
        ValueDraft::Multi(items) => json!(items.iter().cloned().collect::<Vec<_>>()),
        ValueDraft::Table(rows) => json!(rows.iter().map(|row| Value::Object(row.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect())).collect::<Vec<_>>()),
    }
}

// -------------------------------------------------------------------------------------------------------------------------------
// Window state and drawing
// -------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) struct DefForm {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) kind: AttrType,
    pub(crate) options: String,
    pub(crate) min: String,
    pub(crate) max: String,
    pub(crate) applies: Vec<String>,
    pub(crate) columns: Vec<ColumnForm>,
}

#[derive(Clone, Debug)]
pub(crate) struct ColumnForm {
    pub(crate) name: String,
    pub(crate) kind: ColumnType,
    pub(crate) options: String,
}

impl Default for DefForm {
    fn default() -> Self {
        Self { id: None, name: String::new(), description: String::new(), kind: AttrType::Text, options: String::new(), min: String::new(), max: String::new(), applies: vec!["anyTask".to_string()], columns: Vec::new() }
    }
}

impl DefForm {
    fn from_def(def: &AttributeDef) -> Self {
        Self {
            id: Some(def.id.clone()),
            name: def.name.clone(),
            description: def.description.clone(),
            kind: def.kind,
            options: def.options.join("\n"),
            min: def.min.map(|value| format!("{value}")).unwrap_or_default(),
            max: def.max.map(|value| format!("{value}")).unwrap_or_default(),
            applies: def.applies_to.clone(),
            columns: def.columns.iter().map(|column| ColumnForm { name: column.name.clone(), kind: column.kind, options: column.options.join("\n") }).collect(),
        }
    }

    fn to_json(&self) -> Result<Value, String> {
        let lines = |text: &str| text.split(['\n', ';']).map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect::<Vec<_>>();
        let mut map = serde_json::Map::new();
        if let Some(id) = &self.id {
            map.insert("id".into(), json!(id));
        }
        map.insert("name".into(), json!(self.name));
        map.insert("description".into(), json!(self.description));
        map.insert("type".into(), json!(self.kind.as_str()));
        map.insert("appliesTo".into(), json!(self.applies));
        if matches!(self.kind, AttrType::Choice | AttrType::MultiChoice) {
            map.insert("options".into(), json!(lines(&self.options)));
        }
        if self.kind == AttrType::Number {
            if !self.min.trim().is_empty() {
                map.insert("min".into(), json!(self.min.trim().parse::<f64>().map_err(|_| i18n::tr("bpmndocs.min_number"))?));
            }
            if !self.max.trim().is_empty() {
                map.insert("max".into(), json!(self.max.trim().parse::<f64>().map_err(|_| i18n::tr("bpmndocs.max_number"))?));
            }
        }
        if self.kind == AttrType::Table {
            map.insert(
                "columns".into(),
                json!(self.columns.iter().map(|column| {
                    let mut cell = serde_json::Map::new();
                    cell.insert("name".into(), json!(column.name));
                    cell.insert("type".into(), json!(column.kind.as_str()));
                    if column.kind == ColumnType::Choice {
                        cell.insert("options".into(), json!(lines(&column.options)));
                    }
                    Value::Object(cell)
                }).collect::<Vec<_>>()),
            );
        }
        Ok(Value::Object(map))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ElementDraft {
    pub(crate) shape: String,
    pub(crate) editor: RichEditor,
    pub(crate) dirty: bool,
}

#[derive(Default)]
pub(crate) struct BpmnDocsWindow {
    pub open: bool,
    pub tab: usize,
    page: Option<usize>,
    revision: Option<String>,
    docs: Option<DocsPage>,
    failure: Option<String>,
    status: String,
    pub(crate) process: usize,
    pub(crate) process_drafts: BTreeMap<String, (RichEditor, bool)>,
    pub(crate) element_draft: Option<ElementDraft>,
    pub(crate) def_form: Option<DefForm>,
    pub(crate) def_selected: Option<String>,
    pub(crate) value_drafts: BTreeMap<(String, String), ValueDraft>,
    pub(crate) value_shape: Option<String>,
    pub(crate) value_dirty: bool,
    pub(crate) import_append: bool,
}

pub(crate) struct Outcome {
    pub changed: bool,
}

impl BpmnDocsWindow {
    fn refresh(&mut self, engine: &Engine, page: usize, selected: Option<&str>) {
        self.page = Some(page);
        self.revision = engine.revision();
        match engine.bpmn_docs_page(page) {
            Ok(docs) => {
                self.docs = Some(docs);
                self.failure = None;
            }
            Err(error) => {
                self.docs = None;
                self.failure = Some(error);
            }
        }
        self.process_drafts.clear();
        self.element_draft = None;
        self.value_drafts.clear();
        self.value_shape = None;
        self.value_dirty = false;
        if let Some(docs) = &self.docs {
            if self.process >= docs.processes.len() {
                self.process = 0;
            }
            self.load_selected(engine, selected.unwrap_or(""));
        }
    }

    fn load_selected(&mut self, engine: &Engine, selected: &str) {
        let Some(docs) = &self.docs else { return };
        let Some(element) = docs.elements.iter().find(|element| element.shape.as_deref() == Some(selected)) else {
            self.element_draft = None;
            self.value_shape = None;
            self.value_drafts.clear();
            return;
        };
        self.element_draft = Some(ElementDraft { shape: selected.to_string(), editor: RichEditor::load(&element.documentation), dirty: false });
        self.value_shape = Some(selected.to_string());
        self.value_drafts.clear();
        self.value_dirty = false;
        for def in docs.attributes.iter().filter(|def| def.applies_to(&element.kind)) {
            let stored = element.attributes.get(&def.id).map(String::as_str).unwrap_or("");
            self.value_drafts.insert((selected.to_string(), def.id.clone()), draft_from_stored(def, stored));
        }
        let _ = engine;
    }

}

/// Draws the Process > Documentation window. Returns whether the drawing changed (one undo step per Save).
pub(crate) fn show(ctx: &egui::Context, window: &mut BpmnDocsWindow, engine: &mut Engine, page: usize, page_name: &str, selected: Option<&str>) -> Outcome {
    let mut outcome = Outcome { changed: false };
    if !window.open {
        return outcome;
    }
    let current_revision = engine.revision();
    if window.page != Some(page) || window.docs.is_none() || (window.revision != current_revision && !window_has_dirty(window)) {
        window.refresh(engine, page, selected);
    }
    // a newly selected BPMN element gets its documentation draft
    if let Some(selected) = selected {
        if window.element_draft.as_ref().is_none_or(|draft| draft.shape != selected) {
            if window.element_draft.as_ref().is_none_or(|draft| !draft.dirty) {
                window.load_selected(engine, selected);
            }
        }
    }
    let mut open = true;
    let mut save_docs = false;
    let mut save_definition = false;
    let mut save_values = false;
    let mut delete_definition = false;
    let mut move_definition = 0i32;
    let mut new_definition = false;
    let mut export_attributes = false;
    let mut import_attributes = false;
    let mut select_shape: Option<String> = None;

    egui::Window::new(i18n::tr("bpmndocs.title")).open(&mut open).collapsible(false).default_width(780.0).default_height(560.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(i18n::trf("bpmndocs.page", &[("name", page_name)])).strong());
            ui.separator();
            ui.selectable_value(&mut window.tab, 0, i18n::tr("bpmndocs.tab_docs"));
            ui.selectable_value(&mut window.tab, 1, i18n::tr("bpmndocs.tab_attributes"));
        });
        ui.separator();
        if let Some(failure) = &window.failure {
            ui.label(i18n::engine(failure));
            return;
        }
        let Some(docs) = window.docs.clone() else {
            return;
        };
        if window.tab == 0 {
            egui::ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                ui.label(egui::RichText::new(i18n::tr("bpmndocs.process_heading")).strong());
                if docs.processes.is_empty() {
                    ui.label(i18n::tr("bpmndocs.no_process"));
                } else {
                    window.process = window.process.min(docs.processes.len() - 1);
                    let current = docs.processes[window.process].name.clone();
                    let before = window.process;
                    egui::ComboBox::from_id_salt("bpmndocs-process").selected_text(current).show_ui(ui, |ui| {
                        for (index, process) in docs.processes.iter().enumerate() {
                            ui.selectable_value(&mut window.process, index, &process.name);
                        }
                    });
                    if window.process != before {
                        window.element_draft = None;
                    }
                    let process = &docs.processes[window.process];
                    if !window.process_drafts.contains_key(&process.id) {
                        window.process_drafts.insert(process.id.clone(), (RichEditor::load(&process.documentation), false));
                    }
                    if let Some((editor, dirty)) = window.process_drafts.get_mut(&process.id) {
                        let before = editor.to_stored();
                        editor.show(ui, "bpmndocs-process-editor", &i18n::tr("bpmndocs.process_text"));
                        if editor.to_stored() != before {
                            *dirty = true;
                        }
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new(i18n::tr("bpmndocs.element_heading")).strong());
                match selected.and_then(|shape| docs.elements.iter().find(|element| element.shape.as_deref() == Some(shape))) {
                    Some(element) => {
                        let name = if element.name.trim().is_empty() { element.id.clone() } else { element.name.clone() };
                        ui.label(format!("{name} ({})", element.kind));
                        if let Some(draft) = &mut window.element_draft {
                            let before = draft.editor.to_stored();
                            draft.editor.show(ui, "bpmndocs-element-editor", &i18n::tr("bpmndocs.element_text"));
                            if draft.editor.to_stored() != before {
                                draft.dirty = true;
                            }
                        }
                    }
                    None => {
                        ui.label(i18n::tr("bpmndocs.select_element"));
                    }
                }
                ui.separator();
                if ui.button(i18n::tr("bpmndocs.save_docs")).clicked() {
                    save_docs = true;
                }
                if !window.status.is_empty() {
                    ui.label(egui::RichText::new(&window.status).small());
                }
            });
        } else {
            egui::ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                ui.label(egui::RichText::new(i18n::tr("bpmndocs.definitions_heading")).strong());
                ui.horizontal_wrapped(|ui| {
                    if ui.button(i18n::tr("bpmndocs.new_attribute")).clicked() {
                        new_definition = true;
                    }
                    let has = window.def_form.as_ref().is_some_and(|form| form.id.is_some());
                    if ui.add_enabled(has, egui::Button::new(i18n::tr("bpmndocs.delete_attribute"))).clicked() {
                        delete_definition = true;
                    }
                    if ui.add_enabled(has, egui::Button::new(i18n::tr("bpmndocs.move_up"))).clicked() {
                        move_definition = -1;
                    }
                    if ui.add_enabled(has, egui::Button::new(i18n::tr("bpmndocs.move_down"))).clicked() {
                        move_definition = 1;
                    }
                    if ui.button(i18n::tr("bpmndocs.export_attributes")).clicked() {
                        export_attributes = true;
                    }
                    if ui.button(i18n::tr("bpmndocs.import_attributes")).clicked() {
                        import_attributes = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for def in &docs.attributes {
                        if ui.selectable_label(window.def_selected.as_deref() == Some(def.id.as_str()), &def.name).clicked() {
                            window.def_selected = Some(def.id.clone());
                            window.def_form = Some(DefForm::from_def(def));
                        }
                    }
                });
                ui.separator();
                if let Some(form) = &mut window.def_form {
                    egui::Grid::new("bpmndocs-def-form").num_columns(2).show(ui, |ui| {
                        ui.label(i18n::tr("bpmndocs.name"));
                        ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(260.0));
                        ui.end_row();
                        ui.label(i18n::tr("bpmndocs.description_label"));
                        ui.add(egui::TextEdit::multiline(&mut form.description).desired_rows(2).desired_width(360.0));
                        ui.end_row();
                        ui.label(i18n::tr("bpmndocs.type"));
                        egui::ComboBox::from_id_salt("bpmndocs-type").selected_text(form.kind.as_str()).show_ui(ui, |ui| {
                            for kind in [AttrType::Text, AttrType::LongText, AttrType::Number, AttrType::Date, AttrType::Choice, AttrType::MultiChoice, AttrType::Url, AttrType::File, AttrType::Table] {
                                ui.selectable_value(&mut form.kind, kind, kind.as_str());
                            }
                        });
                        ui.end_row();
                        if matches!(form.kind, AttrType::Choice | AttrType::MultiChoice) {
                            ui.label(i18n::tr("bpmndocs.options"));
                            ui.add(egui::TextEdit::multiline(&mut form.options).desired_rows(3).desired_width(360.0).hint_text(i18n::tr("bpmndocs.options_hint")));
                            ui.end_row();
                        }
                        if form.kind == AttrType::Number {
                            ui.label(i18n::tr("bpmndocs.range"));
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut form.min).desired_width(70.0).hint_text(i18n::tr("bpmndocs.min")));
                                ui.label("–");
                                ui.add(egui::TextEdit::singleline(&mut form.max).desired_width(70.0).hint_text(i18n::tr("bpmndocs.max")));
                            });
                            ui.end_row();
                        }
                        if form.kind == AttrType::Table {
                            ui.label(i18n::tr("bpmndocs.columns"));
                            ui.vertical(|ui| {
                                let mut remove = None;
                                for (index, column) in form.columns.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut column.name).desired_width(110.0).hint_text(i18n::tr("bpmndocs.column_name")));
                                        egui::ComboBox::from_id_salt(("bpmndocs-column-type", index)).selected_text(column.kind.as_str()).show_ui(ui, |ui| {
                                            for kind in [ColumnType::Text, ColumnType::Number, ColumnType::Date, ColumnType::Choice] {
                                                ui.selectable_value(&mut column.kind, kind, kind.as_str());
                                            }
                                        });
                                        if column.kind == ColumnType::Choice {
                                            ui.add(egui::TextEdit::singleline(&mut column.options).desired_width(140.0).hint_text(i18n::tr("bpmndocs.options_hint")));
                                        }
                                        if ui.button(i18n::tr("bpmndocs.remove")).clicked() {
                                            remove = Some(index);
                                        }
                                    });
                                }
                                if let Some(index) = remove {
                                    form.columns.remove(index);
                                }
                                if ui.button(i18n::tr("bpmndocs.add_column")).clicked() {
                                    form.columns.push(ColumnForm { name: String::new(), kind: ColumnType::Text, options: String::new() });
                                }
                            });
                            ui.end_row();
                        }
                        ui.label(i18n::tr("bpmndocs.applies_to"));
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                for selector in SELECTORS {
                                    let mut on = form.applies.iter().any(|known| known == selector);
                                    if ui.checkbox(&mut on, selector).changed() {
                                        if on {
                                            form.applies.push(selector.to_string());
                                        } else {
                                            form.applies.retain(|known| known != selector);
                                        }
                                    }
                                }
                            });
                            let concrete: Vec<String> = form.applies.iter().filter(|known| !SELECTORS.contains(&known.as_str())).cloned().collect();
                            ui.horizontal_wrapped(|ui| {
                                for known in &concrete {
                                    if ui.small_button(format!("{} ×", known)).clicked() {
                                        form.applies.retain(|item| item != known);
                                    }
                                }
                                egui::ComboBox::from_id_salt("bpmndocs-add-type").selected_text(i18n::tr("bpmndocs.add_type")).show_ui(ui, |ui| {
                                    for concrete in CONCRETE_TYPES {
                                        if !form.applies.iter().any(|known| known == concrete) && ui.selectable_label(false, concrete).clicked() {
                                            form.applies.push(concrete.to_string());
                                        }
                                    }
                                });
                            });
                        });
                        ui.end_row();
                    });
                    ui.horizontal(|ui| {
                        if ui.button(i18n::tr("bpmndocs.save_definition")).clicked() {
                            save_definition = true;
                        }
                        ui.label(egui::RichText::new(i18n::tr("bpmndocs.definition_note")).small().weak());
                    });
                }
                ui.separator();
                ui.label(egui::RichText::new(i18n::tr("bpmndocs.values_heading")).strong());
                match selected.and_then(|shape| docs.elements.iter().find(|element| element.shape.as_deref() == Some(shape)).map(|element| (shape, element))) {
                    Some((_shape, element)) => {
                        let applicable: Vec<AttributeDef> = docs.attributes.iter().filter(|def| def.applies_to(&element.kind)).cloned().collect();
                        if applicable.is_empty() {
                            ui.label(i18n::tr("bpmndocs.no_applicable"));
                        }
                        for def in &applicable {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new(&def.name).strong());
                                if !def.description.is_empty() {
                                    ui.label(egui::RichText::new(&def.description).small().weak());
                                }
                                let key = (selected.unwrap_or("").to_string(), def.id.clone());
                                let stored = element.attributes.get(&def.id).map(String::as_str).unwrap_or("");
                                if !window.value_drafts.contains_key(&key) {
                                    window.value_drafts.insert(key.clone(), draft_from_stored(def, stored));
                                }
                                if let Some(draft) = window.value_drafts.get_mut(&key) {
                                    let before = draft_to_value(draft);
                                    match draft {
                                        ValueDraft::Text(text) => {
                                            let hint = match def.kind {
                                                AttrType::Date => "YYYY-MM-DD",
                                                AttrType::Url => "https://...",
                                                _ => "",
                                            };
                                            ui.add(egui::TextEdit::singleline(text).desired_width(320.0).hint_text(hint));
                                        }
                                        ValueDraft::Rich(editor) => editor.show(ui, &format!("bpmndocs-value-{}", def.id), &i18n::tr("bpmndocs.value")),
                                        ValueDraft::Choice(choice) => {
                                            egui::ComboBox::from_id_salt(("bpmndocs-choice", &def.id)).selected_text(if choice.is_empty() { i18n::tr("bpmndocs.none") } else { choice.clone() }).show_ui(ui, |ui| {
                                                ui.selectable_value(choice, String::new(), i18n::tr("bpmndocs.none"));
                                                for option in &def.options {
                                                    ui.selectable_value(choice, option.clone(), option);
                                                }
                                            });
                                        }
                                        ValueDraft::Multi(items) => {
                                            ui.horizontal_wrapped(|ui| {
                                                for option in &def.options {
                                                    let mut on = items.contains(option);
                                                    if ui.checkbox(&mut on, option).changed() {
                                                        if on {
                                                            items.insert(option.clone());
                                                        } else {
                                                            items.remove(option);
                                                        }
                                                    }
                                                }
                                            });
                                        }
                                        ValueDraft::Table(rows) => {
                                            let mut remove = None;
                                            for (row_index, row) in rows.iter_mut().enumerate() {
                                                ui.horizontal_wrapped(|ui| {
                                                    for column in &def.columns {
                                                        ui.label(column.name.trim());
                                                        let cell = row.entry(column.name.clone()).or_default();
                                                        let width = if column.kind == ColumnType::Choice { 110.0 } else { 130.0 };
                                                        if column.kind == ColumnType::Choice {
                                                            egui::ComboBox::from_id_salt(("bpmndocs-cell", &def.id, row_index, &column.name)).selected_text(if cell.is_empty() { i18n::tr("bpmndocs.none") } else { cell.clone() }).show_ui(ui, |ui| {
                                                                ui.selectable_value(cell, String::new(), i18n::tr("bpmndocs.none"));
                                                                for option in &column.options {
                                                                    ui.selectable_value(cell, option.clone(), option);
                                                                }
                                                            });
                                                        } else {
                                                            ui.add(egui::TextEdit::singleline(cell).desired_width(width));
                                                        }
                                                    }
                                                    if ui.button(i18n::tr("bpmndocs.remove_row")).clicked() {
                                                        remove = Some(row_index);
                                                    }
                                                });
                                            }
                                            if let Some(index) = remove {
                                                rows.remove(index);
                                            }
                                            if ui.button(i18n::tr("bpmndocs.add_row")).clicked() {
                                                rows.push(BTreeMap::new());
                                            }
                                        }
                                    }
                                    if draft_to_value(draft) != before {
                                        window.value_dirty = true;
                                    }
                                }
                            });
                        }
                        if ui.add_enabled(!applicable.is_empty(), egui::Button::new(i18n::tr("bpmndocs.save_values"))).clicked() {
                            save_values = true;
                        }
                    }
                    None => {
                        ui.label(i18n::tr("bpmndocs.select_element"));
                    }
                }
                ui.separator();
                ui.checkbox(&mut window.import_append, i18n::tr("bpmndocs.append_on_import"));
                if !window.status.is_empty() {
                    ui.label(egui::RichText::new(&window.status).small());
                }
            });
        }
    });

    if new_definition {
        window.def_selected = None;
        window.def_form = Some(DefForm::default());
    }
    if let Some(form) = &window.def_form {
        if delete_definition {
            if let Some(id) = &form.id {
                match engine.remove_bpmn_attribute(id) {
                    Ok(name) => {
                        window.status = i18n::trf("bpmndocs.removed", &[("name", &name)]);
                        window.def_form = None;
                        window.def_selected = None;
                        window.refresh(engine, page, selected);
                        outcome.changed = true;
                    }
                    Err(error) => window.status = i18n::engine(&error),
                }
            }
        } else if move_definition != 0 {
            if let Some(id) = &form.id {
                match engine.move_bpmn_attribute(id, move_definition) {
                    Ok(()) => {
                        window.refresh(engine, page, selected);
                        if let Some(form) = window.def_form.clone() {
                            window.def_selected = form.id.clone();
                        }
                        outcome.changed = true;
                    }
                    Err(error) => window.status = i18n::engine(&error),
                }
            }
        } else if save_definition {
            match form.to_json().and_then(|json| engine.define_bpmn_attribute(&json)) {
                Ok(stored) => {
                    let saved: Value = serde_json::from_str(&stored).unwrap_or(Value::Null);
                    window.status = i18n::trf("bpmndocs.definition_saved", &[("name", saved["name"].as_str().unwrap_or(""))]);
                    window.def_selected = saved["id"].as_str().map(str::to_string);
                    window.def_form = serde_json::from_str::<AttributeDef>(&stored).ok().map(|def| DefForm::from_def(&def));
                    window.refresh(engine, page, selected);
                    // keep the saved definition chosen and its form open
                    if let Some(docs) = &window.docs {
                        if let Some(def) = docs.attributes.iter().find(|def| Some(def.id.as_str()) == window.def_selected.as_deref()) {
                            window.def_form = Some(DefForm::from_def(def));
                        }
                    }
                    outcome.changed = true;
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
    }
    if export_attributes {
        if let Some(path) = crate::file_dialog::save_attributes("attributes.xml") {
            match engine.export_bpmn_attributes_xml() {
                Ok(xml) => match crate::host::write_file(&path, xml.as_bytes()) {
                    Ok(()) => window.status = i18n::trf("bpmndocs.exported_to", &[("path", &path.display().to_string())]),
                    Err(error) => window.status = i18n::engine(&error.to_string()),
                },
                Err(error) => window.status = i18n::engine(&error),
            }
        }
    }
    if import_attributes {
        if let Some(path) = crate::file_dialog::open_attributes() {
            match std::fs::read(&path) {
                Ok(bytes) => match engine.import_bpmn_attributes_xml(&bytes, window.import_append) {
                    Ok(summary) => {
                        window.status = i18n::trf("bpmndocs.imported", &[("summary", &summary)]);
                        window.refresh(engine, page, selected);
                        outcome.changed = true;
                    }
                    Err(error) => window.status = i18n::engine(&error),
                },
                Err(error) => window.status = i18n::engine(&error.to_string()),
            }
        }
    }
    if save_docs {
        let mut documents = Vec::new();
        if let Some(docs) = &window.docs {
            if let Some(process) = docs.processes.get(window.process) {
                if let Some((editor, dirty)) = window.process_drafts.get(&process.id) {
                    if *dirty {
                        documents.push(json!({"target":"process","id":process.id,"text":editor.to_stored(),"format":"plain"}));
                    }
                }
            }
            if let Some(draft) = &window.element_draft {
                if draft.dirty {
                    documents.push(json!({"target":"element","id":draft.shape,"text":draft.editor.to_stored(),"format":"plain"}));
                }
            }
        }
        if documents.is_empty() {
            window.status = i18n::tr("bpmndocs.nothing_to_save");
        } else {
            match engine.apply_bpmn_docs_edits(page, &json!({"documents": documents})) {
                Ok(()) => {
                    window.status = i18n::tr("bpmndocs.saved");
                    window.refresh(engine, page, selected);
                    outcome.changed = true;
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
    }
    if save_values {
        if let (Some(shape), Some(docs)) = (window.value_shape.clone(), window.docs.clone()) {
            let mut values = Vec::new();
            for def in docs.attributes.iter() {
                if let Some(draft) = window.value_drafts.get(&(shape.clone(), def.id.clone())) {
                    values.push(json!({"shape":shape,"attribute":def.id,"value":draft_to_value(draft)}));
                }
            }
            if values.is_empty() {
                window.status = i18n::tr("bpmndocs.nothing_to_save");
            } else {
                match engine.apply_bpmn_docs_edits(page, &json!({"values": values})) {
                    Ok(()) => {
                        window.status = i18n::tr("bpmndocs.values_saved");
                        window.refresh(engine, page, selected);
                        outcome.changed = true;
                    }
                    Err(error) => window.status = i18n::engine(&error),
                }
            }
        }
    }
    if let Some(shape) = select_shape.take() {
        let _ = shape;
    }
    window.open = open;
    outcome
}

fn window_has_dirty(window: &BpmnDocsWindow) -> bool {
    window.process_drafts.values().any(|(_, dirty)| *dirty) || window.element_draft.as_ref().is_some_and(|draft| draft.dirty) || window.value_dirty
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_editor_round_trips_plain_rich_and_list_text() {
        assert_eq!(RichEditor::load("plain text").to_stored(), "plain text");
        assert_eq!(RichEditor::load("").to_stored(), "");
        let rich = "<p>Hello <strong>bold</strong> and <em>italic</em> <u>underlined</u> with <a href=\"https://example.test\">a link</a>.</p><ul><li>One</li><li>Two</li></ul>";
        let stored = RichEditor::load(rich).to_stored();
        assert!(stored.contains("<strong>bold</strong>") && stored.contains("<em>italic</em>") && stored.contains("<u>underlined</u>"), "{stored}");
        assert!(stored.contains("<a href=\"https://example.test\">a link</a>"), "{stored}");
        assert!(stored.contains("<ul><li>One</li><li>Two</li></ul>"), "{stored}");
        let again = RichEditor::load(&stored).to_stored();
        assert_eq!(again, stored, "the editor's own HTML loads and saves back to the same text");
        let plain = RichEditor::load("node <doc> & more").to_stored();
        assert_eq!(plain, "node <doc> & more", "a plain line with angle brackets stays plain");
    }

    #[test]
    fn rich_editor_formats_ranges_toggles_lists_links_and_tracks_edits() {
        let mut editor = RichEditor::load("Hello world");
        editor.toggle_flag((0, 5), |style| &mut style.bold);
        assert_eq!(editor.to_stored(), "<p><strong>Hello</strong> world</p>");
        editor.toggle_flag((0, 5), |style| &mut style.bold);
        assert_eq!(editor.to_stored(), "Hello world", "the second toggle takes bold off");
        editor.toggle_flag((6, 11), |style| &mut style.italic);
        editor.toggle_flag((0, 5), |style| &mut style.underline);
        assert_eq!(editor.to_stored(), "<p><u>Hello</u> <em>world</em></p>");
        // ranges split and merge spans
        editor.toggle_flag((2, 8), |style| &mut style.bold);
        assert!(editor.to_stored().contains("<strong>") && editor.to_stored().contains("<em>"), "{}", editor.to_stored());
        // a link must be one of the safe schemes; an unsafe one leaves the text unchanged
        let mut linked = RichEditor::load("Read this");
        linked.set_link((5, 9), Some("https://example.test/x".to_string()));
        assert_eq!(linked.to_stored(), "<p>Read <a href=\"https://example.test/x\">this</a></p>");
        let before = linked.to_stored();
        linked.set_link((0, 4), Some("javascript:alert(1)".to_string()));
        assert_eq!(linked.to_stored(), before, "an unsafe link is refused");
        linked.set_link((5, 9), None);
        assert_eq!(linked.to_stored(), "Read this");
        // list kinds are per line
        let mut listed = RichEditor::load("One\nTwo\nThree");
        listed.selection = Some((0, 8));
        listed.toggle_list(ParagraphKind::Bullet);
        assert_eq!(listed.to_stored(), "<ul><li>One</li><li>Two</li></ul><p>Three</p>");
        listed.selection = Some((4, 8));
        listed.toggle_list(ParagraphKind::Numbered);
        assert_eq!(listed.to_stored(), "<ul><li>One</li></ul><ol><li>Two</li></ol><p>Three</p>");
        listed.toggle_list(ParagraphKind::Numbered);
        assert_eq!(listed.to_stored(), "<ul><li>One</li></ul><p>Two</p><p>Three</p>");
        // typing before formatted text shifts the span; deleting the formatted text drops the empty span
        let mut edited = RichEditor::load("<p>Hello <strong>world</strong></p>");
        let old_plain = edited.plain.clone();
        let old_kinds = edited.kinds.clone();
        edited.plain = "Say Hello world".to_string();
        edited.reconcile(&old_plain, &old_kinds);
        assert_eq!(edited.to_stored(), "<p>Say Hello <strong>world</strong></p>");
        let old_plain = edited.plain.clone();
        let old_kinds = edited.kinds.clone();
        edited.plain = "Say Hello ".to_string();
        edited.reconcile(&old_plain, &old_kinds);
        assert!(edited.spans.is_empty(), "the removed text leaves no empty span");
        assert_eq!(edited.to_stored(), "Say Hello");
    }
}
