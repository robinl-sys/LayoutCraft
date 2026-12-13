//! A label a shape shows on demand (network stencils: "Show Equipment Label"): a right-click action that flips itself, the
//! hidden text that follows it, and the control handle the text is placed by. These few formulas are read, so the label can
//! still be switched and moved.

use super::super::drawing::{number, Cell, Row, Sheet};
use super::records::{zero_terminated, Reader};

/// What the records of one shape say about such a label.
#[derive(Default)]
pub(super) struct Label {
    /// The self-flipping action: its row, and its menu text while on and while off.
    pub action: Option<(u32, String, String)>,
    pub hide_follows_action: bool,
    pub text_on_handle: bool,
    /// Control handles left out because their positions could not be expressed; the label's own handle is among them.
    pub loose_handles: Vec<Row>,
}

const BLOCK_END: u8 = 0xfe;
/// `NOT(...)`, closing a formula.
const NOT_END: &[u8] = &[0x80, 0x1f, 0x00, 0x00, 0x40, BLOCK_END];

/// The tokens of the formula block of cell `cell` whose first token is `first`.
fn block(data: &[u8], cell: u8, first: u8) -> Option<&[u8]> {
    (0..data.len().saturating_sub(8)).find_map(|at| {
        if data[at + 4] != 2 || data[at + 5] != cell || data[at + 6] != first {
            return None;
        }
        let length = Reader::at(data, at).u32()? as usize;
        let found = data.get(at + 6..at.checked_add(length)?)?;
        (found.last() == Some(&BLOCK_END)).then_some(found)
    })
}

/// The string literals (`0x60, count, UTF-16 characters, 0, 0`) among the tokens.
fn strings(tokens: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 1 < tokens.len() {
        let end = at + 2 + usize::from(tokens[at + 1]) * 2;
        if tokens[at] == 0x60 && tokens[at + 1] > 0 && tokens.get(end..end + 2) == Some(&[0, 0]) {
            out.push(zero_terminated(&tokens[at + 2..end], 11));
            at = end + 2;
        } else {
            at += 1;
        }
    }
    out
}

impl Label {
    /// An action record: cell 0 is the menu text `IF(action, "Hide ...", "Show ...")`, cell 3 the action `NOT(itself)`.
    pub fn actions(&mut self, id: u32, body: &[u8]) {
        let Some(action) = block(body, 3, 0x60) else { return };
        let flips = strings(action).first().is_some_and(|name| name.starts_with("Actions.Action[")) && action.ends_with(NOT_END);
        let menu = block(body, 0, 0x72).map(strings).unwrap_or_default();
        if let (true, [on, off, ..]) = (flips, menu.as_slice()) {
            self.action = Some((id, on.clone(), off.clone()));
        }
    }

    /// The miscellaneous record: cell 5 (`HideText`) as `NOT(an action)`.
    pub fn misc(&mut self, body: &[u8]) {
        self.hide_follows_action |= block(body, 5, 0x72).is_some_and(|t| t.get(5..7) == Some(&[0xf0, 0x03]) && t.ends_with(NOT_END));
    }

    /// The text block record: `TxtPinX` taken from a control handle (token `0x70`).
    pub fn text_block(&mut self, body: &[u8]) {
        self.text_on_handle |= block(body, 0, 0x70).is_some();
    }

    /// Write what was found into the shape, with the formulas a `.vsdx` has for it.
    pub fn finish(mut self, sheet: &mut Sheet) {
        let Some((row, on, off)) = self.action.take() else { return };
        if !self.hide_follows_action {
            return;
        }
        let shown = sheet.cell("HideText").and_then(|c| c.value.as_deref()) != Some("1");
        let name = format!("Row_{row}");
        let cell = |name: &str, value: String, formula: String| Cell { name: name.to_string(), value: Some(value), formula: Some(formula), unit: None };
        let quoted = |text: &str| text.replace('"', "\"\"");
        sheet.section("Actions", None).rows.push(Row {
            name: Some(name.clone()),
            cells: vec![
                cell("Menu", if shown { on.clone() } else { off.clone() }, format!("IF(Actions.{name}.Action,\"{}\",\"{}\")", quoted(&on), quoted(&off))),
                cell("Action", u8::from(shown).to_string(), format!("NOT(\"Actions.Action[{row}]\")")),
            ],
            ..Row::default()
        });
        follow(sheet, "HideText", format!("NOT(Actions.{name}.Action)"));
        if self.text_on_handle {
            self.place_on_handle(sheet);
        }
    }

    /// The text block stands on the handle whose position it has. All lengths are written as multiples of the width, so a
    /// drop at another scale keeps the label in proportion to the shape.
    fn place_on_handle(&mut self, sheet: &mut Sheet) {
        let value = |sheet: &Sheet, name: &str| sheet.cell(name).and_then(|c| c.value.as_deref()).and_then(|v| v.parse::<f64>().ok());
        let (Some(x), Some(y), Some(width)) = (value(sheet, "TxtPinX"), value(sheet, "TxtPinY"), value(sheet, "Width")) else { return };
        if width.abs() < 1e-9 {
            return;
        }
        let near = |row: &Row, name: &str, want: f64| row.cells.iter().any(|c| c.name == name && c.value.as_deref().and_then(|v| v.parse::<f64>().ok()).is_some_and(|v| (v - want).abs() < 1e-6));
        let here = |row: &Row| near(row, "X", x) && near(row, "Y", y);
        let loose = self.loose_handles.iter().position(&here).map(|at| self.loose_handles.swap_remove(at));
        let section = sheet.section("Control", None);
        if let Some(handle) = loose {
            section.rows.push(handle);
        }
        let Some(handle) = section.rows.iter_mut().find(|row| here(row)) else { return };
        let Some(name) = handle.name.clone() else { return };
        for (cell, at) in [("X", x), ("Y", y)] {
            if let Some(cell) = handle.cells.iter_mut().find(|c| c.name == cell) {
                cell.formula = Some(format!("Width*{}", number(at / width)));
            }
        }
        for cell in ["TxtPinX", "TxtPinY"] {
            follow(sheet, cell, format!("LOC(PNT(Controls.{name},Controls.{name}.Y))"));
        }
        for (cell, own, half) in [("TxtWidth", "TxtLocPinX", "TxtWidth*0.5"), ("TxtHeight", "TxtLocPinY", "TxtHeight*0.5")] {
            let Some(size) = value(sheet, cell) else { continue };
            follow(sheet, cell, format!("Width*{}", number(size / width)));
            if value(sheet, own).is_some_and(|v| (v - size / 2.0).abs() < 1e-6) {
                follow(sheet, own, half.to_string());
            }
        }
    }
}

fn follow(sheet: &mut Sheet, name: &str, formula: String) {
    if let Some(cell) = sheet.cells.iter_mut().find(|c| c.name == name) {
        cell.formula = Some(formula);
    }
}
