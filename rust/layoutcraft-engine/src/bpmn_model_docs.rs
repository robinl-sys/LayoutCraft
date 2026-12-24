//! Model-wide BPMN documentation (BP-60/BP-80 slice, docs/86-bpmn-model-docs.md): the documentation of several pages of a drawing
//! in one document — an interactive HTML page with a process list, search, element anchors and deep links; a Word document with one
//! section per page; and one CSV/XLSX elements table with a Page column. Built from the per-page builders (`bpmn_documentation`), so
//! it says what each page says and nothing invented. Changes nothing.

use std::collections::HashSet;

use crate::bpmn::{column_letters, csv_field, escape_html, xml_text, zip_parts, BpmnDocumentation, GLOSSARY};
use crate::Engine;

/// The built-in styles of the model-wide documentation: the default look and a classic serif look.
pub const MODEL_DOC_STYLES: [&str; 2] = ["default", "classic"];

/// A user-editable documentation style: a name, a serif or sans-serif text family and a palette of `#rrggbb` colours. Built from
/// the built-in `default` or `classic` style, it changes the HTML CSS, the Word heading styles and the PDF fonts and colours while the
/// content, selection rules and layout stay the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BpmnModelDocStyle {
    pub name: String,
    pub serif: bool,
    pub paper: String,
    pub body: String,
    pub heading: String,
    pub muted: String,
    pub rule: String,
    pub grid: String,
    pub head_fill: String,
}

impl Default for BpmnModelDocStyle {
    fn default() -> Self {
        BpmnModelDocStyle::default_style()
    }
}

fn valid_hex_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

impl BpmnModelDocStyle {
    /// The built-in default look: sans-serif text, black headings and light grey rules and table headers.
    pub fn default_style() -> BpmnModelDocStyle {
        BpmnModelDocStyle {
            name: "Default".to_string(),
            serif: false,
            paper: "#ffffff".to_string(),
            body: "#111111".to_string(),
            heading: "#111111".to_string(),
            muted: "#444444".to_string(),
            rule: "#cccccc".to_string(),
            grid: "#bbbbbb".to_string(),
            head_fill: "#f2f2f2".to_string(),
        }
    }

    /// The built-in classic look: serif text, deep-blue headings and rules, warm paper and tinted table headers.
    pub fn classic_style() -> BpmnModelDocStyle {
        BpmnModelDocStyle {
            name: "Classic".to_string(),
            serif: true,
            paper: "#fbfaf7".to_string(),
            body: "#17212b".to_string(),
            heading: "#12355b".to_string(),
            muted: "#4a5560".to_string(),
            rule: "#12355b".to_string(),
            grid: "#9aa9b8".to_string(),
            head_fill: "#e8eef5".to_string(),
        }
    }

    /// Checks the name and every colour; a style constructed by hand is checked the same way as one read from JSON.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("the style name must be 1 to 80 characters".to_string());
        }
        for (field, value) in [
            ("paper", &self.paper),
            ("body", &self.body),
            ("heading", &self.heading),
            ("muted", &self.muted),
            ("rule", &self.rule),
            ("grid", &self.grid),
            ("headFill", &self.head_fill),
        ] {
            if !valid_hex_color(value) {
                return Err(format!("{field} must be a colour in #rrggbb form, not \"{value}\""));
            }
        }
        Ok(())
    }

    /// Reads a style file: a JSON object with optional `name` (1 to 80 characters), `basedOn` (`default` or `classic`), `serif`
    /// (true or false) and colours `paper`, `body`, `heading`, `muted`, `rule`, `grid` and `headFill` in `#rrggbb` form. Missing
    /// fields come from the base style; unknown fields, wrong types and bad colours are refused with a plain sentence.
    pub fn parse_json(text: &str) -> Result<BpmnModelDocStyle, String> {
        const FIELDS: [&str; 10] = ["name", "basedOn", "serif", "paper", "body", "heading", "muted", "rule", "grid", "headFill"];
        let value: serde_json::Value = serde_json::from_str(text).map_err(|error| format!("the style file is not valid JSON: {error}"))?;
        let object = value.as_object().ok_or("a style file must be a JSON object")?;
        for key in object.keys() {
            if !FIELDS.contains(&key.as_str()) {
                return Err(format!("unknown style field \"{key}\" (use name, basedOn, serif, paper, body, heading, muted, rule, grid or headFill)"));
            }
        }
        let mut style = match object.get("basedOn") {
            None | Some(serde_json::Value::Null) => BpmnModelDocStyle::default_style(),
            Some(serde_json::Value::String(base)) => match base.trim().to_ascii_lowercase().as_str() {
                "default" => BpmnModelDocStyle::default_style(),
                "classic" => BpmnModelDocStyle::classic_style(),
                other => return Err(format!("unknown basedOn style \"{other}\" (use default or classic)")),
            },
            Some(_) => return Err("basedOn must be text (default or classic)".to_string()),
        };
        style.name = "Custom".to_string();
        if let Some(value) = object.get("name") {
            let name = value.as_str().ok_or("name must be text")?.trim();
            if name.is_empty() || name.chars().count() > 80 {
                return Err("the style name must be 1 to 80 characters".to_string());
            }
            style.name = name.to_string();
        }
        if let Some(value) = object.get("serif") {
            style.serif = value.as_bool().ok_or("serif must be true or false")?;
        }
        let color = |key: &str| -> Result<Option<String>, String> {
            match object.get(key) {
                None => Ok(None),
                Some(serde_json::Value::String(text)) if valid_hex_color(text) => Ok(Some(text.to_ascii_lowercase())),
                Some(_) => Err(format!("{key} must be a colour in #rrggbb form")),
            }
        };
        if let Some(value) = color("paper")? {
            style.paper = value;
        }
        if let Some(value) = color("body")? {
            style.body = value;
        }
        if let Some(value) = color("heading")? {
            style.heading = value;
        }
        if let Some(value) = color("muted")? {
            style.muted = value;
        }
        if let Some(value) = color("rule")? {
            style.rule = value;
        }
        if let Some(value) = color("grid")? {
            style.grid = value;
        }
        if let Some(value) = color("headFill")? {
            style.head_fill = value;
        }
        style.validate()?;
        Ok(style)
    }
}

