//! The model documentation wizard (docs/86-bpmn-model-docs.md, BP-60/BP-80 slice): choose the pages to publish, their order, the
//! document title and the built-in style. It changes the drawing not at all; the Export pane reads these choices.

use eframe::egui;
use layoutcraft_engine::Engine;

use crate::i18n;

#[derive(Default)]
pub(crate) struct ModelDocsWindow {
    pub open: bool,
    /// Whether the page list was read from the drawing at least once.
    pub loaded: bool,
    names: Vec<String>,
    pub title: String,
    /// `default` or `classic`.
    pub template: String,
    /// The selected page indexes, in publication order.
    pub order: Vec<usize>,
}

impl ModelDocsWindow {
    pub(crate) fn ensure(&mut self, engine: &Engine) {
        let names: Vec<String> = engine.page_names_json().ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        if !self.loaded || self.names != names {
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
    let style_labels = [("default", window.style_label("default")), ("classic", window.style_label("classic"))];
    egui::Window::new(i18n::tr("modeldocs.title")).open(&mut open).collapsible(false).default_width(580.0).default_height(480.0).show(ctx, |ui| {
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
        ui.label(egui::RichText::new(i18n::tr("modeldocs.pages")).strong());
        if window.order.is_empty() {
            ui.label(i18n::tr("modeldocs.empty"));
        }
        for (position, page) in window.order.iter().enumerate() {
            let name = names.get(*page).cloned().unwrap_or_else(|| format!("Page {}", page + 1));
            ui.horizontal(|ui| {
                ui.label(format!("{}. {}", position + 1, name));
                if ui.add_enabled(position > 0, egui::Button::new(i18n::tr("modeldocs.up"))).clicked() {
                    move_up = Some(position);
                }
                if ui.add_enabled(position + 1 < window.order.len(), egui::Button::new(i18n::tr("modeldocs.down"))).clicked() {
                    move_down = Some(position);
                }
                if ui.button(i18n::tr("modeldocs.remove")).clicked() {
                    remove = Some(position);
                }
            });
        }
        if ui.button(i18n::tr("modeldocs.all_pages")).clicked() {
            reset = true;
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr("modeldocs.other_pages")).strong());
        let other: Vec<usize> = (0..names.len()).filter(|page| !window.order.contains(page)).collect();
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
        ui.separator();
        if ui.button(i18n::tr("modeldocs.done")).clicked() {
            close = true;
        }
    });
    window.open = open && !close;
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
            window.order.remove(position);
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
}
