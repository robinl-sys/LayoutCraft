//! What a stencil shape shows beyond the resize frame: two round handles at the ends of a one-dimensional group (a rack switch
//! is a line with its picture as height), which turn or scale it, the name of the port under the pointer, and the diamond
//! that moves a label the shape shows on demand (with its right-click switches). The points and the edits are the engine's;
//! this file asks and draws.
use super::{appearance, ConnEndState, DragMode, DragState, Handle, LayoutCraftApp, Tool, HANDLE_SIZE};
use eframe::egui;

/// How near (screen px) a press must be to an end handle, and the pointer to a port to be told its name.
const END_HIT: f32 = 9.0;
const PORT_HIT: f32 = 6.0;

/// The handles of one shape, in scene px; cached until the page is rebuilt.
#[derive(Clone, Default)]
pub(super) struct ShapeHandles {
    pub ends: Option<[egui::Pos2; 2]>,
    pub ports: Vec<(egui::Pos2, String)>,
    /// The right-click switches of the shape: row and menu text.
    pub actions: Vec<(String, String)>,
    /// Where the shown label is held.
    pub label: Option<egui::Pos2>,
}

impl LayoutCraftApp {
    pub(super) fn handles_of(&mut self, id: &str) -> ShapeHandles {
        if let Some(handles) = self.handles_cache.get(id) {
            return handles.clone();
        }
        let (ppi, page_h) = (self.ppi(), self.page_height_in);
        let scene = |x: f64, y: f64| egui::pos2((x * ppi) as f32, ((page_h - y) * ppi) as f32);
        let value = self.engine.shape_handles_json(self.page_index, id).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok()).unwrap_or_default();
        let end = |n: usize| Some(scene(value["ends"][n][0].as_f64()?, value["ends"][n][1].as_f64()?));
        let ports = value["ports"].as_array().map_or_else(Vec::new, |ports| {
            ports.iter().filter_map(|port| Some((scene(port["x"].as_f64()?, port["y"].as_f64()?), port["name"].as_str()?.to_string()))).collect()
        });
        let actions = value["actions"].as_array().map_or_else(Vec::new, |actions| {
            actions.iter().filter_map(|action| Some((action["row"].as_str()?.to_string(), action["name"].as_str()?.to_string()))).collect()
        });
        let label = value["label"][0].as_f64().zip(value["label"][1].as_f64()).map(|(x, y)| scene(x, y));
        let handles = ShapeHandles { ends: end(0).zip(end(1)).map(|(begin, end)| [begin, end]), ports, actions, label };
        self.handles_cache.insert(id.to_string(), handles.clone());
        handles
    }

    /// The end handles of shape `id` on the screen, when it has them and is long enough there for two.
    pub(super) fn end_handles(&mut self, id: &str, image_rect: egui::Rect) -> Option<[egui::Pos2; 2]> {
        let ends = self.handles_of(id).ends?.map(|end| self.scene_to_screen(end, image_rect));
        (ends[0].distance(ends[1]) >= 2.5 * HANDLE_SIZE).then_some(ends)
    }

    /// Whether `pointer` (screen) is on an end handle of the selected shape: there Shift means scaling, not adding to the selection.
    pub(super) fn on_end_handle(&mut self, pointer: egui::Pos2, image_rect: egui::Rect) -> bool {
        let Some(id) = self.selected.clone() else {
            return false;
        };
        self.end_handles(&id, image_rect).is_some_and(|ends| ends.iter().any(|end| end.distance(pointer) <= END_HIT))
    }

    /// A press at `pointer` (screen) on an end handle of the selected shape starts dragging that end.
    pub(super) fn press_end_handle(&mut self, pointer: egui::Pos2, image_rect: egui::Rect) -> bool {
        let Some(id) = self.selected.clone() else {
            return false;
        };
        let Some(ends) = self.end_handles(&id, image_rect) else {
            return false;
        };
        let Some(begin) = [true, false].into_iter().find(|begin| ends[usize::from(!*begin)].distance(pointer) <= END_HIT) else {
            return false;
        };
        let Some(scene) = self.handles_of(&id).ends else {
            return false;
        };
        let (at, fixed) = if begin { (scene[0], scene[1]) } else { (scene[1], scene[0]) };
        let (fx, fy) = self.scene_to_page(fixed);
        self.conn_end = Some(ConnEndState { begin, fixed, fixed_target: layoutcraft_engine::EndTarget::Free(fx, fy) });
        let start = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        self.drag = Some(DragState { visio_id: id.clone(), mode: DragMode::ShapeEnd, start_pointer: at, end_pointer: at, start_rect: start });
        self.preview = None;
        self.status = crate::i18n::trf("stencilhandles.dragging_the_of_shape_it_turns", &[("end", &(if begin { "start" } else { "end" }).to_string()), ("id", &id.to_string())]);
        true
    }

    /// Where a dragged end goes (scene px). A plain drag only turns the shape about the other end: the end stays at its
    /// distance. With Shift held it only scales: the end stays on the shape's line (at the snapped place), on its own side.
    pub(super) fn shape_end_target(&mut self, id: &str, begin: bool, pointer: egui::Pos2) -> egui::Pos2 {
        let Some(ends) = self.handles_of(id).ends else {
            return pointer;
        };
        let (moved, fixed) = if begin { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        let along = (moved - fixed).normalized();
        if self.shift_down {
            fixed + along * (self.snapped_point(pointer) - fixed).dot(along).max(0.0)
        } else if pointer.distance(fixed) > 1.0 {
            fixed + (pointer - fixed).normalized() * moved.distance(fixed)
        } else {
            moved
        }
    }

    /// Whether shape `id` offers this resize handle. A shape with end handles has its height tied to its length, so the handles in
    /// the middle of the top and bottom edges would do nothing.
    pub(super) fn offers_handle(&mut self, id: &str, handle: Handle) -> bool {
        !matches!(handle, Handle::N | Handle::S) || self.handles_of(id).ends.is_none()
    }

    /// The end of shape `id` was let go at `at` (scene px, from `shape_end_target`).
    pub(super) fn commit_shape_end(&mut self, ctx: &egui::Context, id: &str, begin: bool, at: egui::Pos2) {
        let free = self.scene_to_page(at);
        let verb = if self.shift_down { crate::i18n::tr("stencilhandles.resized") } else { crate::i18n::tr("stencilhandles.rotated") };
        let result = self.engine.move_connector_end(self.page_index, id, begin, None, free);
        self.finish_edit(ctx, result, &verb, Some(id.to_string()));
    }

    /// The label handle of the selected shape on the screen.
    fn label_handle(&mut self, image_rect: egui::Rect) -> Option<(String, egui::Pos2)> {
        let id = self.selected.clone()?;
        let at = self.handles_of(&id).label?;
        Some((id, self.scene_to_screen(at, image_rect)))
    }

    /// A press at `pointer` (screen) on the label handle of the selected shape starts moving the label.
    pub(super) fn press_label_handle(&mut self, pointer: egui::Pos2, image_rect: egui::Rect) -> bool {
        let Some((id, _)) = self.label_handle(image_rect).filter(|(_, at)| at.distance(pointer) <= END_HIT) else {
            return false;
        };
        let at = self.screen_to_scene(pointer, image_rect);
        let start = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        self.status = crate::i18n::trf("stencilhandles.dragging_the_label_of_shape_release", &[("id", &id.to_string())]);
        self.drag = Some(DragState { visio_id: id, mode: DragMode::Label, start_pointer: at, end_pointer: at, start_rect: start });
        self.preview = None;
        true
    }

    /// The label of shape `id` was let go: the pointer travelled from `from` to `to` (scene px).
    pub(super) fn commit_label(&mut self, ctx: &egui::Context, id: &str, from: egui::Pos2, to: egui::Pos2) {
        let Some(at) = self.handles_of(id).label.filter(|_| from.distance(to) >= 0.5) else {
            return;
        };
        let page = self.scene_to_page(at + (to - from));
        let result = self.engine.edit(self.page_index, 44, id, page.0, page.1, 0.0, 0.0, 0);
        self.finish_edit(ctx, result, &crate::i18n::tr("stencilhandles.moved_the_label"), Some(id.to_string()));
    }

    /// Run the right-click switch `row` of shape `id`.
    pub(super) fn run_switch(&mut self, ctx: &egui::Context, id: &str, row: &str) {
        let result = self.engine.edit(self.page_index, 43, &format!("{id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0);
        self.finish_edit(ctx, result, &crate::i18n::tr("stencilhandles.switched"), Some(id.to_string()));
    }

    /// The round end handles of the selected shape, and the name of the port the pointer rests on.
    pub(super) fn show_stencil_handles(&mut self, response: &egui::Response, painter: &egui::Painter, image_rect: egui::Rect) {
        // while the shape itself is moved or turned its handles would stay behind at the old place
        let steady = self.drag.as_ref().is_none_or(|drag| drag.mode == DragMode::ShapeEnd);
        if let Some(ends) = self.selected.clone().filter(|_| steady).and_then(|id| self.end_handles(&id, image_rect)) {
            for end in ends {
                painter.circle_filled(end, 5.5, appearance::mark::HANDLE);
                painter.circle_stroke(end, 5.5, egui::Stroke::new(1.5, appearance::mark::HANDLE_RIM));
            }
            if response.hover_pos().is_some_and(|p| ends.iter().any(|end| end.distance(p) <= END_HIT)) {
                response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        // the label handle: a diamond, and while it is dragged a line to where the label will be
        let carried = self.drag.as_ref().filter(|drag| drag.mode == DragMode::Label).map(|drag| drag.end_pointer - drag.start_pointer);
        if let Some((_, mut at)) = self.label_handle(image_rect).filter(|_| self.drag.is_none() || carried.is_some()) {
            if let Some(delta) = carried {
                let from = at;
                at += self.scene_to_screen(delta.to_pos2(), image_rect) - self.scene_to_screen(egui::Pos2::ZERO, image_rect);
                painter.line_segment([from, at], egui::Stroke::new(1.0, appearance::mark::HANDLE));
            }
            let diamond = [egui::vec2(0.0, -6.0), egui::vec2(6.0, 0.0), egui::vec2(0.0, 6.0), egui::vec2(-6.0, 0.0)].map(|d| at + d);
            painter.add(egui::Shape::convex_polygon(diamond.to_vec(), egui::Color32::from_rgb(255, 214, 10), egui::Stroke::new(1.5, appearance::mark::HANDLE_RIM)));
            if carried.is_none() && response.hover_pos().is_some_and(|p| at.distance(p) <= END_HIT) {
                response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
                response.clone().on_hover_text_at_pointer(crate::i18n::tr("stencilhandles.move_the_label"));
            }
        }
        if self.tool != Tool::Select || self.drag.is_some() {
            return;
        }
        if let Some(name) = response.hover_pos().and_then(|pointer| self.port_name_at(pointer, image_rect)) {
            response.clone().on_hover_text_at_pointer(name);
        }
    }

    /// The name of the port within reach of `pointer` (screen) on the shape under it.
    pub(super) fn port_name_at(&mut self, pointer: egui::Pos2, image_rect: egui::Rect) -> Option<String> {
        let id = self.pick_shape_raw(self.screen_to_scene(pointer, image_rect))?;
        let root = self.group_chain(&id).pop()?;
        let ports = self.handles_of(&root).ports;
        ports
            .into_iter()
            .map(|(at, name)| (self.scene_to_screen(at, image_rect).distance(pointer), name))
            .filter(|(distance, _)| *distance <= PORT_HIT)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    }
}