/// The resolved style of one export: a built-in look or a validated user style.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ModelDocStyleChoice<'a> {
    Default,
    Classic,
    Custom(&'a BpmnModelDocStyle),
}

fn model_doc_style(options: &BpmnModelDocOptions) -> Result<ModelDocStyleChoice<'_>, String> {
    if let Some(custom) = options.custom_style.as_ref() {
        custom.validate()?;
        return Ok(ModelDocStyleChoice::Custom(custom));
    }
    let template = options.style.trim();
    match template {
        "default" => Ok(ModelDocStyleChoice::Default),
        "classic" => Ok(ModelDocStyleChoice::Classic),
        _ => Err(format!("unknown documentation style \"{template}\" (use default or classic)")),
    }
}

/// The choices for one model-wide documentation export: the pages and their order, the title, the style and per-page element
/// selection. The default means every page in drawing order, the drawing's name, the `default` style and every element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BpmnModelDocOptions {
    /// Page indexes to include, in publication order; `None` means every page in drawing order.
    pub pages: Option<Vec<usize>>,
    /// The document title; `None` or blank means the drawing's name or "Process documentation".
    pub title: Option<String>,
    /// One of `MODEL_DOC_STYLES`; blank is refused. Ignored when `custom_style` is set.
    pub style: String,
    /// A user style (see `BpmnModelDocStyle::parse_json`) that overrides `style`; `None` uses the built-in style.
    pub custom_style: Option<BpmnModelDocStyle>,
    /// `(page, element ids)` pairs restricting that page's elements table to the listed BPMN element ids (flow nodes and sequence
    /// flows). A page not listed includes every element; an empty id list includes none. Ids must be on the page and are listed
    /// once; pages must be among the selected pages.
    pub elements: Vec<(usize, Vec<String>)>,
}

impl Default for BpmnModelDocOptions {
    fn default() -> Self {
        BpmnModelDocOptions { pages: None, title: None, style: "default".to_string(), custom_style: None, elements: Vec::new() }
    }
}

/// One flow node or sequence flow of a page that the model-wide elements table can include.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BpmnModelDocElement {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// One of the five model-wide documentation formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BpmnModelDocFormat {
    Html,
    Csv,
    Xlsx,
    Docx,
    Pdf,
}

impl BpmnModelDocFormat {
    /// Reads a format name from a command line or JSON: `html`, `csv`, `xlsx`, `docx` or `pdf` (any case).
    pub fn parse(text: &str) -> Result<BpmnModelDocFormat, String> {
        let cleaned = text.trim();
        match cleaned.to_ascii_lowercase().as_str() {
            "html" => Ok(BpmnModelDocFormat::Html),
            "csv" => Ok(BpmnModelDocFormat::Csv),
            "xlsx" => Ok(BpmnModelDocFormat::Xlsx),
            "docx" => Ok(BpmnModelDocFormat::Docx),
            "pdf" => Ok(BpmnModelDocFormat::Pdf),
            _ => Err(format!("unknown documentation format \"{cleaned}\" (use html, csv, xlsx, docx or pdf)")),
        }
    }

    /// The lower-case format name used on the command line, in JSON and as the output file extension.
    pub fn name(self) -> &'static str {
        match self {
            BpmnModelDocFormat::Html => "html",
            BpmnModelDocFormat::Csv => "csv",
            BpmnModelDocFormat::Xlsx => "xlsx",
            BpmnModelDocFormat::Docx => "docx",
            BpmnModelDocFormat::Pdf => "pdf",
        }
    }

    /// The file extension of the exported document.
    pub fn extension(self) -> &'static str {
        self.name()
    }
}

/// One model-wide documentation export in a chosen format.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnModelDocExport {
    pub bytes: Vec<u8>,
    /// How many pages with BPMN content the document includes.
    pub pages: usize,
    /// The file extension: `html`, `csv`, `xlsx`, `docx` or `pdf`.
    pub extension: &'static str,
}

fn model_doc_options(pages: Option<&[usize]>, title: Option<&str>, template: &str) -> BpmnModelDocOptions {
    BpmnModelDocOptions { pages: pages.map(|list| list.to_vec()), title: title.map(str::to_string), style: template.to_string(), custom_style: None, elements: Vec::new() }
}

/// The model-wide process documentation of the selected pages, in their order.
#[derive(Debug, Clone, PartialEq)]
pub struct BpmnModelDocumentation {
    pub title: String,
    /// The names of the pages that had BPMN content and are included, in order.
    pub pages: Vec<String>,
    /// One self-contained HTML page: process list, search, diagrams, element tables, anchors and deep links.
    pub html: String,
    /// The elements table of all selected pages as CSV, with a Page column first.
    pub csv: String,
    /// The elements table of all selected pages as an Excel workbook (`.xlsx`), with a Page column first.
    pub xlsx: Vec<u8>,
}

