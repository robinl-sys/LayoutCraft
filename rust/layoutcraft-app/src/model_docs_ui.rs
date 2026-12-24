//! The model documentation wizard (docs/86-bpmn-model-docs.md, BP-60/BP-80 slice): choose the pages to publish, their order, the
//! document title, the built-in style and which elements of each page appear in the elements tables. It changes the drawing not at
//! all; the Export pane reads these choices.

use std::collections::{BTreeSet, HashMap};

use eframe::egui;
use layoutcraft_engine::bpmn_model_docs::{BpmnModelDocElement, BpmnModelDocOptions};
use layoutcraft_engine::Engine;

use crate::i18n;

#[derive(Default)]
pub(crate) struct ModelDocsWindow {
    pub open: bool,
    /// Whether the page list and element choices were read from the drawing at least once.
    pub loaded: bool,
    /// The drawing revision the element choices were read at.
    revision: Option<String>,
    names: Vec<String>,
    pub title: String,
    /// `default` or `classic`.
    pub template: String,
    /// The selected page indexes, in publication order.
    pub order: Vec<usize>,
    /// Per page, the flow nodes and sequence flows the elements table can include.
    choices: Vec<Vec<BpmnModelDocElement>>,
    /// Per page, the element ids left unchecked; a missing entry means every element is included.
    excluded: HashMap<usize, BTreeSet<String>>,
    /// The page whose element checklist is open.
    expanded: Option<usize>,
}

fn element_label(element: &BpmnModelDocElement) -> String {
    let name = element.name.trim();
    if name.is_empty() {
        format!("{} ({})", element.id, element.kind)
    } else {
        format!("{name} ({}, {})", element.kind, element.id)
    }
}

impl ModelDocsWindow {
    pub(crate) fn ensure(&mut self, engine: &Engine) {
        let names: Vec<String> = engine.page_names_json().ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let revision = engine.revision();
        let pages_changed = !self.loaded || self.names != names;
        let refresh_elements = pages_changed || self.revision != revision;
        if pages_changed {
            // Keep the chosen order and removed pages; read newly added pages (indexes past the old end) and drop gone ones.
            let old_len = if self.loaded { self.names.len() } else { 0 };
            self.order.retain(|page| *page < names.len());
            for page in old_len..names.len() {
                if !self.order.contains(&page) {
                    self.order.push(page);
                }
            }
            self.names = names;
            self.loaded = true;
        }
        if refresh_elements {
            let choices: Vec<Vec<BpmnModelDocElement>> = (0..self.names.len()).map(|page| engine.bpmn_model_documentation_elements(page).unwrap_or_default()).collect();
            // Keep unchecked ids that still exist; new elements and new pages start checked.
            self.excluded.retain(|page, ids| match choices.get(*page) {
                Some(list) => {
                    ids.retain(|id| list.iter().any(|element| element.id == *id));
                    !ids.is_empty()
                }
                None => false,
            });
            self.choices = choices;
            self.revision = revision;
            if let Some(page) = self.expanded {
                if self.choices.get(page).map_or(true, Vec::is_empty) {
                    self.expanded = None;
                }
            }
        }
        if self.template.is_empty() {
            self.template = "default".to_string();
        }
    }

    fn reset(&mut self) {
        self.order = (0..self.names.len()).collect();
    }

    /// The page indexes in the chosen order, or `None` when the wizard was never filled (every page in drawing order).
    pub(crate) fn pages(&self) -> Option<Vec<usize>> {
        self.loaded.then(|| self.order.clone())
    }

    pub(crate) fn title_option(&self) -> Option<&str> {
        let title = self.title.trim();
        (!title.is_empty()).then_some(title)
    }

    pub(crate) fn template_name(&self) -> &str {
        if self.template == "classic" {
            "classic"
        } else {
            "default"
        }
    }

    pub(crate) fn style_text(&self) -> String {
        self.style_label(self.template_name())
    }

    fn style_label(&self, template: &str) -> String {
        i18n::tr(match template {
            "classic" => "modeldocs.style.classic",
            _ => "modeldocs.style.default",
        })
    }

    /// The flow nodes and sequence flows of `page` that can be checked in the elements table.
    pub(crate) fn element_choices(&self, page: usize) -> &[BpmnModelDocElement] {
        self.choices.get(page).map_or(&[], Vec::as_slice)
    }

    /// How many elements of `page` are checked and how many can be chosen.
    pub(crate) fn element_counts(&self, page: usize) -> (usize, usize) {
        let total = self.element_choices(page).len();
        let excluded = self.excluded.get(&page).map_or(0, BTreeSet::len);
        (total.saturating_sub(excluded), total)
    }

