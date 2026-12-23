//! The File tab: a page over the whole window with the file commands at the side and, in the middle, a new drawing, a path
//! to open and the drawings opened lately. Choosing something, Back or Esc return to the tab that was shown before.
use super::i18n;
use eframe::egui;

use super::{iso_from_unix, name_control, read_recent, recent_file, ribbon, Action, LayoutCraftApp};

/// The empty drawings offered: name, paper, page width and height in inches, and whether it measures in millimetres.
/// The first is what "New" makes.
const BLANK_PAGES: [(&str, &str, f64, f64, bool); 4] = [
    ("file.tile_blank", "file.tile_letter_landscape", 11.0, 8.5, false),
    ("file.tile_letter_portrait", "8.5 \u{d7} 11 in", 8.5, 11.0, false),
    ("file.tile_a4_landscape", "297 \u{d7} 210 mm", 297.0 / 25.4, 210.0 / 25.4, true),
    ("file.tile_a4_portrait", "210 \u{d7} 297 mm", 210.0 / 25.4, 297.0 / 25.4, true),
];

/// A button showing an empty page of the given shape (width over height) with the name and paper under it.
fn page_tile(ui: &mut egui::Ui, name: &str, paper: &str, shape: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(128.0, 140.0), egui::Sense::click());
    name_control(ui, &response, &format!("{name}, {paper}"));
    let visuals = ui.visuals();
    let (strong, text, accent) = (visuals.strong_text_color(), visuals.text_color(), visuals.selection.stroke.color);
    let space = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 100.0)).shrink(8.0);
    let size = if shape >= space.width() / space.height() { egui::vec2(space.width(), space.width() / shape) } else { egui::vec2(space.height() * shape, space.height()) };
    let page = egui::Rect::from_center_size(space.center(), size);
    let painter = ui.painter();
    painter.rect_filled(page, 0.0, egui::Color32::WHITE);
    painter.rect_stroke(page, 0.0, egui::Stroke::new(1.0, egui::Color32::GRAY), egui::StrokeKind::Outside);
    painter.text(egui::pos2(rect.center().x, space.bottom() + 14.0), egui::Align2::CENTER_TOP, name, egui::FontId::proportional(13.0), strong);
    painter.text(egui::pos2(rect.center().x, space.bottom() + 31.0), egui::Align2::CENTER_TOP, paper, egui::FontId::proportional(11.0), text);
    if response.hovered() || response.has_focus() {
        painter.rect_stroke(rect, 4.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
    }
    response
}