struct ModelPage {
    page: usize,
    name: String,
    docs: BpmnDocumentation,
    svg: String,
    /// The page's own safe process list (rich process descriptions rendered) taken from `bpmn_documentation`.
    processes_html: String,
}

fn anchor_part(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push('_');
    }
    out
}

fn search_text(parts: &[&str]) -> String {
    escape_html(&parts.iter().map(|part| part.to_lowercase()).collect::<Vec<_>>().join(" "))
}

fn attr_headers(attrs: &[crate::bpmn_docs::AttributeDef]) -> Vec<String> {
    attrs.iter().map(|def| def.name.trim().to_string()).collect()
}

fn model_csv(pages: &[ModelPage], attrs: &[crate::bpmn_docs::AttributeDef], any_performers: bool) -> String {
    let mut head: Vec<String> = ["Page", "Name", "Type", "Pool / lane", "Documentation"].iter().map(|name| name.to_string()).collect();
    if any_performers {
        head.push("Performers".to_string());
    }
    head.extend(attr_headers(attrs).iter().map(|name| csv_field(name)));
    let mut lines = vec![head.join(",")];
    for page in pages {
        for row in &page.docs.rows {
            let mut cells = vec![page.name.clone(), row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
            if any_performers {
                cells.push(row.performers.join(", "));
            }
            cells.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
            lines.push(cells.iter().map(|value| csv_field(value)).collect::<Vec<_>>().join(","));
        }
    }
    lines.join("\r\n") + "\r\n"
}

fn table_xlsx(table: &[Vec<String>], widths: &[usize]) -> Result<Vec<u8>, String> {
    let escape = |text: &str| escape_html(&xml_text(text).chars().take(32_767).collect::<String>());
    let mut sheet = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><cols>");
    for column in 0..table[0].len() {
        let width = widths.get(column).copied().unwrap_or(32);
        sheet.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{width}\" customWidth=\"1\"/>", column + 1, column + 1));
    }
    sheet.push_str("</cols><sheetData>");
    for (r, cells) in table.iter().enumerate() {
        sheet.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, text) in cells.iter().enumerate() {
            sheet.push_str(&format!("<c r=\"{}{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", column_letters(c), r + 1, escape(text)));
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        ("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>")),
        ("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml", format!("{HEAD}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{RELS}\"><sheets><sheet name=\"Elements\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>")),
        ("xl/_rels/workbook.xml.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>")),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    zip_parts(parts.iter().map(|(name, text)| (*name, text.as_bytes())))
}

