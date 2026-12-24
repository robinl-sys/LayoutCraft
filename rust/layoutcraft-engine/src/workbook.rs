//! Excel workbooks (`.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`; OpenDocument `.ods` is read by `ods.rs`) for the table import and link data: the first visible worksheet (or one
//! called by name) is turned into CSV text, so the column choices, preview, warnings and one undo step of `table_import` work the same.
//! The workbook part is read by `craft-xlsx` (vendored from craft-libs), bounded by its package, XML and record limits.
use craft_xlsx::{Limits, Package, SheetKind, Value, Visibility};

use crate::table_import::{MAX_COLUMNS, MAX_ROWS};
use crate::Engine;

impl Engine {
    /// Excel workbook bytes (`.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`) as CSV text for the table import and link data: the first visible
    /// worksheet, or the worksheet called `sheet` (without case). Cells show their saved values; dates stay serial numbers; formatting is not
    /// applied. Refused when the worksheet has more than 200 rows of data or 64 columns. See [`workbook_csv`].
    pub fn table_text_from_workbook(&self, bytes: &[u8], sheet: Option<&str>) -> Result<String, String> {
        workbook_csv(bytes, sheet)
    }
}

/// The CSV text of the first visible worksheet of an Excel workbook, or of the worksheet called `sheet` (without case). Blank rows
/// are skipped; a cell keeps its column place. Refused when the sheet is not a worksheet, has no such name, or has more than 200 rows
/// of data or 64 columns.
pub fn workbook_csv(bytes: &[u8], sheet: Option<&str>) -> Result<String, String> {
    if crate::ods::is_ods(bytes) {
        return Ok(csv(&crate::ods::rows(bytes, sheet)?));
    }
    let mut package = Package::open(bytes, &Limits::default()).map_err(|error| format!("Could not read the workbook: {error}"))?;
    let workbook = package.workbook().map_err(|error| format!("Could not read the workbook: {error}"))?;
    let wanted = sheet.map(str::trim).filter(|name| !name.is_empty());
    let entry = match wanted {
        Some(name) => workbook.sheets.iter().find(|entry| entry.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("the workbook has no sheet called \"{name}\""))?,
        None => workbook
            .sheets
            .iter()
            .find(|entry| entry.kind == SheetKind::Worksheet && entry.visibility == Visibility::Visible)
            .or_else(|| workbook.sheets.iter().find(|entry| entry.kind == SheetKind::Worksheet))
            .or_else(|| workbook.sheets.first())
            .ok_or("the workbook has no sheets")?,
    };
    if entry.kind != SheetKind::Worksheet {
        return Err(format!("the sheet \"{}\" is not a worksheet", entry.name));
    }
    let strings = package.shared_strings().map_err(|error| format!("Could not read the workbook: {error}"))?;
    let date_1904 = workbook.date_1904;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut too_many_rows, mut too_many_columns) = (false, false);
    package
        .sheet(entry, |row| {
            let mut cells: Vec<String> = Vec::new();
            let mut any = false;
            for cell in &row.cells {
                let column = cell.at.col as usize;
                if column >= MAX_COLUMNS {
                    too_many_columns = true;
                    continue;
                }
                if cells.len() <= column {
                    cells.resize(column + 1, String::new());
                }
                let text = cell_text(cell.value.resolve(&strings, date_1904));
                if !text.is_empty() {
                    any = true;
                }
                cells[column] = text;
            }
            if !any {
                return Ok(());
            }
            while cells.last().is_some_and(String::is_empty) {
                cells.pop();
            }
            if rows.len() >= MAX_ROWS {
                too_many_rows = true;
                return Ok(());
            }
            rows.push(cells);
            Ok(())
        })
        .map_err(|error| format!("Could not read the worksheet: {error}"))?;
    if too_many_columns {
        return Err(format!("the worksheet has more than {MAX_COLUMNS} columns; the most is {MAX_COLUMNS}"));
    }
    if too_many_rows {
        return Err(format!("the worksheet has more than {MAX_ROWS} rows of data; the most is {MAX_ROWS}"));
    }
    Ok(csv(&rows))
}

fn csv(rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    for row in rows {
        for (column, field) in row.iter().enumerate() {
            if column > 0 {
                out.push(',');
            }
            if field.contains([',', '"', '\n', '\r']) || field.starts_with(' ') || field.ends_with(' ') || field.starts_with('\t') || field.ends_with('\t') {
                out.push('"');
                for ch in field.chars() {
                    if ch == '"' {
                        out.push('"');
                    }
                    out.push(ch);
                }
                out.push('"');
            } else {
                out.push_str(field);
            }
        }
        out.push('\n');
    }
    out
}