/// One recently opened drawing: its name over its folder, and when the file was last changed.
fn recent_row(ui: &mut egui::Ui, path: &std::path::Path, changed: &str) -> egui::Response {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    let folder = path.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
    let width = ui.available_width().min(900.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 38.0), egui::Sense::click());
    name_control(ui, &response, &crate::i18n::trf("file.recent_named", &[("name", &name.to_string()), ("folder", &folder.to_string()), ("changed", &changed.to_string())]));
    let visuals = ui.visuals();
    let (strong, text, accent, hover) = (visuals.strong_text_color(), visuals.text_color(), visuals.selection.stroke.color, visuals.widgets.hovered.weak_bg_fill);
    if response.hovered() {
        ui.painter().rect_filled(rect, 4.0, hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
    }
    let room = (width - 150.0).max(60.0);
    for (line, size, colour, top) in [(name, 14.0, strong, 3.0), (folder, 11.0, text, 22.0)] {
        let mut job = egui::text::LayoutJob::simple_singleline(line, egui::FontId::proportional(size), colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(rect.min + egui::vec2(6.0, top), galley, colour);
    }
    ui.painter().text(egui::pos2(rect.right() - 6.0, rect.center().y), egui::Align2::RIGHT_CENTER, changed, egui::FontId::proportional(12.0), text);
    response
}

/// How long before `now` the time `changed` was, in words; the date itself when it was a month ago or more.
fn age_text(changed: std::time::SystemTime, now: std::time::SystemTime) -> String {
    let age = now.duration_since(changed).map_or(0, |age| age.as_secs());
    match age {
        0..=59 => crate::i18n::tr("filepage.just_now"),
        60..=3_599 => crate::i18n::trf("filepage.min_ago", &[("age", &(age / 60).to_string())]),
        3_600..=86_399 => crate::i18n::trf("filepage.h_ago", &[("_600", &(age / 3_600).to_string())]),
        86_400..=172_799 => crate::i18n::tr("filepage.1_day_ago"),
        172_800..=2_591_999 => crate::i18n::trf("filepage.days_ago", &[("_400", &(age / 86_400).to_string())]),
        _ => {
            let seconds = changed.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
            iso_from_unix(seconds).chars().take(10).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::age_text;
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_change_is_told_by_its_age_and_an_old_one_by_its_date() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let ago = |seconds: u64| age_text(now - Duration::from_secs(seconds), now);
        let told = [ago(5), ago(600), ago(7_200), ago(90_000), ago(500_000), ago(9_000_000)];
        assert!(told[0] == "just now" && told[1].ends_with("min ago") && told[2].ends_with("h ago"), "{told:?}");
        assert!(told[3].starts_with("1 day") && told[4].ends_with("days ago"), "{told:?}");
        assert!(told[5].len() == 10 && told[5].matches('-').count() == 2, "{told:?}");
        // a file changed "later than now" (another machine's clock) is not an error
        assert_eq!(age_text(now + Duration::from_secs(60), now), "just now");
    }
}

/// The command entries of the File page's left column: enabled, label and action.
pub(crate) fn file_page_commands(open: bool, saved: bool) -> Vec<(bool, String, Action)> {
    vec![
        (true, i18n::tr("file.new"), Action::NewDrawing),
        (true, i18n::tr("file.new_tab"), Action::NewTab),
        (true, i18n::tr("file.new_from_template_more"), Action::NewFromTemplate),
        (true, i18n::tr("file.diagram_from_a_table_more"), Action::DiagramFromTable),
        (true, i18n::tr("file.link_data_to_shapes_more"), Action::LinkData),
        (true, i18n::tr("file.review_changes_more"), Action::ReviewChanges),
        (true, i18n::tr("file.undo_history_more"), Action::UndoHistory),
        (true, i18n::tr("file.version_history_more"), Action::VersionHistory),
        (true, i18n::tr("file.open_more"), Action::OpenDialog),
        (true, i18n::tr("file.open_in_new_tab_more"), Action::OpenInNewTab),
        (true, i18n::tr("file.open_model_json_more"), Action::OpenModelJson),
        (true, i18n::tr("file.check_a_file_more"), Action::CheckFile),
        (true, i18n::tr("file.open_and_repair_more"), Action::OpenRepaired),
        (saved, i18n::tr("file.reload"), Action::Reload),
        (open, i18n::tr("file.save"), Action::Save),
        (saved, i18n::tr("file.save_a_copy"), Action::SaveCopy),
        (open, i18n::tr("file.save_as_more"), Action::SaveAs),
        (open, i18n::tr("file.save_model_json_more"), Action::SaveModelJson),
        (open, i18n::tr("file.export_more"), Action::Export),
        (open, i18n::tr("file.print_more"), Action::Print),
        (open, i18n::tr("file.print_preview_more"), Action::PrintPreview),
        (open, i18n::tr("file.copy_as_picture"), Action::CopyPicture),
        (open, i18n::tr("file.document_properties"), Action::DocProps),
        (true, i18n::tr("file.options_more"), Action::Options),
    ]
}

impl LayoutCraftApp {
    /// Whether the File page is what the window shows.
    pub(crate) fn file_page_open(&self) -> bool {
        !self.full_screen && self.ribbon.tabs.get(self.ribbon_tab).is_some_and(|tab| tab.name == "File")
    }

    /// Draw the File page; what was chosen is returned, and then (as for Back) the earlier tab is shown again.
    pub(crate) fn file_page(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let ctx = ui.ctx().clone();
        let mut action: Option<Action> = None;
        // The same top row in the same panel frame as the ribbon's: quick access toolbar buttons and, with the app's own title
        // bar, the app icon, the drawing's name and the window buttons. The File page covers the ribbon, so it draws the row.
        let frame = egui::Frame::side_top_panel(ui.style());
        egui::Panel::top("file-titlebar").frame(frame).show(ui, |ui| {
            self.window_top_row(ui, &ctx, &mut action);
        });
        let (open, saved) = (self.engine.export().is_some(), self.loaded_path.is_some());
        let entries = file_page_commands(open, saved);
        let mut labels: Vec<&str> = vec!["\u{2190} Back"];
        labels.extend(entries.iter().map(|(_, label, _)| label.as_str()));
        let letters = ribbon::label_key_tip_letters(&labels);
        // a shortcut being recorded in the Options pane takes the next key press (Esc cancels it and does not leave the page)
        let mut capture_consumed = false;
        if self.shortcut_capture.is_some() {
            let mut taken: Option<(egui::Key, egui::Modifiers)> = None;
            let mut cancel = false;
            ctx.input(|input| {
                for event in &input.events {
                    if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event {
                        if *key == egui::Key::Escape && !modifiers.ctrl && !modifiers.alt && !modifiers.shift {
                            cancel = true;
                        } else {
                            taken = Some((*key, *modifiers));
                        }
                        break;
                    }
                }
            });
            if cancel || taken.is_some() {
                if cancel {
                    self.shortcut_capture = None;
                    self.shortcut_message = crate::i18n::tr("filepage.shortcut_change_cancelled");
                } else if let Some((key, modifiers)) = taken {
                    self.finish_shortcut_capture(key, modifiers);
                }
                capture_consumed = true;
            }
            // the keys belong to the shortcut editor: no text field, key tip or page key sees them
            ctx.input_mut(|input| input.events.retain(|event| !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_))));
        }
        // key tips on the File page: Alt tapped on its own letters these entries; a letter runs an enabled one, Esc or a click closes
        let taking_shortcut = capture_consumed || self.shortcut_capture.is_some();
        let (alt, typed, esc_key, pressed, alt_key) = if taking_shortcut {
            (false, Vec::new(), false, false, false)
        } else {
            ctx.input(|input| {
                let typed: Vec<char> = input.events.iter().filter_map(|event| if let egui::Event::Text(text) = event { text.chars().next() } else { None }).collect();
                let alt_key = input.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, modifiers, .. } if modifiers.alt));
                (input.modifiers.alt, typed, input.key_pressed(egui::Key::Escape), input.pointer.any_pressed(), alt_key)
            })
        };
        if alt && !self.alt_was_down {
            self.alt_armed = !ctx.egui_wants_keyboard_input();
        }
        if alt_key && alt {
            self.alt_armed = false;
        }
        if !alt && self.alt_was_down {
            if self.alt_armed {
                self.key_tips = !self.key_tips;
                self.command_key_tips = false;
            }
            self.alt_armed = false;
        }
        self.alt_was_down = alt;
        let tips_esc = self.key_tips && esc_key;
        let mut tip_entry: Option<usize> = None;
        let mut tip_back = false;
        if self.key_tips && (esc_key || pressed) {
            self.key_tips = false;
        } else if self.key_tips && !alt {
            for c in typed {
                if let Some(index) = letters.iter().position(|letter| letter.eq_ignore_ascii_case(&c)) {
                    if index == 0 {
                        tip_back = true;
                    } else if entries[index - 1].0 {
                        tip_entry = Some(index - 1);
                    }
                    self.key_tips = false;
                    break;
                }
            }
        }
        let mut back = tip_back || (!tips_esc && !self.focus_at_frame_start && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::S)) {
            action = Some(Action::Save);
        }
        let mut clicked_entry: Option<usize> = None;
        egui::Panel::left("file-commands").resizable(false).default_size(190.0).show(ui, |ui| {
            let wide = egui::vec2(ui.available_width(), 30.0);
            let command = |ui: &mut egui::Ui, enabled: bool, label: &str, tip: Option<char>| -> bool {
                let response = ui.add_enabled(enabled, egui::Button::new(label).frame(false).min_size(wide));
                if let Some(letter) = tip {
                    // the letter sits at the right end of the row, in a small box so that it reads on any background
                    let badge = egui::Rect::from_center_size(egui::pos2(response.rect.right() - 14.0, response.rect.center().y), egui::vec2(16.0, 16.0));
                    ui.painter().rect(badge, 3.0, ui.visuals().extreme_bg_color, ui.visuals().widgets.active.fg_stroke, egui::StrokeKind::Inside);
                    ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, letter.to_string(), egui::FontId::proportional(12.0), ui.visuals().strong_text_color());
                }
                response.clicked()
            };
            ui.add_space(8.0);
            back |= command(ui, true, "\u{2190} Back", self.key_tips.then(|| letters[0]));
            ui.separator();
            // the command list can be taller than a window: it scrolls, so the entries at the bottom (Options...) stay reachable
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (index, (enabled, label, _)) in entries.iter().enumerate() {
                    if command(ui, *enabled, label, self.key_tips.then(|| letters[index + 1])) {
                        clicked_entry = Some(index);
                    }
                }
                if self.key_tips {
                    // the letters for a screen reader (a live status region that changes when the tips open)
                    let spoken = crate::i18n::trf("filepage.key_tips_press_a_letter_escape", &[("join", &(labels
                            .iter()
                            .zip(&letters)
                            .map(|(label, letter)| format!("{letter} {}", label.trim_start_matches("\u{2190} ")))
                            .collect::<Vec<_>>()
                            .join(", ")).to_string())]);
                    let response = ui.label(egui::RichText::new(crate::i18n::tr("filepage.key_tips_press_a_letter_esc")).small().strong());
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_role(egui::Role::Status);
                        node.set_live(egui::accesskit::Live::Polite);
                        node.set_label(spoken);
                    });
                }
            });
        });
        if action.is_none() {
            if let Some(index) = clicked_entry.or(tip_entry) {
                if index == 0 && (self.options_open || self.print_open || self.doc_props_open || self.export_open) {
                    // "New" while the Options, Print, Document properties or Export pane is shown brings back the New view
                    self.options_open = false;
                    self.print_open = false;
                    self.doc_props_open = false;
                    self.doc_props_draft = None;
                    self.doc_props_message.clear();
                    self.export_open = false;
                    self.export_message.clear();
                } else {
                    action = Some(entries.into_iter().nth(index).expect("the entry exists").2);
                }
            }
        }
        // Options and Print are panes of the File page (in place of the New view), not separate windows that can overflow a short screen
        if matches!(action, Some(Action::Options)) {
            self.options_open = true;
            self.print_open = false;
            self.doc_props_open = false;
            self.export_open = false;
            self.options_my_shapes = None;
            self.options_template_folder = None;
            action = None;
        }
        if matches!(action, Some(Action::Print)) {
            self.options_open = false;
            self.doc_props_open = false;
            self.export_open = false;
            self.print_open = false;
            self.open_print();
            action = None;
        }
        if matches!(action, Some(Action::DocProps)) {
            self.options_open = false;
            self.print_open = false;
            self.export_open = false;
            self.doc_props_open = true;
            self.doc_props_draft = None;
            self.doc_props_message.clear();
            action = None;
        }
        if matches!(action, Some(Action::Export)) {
            self.options_open = false;
            self.print_open = false;
            self.doc_props_open = false;
            self.export_open = true;
            self.export_message.clear();
            action = None;
        }
        let mut leave_print = false;
        egui::CentralPanel::default().show(ui, |ui| {
            if self.options_open {
                self.options_pane(ui);
                return;
            }
            if self.print_open {
                leave_print = self.print_pane(ui);
                return;
            }
            if self.doc_props_open {
                self.doc_props_pane(ui);
                return;
            }
            if self.export_open {
                self.export_pane(ui);
                return;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading(i18n::tr("file.heading_new"));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (name, paper, width, height, metric) in BLANK_PAGES {
                        // a paper size in figures is the same in every language
                        let paper = if paper.starts_with("file.") { i18n::tr(paper) } else { paper.to_string() };
                        if page_tile(ui, &i18n::tr(name), &paper, (width / height) as f32).clicked() {
                            action = Some(Action::NewSized(width, height, metric));
                        }
                    }
                });
                ui.add_space(18.0);
                ui.heading(i18n::tr("file.heading_open"));
                if !crate::host::has_file_paths() {
                    // the browser has no paths to type and keeps no list of them: the chooser is the way in
                    if ui.button(i18n::tr("file.choose")).clicked() {
                        action = Some(Action::OpenDialog);
                    }
                    ui.label(i18n::tr("file.browser_note"));
                    if self.engine.document().is_some() {
                        ui.horizontal(|ui| {
                            let label = ui.label(i18n::tr("file.download_name"));
                            let field = ui.add(egui::TextEdit::singleline(&mut self.path_input).desired_width(280.0)).labelled_by(label.id);
                            if field.lost_focus() {
                                self.name_download();
                            }
                        });
                    }
                    return;
                }
                ui.horizontal(|ui| {
                    let label = ui.label(i18n::tr("file.path"));
                    let width = (ui.available_width() - 90.0).clamp(120.0, 520.0);
                    let field = ui.add(egui::TextEdit::singleline(&mut self.path_input).hint_text(r"path\to\drawing.vsdx or drawing.layoutcraft.json").desired_width(width)).labelled_by(label.id);
                    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if ui.button(i18n::tr("file.load")).clicked() || entered {
                        action = Some(Action::Load);
                    }
                });
                ui.add_space(18.0);
                ui.heading(i18n::tr("file.heading_recent"));
                let recent = recent_file().map(|file| read_recent(&file)).unwrap_or_default();
                if recent.is_empty() {
                    ui.label(i18n::tr("file.no_recent"));
                }
                if self.recent_dates.iter().map(|(path, _)| path).ne(recent.iter()) {
                    let now = crate::host::now();
                    self.recent_dates = recent.iter().map(|path| (path.clone(), std::fs::metadata(path).and_then(|file| file.modified()).map(|changed| age_text(changed, now)).unwrap_or_default())).collect();
                }
                for (path, changed) in &self.recent_dates {
                    if recent_row(ui, path, changed).on_hover_text(path.display().to_string()).clicked() {
                        action = Some(Action::OpenRecent(path.clone()));
                    }
                    ui.separator();
                }
            });
        });
        if back || leave_print || action.is_some() {
            self.ribbon_tab = self.tab_before_file;
            self.ribbon_peek = false;
            self.key_tips = false;
            self.options_open = false;
            self.print_open = false;
            self.doc_props_open = false;
            self.doc_props_draft = None;
            self.doc_props_message.clear();
            self.export_open = false;
            self.export_message.clear();
            self.options_my_shapes = None;
            self.options_template_folder = None;
            // a command's own dialog may still be cancelled: then the File page comes back (see `file_page_cancel`)
            self.file_page_command = action.is_some();
            // read the dates afresh the next time
            self.recent_dates.clear();
        }
        action
    }

    /// The browser build has no folders: the name in the File page's box is the name the drawing is downloaded under. A path
    /// typed there keeps only its last part, and an empty box keeps the old name.
    fn name_download(&mut self) {
        let typed = self.path_input.rsplit(['/', '\\']).next().unwrap_or_default().trim().to_string();
        if typed.is_empty() {
            self.path_input = self.loaded_path.as_ref().map(|path| path.display().to_string()).unwrap_or_default();
            return;
        }
        // a name without a drawing's ending gets one (dots inside a name stay)
        let ending = std::path::Path::new(&typed).extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
        let known = ending.is_some_and(|ending| ["vsdx", "vsdm", "vstx", "vstm", "vssx", "vssm", "vsd", "vss", "vst", "vdx", "vsx", "vtx"].contains(&ending.as_str()));
        let typed = if known { typed } else { format!("{typed}.vsdx") };
        let path = crate::vsdx_name(std::path::Path::new(&typed));
        self.path_input = path.display().to_string();
        self.loaded_path = Some(path);
    }
}

#[cfg(test)]
mod download_name_tests {
    #[test]
    fn a_typed_name_becomes_a_drawing_file_name() {
        let mut app = crate::LayoutCraftApp::new(&eframe::CreationContext::_new_kittest(eframe::egui::Context::default()), None);
        for (typed, wanted) in [("plan", "plan.vsdx"), ("C:\\x\\Plan v1.2", "Plan v1.2.vsdx"), ("old.vsd", "old.vsdx"), ("  ", "old.vsdx")] {
            app.path_input = typed.to_string();
            app.name_download();
            assert_eq!(app.loaded_path.as_deref(), Some(std::path::Path::new(wanted)), "{typed}");
        }
    }
}
