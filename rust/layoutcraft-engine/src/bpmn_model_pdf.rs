//! Model-wide BPMN documentation as one PDF (BP-60/BP-80 slice, docs/86-bpmn-model-docs.md): a cover page with the title, the intro
//! note and the process list; then one section per selected page with its processes, a picture of the page diagram, its elements
//! table and notes; then the glossary. The text pages are vector PDF pages drawn with the standard fonts; each diagram is an embedded
//! Flate-compressed RGB picture. Our own layout; nothing copied. Changes nothing.

use std::io::Write;

use crate::bpmn::{BpmnDocumentation, GLOSSARY};
use crate::bpmn_docs::AttributeDef;
use crate::bpmn_model_docs::ModelDocStyleChoice;
use crate::pdf::{build_pdf, PdfPageOut};
use crate::svgpdf::{text_codes_lossy, text_width, PdfImage, PdfPage};
use crate::Engine;

pub(crate) struct ModelPdfPage<'a> {
    pub(crate) page: usize,
    pub(crate) name: &'a str,
    pub(crate) docs: &'a BpmnDocumentation,
}

const PAGE_W: f64 = 595.28;
const PAGE_H: f64 = 841.89;
const MARGIN_X: f64 = 42.0;
const MARGIN_TOP: f64 = 48.0;
const MARGIN_BOTTOM: f64 = 54.0;
const CONTENT_W: f64 = PAGE_W - 2.0 * MARGIN_X;

/// Standard font base name -> resource name. Every page lists all six so a page number can always use Helvetica.
const FONTS: [(&str, &str); 6] = [
    ("Helvetica", "F1"),
    ("Helvetica-Bold", "F2"),
    ("Helvetica-Oblique", "F3"),
    ("Times-Roman", "F4"),
    ("Times-Bold", "F5"),
    ("Times-Italic", "F6"),
];

type Rgb = (f64, f64, f64);

fn rgb(hex: u32) -> Rgb {
    (((hex >> 16) & 0xff) as f64 / 255.0, ((hex >> 8) & 0xff) as f64 / 255.0, (hex & 0xff) as f64 / 255.0)
}

fn num(n: f64) -> String {
    crate::svgutil::js_string(crate::svgutil::js_round(n * 1000.0) / 1000.0)
}

fn color_cmd(color: Rgb, stroke: bool) -> String {
    format!("{} {} {} {}", num(color.0), num(color.1), num(color.2), if stroke { "RG" } else { "rg" })
}

struct Theme {
    serif: bool,
    paper: Rgb,
    body: Rgb,
    heading: Rgb,
    muted: Rgb,
    rule: Rgb,
    grid: Rgb,
    head_fill: Rgb,
}

fn rgb_text(text: &str) -> Rgb {
    let hex = u32::from_str_radix(text.trim().trim_start_matches('#'), 16).unwrap_or(0);
    rgb(hex)
}

impl Theme {
    fn new(look: &ModelDocStyleChoice<'_>) -> Theme {
        match look {
            ModelDocStyleChoice::Default => Theme {
                serif: false,
                paper: rgb(0xffffff),
                body: rgb(0x111111),
                heading: rgb(0x111111),
                muted: rgb(0x444444),
                rule: rgb(0xcccccc),
                grid: rgb(0xbbbbbb),
                head_fill: rgb(0xf2f2f2),
            },
            ModelDocStyleChoice::Classic => Theme {
                serif: true,
                paper: rgb(0xfbfaf7),
                body: rgb(0x17212b),
                heading: rgb(0x12355b),
                muted: rgb(0x4a5560),
                rule: rgb(0x12355b),
                grid: rgb(0x9aa9b8),
                head_fill: rgb(0xe8eef5),
            },
            ModelDocStyleChoice::Custom(style) => Theme {
                serif: style.serif,
                paper: rgb_text(&style.paper),
                body: rgb_text(&style.body),
                heading: rgb_text(&style.heading),
                muted: rgb_text(&style.muted),
                rule: rgb_text(&style.rule),
                grid: rgb_text(&style.grid),
                head_fill: rgb_text(&style.head_fill),
            },
        }
    }

