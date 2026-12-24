//! OpenDocument spreadsheets (`.ods`) for the table import and link data: the first visible table (or one called by name) as rows
//! of cell text, read from `content.xml` following the OpenDocument (OASIS) format. Bounded by the part's size, the XML node
//! count and the table limits.
use std::io::{Cursor, Read};

use roxmltree::{Document, Node, ParsingOptions};

use crate::table_import::{MAX_COLUMNS, MAX_ROWS};

const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";
const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const STYLE: &str = "urn:oasis:names:tc:opendocument:xmlns:style:1.0";
const MIMETYPE: &str = "application/vnd.oasis.opendocument.spreadsheet";
const MAX_CONTENT: u64 = 32 << 20;
const MAX_NODES: u32 = 2_000_000;
/// The longest text kept of one cell, in bytes (a run of spaces is written as a count).
const MAX_CELL: usize = 32_768;

fn part(archive: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str, limit: u64) -> Option<String> {
    let mut text = String::new();
    archive.by_name(name).ok()?.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= limit).then_some(text)
}

/// Whether the bytes are an OpenDocument spreadsheet.
pub(crate) fn is_ods(bytes: &[u8]) -> bool {
    zip::ZipArchive::new(Cursor::new(bytes)).ok().and_then(|mut archive| part(&mut archive, "mimetype", 256)).is_some_and(|kind| kind.trim().starts_with(MIMETYPE))
}

/// The rows of the first visible table, or of the table called `sheet` (without case). Blank rows are skipped.
pub(crate) fn rows(bytes: &[u8], sheet: Option<&str>) -> Result<Vec<Vec<String>>, String> {
    let unreadable = "Could not read the workbook";
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| format!("{unreadable}: {error}"))?;
    let content = part(&mut archive, "content.xml", MAX_CONTENT).ok_or_else(|| format!("{unreadable}: it has no content.xml, or one over 32 MB"))?;
    let options = ParsingOptions { nodes_limit: MAX_NODES, ..ParsingOptions::default() };
    let document = Document::parse_with_options(&content, options).map_err(|error| format!("{unreadable}: {error}"))?;
    let hidden: Vec<&str> = document
        .descendants()
        .filter(|node| node.has_tag_name((STYLE, "table-properties")) && node.attribute((TABLE, "display")) == Some("false"))
        .filter_map(|node| node.parent()?.attribute((STYLE, "name")))
        .collect();
    let tables: Vec<Node> = document.descendants().filter(|node| node.has_tag_name((OFFICE, "spreadsheet"))).flat_map(|body| body.children()).filter(|node| node.has_tag_name((TABLE, "table"))).collect();
    let table = match sheet.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => tables.iter().find(|table| table.attribute((TABLE, "name")).is_some_and(|other| other.eq_ignore_ascii_case(name))).ok_or_else(|| format!("the workbook has no sheet called \"{name}\""))?,
        None => tables
            .iter()
            .find(|table| !table.attribute((TABLE, "style-name")).is_some_and(|style| hidden.contains(&style)))
            .or_else(|| tables.first())
            .ok_or("the workbook has no sheets")?,
    };
    let repeats = |node: Node, name: &str| node.attribute((TABLE, name)).and_then(|count| count.parse::<usize>().ok()).unwrap_or(1).max(1);
    let mut rows: Vec<Vec<String>> = Vec::new();
    // rows may sit in header or group elements inside the table
    for row in table.descendants().filter(|node| node.has_tag_name((TABLE, "table-row"))) {
        let mut cells: Vec<String> = Vec::new();
        let mut column = 0_usize;
        for cell in row.children().filter(|node| node.has_tag_name((TABLE, "table-cell")) || node.has_tag_name((TABLE, "covered-table-cell"))) {
            let count = repeats(cell, "number-columns-repeated");
            let text = cell_text(cell);
            if !text.is_empty() {
                if column.saturating_add(count) > MAX_COLUMNS {
                    return Err(format!("the worksheet has more than {MAX_COLUMNS} columns; the most is {MAX_COLUMNS}"));
                }
                cells.resize(column, String::new());
                cells.resize(column + count, text);
            }
            column = column.saturating_add(count);
        }
        if cells.is_empty() {
            continue;
        }
        let count = repeats(row, "number-rows-repeated");
        if rows.len().saturating_add(count) > MAX_ROWS {
            return Err(format!("the worksheet has more than {MAX_ROWS} rows of data; the most is {MAX_ROWS}"));
        }
        rows.extend(std::iter::repeat_n(cells, count));
    }
    Ok(rows)
}