    /// Checks or unchecks one element of `page`.
    pub(crate) fn set_element_included(&mut self, page: usize, id: &str, included: bool) {
        if !self.element_choices(page).iter().any(|element| element.id == id) {
            return;
        }
        if included {
            if let Some(set) = self.excluded.get_mut(&page) {
                set.remove(id);
                if set.is_empty() {
                    self.excluded.remove(&page);
                }
            }
        } else {
            self.excluded.entry(page).or_default().insert(id.to_string());
        }
    }

    /// Pages whose elements table is restricted, each with the checked ids; pages not listed include every element.
    pub(crate) fn element_selection(&self) -> Vec<(usize, Vec<String>)> {
        let mut out = Vec::new();
        for &page in &self.order {
            let Some(choices) = self.choices.get(page) else { continue };
            let Some(excluded) = self.excluded.get(&page).filter(|set| !set.is_empty()) else { continue };
            let ids = choices.iter().filter(|element| !excluded.contains(&element.id)).map(|element| element.id.clone()).collect();
            out.push((page, ids));
        }
        out
    }

    /// Whether any published page leaves out at least one element.
    pub(crate) fn filters_elements(&self) -> bool {
        !self.element_selection().is_empty()
    }

    /// All choices in the form the engine takes.
    pub(crate) fn options(&self) -> BpmnModelDocOptions {
        BpmnModelDocOptions {
            pages: self.pages(),
            title: self.title_option().map(str::to_string),
            style: self.template_name().to_string(),
            elements: self.element_selection(),
        }
    }
}