fn model_xlsx(pages: &[ModelPage], attrs: &[crate::bpmn_docs::AttributeDef], any_performers: bool) -> Result<Vec<u8>, String> {
    let mut head: Vec<String> = ["Page", "Name", "Type", "Pool / lane", "Documentation"].iter().map(|name| name.to_string()).collect();
    if any_performers {
        head.push("Performers".to_string());
    }
    head.extend(attr_headers(attrs));
    let mut table = vec![head];
    for page in pages {
        for row in &page.docs.rows {
            let mut cells = vec![page.name.clone(), row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
            if any_performers {
                cells.push(row.performers.join(", "));
            }
            cells.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
            table.push(cells);
        }
    }
    let mut widths = vec![24, 32, 24, 24, 60];
    if any_performers {
        widths.push(32);
    }
    widths.extend(std::iter::repeat_n(32, attrs.len()));
    table_xlsx(&table, &widths)
}

fn custom_html_css(style: &BpmnModelDocStyle) -> String {
    let family = if style.serif { "Georgia,'Times New Roman',serif" } else { "system-ui,sans-serif" };
    format!(
        "body{{font-family:{family};line-height:1.5;color:{};background:{}}}h1,h2,h3{{color:{}}}h2{{border-bottom:2px solid {}}}.process-list a{{color:{}}}th{{background:{}}}th,td{{border-color:{}}}.diagram{{border-color:{}}}tr:target{{background:{};outline-color:{}}}",
        style.body, style.paper, style.heading, style.heading, style.heading, style.head_fill, style.grid, style.grid, style.head_fill, style.heading
    )
}

fn model_html(title: &str, pages: &[ModelPage], attrs: &[crate::bpmn_docs::AttributeDef], any_performers: bool, look: &ModelDocStyleChoice<'_>) -> String {
    const CSS: &str = "body{font-family:system-ui,sans-serif;line-height:1.45;max-width:78rem;margin:0 auto;padding:1rem 1.25rem;color:#111;background:#fff}h1,h2,h3{line-height:1.2}h2{border-bottom:1px solid #ccc;padding-bottom:.25rem}nav.process-list ul{padding-left:1.25rem}.process-list a{color:#0b57a4;text-decoration:none}.process-list a:hover{text-decoration:underline}.toolbar{position:sticky;top:0;background:#fff;border-bottom:1px solid #ccc;padding:.6rem 0;display:flex;gap:.75rem;align-items:center;flex-wrap:wrap;z-index:2}.toolbar input{min-width:16rem;padding:.35rem .5rem;font:inherit}table{border-collapse:collapse;width:100%;margin:.5rem 0 1.5rem}th,td{border:1px solid #bbb;padding:.35rem .5rem;text-align:left;vertical-align:top}th{background:#f2f2f2;position:sticky;top:3.1rem}tr:target{background:#fff6c9;outline:2px solid #f0b400}.diagram{overflow:auto;border:1px solid #bbb;padding:.5rem;background:#fff}.note{color:#444}.anchor{color:inherit;text-decoration:none}.anchor:hover{text-decoration:underline}section.page{margin-top:2rem}.page-link{font-size:.85em;color:#666;margin-left:.35rem}dl dt{font-weight:600;margin-top:.5rem}@media print{body{max-width:none;margin:0;padding:0}.toolbar{display:none}th{position:static}.diagram{overflow:visible;border:0;padding:0;break-inside:avoid}.diagram svg{max-width:100%;height:auto}tr{break-inside:avoid}thead{display:table-header-group}section.page{break-before:page}a{color:inherit;text-decoration:none}}";
    let mut html = String::new();
    html.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>");
    html.push_str(&escape_html(title));
    html.push_str(" - process documentation</title>\n<style>");
    html.push_str(CSS);
    match look {
        ModelDocStyleChoice::Default => {}
        ModelDocStyleChoice::Classic => html.push_str("body{font-family:Georgia,'Times New Roman',serif;line-height:1.55;color:#17212b;background:#fbfaf7}h1,h2,h3{color:#12355b}h2{border-bottom:2px solid #12355b}.process-list a{color:#12355b}th{background:#e8eef5}tr:target{background:#fff3c4;outline-color:#12355b}"),
        ModelDocStyleChoice::Custom(style) => html.push_str(&custom_html_css(style)),
    }
    html.push_str("</style>\n</head>\n<body>\n<header>\n<h1>");
    html.push_str(&escape_html(title));
    html.push_str("</h1>\n<p class=\"note\">Model-wide process documentation made by LayoutCraft from the drawing, based on BPMN 2.0. It describes the diagrams; it is not an executable process and not a conformance claim.</p>\n</header>\n");
    let total_rows: usize = pages.iter().map(|page| page.docs.rows.len()).sum();
    html.push_str("<div class=\"toolbar\" role=\"search\"><label for=\"doc-search\">Search</label><input id=\"doc-search\" type=\"search\" placeholder=\"Filter processes and elements\" autocomplete=\"off\"><span id=\"doc-count\" aria-live=\"polite\">");
    html.push_str(&format!("{total_rows} element(s) shown"));
    html.push_str("</span></div>\n");
    html.push_str("<nav class=\"process-list\" aria-label=\"Processes\">\n<h2>Processes</h2>\n<ul>\n");
    for (index, page) in pages.iter().enumerate() {
        let page_anchor = format!("page-{}", index + 1);
        for line in &page.docs.processes {
            html.push_str(&format!(
                "<li class=\"process-entry\" data-search=\"{}\"><a href=\"#{}\">{}</a> <span class=\"page-link\">({})</span></li>\n",
                search_text(&[&page.name, line]),
                page_anchor,
                escape_html(line),
                escape_html(&page.name)
            ));
        }
    }
    html.push_str("</ul>\n</nav>\n");
    for (index, page) in pages.iter().enumerate() {
        let page_anchor = format!("page-{}", index + 1);
        html.push_str(&format!("<section class=\"page\" id=\"{page_anchor}\" aria-label=\"{}\">\n<h2>{}</h2>\n", escape_html(&page.name), escape_html(&page.name)));
        html.push_str("<h3>Processes</h3>\n");
        if page.processes_html.is_empty() {
            html.push_str("<ul>\n");
            for line in &page.docs.processes {
                html.push_str(&format!("<li>{}</li>\n", escape_html(line)));
            }
            html.push_str("</ul>\n");
        } else {
            html.push_str(&page.processes_html);
            html.push('\n');
        }
        html.push_str("<h3>Diagram</h3>\n<div class=\"diagram\">\n");
        html.push_str(&page.svg);
        html.push_str("\n</div>\n<h3>Elements</h3>\n<table>\n<thead><tr><th>Name</th><th>Type</th><th>Pool / lane</th><th>Documentation</th>");
        if any_performers {
            html.push_str("<th>Performers</th>");
        }
        for name in attr_headers(attrs) {
            html.push_str(&format!("<th>{}</th>", escape_html(&name)));
        }
        html.push_str("</tr></thead>\n<tbody>\n");
        for (row_index, row) in page.docs.rows.iter().enumerate() {
            let anchor = format!("{page_anchor}-el-{}-{}", anchor_part(&row.id), row_index + 1);
            let mut search: Vec<&str> = vec![&page.name, &row.name, &row.kind, &row.place];
            for text in &row.documentation {
                search.push(text);
            }
            for performer in &row.performers {
                search.push(performer);
            }
            for (_, plain, _) in &row.attributes {
                search.push(plain);
            }
            html.push_str(&format!("<tr class=\"element\" id=\"{anchor}\" data-search=\"{}\">", search_text(&search)));
            html.push_str(&format!(
                "<td><a class=\"anchor\" href=\"#{anchor}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td>",
                escape_html(&row.name),
                escape_html(&row.kind),
                escape_html(&row.place),
                row.documentation_html
            ));
            if any_performers {
                html.push_str(&format!("<td>{}</td>", escape_html(&row.performers.join(", "))));
            }
            for (_, _, attr_html) in &row.attributes {
                html.push_str(&format!("<td>{attr_html}</td>"));
            }
            html.push_str("</tr>\n");
        }
        if page.docs.rows.is_empty() {
            html.push_str(&format!("<tr><td colspan=\"{}\">No flow nodes or sequence flows are included for this page.</td></tr>\n", 4 + usize::from(any_performers) + attrs.len()));
        }
        html.push_str("</tbody>\n</table>\n");
        if !page.docs.notes.is_empty() {
            html.push_str("<h3>Notes about this page</h3>\n<ul>\n");
            for note in &page.docs.notes {
                html.push_str(&format!("<li>{}</li>\n", escape_html(note)));
            }
            html.push_str("</ul>\n");
        }
        html.push_str("</section>\n");
    }
    html.push_str("<section id=\"glossary\"><h2>Glossary</h2><dl>\n");
    for (term, meaning) in GLOSSARY {
        html.push_str(&format!("<dt>{}</dt><dd>{}</dd>\n", escape_html(term), escape_html(meaning)));
    }
    html.push_str("</dl></section>\n<script>\n(function () {\n  var input = document.getElementById('doc-search');\n  var count = document.getElementById('doc-count');\n  var rows = Array.prototype.slice.call(document.querySelectorAll('tr.element'));\n  var entries = Array.prototype.slice.call(document.querySelectorAll('.process-entry'));\n  function apply() {\n    var q = (input && input.value ? input.value : '').trim().toLowerCase();\n    var shown = 0;\n    rows.forEach(function (row) {\n      var hit = !q || (row.getAttribute('data-search') || '').indexOf(q) !== -1;\n      row.style.display = hit ? '' : 'none';\n      if (hit) { shown += 1; }\n    });\n    entries.forEach(function (entry) {\n      var hit = !q || (entry.getAttribute('data-search') || '').indexOf(q) !== -1;\n      entry.style.display = hit ? '' : 'none';\n    });\n    if (count) { count.textContent = shown + ' element(s) shown'; }\n  }\n  if (input) { input.addEventListener('input', apply); apply(); }\n})();\n</script>\n</body>\n</html>\n");
    html
}

fn png_side(png: &[u8], at: usize) -> Result<u32, String> {
    png.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).ok_or_else(|| "the page picture has no size".to_string())
}

