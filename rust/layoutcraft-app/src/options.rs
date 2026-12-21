//! File > Options: the settings of the application in one window with sections: the quick access toolbar and ribbon, the UI color
//! mode, folders, language, the SVG import choice, glue settings of the shown drawing, AutoRecover and stencil pairs. Controls that
//! also exist elsewhere (the View tab's UI color mode, the template window's paper check box, the SVG question) edit the same
//! setting.
#[cfg(test)]
use std::path::Path;

use eframe::egui;

use super::{appearance, autorecover, i18n, myshapes, quick_shapes, ribbon, settings, shortcuts, svgimport, templates, LayoutCraftApp};

/// The commands the quick access toolbar holds until the user changes them.
const QAT_DEFAULT: [&str; 3] = ["save", "undo", "redo"];
/// How many commands the quick access toolbar may hold.
const QAT_LIMIT: usize = 10;

/// The default quick access toolbar.
pub(super) fn default_qat() -> Vec<String> {
    QAT_DEFAULT.iter().map(|id| id.to_string()).collect()
}

/// The command ids in `text`, one per line, in order.
fn parse_ids(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// The command ids in `file`, one per line, in order; an empty list when it cannot be read.
#[cfg(test)]
fn read_ids(file: &Path) -> Vec<String> {
    parse_ids(&std::fs::read_to_string(file).unwrap_or_default())
}

fn ids_text(ids: &[String]) -> String {
    ids.iter().map(|id| format!("{id}\n")).collect()
}

#[cfg(test)]
fn write_ids(file: &Path, ids: &[String]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    craft_atomic::atomic_write(file, ids_text(ids).as_bytes())
}

impl LayoutCraftApp {
    /// Write a setting kept in the settings folder; tests keep out of the user's own files.
    fn remember_setting(&self, name: &str, text: &str) -> std::io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        settings::write_text(name, text)
    }

    /// The quick access toolbar and the hidden ribbon commands kept from the last run.
    pub(super) fn restore_ribbon_options(&mut self) {
        #[cfg(not(test))]
        {
            if let Some(text) = settings::read_text("qat.txt") {
                self.qat_commands = parse_ids(&text);
            }
            if let Some(text) = settings::read_text("ribbon-hidden.txt") {
                self.hidden_commands = parse_ids(&text).into_iter().collect();
            }
            self.ribbon_simplified = settings::read_text("ribbon-simplified.txt").is_some_and(|text| text.trim() == "on");
            if let Some(text) = settings::read_text("recent-commands.txt") {
                self.recent_commands = parse_ids(&text).into_iter().take(5).collect();
            }
            if let Some(text) = settings::read_text("shortcuts.txt") {
                self.key_bindings.load(&text);
            }
            if let Some(text) = settings::read_text("ribbon-size.txt") {
                self.ribbon_size = ribbon::RibbonSize::parse(&text);
            }
        }
        self.rebuild_ribbon();
    }

    /// Build the ribbon again, leaving out the hidden commands (and everything but the everyday ones when simplified).
    pub(super) fn rebuild_ribbon(&mut self) {
        self.ribbon = ribbon::Ribbon::for_desktop();
        self.ribbon.hide(&self.hidden_commands);
        if self.ribbon_simplified {
            self.ribbon.simplify();
        }
        // a smaller ribbon can lose the tab that was picked: fall back to Home (or the first tab)
        let last = self.ribbon.tabs.len().saturating_sub(1);
        if self.ribbon_tab > last {
            self.ribbon_tab = last.min(1);
        }
        if self.tab_before_file > self.ribbon.tabs.len() {
            self.tab_before_file = self.ribbon_tab;
        }
    }

    fn persist_ribbon_options(&self) {
        #[cfg(not(test))]
        {
            let _ = settings::write_text("qat.txt", &ids_text(&self.qat_commands));
            let _ = settings::write_text("ribbon-hidden.txt", &ids_text(&self.hidden_commands.iter().cloned().collect::<Vec<_>>()));
            let _ = settings::write_text("ribbon-simplified.txt", if self.ribbon_simplified { "on\n" } else { "off\n" });
            let _ = settings::write_text("ribbon-size.txt", &format!("{}\n", self.ribbon_size.stored()));
        }
    }

    /// The Options pane shown in the File page in place of its New view (T3-11: not a window of its own, which overflowed short
    /// screens): one scrolling column with a section for each group of settings.
    pub(super) fn options_pane(&mut self, ui: &mut egui::Ui) {
        if !self.options_open {
            return;
        }
        let ctx = ui.ctx().clone();
        if self.options_my_shapes.is_none() {
            self.options_my_shapes = Some(if cfg!(test) {
                String::new()
            } else {
                settings::read_text("myshapes.txt").unwrap_or_default().lines().next().unwrap_or("").trim().to_string()
            });
        }
        if self.options_template_folder.is_none() {
            self.options_template_folder = Some(if cfg!(test) { String::new() } else { templates::remembered_folder().unwrap_or_default() });
        }
        let (mut changed, mut restore) = (false, false);
        let (mut remove, mut up, mut down, mut add) = (None, None, None, None);
        let (mut shortcut_capture, mut reset_shortcut, mut reset_all_shortcuts) = (None, None, false);
        let mut apply_my_shapes = false;
        let mut apply_template_folder = false;
        let mut clear_recent = false;
        let mut colour_changed: Option<egui::ThemePreference> = None;
        let mut language_changed: Option<String> = None;
        let mut svg_changed: Option<Option<svgimport::Answer>> = None;
        let mut paper_changed = false;
        let before_glue = self.engine.glue_settings().0;
        let mut glue = before_glue;
        let before_avoid = self.engine.avoid_shapes();
        let mut avoid = before_avoid;
        let before_route = self.engine.connector_route_style();
        let mut route_style = before_route;
        let has_drawing = self.engine.package.is_some();
        ui.heading("Options");
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.0);
            ui.heading("Ribbon and toolbar");
            ui.label(egui::RichText::new("Quick access toolbar").strong());
            ui.label("The commands above the ribbon, in this order.");
            let count = self.qat_commands.len();
            for index in 0..count {
                let id = self.qat_commands[index].clone();
                ui.horizontal(|ui| {
                    ui.label(ribbon::label(&id));
                    if ui.add_enabled(index > 0, egui::Button::new("Up")).clicked() {
                        up = Some(index);
                    }
                    if ui.add_enabled(index + 1 < count, egui::Button::new("Down")).clicked() {
                        down = Some(index);
                    }
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                });
            }
            // the built commands not already on the toolbar, by their names
            let mut available: Vec<(String, String)> = ribbon::Ribbon::for_desktop()
                .tabs
                .iter()
                .flat_map(|tab| tab.groups.iter())
                .flat_map(|group| group.items.iter())
                .flat_map(|item| match item {
                    ribbon::Item::Command { id } => vec![id.as_str()],
                    ribbon::Item::Menu { ids, .. } => ids.iter().map(String::as_str).collect(),
                })
                .filter(|id| ribbon::native(id).is_some() && !self.qat_commands.iter().any(|chosen| chosen == id))
                .map(|id| (id.to_string(), ribbon::label(id)))
                .collect();
            available.sort_by_key(|(_, name)| name.to_lowercase());
            available.dedup_by(|a, b| a.0 == b.0);
            ui.horizontal(|ui| {
                let label = ui.label("Add");
                egui::ComboBox::from_id_salt("qat-add").selected_text("A command...").show_ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for (id, name) in &available {
                            if ui.button(name).clicked() {
                                add = Some(id.clone());
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .labelled_by(label.id);
            });
            ui.label(egui::RichText::new("Ribbon").strong());
            if ui
                .checkbox(&mut self.ribbon_simplified, "Simplified ribbon (everyday commands only)")
                .on_hover_text("Keeps about twenty everyday commands on the ribbon; clear it for the full ribbon")
                .changed()
            {
                changed = true;
                self.status = if self.ribbon_simplified { "Simplified ribbon: on".to_string() } else { "Full ribbon".to_string() };
            }
            ui.horizontal(|ui| {
                let label = ui.label("Ribbon size").on_hover_text("The height of the ribbon's command area: Small leaves the most room for the drawing; Normal is the default");
                let before = self.ribbon_size;
                egui::ComboBox::from_id_salt("options-ribbon-size").selected_text(self.ribbon_size.label()).show_ui(ui, |ui| {
                    for size in ribbon::RibbonSize::ALL {
                        ui.selectable_value(&mut self.ribbon_size, size, size.label());
                    }
                })
                .response
                .labelled_by(label.id);
                if self.ribbon_size != before {
                    changed = true;
                    self.status = format!("Ribbon size: {}.", self.ribbon_size.label());
                }
            });
            ui.label("Clear a command to leave it out of its tab.");
            let all = ribbon::Ribbon::for_desktop();
            egui::CollapsingHeader::new("Commands on the ribbon").default_open(false).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for tab in &all.tabs {
                        egui::CollapsingHeader::new(&tab.name).show(ui, |ui| {
                            for group in &tab.groups {
                                ui.label(egui::RichText::new(&group.name).small().weak());
                                for id in group.items.iter().flat_map(|item| match item {
                                    ribbon::Item::Command { id } => std::slice::from_ref(id),
                                    ribbon::Item::Menu { ids, .. } => ids.as_slice(),
                                }) {
                                    let mut shown = !self.hidden_commands.contains(id);
                                    if ui.checkbox(&mut shown, ribbon::label(id)).changed() {
                                        if shown {
                                            self.hidden_commands.remove(id);
                                        } else {
                                            self.hidden_commands.insert(id.clone());
                                        }
                                        changed = true;
                                    }
                                }
                            }
                        });
                    }
                });
            });
            if ui.button("Restore the defaults").clicked() {
                restore = true;
            }
            ui.separator();

            ui.separator();

            ui.heading("Appearance and language");
            ui.horizontal(|ui| {
                let label = ui.label("UI color mode").on_hover_text("The colours of the application window; the drawing keeps its own colours (Design > Themes)");
                let current = ctx.options(|options| options.theme_preference);
                let mut chosen = current;
                egui::ComboBox::from_id_salt("options-color-mode").selected_text(appearance::shown_name(current)).show_ui(ui, |ui| {
                    for (_, name, preference) in appearance::PALETTES {
                        ui.selectable_value(&mut chosen, preference, name);
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    colour_changed = Some(chosen);
                }
            });
            ui.horizontal(|ui| {
                let label = ui.label("Language");
                let current = i18n::language();
                let mut chosen = current.clone();
                egui::ComboBox::from_id_salt("options-language").selected_text(i18n::language_name(&current)).show_ui(ui, |ui| {
                    for code in i18n::languages() {
                        ui.selectable_value(&mut chosen, code.to_string(), i18n::language_name(code));
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    language_changed = Some(chosen);
                }
                if i18n::languages().len() < 2 {
                    ui.label(egui::RichText::new("more come with a reviewed language").small().weak());
                }
            });
            ui.separator();

            ui.heading("Files and folders");
            let files_enabled = !cfg!(target_arch = "wasm32");
            ui.add_enabled_ui(files_enabled, |ui| {
                if let Some(folder) = self.options_my_shapes.as_mut() {
                    ui.horizontal(|ui| {
                        let label = ui.label("My Shapes folder");
                        let hint = myshapes::default_folder().map(|folder| folder.display().to_string()).unwrap_or_else(|| "Documents\\My Shapes".to_string());
                        let edit = ui.add(egui::TextEdit::singleline(folder).hint_text(hint).desired_width(380.0)).labelled_by(label.id);
                        if edit.lost_focus() {
                            apply_my_shapes = true;
                        }
                    });
                }
                if let Some(folder) = self.options_template_folder.as_mut() {
                    ui.horizontal(|ui| {
                        let label = ui.label("Template folder");
                        let edit = ui.add(egui::TextEdit::singleline(folder).hint_text("the usual Office template folders").desired_width(380.0)).labelled_by(label.id);
                        if edit.lost_focus() {
                            apply_template_folder = true;
                        }
                    });
                }
                if ui.checkbox(&mut self.template_a4, "A4 paper for built-in templates (otherwise US Letter)").changed() {
                    paper_changed = true;
                }
                if ui.button("Clear recent list").on_hover_text("Forget the drawings listed under Recent on the File page").clicked() {
                    clear_recent = true;
                }
            });
            if !files_enabled {
                ui.label("Choosing folders is not available in the browser.");
            }
            ui.horizontal(|ui| {
                let before = self.stencil_variant;
                let label = ui.label("Stencil pairs (US units and metric)");
                egui::ComboBox::from_id_salt("stencil-variant")
                    .selected_text(self.stencil_variant.label())
                    .show_ui(ui, |ui| {
                        for variant in quick_shapes::Variant::ALL {
                            ui.selectable_value(&mut self.stencil_variant, variant, variant.label());
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if before != self.stencil_variant {
                    self.stencil_variant.save();
                }
            });
            ui.separator();

            ui.heading("SVG files");
            ui.horizontal(|ui| {
                let label = ui.label("Dropped SVG files").on_hover_text("Insert > Picture always asks; a remembered choice is for files dropped on the page");
                let current = svgimport::remembered_answer();
                let mut chosen = current;
                egui::ComboBox::from_id_salt("options-svg-choice").selected_text(svgimport::answer_label(chosen)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, svgimport::answer_label(None));
                    for answer in [svgimport::Answer::Picture, svgimport::Answer::Shapes, svgimport::Answer::Stencil] {
                        ui.selectable_value(&mut chosen, Some(answer), svgimport::answer_label(Some(answer)));
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    svg_changed = Some(chosen);
                }
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.heading("This drawing");
                ui.add_enabled_ui(has_drawing, |ui| {
                    let label = ui.label("New connectors:");
                    let current = match route_style {
                        layoutcraft_engine::ConnectorRouteStyle::RightAngle => "Right-angle elbows",
                        layoutcraft_engine::ConnectorRouteStyle::Straight => "Straight lines",
                    };
                    egui::ComboBox::from_id_salt("connector-route-style")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut route_style, layoutcraft_engine::ConnectorRouteStyle::RightAngle, "Right-angle elbows");
                            ui.selectable_value(&mut route_style, layoutcraft_engine::ConnectorRouteStyle::Straight, "Straight lines");
                        })
                        .response
                        .labelled_by(label.id)
                        .on_hover_text("The route style connectors made from now on get, until the drawing is closed; not saved with the drawing");
                });
            });
            ui.add_enabled_ui(has_drawing, |ui| {
                use layoutcraft_engine::gluesettings as bits;
                let mut on = glue & bits::GLUE_OFF == 0;
                ui.checkbox(&mut on, "Connector ends attach where they are dropped").on_hover_text("Off: a dropped end stays loose");
                glue = if on { glue & !bits::GLUE_OFF } else { glue | bits::GLUE_OFF };
                ui.add_enabled_ui(on, |ui| {
                    let mut points = glue & bits::GLUE_TO_CONNECTION_POINTS != 0;
                    ui.checkbox(&mut points, "Connection points").on_hover_text("Off: an end attaches to the shape as a whole, never to a point");
                    glue = if points { glue | bits::GLUE_TO_CONNECTION_POINTS } else { glue & !bits::GLUE_TO_CONNECTION_POINTS };
                    for (bit, name) in [(bits::GLUE_TO_GUIDES, "Ruler guides"), (bits::GLUE_TO_HANDLES, "Shape handles"), (bits::GLUE_TO_VERTICES, "Shape vertices"), (bits::GLUE_TO_GEOMETRY, "Shape outlines")] {
                        let mut set = glue & bit != 0;
                        ui.checkbox(&mut set, format!("{name} (kept in the file; not used here yet)")).on_hover_text("Saved with the drawing for other programs; LayoutCraft attaches only to connection points and whole shapes");
                        glue = if set { glue | bit } else { glue & !bit };
                    }
                });
                ui.checkbox(&mut avoid, "Route connectors around other shapes").on_hover_text("Off by default: a connector routed again after a glued shape moves may pass through other shapes. On: it keeps clear of them (worked out when a shape moves; until the drawing is closed)");
            });
            if !has_drawing {
                ui.label("No drawing is open.");
            }
            ui.separator();

            ui.heading("AutoRecover");
            ui.horizontal(|ui| {
                let before = self.autorecover;
                ui.checkbox(&mut self.autorecover.on, "Keep a copy of unsaved changes every");
                egui::ComboBox::from_id_salt("autorecover-minutes")
                    .selected_text(format!("{} min", self.autorecover.minutes))
                    .show_ui(ui, |ui| {
                        for minutes in autorecover::MINUTES {
                            ui.selectable_value(&mut self.autorecover.minutes, minutes, format!("{minutes} min"));
                        }
                    });
                if before != self.autorecover {
                    self.autorecover.save();
                }
            });
            ui.separator();

            ui.heading("Keyboard shortcuts");
            ui.label("Choose Change and press the new keys (Ctrl or Alt with one key); Esc cancels. The Tools, Arrange, Text and View keys below can be changed; the editing keys (Ctrl+C, Ctrl+V, Ctrl+Z, F2 ...) stay fixed.");
            let capturing = self.shortcut_capture.is_some();
            for (group, rows) in shortcuts::groups() {
                egui::CollapsingHeader::new(group).default_open(true).show(ui, |ui| {
                    egui::Grid::new(format!("shortcut-editor-{group}")).num_columns(4).show(ui, |ui| {
                        for shortcut in rows {
                            ui.label(shortcut.label);
                            ui.monospace(self.key_bindings.binding(shortcut.id).map(|binding| binding.display()).unwrap_or_default());
                            if self.shortcut_capture.as_deref() == Some(shortcut.id) {
                                ui.label(egui::RichText::new("Press keys (Esc cancels)...").strong());
                            } else {
                                let change = ui.add_enabled(!capturing, egui::Button::new("Change"));
                                ui.ctx().accesskit_node_builder(change.id, |node| node.set_label(format!("Change {}", shortcut.label)));
                                if change.clicked() {
                                    shortcut_capture = Some(shortcut.id.to_string());
                                }
                            }
                            let reset = ui.add_enabled(self.key_bindings.is_custom(shortcut.id) && !capturing, egui::Button::new("Reset"));
                            ui.ctx().accesskit_node_builder(reset.id, |node| node.set_label(format!("Reset {} to its default", shortcut.label)));
                            if reset.clicked() {
                                reset_shortcut = Some(shortcut.id.to_string());
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            if !self.shortcut_message.is_empty() {
                ui.label(egui::RichText::new(&self.shortcut_message).strong());
            }
            if ui.button("Reset all shortcuts").clicked() {
                reset_all_shortcuts = true;
            }
        });
        if let Some(index) = remove {
            self.qat_commands.remove(index);
            changed = true;
        }
        if let Some(index) = up {
            self.qat_commands.swap(index, index - 1);
            changed = true;
        }
        if let Some(index) = down {
            self.qat_commands.swap(index, index + 1);
            changed = true;
        }
        if let Some(id) = add {
            if self.qat_commands.len() < QAT_LIMIT {
                self.qat_commands.push(id);
                changed = true;
            }
        }
        if restore {
            self.hidden_commands.clear();
            self.qat_commands = default_qat();
            self.ribbon_simplified = false;
            self.ribbon_size = ribbon::RibbonSize::default();
            changed = true;
        }
        if changed {
            self.rebuild_ribbon();
            self.persist_ribbon_options();
        }
        if let Some(preference) = colour_changed {
            ctx.set_theme(preference);
            let stored = appearance::stored_name(preference);
            self.status = match self.remember_setting("appearance.txt", stored) {
                Ok(()) => format!("UI color mode: {}", appearance::shown_name(preference)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => format!("UI color mode: {} (it will not be remembered: no settings folder)", appearance::shown_name(preference)),
                Err(error) => format!("UI color mode: {} (it could not be saved: {error})", appearance::shown_name(preference)),
            };
        }
        if apply_my_shapes {
            if let Some(folder) = self.options_my_shapes.take() {
                let folder = folder.trim().to_string();
                self.status = match self.remember_setting("myshapes.txt", &format!("{folder}\n")) {
                    Ok(()) => {
                        self.my_shapes = None;
                        if folder.is_empty() {
                            "My Shapes folder: the default folder.".to_string()
                        } else {
                            format!("My Shapes folder: {folder}")
                        }
                    }
                    Err(error) => format!("Could not keep the My Shapes folder: {error}"),
                };
            }
        }
        if apply_template_folder {
            if let Some(folder) = self.options_template_folder.take() {
                let folder = folder.trim().to_string();
                self.status = match self.remember_setting("template-folder.txt", &format!("{folder}\n")) {
                    Ok(()) => {
                        if folder.is_empty() {
                            "Template folder: the usual Office template folders.".to_string()
                        } else {
                            format!("Template folder: {folder}")
                        }
                    }
                    Err(error) => format!("Could not keep the template folder: {error}"),
                };
            }
        }
        if paper_changed {
            templates::remember_builtin_paper_a4(self.template_a4);
            self.status = if self.template_a4 { "Built-in templates: A4 paper.".to_string() } else { "Built-in templates: US Letter paper.".to_string() };
        }
        if clear_recent {
            let _ = self.remember_setting("recent.txt", "");
            self.recent_dates.clear();
            self.status = "Recent list cleared.".to_string();
        }
        if let Some(code) = language_changed {
            i18n::set_language(&code);
            match self.remember_setting("language.txt", &code) {
                Ok(()) => self.status = format!("Language: {}", i18n::language_name(&code)),
                Err(error) => self.status = format!("Language: {} (it could not be saved: {error})", i18n::language_name(&code)),
            }
        }
        if let Some(answer) = svg_changed {
            svgimport::set_remembered(answer);
            self.status = format!("SVG files dropped on the page: {}", svgimport::answer_label(answer));
        }
        if glue != before_glue {
            let result = self.engine.set_glue_settings(glue);
            self.finish_edit(&ctx, result, "Changed what connector ends attach to", self.selected.clone());
        }
        if avoid != before_avoid {
            self.engine.set_avoid_shapes(avoid);
            self.status = if avoid { "Connectors route around other shapes (until the drawing is closed)." } else { "Connectors route between their shapes only." }.to_string();
        }
        if route_style != before_route {
            self.engine.set_connector_route_style(route_style);
            self.status = match route_style {
                layoutcraft_engine::ConnectorRouteStyle::RightAngle => "New connectors: right-angle elbows (until the drawing is closed).".to_string(),
                layoutcraft_engine::ConnectorRouteStyle::Straight => "New connectors: straight lines (until the drawing is closed).".to_string(),
            };
        }
        if let Some(id) = shortcut_capture {
            self.shortcut_capture = Some(id);
            self.shortcut_message.clear();
        }
        if let Some(id) = reset_shortcut {
            self.key_bindings.reset(&id);
            if let Some(shortcut) = shortcuts::find(&id) {
                self.shortcut_message = format!("{}: back to {}.", shortcut.label, self.key_bindings.binding(&id).map(|binding| binding.display()).unwrap_or_default());
            }
            self.save_shortcuts();
        }
        if reset_all_shortcuts {
            self.key_bindings.reset_all();
            self.shortcut_capture = None;
            self.shortcut_message = "Every listed shortcut is back to its default.".to_string();
            self.save_shortcuts();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{read_ids, write_ids};

    #[test]
    fn the_lists_read_back_in_order_and_ignore_empty_lines() {
        let folder = std::env::temp_dir().join(format!("layoutcraft-options-{}", std::process::id()));
        let file = folder.join("qat.txt");
        assert!(read_ids(&file).is_empty());
        write_ids(&file, &["save".to_string(), "undo".to_string(), "redo".to_string()]).unwrap();
        assert_eq!(read_ids(&file), ["save", "undo", "redo"]);
        std::fs::write(&file, "save\n\nundo\n").unwrap();
        assert_eq!(read_ids(&file), ["save", "undo"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