    fn body_name(&self) -> &'static str {
        if self.serif { "Times-Roman" } else { "Helvetica" }
    }

    fn bold_name(&self) -> &'static str {
        if self.serif { "Times-Bold" } else { "Helvetica-Bold" }
    }

    fn italic_name(&self) -> &'static str {
        if self.serif { "Times-Italic" } else { "Helvetica-Oblique" }
    }

    fn body_res(&self) -> &'static str {
        if self.serif { "F4" } else { "F1" }
    }

    fn bold_res(&self) -> &'static str {
        if self.serif { "F5" } else { "F2" }
    }

    fn italic_res(&self) -> &'static str {
        if self.serif { "F6" } else { "F3" }
    }
}

fn text_width_of(text: &str, base: &str, size: f64) -> f64 {
    text_width(&text_codes_lossy(text), size, base)
}

fn pdf_literal(codes: &[u32]) -> String {
    let mut out = String::from("(");
    for &c in codes {
        if matches!(c, 0x28 | 0x29 | 0x5c) {
            out.push('\\');
            out.push(c as u8 as char);
        } else if (32..127).contains(&c) {
            out.push(c as u8 as char);
        } else {
            out.push_str(&format!("\\{c:03o}"));
        }
    }
    out.push(')');
    out
}

/// Content-stream command for one text line whose line box starts `top` points below the page top.
fn text_cmd(x: f64, top: f64, text: &str, font: &str, size: f64, color: Rgb) -> String {
    if text.is_empty() {
        return String::new();
    }
    let codes = text_codes_lossy(text);
    let baseline = PAGE_H - (top + size * 0.8);
    format!("{} BT /{font} {} Tf {} {} Td {} Tj ET\n", color_cmd(color, false), num(size), num(x), num(baseline), pdf_literal(&codes))
}

fn stroke_cmd(x1: f64, y1: f64, x2: f64, y2: f64, color: Rgb, width: f64) -> String {
    format!("q {} {} w {} {} m {} {} l S Q\n", color_cmd(color, true), num(width), num(x1), num(y1), num(x2), num(y2))
}

fn rect_stroke_cmd(x: f64, y: f64, w: f64, h: f64, color: Rgb, width: f64) -> String {
    format!("q {} {} w {} {} {} {} re S Q\n", color_cmd(color, true), num(width), num(x), num(y), num(w), num(h))
}

fn rect_fill_cmd(x: f64, y: f64, w: f64, h: f64, color: Rgb) -> String {
    format!("q {} {} {} {} {} re f Q\n", color_cmd(color, false), num(x), num(y), num(w), num(h))
}

/// Break `text` into lines that fit `width` at `size` in the standard font `base`; newlines start a new line and long words are
/// split by character. Always returns at least one line.
fn wrap_text(text: &str, base: &str, size: f64, width: f64) -> Vec<String> {
    let width = width.max(8.0);
    let mut out = Vec::new();
    for paragraph in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let paragraph = paragraph.trim_end();
        if paragraph.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width_of(&candidate, base, size) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            let mut rest = word.to_string();
            while text_width_of(&rest, base, size) > width {
                let mut taken = String::new();
                let mut cut = 0usize;
                for (index, ch) in rest.char_indices() {
                    let next = format!("{taken}{ch}");
                    if text_width_of(&next, base, size) > width && !taken.is_empty() {
                        break;
                    }
                    taken.push(ch);
                    cut = index + ch.len_utf8();
                }
                if cut == 0 {
                    cut = rest.chars().next().map_or(0, char::len_utf8);
                }
                out.push(rest[..cut].to_string());
                rest = rest[cut..].to_string();
            }
            line = rest;
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

struct Writer<'a> {
    engine: &'a Engine,
    theme: Theme,
    pages: Vec<PdfPage>,
    /// The top of the next free line, in points below the page top.
    y: f64,
}

