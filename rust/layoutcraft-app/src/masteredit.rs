//! Editing one shape of a stencil in a view of its own. The engine puts the open drawing aside and shows the master as a
//! drawing that every tool works on (`Engine::begin_master_edit`); "Save to stencil" puts it back. Nothing else can be opened
//! or saved meanwhile, so that the drawing put aside cannot be lost.
use super::LayoutCraftApp;
use eframe::egui;
use layoutcraft_model::Document;
use std::path::PathBuf;

pub(super) struct MasterView {
    pub stencil: usize,
    name: String,
    /// "Back" was pressed once with unsaved edits: a second press throws them away.
    sure: bool,
    kept: Box<Kept>,
}

/// What the window held for the drawing that was open.
struct Kept {
    baseline: Option<Document>,
    loaded_path: Option<PathBuf>,
    path_input: String,
    page_index: usize,
    dirty: bool,
}

impl LayoutCraftApp {
    /// `true`, with a word about it, while a master is edited: for what must wait until that is finished.
    pub(super) fn master_view_blocks(&mut self) -> bool {
        if self.master_view.is_some() {
            self.status = crate::i18n::tr("masteredit.finish_editing_the_stencil_shape_first");
        }
        self.master_view.is_some()
    }

    /// Open master `id` of stencil `index` to be edited.
    pub(super) fn edit_master(&mut self, ctx: &egui::Context, index: usize, id: &str) {
        if self.master_view_blocks() {
            return;
        }
        let name = self.stencils.iter().find(|s| s.index == index).and_then(|s| s.masters.iter().find(|(one, _)| one == id)).map(|(_, name)| name.clone()).unwrap_or_default();
        if let Err(error) = self.engine.begin_master_edit(index, id) {
            self.status = crate::i18n::trf("masteredit.could_not_open", &[("name", &name.to_string()), ("error", &error.to_string())]);
            return;
        }
        let kept = Box::new(Kept {
            baseline: self.baseline.take(),
            loaded_path: self.loaded_path.take(),
            path_input: std::mem::take(&mut self.path_input),
            page_index: self.page_index,
            dirty: self.dirty,
        });
        self.master_view = Some(MasterView { stencil: index, name: name.clone(), sure: false, kept });
        self.show_drawing(ctx, 0, false);
        self.status = crate::i18n::trf("masteredit.editing_shapes_already_placed_from_it", &[("name", &name.to_string())]);
    }

    /// Back to the drawing; `save` first puts the master back into its stencil, and stays when that fails.
    pub(super) fn leave_master(&mut self, ctx: &egui::Context, save: bool) {
        let Some(view) = self.master_view.as_ref() else { return };
        let (index, name) = (view.stencil, view.name.clone());
        if save && self.text_editor.is_some() {
            self.status = crate::i18n::tr("masteredit.finish_the_text_first_then_save");
            return;
        }
        let done = match self.engine.end_master_edit(save) {
            Ok(done) => done,
            Err(error) => {
                self.status = crate::i18n::trf("masteredit.could_not_save", &[("name", &name.to_string()), ("error", &error.to_string())]);
                return;
            }
        };
        let Some(view) = self.master_view.take() else { return };
        let kept = *view.kept;
        self.baseline = kept.baseline;
        self.loaded_path = kept.loaded_path;
        self.path_input = kept.path_input;
        self.show_drawing(ctx, kept.page_index, kept.dirty);
        self.status = if save {
            self.after_stencil_change(index, Ok(done), String::new());
            crate::i18n::trf("masteredit.saved_to_the_stencil_save_the", &[("name", &name.to_string())])
        } else {
            crate::i18n::trf("masteredit.left_unchanged", &[("name", &name.to_string())])
        };
    }

    /// Show the engine's drawing from page `page`, with nothing selected or half done.
    fn show_drawing(&mut self, ctx: &egui::Context, page: usize, dirty: bool) {
        if self.baseline.is_none() {
            self.baseline = self.engine.document().cloned();
        }
        self.page_index = page;
        self.selected = None;
        self.extra_selected.clear();
        self.drag = None;
        self.preview = None;
        self.pending_open = None;
        self.armed_master = None;
        self.forget_drawing_state();
        self.dirty = dirty;
        self.build_page(ctx, true);
    }

    /// The strip that says a stencil shape is being edited, and ends it.
    pub(super) fn master_banner(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // closing the window now would drop the drawing that was put aside
        if self.master_view.is_some() && ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.master_view_blocks();
        }
        let dirty = self.dirty;
        let Some(view) = &mut self.master_view else { return };
        let (mut save, mut back) = (false, false);
        egui::Panel::top("master-view").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(crate::i18n::trf("masteredit.editing_the_stencil_shape", &[("name", &view.name.to_string())]));
                save = ui.button(crate::i18n::tr("masteredit.save_to_stencil")).clicked();
                let label = if view.sure { crate::i18n::tr("masteredit.discard_the_changes") } else { crate::i18n::tr("masteredit.back") };
                if ui.button(label).clicked() {
                    back = view.sure || !dirty;
                    view.sure = true;
                }
            });
        });
        if save || back {
            self.leave_master(ctx, save);
        }
    }
}
