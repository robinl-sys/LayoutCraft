//! The Named styles window: give the selection one of the drawing's styles, and make or delete styles of the drawing's own. The
//! styles and the changes are the engine's; this file asks and draws.
use super::{hex, typed_colour, LayoutCraftApp};
use eframe::egui;

/// What of a style is applied, with the words the engine takes.
const SCOPES: [(&str, &str); 4] = [("all", "Line, fill and text"), ("line", "Line only"), ("fill", "Fill only"), ("text", "Text only")];

/// The window's choice: the style's ID and the part of it to apply, and the style being described.
pub(super) struct StylePick {
    pub(super) style: Option<String>,
    scope: &'static str,
    pub(super) new: NewStyle,
}

/// A style as typed: what is left empty is not set, and comes from the style it rests on.
#[derive(Default)]
pub(super) struct NewStyle {
    pub(super) name: String,
    pub(super) line: String,
    pub(super) weight: String,
    pub(super) fill: String,
    pub(super) text: String,
    pub(super) size: String,
    pub(super) bold: bool,
    pub(super) italic: bool,
    /// The style this one rests on (its ID); `None`: Normal for a new style, unchanged for one that exists.
    pub(super) based_on: Option<String>,
    /// Bold and italic are sent even when both are off: the form holds a style that sets them, so unticking them must reach it.
    pub(super) send_bold_italic: bool,
}

/// A style's colour value as the form shows it: `#rrggbb`, or empty for a theme or index colour (left as it is).
fn form_colour(value: &serde_json::Value) -> String {
    value.as_str().filter(|text| typed_colour(text).is_some()).map(str::to_string).unwrap_or_default()
}

/// Points as the form shows them: to a hundredth, without trailing zeros (0.75 pt, 12 pt).
fn points_text(points: f64) -> String {
    let rounded = (points * 100.0).round() / 100.0;
    if rounded == 0.0 { "0".to_string() } else { rounded.to_string() }
}

/// A length in inches (a style cell's value) as points for the form, empty when it is no number.
fn form_points(value: &serde_json::Value) -> String {
    value.as_str().and_then(|text| text.parse::<f64>().ok()).filter(|inches| inches.is_finite()).map(|inches| points_text(inches * 72.0)).unwrap_or_default()
}

impl NewStyle {
    /// The form filled from a style of the drawing (`Engine::styles_list_json` row): its name, the colours and sizes it sets
    /// itself, bold and italic, and the style it rests on.
    pub(super) fn from_style(style: &serde_json::Value) -> Self {
        let bits = style["textStyle"].as_str().and_then(|text| text.parse::<f64>().ok()).map(|value| value as u64);
        Self {
            name: style["name"].as_str().unwrap_or("").to_string(),
            line: form_colour(&style["lineColor"]),
            weight: form_points(&style["lineWeight"]),
            fill: form_colour(&style["fillColor"]),
            text: form_colour(&style["textColor"]),
            size: form_points(&style["textSize"]),
            bold: bits.is_some_and(|bits| bits & 1 != 0),
            italic: bits.is_some_and(|bits| bits & 2 != 0),
            // one base for line, fill and text: a style that rests on different ones keeps them (the choice stays empty)
            based_on: style["line"].as_str().filter(|id| !id.is_empty() && style["fill"].as_str() == Some(*id) && style["text"].as_str() == Some(*id)).map(str::to_string),
            send_bold_italic: bits.is_some(),
        }
    }
}

impl NewStyle {
    /// The engine's description of the style, or what to correct.
    fn spec(&self) -> Result<serde_json::Value, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Give the style a name.".to_string());
        }
        let mut spec = serde_json::json!({ "name": name });
        for (key, typed, what) in [("lineColor", &self.line, "line colour"), ("fillColor", &self.fill, "fill colour"), ("textColor", &self.text, "text colour")] {
            if !typed.trim().is_empty() {
                let colour = typed_colour(typed).ok_or_else(|| format!("Type the {what} as #rrggbb."))?;
                spec[key] = hex(colour).into();
            }
        }
        for (key, typed, what) in [("lineWeight", &self.weight, "line weight"), ("fontSize", &self.size, "font size")] {
            if !typed.trim().is_empty() {
                let points = typed.trim().parse::<f64>().ok().filter(|points| points.is_finite()).ok_or_else(|| format!("Type the {what} as a number of points."))?;
                spec[key] = points.into();
            }
        }
        if self.bold || self.italic || self.send_bold_italic {
            spec["bold"] = self.bold.into();
            spec["italic"] = self.italic.into();
        }
        if let Some(base) = &self.based_on {
            spec["basedOn"] = base.clone().into();
        }
        Ok(spec)
    }
}