impl<'a> Writer<'a> {
    fn new(engine: &'a Engine, theme: Theme) -> Writer<'a> {
        let page = Self::blank_page(&theme);
        Writer { engine, theme, pages: vec![page], y: MARGIN_TOP }
    }

    fn blank_page(theme: &Theme) -> PdfPage {
        let mut content = String::new();
        content.push_str(&rect_fill_cmd(0.0, 0.0, PAGE_W, PAGE_H, theme.paper));
        PdfPage {
            content,
            fonts: FONTS.iter().map(|(base, res)| (base.to_string(), res.to_string())).collect(),
            gstates: Vec::new(),
            patterns: Vec::new(),
            images: Vec::new(),
            embedded: Vec::new(),
            width_pt: PAGE_W,
            height_pt: PAGE_H,
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Self::blank_page(&self.theme));
        self.y = MARGIN_TOP;
    }

    fn section_break(&mut self) {
        if self.y > MARGIN_TOP + 1.0 || self.pages.len() > 1 {
            self.new_page();
        }
    }

    fn push(&mut self, command: &str) {
        if let Some(page) = self.pages.last_mut() {
            page.content.push_str(command);
        }
    }

    fn ensure_space(&mut self, height: f64) {
        if self.y + height > PAGE_H - MARGIN_BOTTOM {
            self.new_page();
        }
    }

    fn heading(&mut self, text: &str, level: u8) {
        let (size, line_height, before, after) = match level {
            1 => (22.0, 28.0, 0.0, 10.0),
            2 => (15.0, 20.0, 8.0, 6.0),
            _ => (11.5, 15.0, 6.0, 2.0),
        };
        self.ensure_space(before + line_height + after);
        self.y += before;
        let font = self.theme.bold_res();
        let color = self.theme.heading;
        let command = text_cmd(MARGIN_X, self.y, text, font, size, color);
        self.push(&command);
        self.y += line_height;
        if level == 2 {
            let (r, g, b) = self.theme.rule;
            let width = if self.theme.serif { 1.0 } else { 0.5 };
            let y_pdf = PAGE_H - self.y;
            let command = stroke_cmd(MARGIN_X, y_pdf, PAGE_W - MARGIN_X, y_pdf, (r, g, b), width);
            self.push(&command);
            self.y += 4.0;
        }
        self.y += after;
    }

    fn paragraphs(&mut self, text: &str, base: &str, font: &str, size: f64, line_height: f64, color: Rgb, x: f64, width: f64, gap: f64) {
        let lines = wrap_text(text, base, size, width);
        for line in lines {
            self.ensure_space(line_height);
            if !line.is_empty() {
                let command = text_cmd(x, self.y, &line, font, size, color);
                self.push(&command);
            }
            self.y += line_height;
        }
        self.y += gap;
    }

    fn intro(&mut self, text: &str) {
        let base = self.theme.italic_name();
        let font = self.theme.italic_res();
        let color = self.theme.muted;
        self.paragraphs(text, base, font, 9.0, 12.0, color, MARGIN_X, CONTENT_W, 6.0);
    }

    fn bullets(&mut self, items: &[String]) {
        let base = self.theme.body_name();
        let font = self.theme.body_res();
        let color = self.theme.body;
        let size = 10.0;
        let line_height = 13.0;
        let text_x = MARGIN_X + 12.0;
        let width = CONTENT_W - 12.0;
        for item in items {
            let lines = wrap_text(item, base, size, width);
            for (index, line) in lines.iter().enumerate() {
                self.ensure_space(line_height);
                if index == 0 {
                    let bullet = text_cmd(MARGIN_X + 1.0, self.y, "\u{2022}", font, size, color);
                    self.push(&bullet);
                }
                if !line.is_empty() {
                    let command = text_cmd(text_x, self.y, line, font, size, color);
                    self.push(&command);
                }
                self.y += line_height;
            }
        }
        self.y += 2.0;
    }

    fn diagram(&mut self, page: usize) -> Result<(), String> {
        let (pixel_width, pixel_height, rgb) = self.engine.render_page_rgb(page, 2.0)?;
        let expected = pixel_width as usize * pixel_height as usize * 3;
        if pixel_width == 0 || pixel_height == 0 || rgb.len() != expected {
            return Err(format!("page {} has no picture", page + 1));
        }
        let max_height = PAGE_H - MARGIN_TOP - MARGIN_BOTTOM - 30.0;
        let mut width = CONTENT_W;
        let mut height = width * pixel_height as f64 / pixel_width as f64;
        if height > max_height {
            height = max_height;
            width = height * pixel_width as f64 / pixel_height as f64;
        }
        // Keep the "Diagram" heading together with its picture (the level-3 heading is 23 pt).
        self.ensure_space(23.0 + height + 6.0);
        self.heading("Diagram", 3);
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&rgb).map_err(|e| e.to_string())?;
        let rgb_flate = encoder.finish().map_err(|e| e.to_string())?;
        let content_width = CONTENT_W;
        let x = MARGIN_X + (content_width - width) / 2.0;
        let top = self.y;
        let y_pdf = PAGE_H - top - height;
        let name = format!("Im{}", self.pages.last().map_or(0, |page| page.images.len()));
        let mut commands = String::new();
        commands.push_str(&format!("q {} 0 0 {} {} {} cm /{} Do Q\n", num(width), num(height), num(x), num(y_pdf), name));
        commands.push_str(&rect_stroke_cmd(x, y_pdf, width, height, self.theme.grid, 0.5));
        if let Some(current) = self.pages.last_mut() {
            current.images.push((name, PdfImage { pixel_width, pixel_height, rgb_flate }));
            current.content.push_str(&commands);
        }
        self.y = top + height + 8.0;
        Ok(())
    }