/// What a cell shows for the diagram: text as it is, a number as a plain number (`2`, `2.5`), TRUE/FALSE, an error as its text, blank
/// empty. Dates were already turned into their serial number by `craft-xlsx`; their number format is not applied.
fn cell_text(value: Value) -> String {
    match value {
        Value::Empty => String::new(),
        Value::Text(text) => text.to_string(),
        Value::Number(number) => {
            if number.fract() == 0.0 && number.abs() < 1e15 {
                format!("{}", number as i64)
            } else {
                format!("{number}")
            }
        }
        Value::Bool(true) => "TRUE".to_string(),
        Value::Bool(false) => "FALSE".to_string(),
        Value::Error(error) => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_import::{parse_csv, preview, TableSpec};

    fn row(cells: &str) -> String {
        format!("<row>{cells}</row>")
    }

    #[test]
    fn a_workbook_becomes_csv_with_gaps_numbers_and_quoted_text() {
        let strings = ["Id", "Name", "Boss", "Ada, A. \"the first\"", "Bo"];
        let rows = [
            row(r#"<c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c>"#),
            row(r#"<c r="A2"><v>1</v></c><c r="B2" t="s"><v>3</v></c>"#),
            row(r#"<c r="A3"><v>2.5</v></c><c r="C3" t="s"><v>4</v></c><c r="D3" t="b"><v>1</v></c>"#),
            row(""),
        ]
        .join("");
        let bytes = craft_xlsx::testing::workbook(&[("Sheet1", &rows)], &strings).unwrap();
        let csv = workbook_csv(&bytes, None).unwrap();
        let parsed = parse_csv(&csv, None).unwrap();
        assert_eq!(parsed.len(), 3, "the header and two rows; the blank row is skipped: {csv:?}");
        assert_eq!(parsed[0], ["Id", "Name", "Boss"]);
        assert_eq!(parsed[1], ["1", "Ada, A. \"the first\""], "a trailing gap is dropped and quotes and commas survive");
        assert_eq!(parsed[2], ["2.5", "", "Bo", "TRUE"], "a number is plain, a missing cell is empty");
        // the same CSV feeds the table import preview and column choices
        let spec = TableSpec { label_column: 1, parent_column: Some(2), ..TableSpec::default() };
        let p = preview(&csv, &spec).unwrap();
        assert_eq!((p.rows, p.boxes, p.connectors), (2, 2, 0), "{p:?}");
    }

    #[test]
    fn numbers_without_a_fraction_are_whole_and_errors_keep_their_text() {
        assert_eq!(cell_text(Value::number(2.0)), "2");
        assert_eq!(cell_text(Value::number(-3.25)), "-3.25");
        assert_eq!(cell_text(Value::Bool(false)), "FALSE");
        assert_eq!(cell_text(Value::Error(craft_xlsx::CellError::Div0)), "#DIV/0!");
    }

    #[test]
    fn a_sheet_is_chosen_by_name_or_the_first_visible_one_and_unknown_names_are_refused() {
        let first = row(r#"<c r="A1" t="inlineStr"><is><t>first</t></is></c>"#);
        let second = row(r#"<c r="A1" t="inlineStr"><is><t>second</t></is></c>"#);
        let bytes = craft_xlsx::testing::workbook(&[("One", &first), ("Two", &second)], &[]).unwrap();
        assert_eq!(workbook_csv(&bytes, None).unwrap(), "first\n");
        assert_eq!(workbook_csv(&bytes, Some("two")).unwrap(), "second\n", "sheet names ignore case");
        let error = workbook_csv(&bytes, Some("Three")).unwrap_err();
        assert!(error.contains("no sheet called \"Three\""), "{error}");
    }

    #[test]
    fn too_many_rows_or_columns_are_refused_not_cut() {
        let rows: String = (0..=MAX_ROWS).map(|r| row(&format!(r#"<c r="A{}"><v>{}</v></c>"#, r + 1, r))).collect();
        let bytes = craft_xlsx::testing::workbook(&[("Long", &rows)], &[]).unwrap();
        assert!(workbook_csv(&bytes, None).unwrap_err().contains("rows"), "more than {MAX_ROWS} data rows");
        let wide: String = (0..=MAX_COLUMNS)
            .map(|c| {
                let mut name = String::new();
                let mut n = c as u32;
                loop {
                    name.insert(0, (b'A' + (n % 26) as u8) as char);
                    if n < 26 {
                        break;
                    }
                    n = n / 26 - 1;
                }
                format!(r#"<c r="{name}1"><v>1</v></c>"#)
            })
            .collect();
        let bytes = craft_xlsx::testing::workbook(&[("Wide", &row(&wide))], &[]).unwrap();
        assert!(workbook_csv(&bytes, None).unwrap_err().contains("columns"), "more than {MAX_COLUMNS} columns");
    }
}