fn model_docx(title: &str, pages: &[ModelPage], attrs: &[crate::bpmn_docs::AttributeDef], pictures: &[Option<Vec<u8>>], look: &ModelDocStyleChoice<'_>) -> Result<Vec<u8>, String> {
    let run = |text: &str, bold: bool| {
        let body = xml_text(text).split('\n').map(|line| format!("<w:t xml:space=\"preserve\">{}</w:t>", escape_html(line))).collect::<Vec<_>>().join("<w:br/>");
        format!("<w:r>{}{body}</w:r>", if bold { "<w:rPr><w:b/></w:rPr>" } else { "" })
    };
    let paragraph = |style: &str, text: &str| {
        let style = if style.is_empty() { String::new() } else { format!("<w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>") };
        format!("<w:p>{style}{}</w:p>", run(text, false))
    };
    let mut body = paragraph("Title", title);
    body.push_str(&paragraph("", "Model-wide process documentation made by LayoutCraft from the drawing, based on BPMN 2.0. It describes the diagrams; it is not an executable process and not a conformance claim."));
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"].iter().map(|side| format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:color=\"808080\"/>")).collect();
    let cells = |texts: &[String], head: bool| {
        let cells: String = texts.iter().map(|text| format!("<w:tc><w:p>{}</w:p></w:tc>", run(text, head))).collect();
        format!("<w:tr>{}{cells}</w:tr>", if head { "<w:trPr><w:tblHeader/></w:trPr>" } else { "" })
    };
    let any_performers = pages.iter().any(|page| page.docs.rows.iter().any(|row| !row.performers.is_empty()));
    for (index, page) in pages.iter().enumerate() {
        body.push_str(&paragraph("Heading1", &page.name));
        body.push_str(&paragraph("Heading2", "Processes"));
        for line in &page.docs.processes {
            body.push_str(&paragraph("", line));
        }
        if let Some(png) = pictures.get(index).and_then(|picture| picture.as_ref()) {
            let (width_px, height_px) = (png_side(png, 16)?, png_side(png, 20)?);
            let (width, height) = (f64::from(width_px / 2) / 96.0, f64::from(height_px / 2) / 96.0);
            let shrink = (6.5 / width).min(8.0 / height).min(1.0);
            let (cx, cy) = ((width * shrink * 914_400.0).round() as i64, (height * shrink * 914_400.0).round() as i64);
            let number = index + 1;
            let rid = format!("rId{}", index + 2);
            body.push_str(&paragraph("Heading2", "Diagram"));
            body.push_str(&format!("<w:p><w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{number}\" name=\"Diagram {number}\" descr=\"The process diagram; its elements are listed in the table below\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{number}\" name=\"diagram{number}.png\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"));
        }
        body.push_str(&paragraph("Heading2", "Elements"));
        let widths: Vec<u32> = {
            let mut widths = vec![1800, 1200, 1200, 1800];
            if any_performers {
                widths.push(1300);
            }
            if !attrs.is_empty() {
                let used: u32 = widths.iter().sum();
                let each = (9360u32.saturating_sub(used) / attrs.len() as u32).max(600);
                widths.extend(std::iter::repeat_n(each, attrs.len()));
            }
            widths
        };
        let grid: String = widths.iter().map(|width| format!("<w:gridCol w:w=\"{width}\"/>")).collect();
        body.push_str(&format!("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>{borders}</w:tblBorders></w:tblPr><w:tblGrid>{grid}</w:tblGrid>"));
        let mut head = vec!["Name".to_string(), "Type".to_string(), "Pool / lane".to_string(), "Documentation".to_string()];
        if any_performers {
            head.push("Performers".to_string());
        }
        head.extend(attr_headers(attrs));
        body.push_str(&cells(&head, true));
        for row in &page.docs.rows {
            let mut line = vec![row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
            if any_performers {
                line.push(row.performers.join(", "));
            }
            line.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
            body.push_str(&cells(&line, false));
        }
        body.push_str("</w:tbl>");
        if !page.docs.notes.is_empty() {
            body.push_str(&paragraph("Heading2", "Notes about this page"));
            for note in &page.docs.notes {
                body.push_str(&paragraph("", note));
            }
        }
    }
    body.push_str(&paragraph("Heading1", "Glossary"));
    for (term, meaning) in GLOSSARY {
        body.push_str(&format!("<w:p>{}{}</w:p>", run(&format!("{term}: "), true), run(meaning, false)));
    }
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let style = |id: &str, name: &str, size: u32| {
        let (serif, color, size) = match look {
            ModelDocStyleChoice::Default => (false, None, size),
            ModelDocStyleChoice::Classic => (true, Some("12355B".to_string()), size + 2),
            ModelDocStyleChoice::Custom(style) => (
                style.serif,
                Some(style.heading.trim_start_matches('#').to_ascii_uppercase()),
                if style.serif { size + 2 } else { size },
            ),
        };
        let fonts = if serif { "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/>" } else { "" };
        let color = color.map(|color| format!("<w:color w:val=\"{color}\"/>")).unwrap_or_default();
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/></w:pPr><w:rPr>{fonts}<w:b/>{color}<w:sz w:val=\"{size}\"/></w:rPr></w:style>")
    };
    let mut media: Vec<(String, Vec<u8>)> = Vec::new();
    let mut rels = format!("<Relationship Id=\"rId1\" Type=\"{RELS}/styles\" Target=\"styles.xml\"/>");
    for (index, picture) in pictures.iter().enumerate() {
        if let Some(png) = picture {
            let number = index + 1;
            rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"{RELS}/image\" Target=\"media/diagram{number}.png\"/>", index + 2));
            media.push((format!("word/media/diagram{number}.png"), png.clone()));
        }
    }
    let mut parts: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>").into_bytes()),
        ("_rels/.rels".into(), format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/officeDocument\" Target=\"word/document.xml\"/></Relationships>").into_bytes()),
        ("word/_rels/document.xml.rels".into(), format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>").into_bytes()),
        ("word/styles.xml".into(), format!("{HEAD}<w:styles xmlns:w=\"{W}\">{}{}{}</w:styles>", style("Title", "Title", 40), style("Heading1", "heading 1", 32), style("Heading2", "heading 2", 26)).into_bytes()),
        ("word/document.xml".into(), format!("{HEAD}<w:document xmlns:w=\"{W}\" xmlns:r=\"{RELS}\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>").into_bytes()),
    ];
    for (name, bytes) in media {
        parts.push((name, bytes));
    }
    // zip_parts borrows the names and bytes for the call; make owned slices stable
    let parts_ref: Vec<(&str, &[u8])> = parts.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    zip_parts(parts_ref.into_iter())
}