    fn table_columns(headers: &[String]) -> Vec<f64> {
        let weights: Vec<f64> = headers
            .iter()
            .enumerate()
            .map(|(index, _)| match index {
                0 => 1.25,
                1 => 0.85,
                2 => 0.95,
                3 => 2.2,
                _ => 0.9,
            })
            .collect();
        let total: f64 = weights.iter().sum();
        weights.iter().map(|weight| CONTENT_W * weight / total).collect()
    }

    fn table_header_height(&self, headers: &[String], widths: &[f64], size: f64, line_height: f64, pad: f64) -> f64 {
        let base = self.theme.bold_name();
        let lines = headers.iter().zip(widths).map(|(text, width)| wrap_text(text, base, size, width - 2.0 * pad).len()).max().unwrap_or(1);
        lines as f64 * line_height + 2.0 * pad
    }

    fn draw_table_header(&mut self, headers: &[String], widths: &[f64], size: f64, line_height: f64, pad: f64) {
        let base = self.theme.bold_name();
        let font = self.theme.bold_res();
        let cells: Vec<Vec<String>> = headers.iter().zip(widths).map(|(text, width)| wrap_text(text, base, size, width - 2.0 * pad)).collect();
        let count = cells.iter().map(Vec::len).max().unwrap_or(1);
        self.draw_table_segment(&cells, 0, count, widths, size, line_height, pad, font, self.theme.heading, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_table_segment(&mut self, cells: &[Vec<String>], start: usize, count: usize, widths: &[f64], size: f64, line_height: f64, pad: f64, font: &str, color: Rgb, header: bool) {
        let height = count as f64 * line_height + 2.0 * pad;
        let top = self.y;
        let y_top = PAGE_H - top;
        let y_bottom = PAGE_H - (top + height);
        let mut commands = String::new();
        if header {
            commands.push_str(&rect_fill_cmd(MARGIN_X, y_bottom, CONTENT_W, height, self.theme.head_fill));
        }
        let grid = self.theme.grid;
        commands.push_str(&stroke_cmd(MARGIN_X, y_top, MARGIN_X + CONTENT_W, y_top, grid, 0.5));
        commands.push_str(&stroke_cmd(MARGIN_X, y_bottom, MARGIN_X + CONTENT_W, y_bottom, grid, 0.5));
        let mut x = MARGIN_X;
        for (column, lines) in cells.iter().enumerate() {
            let width = widths.get(column).copied().unwrap_or(0.0);
            commands.push_str(&stroke_cmd(x, y_top, x, y_bottom, grid, 0.5));
            for row_line in 0..count {
                if let Some(line) = lines.get(start + row_line) {
                    if !line.is_empty() {
                        let line_top = top + pad + row_line as f64 * line_height;
                        commands.push_str(&text_cmd(x + pad, line_top, line, font, size, color));
                    }
                }
            }
            x += width;
        }
        commands.push_str(&stroke_cmd(x, y_top, x, y_bottom, grid, 0.5));
        self.push(&commands);
        self.y += height;
    }

    fn table(&mut self, headers: &[String], rows: &[Vec<String>]) {
        if rows.is_empty() {
            let base = self.theme.italic_name();
            let font = self.theme.italic_res();
            let color = self.theme.muted;
            self.paragraphs("No flow nodes or sequence flows are included for this page.", base, font, 9.5, 12.5, color, MARGIN_X, CONTENT_W, 4.0);
            return;
        }
        let widths = Self::table_columns(headers);
        let size = 8.5;
        let line_height = 10.5;
        let pad = 3.0;
        let header_height = self.table_header_height(headers, &widths, size, line_height, pad);
        self.ensure_space(header_height + line_height + 2.0 * pad);
        self.draw_table_header(headers, &widths, size, line_height, pad);
        let base = self.theme.body_name();
        let font = self.theme.body_res();
        for row in rows {
            let mut cells: Vec<Vec<String>> = Vec::with_capacity(headers.len());
            for column in 0..headers.len() {
                let text = row.get(column).map_or("", String::as_str);
                cells.push(wrap_text(text, base, size, widths.get(column).copied().unwrap_or(CONTENT_W) - 2.0 * pad));
            }
            let total_lines = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let mut offset = 0usize;
            loop {
                let available = (PAGE_H - MARGIN_BOTTOM) - self.y - 2.0 * pad;
                let fit = (available / line_height).floor().max(0.0) as usize;
                if fit == 0 {
                    self.new_page();
                    self.draw_table_header(headers, &widths, size, line_height, pad);
                    continue;
                }
                let take = fit.min(total_lines - offset);
                self.draw_table_segment(&cells, offset, take, &widths, size, line_height, pad, font, self.theme.body, false);
                offset += take;
                if offset >= total_lines {
                    break;
                }
                self.new_page();
                self.draw_table_header(headers, &widths, size, line_height, pad);
            }
        }
        self.y += 4.0;
    }

    fn glossary(&mut self) {
        self.section_break();
        self.heading("Glossary", 2);
        let base = self.theme.body_name();
        let font = self.theme.body_res();
        let bold = self.theme.bold_res();
        let body = self.theme.body;
        let heading = self.theme.heading;
        for (term, meaning) in GLOSSARY {
            let lines = wrap_text(meaning, base, 9.5, CONTENT_W - 12.0);
            self.ensure_space(14.0 + 12.0);
            let command = text_cmd(MARGIN_X, self.y, term, bold, 10.0, heading);
            self.push(&command);
            self.y += 14.0;
            for line in lines {
                self.ensure_space(12.0);
                if !line.is_empty() {
                    let command = text_cmd(MARGIN_X + 12.0, self.y, &line, font, 9.5, body);
                    self.push(&command);
                }
                self.y += 12.0;
            }
            self.y += 4.0;
        }
    }

    fn finish(mut self, title: &str) -> Result<Vec<u8>, String> {
        let total = self.pages.len();
        let size = 8.0;
        let footer = (0.3, 0.3, 0.3);
        let top = PAGE_H - 24.0 - size * 0.8;
        for (index, page) in self.pages.iter_mut().enumerate() {
            let right = format!("Page {} of {}", index + 1, total);
            let right_width = text_width_of(&right, "Helvetica", size);
            let right_x = PAGE_W - MARGIN_X - right_width;
            let max_left = (right_x - 12.0 - MARGIN_X).max(0.0);
            let mut left: String = title.to_string();
            while !left.is_empty() && text_width_of(&left, "Helvetica", size) > max_left {
                left.pop();
            }
            let mut commands = String::new();
            if !left.is_empty() {
                commands.push_str(&text_cmd(MARGIN_X, top, &left, "F1", size, footer));
            }
            commands.push_str(&text_cmd(right_x, top, &right, "F1", size, footer));
            page.content.push_str(&commands);
            page.fonts.retain(|(_, resource)| page.content.contains(&format!("/{resource} ")));
        }
        let pages: Vec<PdfPageOut> = self.pages.into_iter().map(PdfPageOut::Vector).collect();
        build_pdf(&pages, title)
    }
}

fn table_headers(attrs: &[AttributeDef], any_performers: bool) -> Vec<String> {
    let mut headers: Vec<String> = ["Name", "Type", "Pool / lane", "Documentation"].iter().map(|name| name.to_string()).collect();
    if any_performers {
        headers.push("Performers".to_string());
    }
    headers.extend(attrs.iter().map(|def| def.name.trim().to_string()));
    headers
}

pub(crate) fn model_pdf(engine: &Engine, title: &str, pages: &[ModelPdfPage<'_>], attrs: &[AttributeDef], any_performers: bool, look: &ModelDocStyleChoice<'_>) -> Result<Vec<u8>, String> {
    let theme = Theme::new(look);
    let mut writer = Writer::new(engine, theme);
    writer.heading(title, 1);
    writer.intro("Model-wide process documentation made by LayoutCraft from the drawing, based on BPMN 2.0. It describes the diagrams; it is not an executable process and not a conformance claim.");
    writer.heading("Processes", 2);
    let mut entries = Vec::new();
    for page in pages {
        for line in &page.docs.processes {
            entries.push(format!("{line} ({})", page.name));
        }
    }
    if entries.is_empty() {
        writer.intro("No BPMN process is documented on the selected pages.");
    } else {
        writer.bullets(&entries);
    }
    let headers = table_headers(attrs, any_performers);
    for page in pages {
        writer.section_break();
        writer.heading(page.name, 2);
        writer.heading("Processes", 3);
        if page.docs.processes.is_empty() {
            writer.intro("No BPMN process is documented on this page.");
        } else {
            writer.bullets(&page.docs.processes);
        }
        writer.diagram(page.page)?;
        writer.heading("Elements", 3);
        let rows: Vec<Vec<String>> = page
            .docs
            .rows
            .iter()
            .map(|row| {
                let mut cells = vec![row.name.clone(), row.kind.clone(), row.place.clone(), row.documentation.join("\n")];
                if any_performers {
                    cells.push(row.performers.join(", "));
                }
                cells.extend(row.attributes.iter().map(|(_, plain, _)| plain.clone()));
                cells
            })
            .collect();
        writer.table(&headers, &rows);
        if !page.docs.notes.is_empty() {
            writer.heading("Notes about this page", 3);
            writer.bullets(&page.docs.notes);
        }
    }
    writer.glossary();
    writer.finish(title)
}
