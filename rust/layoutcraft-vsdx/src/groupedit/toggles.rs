//! What a shape offers to switch: right-click actions that flip themselves (the "Show Equipment Label" of network
//! stencils), and the handle such a label is placed by. No other `Action` formula is run.

use super::{fmt, num, GroupEditor};
use crate::shapes::{ResolvedShape, SectionRow};
use crate::writer::{RowOverride, ShapeCellPatch};
use crate::{Error, Result};

fn plain(formula: &str) -> String {
    formula.chars().filter(|c| !c.is_whitespace() && *c != '"').collect()
}

fn value<'a>(row: &'a SectionRow, name: &str) -> Option<&'a str> {
    row.cells.get(name).and_then(|cell| cell.value.as_deref())
}

fn rows<'a>(node: &'a ResolvedShape, section: &'a str) -> impl Iterator<Item = &'a SectionRow> {
    node.sections.iter().filter(move |s| s.name == section).flat_map(|s| s.rows.iter()).filter(|row| !row.deleted)
}

/// The action rows of the shape whose formula flips their own value.
fn flipping(node: &ResolvedShape) -> impl Iterator<Item = (&str, &SectionRow)> {
    rows(node, "Actions").filter_map(|row| {
        let name = row.name.as_deref()?;
        let formula = plain(row.cells.get("Action")?.formula.as_deref()?);
        let own = formula == format!("NOT(Actions.{name}.Action)") || name.strip_prefix("Row_").is_some_and(|n| formula == format!("NOT(Actions.Action[{n}])"));
        own.then_some((name, row))
    })
}

fn is_on(row: &SectionRow) -> bool {
    value(row, "Action").and_then(|v| v.parse::<f64>().ok()).is_some_and(|v| v != 0.0)
}

/// The control row the text block stands on, when the text is shown.
fn text_row(node: &ResolvedShape) -> Option<&SectionRow> {
    if num(node, "HideText").is_some_and(|v| v != 0.0) {
        return None;
    }
    let formula = plain(node.cells.get("TxtPinX")?.formula.as_deref()?);
    let name = formula.split("Controls.").nth(1)?.split([',', ')', '.']).next()?;
    rows(node, "Control").find(|row| row.name.as_deref() == Some(name))
}

impl GroupEditor {
    fn own_node(&self, id: &str) -> Option<&ResolvedShape> {
        self.chain(id).and_then(|chain| chain.last().copied())
    }

    /// The switches of shape `id`: the row and its menu text as it reads now.
    pub fn shape_actions(&self, id: &str) -> Vec<(String, String)> {
        let Some(node) = self.own_node(id) else { return Vec::new() };
        flipping(node).filter_map(|(name, row)| Some((name.to_string(), value(row, "Menu").filter(|m| !m.is_empty())?.to_string()))).collect()
    }

    /// Run the switch `row` of shape `id`: its value, the menu text and the hidden text that follow it.
    pub fn toggle_action(&self, id: &str, row: &str) -> Result<Vec<ShapeCellPatch>> {
        let node = self.own_node(id).ok_or_else(|| Error(format!("no shape {id}")))?;
        let (_, found) = flipping(node).find(|(name, _)| *name == row).ok_or_else(|| Error(format!("shape {id} has no switch {row}")))?;
        let on = !is_on(found);
        let mut cells = vec![("Action".to_string(), u8::from(on).to_string(), found.cells.get("Action").and_then(|c| c.formula.clone()).unwrap_or_default())];
        // `IF(Actions.Row_1.Action, "Hide ...", "Show ...")`
        let menu = found.cells.get("Menu").and_then(|c| c.formula.clone()).unwrap_or_default();
        let texts: Vec<&str> = menu.split('"').collect();
        if menu.starts_with(&format!("IF(Actions.{row}.Action,")) && texts.len() == 5 {
            cells.push(("Menu".to_string(), texts[if on { 1 } else { 3 }].to_string(), menu.clone()));
        }
        let mut patch = ShapeCellPatch::new(id).row_override(RowOverride { section: "Actions".to_string(), section_index: String::new(), row_index: row.to_string(), row_type: None, cells });
        if let Some(formula) = node.cells.get("HideText").and_then(|c| c.formula.clone()) {
            let follows = plain(&formula);
            if follows == format!("NOT(Actions.{row}.Action)") {
                patch = patch.set_with_formula("HideText", if on { "0" } else { "1" }, formula);
            } else if follows == format!("Actions.{row}.Action") {
                patch = patch.set_with_formula("HideText", if on { "1" } else { "0" }, formula);
            }
        }
        Ok(vec![patch])
    }

    /// Where the handle of the shown label of shape `id` is on the page (inches, y up).
    pub fn label_handle(&self, id: &str) -> Option<(f64, f64)> {
        let row = text_row(self.own_node(id)?)?;
        let at = |name: &str| value(row, name)?.parse::<f64>().ok();
        self.world_point(id, (at("X")?, at("Y")?))
    }

    /// Put the label of shape `id` at the page point `to`: its handle and the text block on it. The new place is written
    /// as multiples of the width, so it stays in proportion when the shape is resized.
    pub fn move_label(&self, id: &str, to: (f64, f64)) -> Result<Vec<ShapeCellPatch>> {
        let none = || Error(format!("shape {id} shows no label that can be moved"));
        let node = self.own_node(id).ok_or_else(none)?;
        let row = text_row(node).and_then(|row| row.name.clone()).ok_or_else(none)?;
        let width = num(node, "Width").filter(|w| w.abs() > 1e-9).ok_or_else(none)?;
        let fraction = self.shape_fraction(id, to).ok_or_else(none)?;
        let own = (fraction.0 * width, fraction.1 * num(node, "Height").ok_or_else(none)?);
        let formula = |v: f64| format!("Width*{}", fmt(v / width));
        let cells = vec![("X".to_string(), fmt(own.0), formula(own.0)), ("Y".to_string(), fmt(own.1), formula(own.1))];
        let text = |name: &str| node.cells.get(name).and_then(|c| c.formula.clone()).unwrap_or_default();
        Ok(vec![ShapeCellPatch::new(id)
            .row_override(RowOverride { section: "Control".to_string(), section_index: String::new(), row_index: row, row_type: None, cells })
            .set_with_formula("TxtPinX", fmt(own.0), text("TxtPinX"))
            .set_with_formula("TxtPinY", fmt(own.1), text("TxtPinY"))])
    }
}