impl Default for StylePick {
    fn default() -> Self {
        Self { style: None, scope: SCOPES[0].0, new: NewStyle::default() }
    }
}

impl LayoutCraftApp {
    /// The drawing's styles as (ID, name, made for this drawing: only those can be deleted).
    fn style_list(&self) -> Vec<(String, String, bool)> {
        let list = self.engine.styles_list_json().ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok()).and_then(|value| value.as_array().cloned()).unwrap_or_default();
        list.iter().filter_map(|style| Some((style["id"].as_str()?.to_string(), style["name"].as_str()?.to_string(), style["custom"].as_bool() == Some(true)))).collect()
    }

    pub(super) fn draw_styles_window(&mut self, ctx: &egui::Context) {
        if self.style_pick.is_none() {
            return;
        }
        let styles = self.style_list();
        let selected = self.all_selected();
        let Some(pick) = self.style_pick.as_mut() else { return };
        // a style that is gone (undo, another drawing) is no longer chosen
        if pick.style.as_ref().is_some_and(|chosen| styles.iter().all(|style| &style.0 != chosen)) {
            pick.style = None;
        }
        let (mut open, mut apply, mut delete, mut save, mut load) = (true, false, false, false, false);
        egui::Window::new("Named styles").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(egui::RichText::new("Styles saved in the drawing: shapes that use one follow it when you change it. For a one-click look, use Shape Styles on the Home tab.").small().weak());
            if styles.is_empty() {
                ui.label("This drawing has no styles.");
            }
            let label = ui.label("Style");
            let shown = styles.iter().find(|style| Some(&style.0) == pick.style.as_ref()).map_or("Choose a style", |style| style.1.as_str());
            egui::ComboBox::from_id_salt("style-pick")
                .selected_text(shown)
                .width(180.0)
                .show_ui(ui, |ui| {
                    for (id, name, _) in &styles {
                        ui.selectable_value(&mut pick.style, Some(id.clone()), name);
                    }
                })
                .response
                .labelled_by(label.id);
            for (scope, name) in SCOPES {
                ui.radio_value(&mut pick.scope, scope, name);
            }
            apply = ui.add_enabled(pick.style.is_some() && !selected.is_empty(), egui::Button::new("Apply style to selection")).clicked();
            if selected.is_empty() {
                ui.label("Select shapes to give them a style.");
            }
            ui.separator();
            let own = styles.iter().any(|style| style.2 && Some(&style.0) == pick.style.as_ref());
            delete = ui
                .add_enabled(own, egui::Button::new("Delete style"))
                .on_hover_text("Shapes that use it fall back to no style; Undo brings it back")
                .on_disabled_hover_text("Choose a style made for this drawing; the built-in ones stay")
                .clicked();
            load = ui
                .add_enabled(own, egui::Button::new("Edit the chosen style"))
                .on_hover_text("Puts the style into the form below: change it and Save style")
                .on_disabled_hover_text("Choose a style made for this drawing; the built-in ones cannot be changed")
                .clicked();
            ui.separator();
            let header = egui::CollapsingHeader::new("New style");
            let header = if load { header.open(Some(true)) } else { header };
            header.show(ui, |ui| {
                let new = &mut pick.new;
                egui::Grid::new("new-style").num_columns(2).show(ui, |ui| {
                    // the colours are a code with a swatch that opens the picker; the others are plain text
                    for (name, value, colour) in [
                        ("Name", &mut new.name, false),
                        ("Line colour", &mut new.line, true),
                        ("Line weight (pt)", &mut new.weight, false),
                        ("Fill colour", &mut new.fill, true),
                        ("Text colour", &mut new.text, true),
                        ("Font size (pt)", &mut new.size, false),
                    ] {
                        if colour {
                            let label = ui.label(name);
                            super::colourpicker::field(ui, value, "#rrggbb", name, label.id);
                        } else {
                            let label = ui.label(name);
                            ui.add(egui::TextEdit::singleline(value).desired_width(140.0)).labelled_by(label.id);
                        }
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut new.bold, "Bold");
                    ui.checkbox(&mut new.italic, "Italic");
                });
                ui.horizontal(|ui| {
                    let label = ui.label("Based on");
                    let own_name = new.name.trim().to_string();
                    let shown = new.based_on.as_ref().and_then(|id| styles.iter().find(|style| &style.0 == id)).map_or("Normal (new) / as it is (changed)", |style| style.1.as_str());
                    egui::ComboBox::from_id_salt("style-based-on")
                        .selected_text(shown)
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut new.based_on, None, "Normal (new) / as it is (changed)");
                            // a style cannot rest on itself; the engine refuses a longer loop
                            for (id, name, _) in styles.iter().filter(|style| style.1 != own_name) {
                                ui.selectable_value(&mut new.based_on, Some(id.clone()), name);
                            }
                        })
                        .response
                        .labelled_by(label.id)
                        .on_hover_text("What the style leaves empty comes from this style");
                });
                save = ui.button("Save style").on_hover_text("A new style: what is left empty comes from the style it is based on. A style of this name made for the drawing is changed: what is left empty stays as it was.").clicked();
            });
        });
        let request = pick.style.clone().filter(|_| apply).map(|style| format!("{style}|{}|{}", pick.scope, selected.join(",")));
        let doomed = pick.style.clone().filter(|_| delete);
        if load {
            let list = self.engine.styles_list_json().ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok()).and_then(|value| value.as_array().cloned()).unwrap_or_default();
            if let Some(style) = list.iter().find(|style| style["id"].as_str() == pick.style.as_deref()) {
                pick.new = NewStyle::from_style(style);
                self.status = format!("Editing the style {}: change it and Save style.", pick.new.name);
            }
        }
        let described = save.then(|| (pick.new.name.trim().to_string(), pick.new.spec()));
        if !open || (!self.focus_at_frame_start && ctx.input(|input| input.key_pressed(egui::Key::Escape))) {
            self.style_pick = None;
        }
        match described {
            Some((name, Ok(spec))) => {
                // a style of this name that already exists is changed (its shapes follow); a new one is given to the selection
                let existed = self.style_list().iter().any(|style| style.1 == name);
                let result = self.engine.page_op(37, self.page_index, 0, &spec.to_string()).map(|_| ());
                let saved = result.is_ok();
                let primary = self.selected.clone();
                self.finish_edit(ctx, result, "Saved the style", primary);
                // the new style is the chosen one
                let made = self.style_list().into_iter().find(|style| style.1 == name).map(|style| style.0);
                if let (true, false, Some(id)) = (saved, existed, made.as_ref()) {
                    let selection = self.all_selected();
                    if !selection.is_empty() {
                        let request = format!("{id}|all|{}", selection.join(","));
                        let result = self.engine.page_op(36, self.page_index, 0, &request).map(|_| ());
                        let primary = self.selected.clone();
                        self.finish_edit(ctx, result, "Saved the style and applied it to the selection", primary);
                    }
                }
                if let Some(pick) = self.style_pick.as_mut().filter(|_| saved) {
                    pick.style = made;
                }
            }
            Some((_, Err(why))) => self.status = why,
            None => {}
        }
        if let Some(style) = doomed {
            let result = self.engine.page_op(38, self.page_index, 0, &style).map(|_| ());
            let primary = self.selected.clone();
            self.finish_edit(ctx, result, "Deleted the style", primary);
        }
        if let Some(request) = request {
            let result = self.engine.page_op(36, self.page_index, 0, &request).map(|_| ());
            let primary = self.selected.clone();
            self.finish_edit(ctx, result, "Applied the style", primary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NewStyle;

    #[test]
    fn a_style_fills_the_form_and_unticked_bold_still_reaches_it() {
        let style = serde_json::json!({ "id": "7", "name": "Warning", "line": "3", "fill": "3", "text": "3", "lineColor": "#c00000", "lineWeight": "0.0104166667", "fillColor": "4", "textColor": "#202020", "textSize": "0.1666666667", "textStyle": "1" });
        let mut form = NewStyle::from_style(&style);
        assert_eq!((form.name.as_str(), form.line.as_str(), form.fill.as_str(), form.weight.as_str(), form.size.as_str()), ("Warning", "#c00000", "", "0.75", "12"));
        assert!(form.bold && !form.italic && form.based_on.as_deref() == Some("3"));
        form.bold = false;
        let spec = form.spec().unwrap();
        assert_eq!(spec["bold"], serde_json::json!(false), "unticking bold is sent: {spec}");
        assert_eq!(spec["basedOn"], serde_json::json!("3"));
        // different bases for line and text: the form does not pick one
        let mixed = serde_json::json!({ "id": "8", "name": "Mixed", "line": "3", "fill": "3", "text": "6" });
        assert!(NewStyle::from_style(&mixed).based_on.is_none());
    }
}