impl Engine {
    fn model_doc_page_list(&self, pages: Option<&[usize]>) -> Result<Vec<usize>, String> {
        let count = self.page_count().ok_or("no document")?;
        let list: Vec<usize> = match pages {
            Some(list) => list.to_vec(),
            None => (0..count).collect(),
        };
        if list.is_empty() {
            return Err("select at least one page to document.".to_string());
        }
        let mut seen = std::collections::HashSet::new();
        for &page in &list {
            if page >= count {
                return Err(format!("page {page} does not exist"));
            }
            if !seen.insert(page) {
                return Err(format!("page {page} is selected more than once"));
            }
        }
        Ok(list)
    }

    fn model_pages(&self, pages: Option<&[usize]>, element_filter: &[(usize, Vec<String>)]) -> Result<(String, Vec<ModelPage>), String> {
        let selected = self.model_doc_page_list(pages)?;
        let count = self.page_count().ok_or("no document")?;
        if !element_filter.is_empty() {
            let selected_set: HashSet<usize> = selected.iter().copied().collect();
            let mut seen_pages = HashSet::new();
            for (page, ids) in element_filter {
                if *page >= count {
                    return Err(format!("page {page} does not exist"));
                }
                if !selected_set.contains(page) {
                    return Err(format!("page {} is not one of the selected pages", page + 1));
                }
                if !seen_pages.insert(*page) {
                    return Err(format!("page {} is selected for element filtering more than once", page + 1));
                }
                let mut seen_ids = HashSet::new();
                for id in ids {
                    if id.trim().is_empty() {
                        return Err(format!("an element id for page {} is empty", page + 1));
                    }
                    if !seen_ids.insert(id.as_str()) {
                        return Err(format!("element \"{id}\" is selected more than once on page {}", page + 1));
                    }
                }
            }
        }
        let default_title = self.document().and_then(|document| document.name.clone()).filter(|name| !name.trim().is_empty()).unwrap_or_else(|| "Process documentation".to_string());
        let title = default_title;
        let mut out = Vec::new();
        for page in selected {
            let docs = match self.bpmn_documentation(page) {
                Ok(docs) => docs,
                Err(error) if error == "The page has no shapes of the BPMN stencil to write." => continue,
                Err(error) => return Err(format!("page {}: {error}", page + 1)),
            };
            let svg = match self.svg(page, false) {
                Some(Ok(svg)) => svg[svg.find("<svg").unwrap_or(0)..].to_string(),
                Some(Err(error)) => return Err(format!("page {}: {error}", page + 1)),
                None => return Err(format!("page {} has no picture", page + 1)),
            };
            let processes_html = docs
                .html
                .find("<h2>Processes</h2>")
                .and_then(|start| {
                    let after = &docs.html[start + "<h2>Processes</h2>".len()..];
                    let end = after.find("<h2>Diagram</h2>")?;
                    Some(after[..end].trim().to_string())
                })
                .unwrap_or_default();
            out.push(ModelPage { page, name: docs.title.clone(), docs, svg, processes_html });
        }
        for (page, ids) in element_filter {
            let Some(model_page) = out.iter_mut().find(|item| item.page == *page) else {
                if !ids.is_empty() {
                    return Err(format!("page {} has no BPMN elements to select from", page + 1));
                }
                continue;
            };
            let available: HashSet<&str> = model_page.docs.rows.iter().map(|row| row.id.as_str()).collect();
            for id in ids {
                if !available.contains(id.as_str()) {
                    return Err(format!("element \"{id}\" is not on page {}", page + 1));
                }
            }
            let keep: HashSet<&str> = ids.iter().map(String::as_str).collect();
            model_page.docs.rows.retain(|row| keep.contains(row.id.as_str()));
        }
        if out.is_empty() {
            return Err("none of the selected pages has a BPMN process to document.".to_string());
        }
        Ok((title, out))
    }