/// Draws the wizard window. Changes nothing in the drawing.
pub(crate) fn show(ctx: &egui::Context, window: &mut ModelDocsWindow, engine: &Engine) {
    if !window.open {
        return;
    }
    window.ensure(engine);
    let mut open = true;
    let mut close = false;
    let mut move_up: Option<usize> = None;
    let mut move_down: Option<usize> = None;
    let mut remove: Option<usize> = None;
    let mut add: Option<usize> = None;
    let mut reset = false;
    let names = window.names.clone();
    let order = window.order.clone();
    let choices = window.choices.clone();
    let mut excluded = window.excluded.clone();
    let mut expanded = window.expanded;
    let style_labels = [("default", window.style_label("default")), ("classic", window.style_label("classic"))];
    egui::Window::new(i18n::tr("modeldocs.title")).open(&mut open).collapsible(false).default_width(620.0).default_height(520.0).show(ctx, |ui| {
        ui.label(i18n::tr("modeldocs.intro"));
        egui::Grid::new("modeldocs-form").num_columns(2).show(ui, |ui| {
            ui.label(i18n::tr("modeldocs.title_label"));
            ui.add(egui::TextEdit::singleline(&mut window.title).desired_width(340.0));
            ui.end_row();
            ui.label(i18n::tr("modeldocs.style"));
            let current = style_labels.iter().find(|(value, _)| *value == window.template_name()).map(|(_, label)| label.clone()).unwrap_or_else(|| window.style_label("default"));
            egui::ComboBox::from_id_salt("modeldocs-style").selected_text(current).show_ui(ui, |ui| {
                for (value, label) in &style_labels {
                    ui.selectable_value(&mut window.template, value.to_string(), label);
                }
            });
            ui.end_row();
        });
        ui.separator();
        egui::ScrollArea::vertical().max_height(330.0).auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new(i18n::tr("modeldocs.pages")).strong());
            if order.is_empty() {
                ui.label(i18n::tr("modeldocs.empty"));
            }
            for (position, page) in order.iter().enumerate() {
                let name = names.get(*page).cloned().unwrap_or_else(|| format!("Page {}", page + 1));
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", position + 1, name));
                    if ui.add_enabled(position > 0, egui::Button::new(i18n::tr("modeldocs.up"))).clicked() {
                        move_up = Some(position);
                    }
                    if ui.add_enabled(position + 1 < order.len(), egui::Button::new(i18n::tr("modeldocs.down"))).clicked() {
                        move_down = Some(position);
                    }
                    if ui.button(i18n::tr("modeldocs.remove")).clicked() {
                        remove = Some(position);
                    }
                    let total = choices.get(*page).map_or(0, Vec::len);
                    if total == 0 {
                        ui.add_enabled(false, egui::Button::new(i18n::tr("modeldocs.elements_empty")));
                    } else {
                        let selected = total.saturating_sub(excluded.get(page).map_or(0, BTreeSet::len));
                        let label = i18n::trf("modeldocs.elements", &[("chosen", &selected.to_string()), ("total", &total.to_string())]);
                        if ui.button(label).clicked() {
                            expanded = if expanded == Some(*page) { None } else { Some(*page) };
                        }
                    }
                });
                if expanded == Some(*page) {
                    ui.indent(("modeldocs-elements", *page), |ui| {
                        ui.label(egui::RichText::new(i18n::trf("modeldocs.elements_title", &[("page", &(page + 1).to_string())])).strong());
                        ui.label(i18n::tr("modeldocs.elements_note"));
                        ui.horizontal(|ui| {
                            if ui.button(i18n::tr("modeldocs.elements_all")).clicked() {
                                excluded.remove(page);
                            }
                            if ui.button(i18n::tr("modeldocs.elements_none")).clicked() {
                                excluded.insert(*page, choices.get(*page).into_iter().flatten().map(|element| element.id.clone()).collect());
                            }
                            if ui.button(i18n::tr("modeldocs.elements_close")).clicked() {
                                expanded = None;
                            }
                        });
                        let mut set = excluded.remove(page).unwrap_or_default();
                        let mut changed = false;
                        for element in choices.get(*page).into_iter().flatten() {
                            let mut checked = !set.contains(&element.id);
                            if ui.checkbox(&mut checked, element_label(element)).changed() {
                                changed = true;
                                if checked {
                                    set.remove(&element.id);
                                } else {
                                    set.insert(element.id.clone());
                                }
                            }
                        }
                        if changed || !set.is_empty() {
                            if set.is_empty() {
                                excluded.remove(page);
                            } else {
                                excluded.insert(*page, set);
                            }
                        }
                    });
                }
            }
            if ui.button(i18n::tr("modeldocs.all_pages")).clicked() {
                reset = true;
            }
            ui.separator();
            ui.label(egui::RichText::new(i18n::tr("modeldocs.other_pages")).strong());
            let other: Vec<usize> = (0..names.len()).filter(|page| !order.contains(page)).collect();
            if other.is_empty() {
                ui.label(i18n::tr("modeldocs.no_other"));
            }
            for page in other {
                let name = names.get(page).cloned().unwrap_or_else(|| format!("Page {}", page + 1));
                ui.horizontal(|ui| {
                    ui.label(name);
                    if ui.button(i18n::tr("modeldocs.add")).clicked() {
                        add = Some(page);
                    }
                });
            }
        });
        ui.separator();
        if ui.button(i18n::tr("modeldocs.done")).clicked() {
            close = true;
        }
    });
    window.open = open && !close;
    window.expanded = expanded;
    window.excluded = excluded;
    if reset {
        window.reset();
    }
    if let Some(position) = move_up {
        window.order.swap(position, position - 1);
    }
    if let Some(position) = move_down {
        window.order.swap(position, position + 1);
    }
    if let Some(position) = remove {
        if position < window.order.len() {
            let removed = window.order.remove(position);
            if window.expanded == Some(removed) {
                window.expanded = None;
            }
        }
    }
    if let Some(page) = add {
        if !window.order.contains(&page) {
            window.order.push(page);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_option_is_none_until_loaded_and_template_falls_back_to_default() {
        let window = ModelDocsWindow::default();
        assert!(window.pages().is_none());
        assert_eq!(window.template_name(), "default");
        assert!(window.title_option().is_none());
    }

    #[test]
    fn wizard_keeps_removed_and_reordered_pages_when_it_refreshes() {
        let mut engine = Engine::new();
        engine.new_from_builtin("bpmn", false).unwrap();
        let mut window = ModelDocsWindow::default();
        window.ensure(&engine);
        assert_eq!(window.pages(), Some(vec![0]));
        window.order = Vec::new();
        window.ensure(&engine);
        assert_eq!(window.pages(), Some(Vec::new()), "a removed page is not added again while the drawing's pages stay the same");
        window.title = "  Plan  ".to_string();
        assert_eq!(window.title_option(), Some("Plan"));
        window.template = "neon".to_string();
        assert_eq!(window.template_name(), "default");
    }

    #[test]
    fn unchecked_elements_are_left_out_of_the_export_options() {
        let mut engine = Engine::new();
        engine.new_from_builtin("bpmn", false).unwrap();
        let mut window = ModelDocsWindow::default();
        window.ensure(&engine);
        let choices = window.element_choices(0).to_vec();
        assert!(!choices.is_empty(), "the built-in BPMN page has elements to choose");
        let total = choices.len();
        assert_eq!(window.element_counts(0), (total, total));
        let first = choices[0].id.clone();
        window.set_element_included(0, &first, false);
        assert_eq!(window.element_counts(0), (total - 1, total));
        assert!(window.filters_elements());
        let options = window.options();
        assert_eq!(options.elements.len(), 1);
        assert_eq!(options.elements[0].0, 0);
        assert!(!options.elements[0].1.contains(&first) && options.elements[0].1.len() == total - 1);
        assert_eq!(options.pages, Some(vec![0]));
        // Unchecking every element still sends the page with an empty id list, so the table has no rows.
        for element in &choices {
            window.set_element_included(0, &element.id, false);
        }
        assert_eq!(window.options().elements, vec![(0, Vec::new())]);
        // Checking them all again returns to the default (no filter entry).
        for element in &choices {
            window.set_element_included(0, &element.id, true);
        }
        assert!(window.options().elements.is_empty());
        assert!(!window.filters_elements());
    }
}