/// What a cell shows for the diagram, as for an Excel workbook: a number as a plain number, TRUE/FALSE, a date as written in the
/// file, else the text of its paragraphs (not of its comment).
fn cell_text(cell: Node) -> String {
    let value = |name: &str| cell.attribute((OFFICE, name));
    match value("value-type") {
        Some("float" | "percentage" | "currency") => {
            if let Some(number) = value("value").and_then(|text| text.parse::<f64>().ok()) {
                return if number.fract() == 0.0 && number.abs() < 1e15 { format!("{number:.0}") } else { format!("{number}") };
            }
        }
        Some("boolean") => return value("boolean-value").unwrap_or_default().to_uppercase(),
        Some("date") => return value("date-value").unwrap_or_default().to_string(),
        _ => {}
    }
    let mut out = String::new();
    for (index, paragraph) in cell.children().filter(|node| node.has_tag_name((TEXT, "p"))).enumerate() {
        if index > 0 {
            out.push('\n');
        }
        for node in paragraph.descendants() {
            if out.len() >= MAX_CELL {
                return out;
            }
            // a comment may sit inside the paragraph
            if node.ancestors().any(|above| above.has_tag_name((OFFICE, "annotation"))) {
                continue;
            }
            if node.is_text() {
                out.push_str(node.text().unwrap_or_default());
            } else if node.has_tag_name((TEXT, "s")) {
                let count = node.attribute((TEXT, "c")).and_then(|count| count.parse::<usize>().ok()).unwrap_or(1);
                out.extend(std::iter::repeat_n(' ', count.min(MAX_CELL)));
            } else if node.has_tag_name((TEXT, "tab")) {
                out.push('\t');
            } else if node.has_tag_name((TEXT, "line-break")) {
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn ods(tables: &str) -> Vec<u8> {
        let content = format!(
            "<office:document-content xmlns:office='{OFFICE}' xmlns:table='{TABLE}' xmlns:text='{TEXT}' xmlns:style='{STYLE}'><office:automatic-styles><style:style style:name='gone'><style:table-properties table:display='false'/></style:style></office:automatic-styles><office:body><office:spreadsheet>{tables}</office:spreadsheet></office:body></office:document-content>"
        );
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in [("mimetype", MIMETYPE), ("content.xml", content.as_str())] {
            out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(text.as_bytes()).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    fn text(words: &str) -> String {
        format!("<table:table-cell office:value-type='string'><text:p>{words}</text:p></table:table-cell>")
    }

    #[test]
    fn an_opendocument_spreadsheet_becomes_the_same_csv_as_a_workbook() {
        let header = format!("<table:table-header-rows><table:table-row>{}{}{}</table:table-row></table:table-header-rows>", text("Id"), text("Name"), text("Boss"));
        let rows = format!(
            "<table:table-row><table:table-cell office:value-type='float' office:value='1'><text:p>1,00</text:p></table:table-cell>{}<table:table-cell table:number-columns-repeated='1000'/></table:table-row><table:table-row table:number-rows-repeated='1000000'><table:table-cell/></table:table-row>",
            text("<office:annotation><text:p>a note</text:p></office:annotation>Ada,<text:s text:c='2'/><text:span>A.</text:span>")
        );
        let bytes = ods(&format!("<table:table table:name='Hidden' table:style-name='gone'><table:table-row>{}</table:table-row></table:table><table:table table:name='People'>{header}{rows}</table:table>", text("no")));
        assert_eq!(crate::workbook::workbook_csv(&bytes, None).unwrap(), "Id,Name,Boss\n1,\"Ada,  A.\"\n");
        assert_eq!(crate::workbook::workbook_csv(&bytes, Some("hidden")).unwrap(), "no\n");
        assert!(crate::workbook::workbook_csv(&bytes, Some("Missing")).is_err());
    }

    #[test]
    fn repeats_and_nesting_that_would_fill_memory_are_refused() {
        let many = ods(&format!("<table:table><table:table-row table:number-rows-repeated='4000000000'>{}</table:table-row></table:table>", text("x")));
        assert!(rows(&many, None).is_err());
        let wide = ods("<table:table><table:table-row><table:table-cell table:number-columns-repeated='4000000000' office:value-type='float' office:value='1'/></table:table-row></table:table>");
        assert!(rows(&wide, None).is_err());
        let deep = ods(&format!("<table:table>{}{}</table:table>", "<table:table-row-group>".repeat(100_000), "</table:table-row-group>".repeat(100_000)));
        let _ = rows(&deep, None);
    }
}