    fn model_documentation_inputs<'a>(&self, options: &'a BpmnModelDocOptions) -> Result<(ModelDocStyleChoice<'a>, String, Vec<ModelPage>, Vec<crate::bpmn_docs::AttributeDef>, bool), String> {
        let look = model_doc_style(options)?;
        let (default_title, pages) = self.model_pages(options.pages.as_deref(), &options.elements)?;
        let title = options.title.as_deref().map(str::trim).filter(|title| !title.is_empty()).map(str::to_string).unwrap_or(default_title);
        let attrs = pages.iter().find(|page| !page.docs.attributes.is_empty()).map(|page| page.docs.attributes.clone()).unwrap_or_default();
        let any_performers = pages.iter().any(|page| page.docs.rows.iter().any(|row| !row.performers.is_empty()));
        Ok((look, title, pages, attrs, any_performers))
    }

    /// The flow nodes and sequence flows of `page` whose ids the model-wide documentation element selection accepts, in table
    /// order; empty for a page without BPMN shapes. Changes nothing.
    pub fn bpmn_model_documentation_elements(&self, page: usize) -> Result<Vec<BpmnModelDocElement>, String> {
        let count = self.page_count().ok_or("no document")?;
        if page >= count {
            return Err(format!("page {page} does not exist"));
        }
        match self.bpmn_documentation(page) {
            Ok(docs) => Ok(docs.rows.iter().map(|row| BpmnModelDocElement { id: row.id.clone(), name: row.name.clone(), kind: row.kind.clone() }).collect()),
            Err(error) if error == "The page has no shapes of the BPMN stencil to write." => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Model-wide BPMN documentation of the selected pages (default: every page, in order): one interactive HTML document with a
    /// process list, search, element anchors and deep links; one CSV and one XLSX elements table with a Page column. A page without
    /// BPMN shapes is left out; if no selected page has a BPMN process the call is refused. `title` defaults to the drawing's name.
    /// Changes nothing.
    pub fn bpmn_model_documentation(&self, pages: Option<&[usize]>, title: Option<&str>) -> Result<BpmnModelDocumentation, String> {
        self.bpmn_model_documentation_with_options(&model_doc_options(pages, title, "default"))
    }

    /// The model-wide documentation in one of the built-in styles (`default` or `classic`; see `MODEL_DOC_STYLES`). The style
    /// changes the HTML CSS and the Word heading style; the content and selection rules are the same as `bpmn_model_documentation`.
    pub fn bpmn_model_documentation_with_style(&self, pages: Option<&[usize]>, title: Option<&str>, template: &str) -> Result<BpmnModelDocumentation, String> {
        self.bpmn_model_documentation_with_options(&model_doc_options(pages, title, template))
    }

    /// The model-wide documentation with full options: pages and order, title, built-in style and per-page element selection.
    /// Pages left out of `elements` include every element; an empty id list includes none; unknown or duplicate ids and pages not
    /// in the selected pages are refused. Changes nothing.
    pub fn bpmn_model_documentation_with_options(&self, options: &BpmnModelDocOptions) -> Result<BpmnModelDocumentation, String> {
        let (look, title, pages, attrs, any_performers) = self.model_documentation_inputs(options)?;
        let html = model_html(&title, &pages, &attrs, any_performers, &look);
        let csv = model_csv(&pages, &attrs, any_performers);
        let xlsx = model_xlsx(&pages, &attrs, any_performers)?;
        Ok(BpmnModelDocumentation { title, pages: pages.iter().map(|page| page.name.clone()).collect(), html, csv, xlsx })
    }

    /// The model-wide process documentation as a Word document (`.docx`): one section per selected page (processes, diagram as a
    /// picture, elements table, notes) and one glossary at the end. A page without BPMN shapes is left out. Changes nothing.
    pub fn bpmn_model_documentation_docx(&self, pages: Option<&[usize]>, title: Option<&str>) -> Result<Vec<u8>, String> {
        self.bpmn_model_documentation_docx_with_options(&model_doc_options(pages, title, "default"))
    }

    /// The model-wide Word document in one of the built-in styles (`default` or `classic`; see `MODEL_DOC_STYLES`).
    pub fn bpmn_model_documentation_docx_with_style(&self, pages: Option<&[usize]>, title: Option<&str>, template: &str) -> Result<Vec<u8>, String> {
        self.bpmn_model_documentation_docx_with_options(&model_doc_options(pages, title, template))
    }

    /// The model-wide Word document with full options (pages and order, title, built-in style and per-page element selection).
    pub fn bpmn_model_documentation_docx_with_options(&self, options: &BpmnModelDocOptions) -> Result<Vec<u8>, String> {
        let (look, title, pages, attrs, _any_performers) = self.model_documentation_inputs(options)?;
        let mut pictures = Vec::new();
        for page in &pages {
            let png = self.png_with_options(page.page, 2.0, false).ok_or_else(|| format!("page {} has no picture", page.page + 1))??;
            pictures.push(Some(png));
        }
        model_docx(&title, &pages, &attrs, &pictures, &look)
    }

    /// The model-wide process documentation as one PDF: a cover page (title, note, process list), then one section per selected
    /// page (processes, a 2x picture of the page diagram, the elements table with a repeated header and notes), then the glossary;
    /// page numbers are in the footer. `pages` selects and orders pages, `title` sets the document title. Changes nothing.
    pub fn bpmn_model_documentation_pdf(&self, pages: Option<&[usize]>, title: Option<&str>) -> Result<Vec<u8>, String> {
        self.bpmn_model_documentation_pdf_with_options(&model_doc_options(pages, title, "default"))
    }

    /// The model-wide PDF in one of the built-in styles (`default` or `classic`; see `MODEL_DOC_STYLES`). `classic` uses Times text,
    /// deep-blue headings, warm paper and tinted table headers; the content and selection rules are the same.
    pub fn bpmn_model_documentation_pdf_with_style(&self, pages: Option<&[usize]>, title: Option<&str>, template: &str) -> Result<Vec<u8>, String> {
        self.bpmn_model_documentation_pdf_with_options(&model_doc_options(pages, title, template))
    }

    /// The model-wide PDF document with full options (pages and order, title, built-in style and per-page element selection).
    pub fn bpmn_model_documentation_pdf_with_options(&self, options: &BpmnModelDocOptions) -> Result<Vec<u8>, String> {
        let (look, title, pages, attrs, any_performers) = self.model_documentation_inputs(options)?;
        let input: Vec<crate::bpmn_model_pdf::ModelPdfPage<'_>> = pages
            .iter()
            .map(|page| crate::bpmn_model_pdf::ModelPdfPage { page: page.page, name: &page.name, docs: &page.docs })
            .collect();
        crate::bpmn_model_pdf::model_pdf(self, &title, &input, &attrs, any_performers, &look)
    }

    /// Model-wide documentation in one of the five formats with the given options: the same bytes, included page count and file
    /// extension a host writes. Changes nothing.
    pub fn bpmn_model_documentation_export(&self, format: BpmnModelDocFormat, options: &BpmnModelDocOptions) -> Result<BpmnModelDocExport, String> {
        let extension = format.extension();
        match format {
            BpmnModelDocFormat::Html => {
                let doc = self.bpmn_model_documentation_with_options(options)?;
                Ok(BpmnModelDocExport { bytes: doc.html.into_bytes(), pages: doc.pages.len(), extension })
            }
            BpmnModelDocFormat::Csv => {
                let doc = self.bpmn_model_documentation_with_options(options)?;
                Ok(BpmnModelDocExport { bytes: doc.csv.into_bytes(), pages: doc.pages.len(), extension })
            }
            BpmnModelDocFormat::Xlsx => {
                let doc = self.bpmn_model_documentation_with_options(options)?;
                Ok(BpmnModelDocExport { bytes: doc.xlsx, pages: doc.pages.len(), extension })
            }
            BpmnModelDocFormat::Docx => {
                let doc = self.bpmn_model_documentation_with_options(options)?;
                let bytes = self.bpmn_model_documentation_docx_with_options(options)?;
                Ok(BpmnModelDocExport { bytes, pages: doc.pages.len(), extension })
            }
            BpmnModelDocFormat::Pdf => {
                let doc = self.bpmn_model_documentation_with_options(options)?;
                let bytes = self.bpmn_model_documentation_pdf_with_options(options)?;
                Ok(BpmnModelDocExport { bytes, pages: doc.pages.len(), extension })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_safe_and_unique_parts_keep_letters_digits_and_links() {
        assert_eq!(anchor_part("Task_1"), "Task_1");
        assert_eq!(anchor_part("a b/c"), "a_b_c");
        assert_eq!(anchor_part(""), "_");
    }
}
