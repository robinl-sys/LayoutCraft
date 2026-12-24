//! Lines and arrows between shapes: the arrows around a shape under the pointer that add a connection, connectors with loose ends,
//! the line end (arrowhead) menu and reversing a connector's ends. The rules are the engine's; this file asks and draws.
use super::{Action, BpmnGuide, DragMode, DragState, LayoutCraftApp, Tool, MIN_SHAPE_PX};
use eframe::egui;
use layoutcraft_engine::{ConnectorEnds, Direction, EndTarget};
use layoutcraft_render::SceneItem;
use serde_json::Value;

/// The line end styles offered, with the numbers the file stores (`BeginArrow` / `EndArrow`), as the browser shell lists them.
const LINE_ENDS: [(u32, &str); 9] = [
    (0, "None"),
    (1, "Open V"),
    (4, "Filled triangle"),
    (10, "Filled circle"),
    (11, "Filled square"),
    (14, "Hollow triangle"),
    (20, "Hollow circle"),
    (22, "Hollow diamond"),
    (27, "Crow's foot"),
];
const LINE_END_SIZES: [&str; 7] = ["Very small", "Small", "Medium", "Large", "Extra large", "Jumbo", "Colossal"];

/// The name of a `BeginArrow` / `EndArrow` number, for the status line.
pub(super) fn line_end_name(number: u32) -> String {
    LINE_ENDS.iter().find(|(value, _)| *value == number).map_or_else(|| crate::i18n::tr("connectors.that_arrowhead"), |(_, name)| crate::i18n::named("lineend", name, name))
}

/// How far outside a shape's edge its connect arrows sit (screen px).
const ARROW_GAP: f32 = 16.0;
/// The top arrow of the selected shape sits above its rotate handle.
const ARROW_GAP_OVER_ROTATE: f32 = 46.0;
/// The radius within which a connect arrow is hit, and half its drawn length.
const ARROW_HIT: f32 = 10.0;
const ARROW_SIZE: f32 = 6.0;
const DIRECTIONS: [Direction; 4] = [Direction::Right, Direction::Left, Direction::Up, Direction::Down];
/// How many shapes of the open stencil are offered beside a connect arrow, and how far from the arrow's middle.
const QUICK_SHAPES: usize = 4;
const PICKER_GAP: f32 = 14.0;

/// The list of shapes beside a connect arrow: whose arrow, which side, and where the list was drawn.
pub(super) struct ArrowPicker {
    id: String,
    direction: Direction,
    area: egui::Rect,
}

/// The line ends of the selected line as last read: (page, shape, undo depth) and the values.
pub(super) type LineEndsRead = ((usize, String, usize), serde_json::Value);

/// The unit step of `direction` on screen (y down).
fn screen_step(direction: Direction) -> egui::Vec2 {
    let (x, y) = direction.step();
    egui::vec2(x as f32, -y as f32)
}

/// Where the connect arrows of a shape shown at `rect` sit; `over_rotate` moves the top one clear of the rotate handle.
fn arrow_places(rect: egui::Rect, over_rotate: bool, turn: f32) -> [(Direction, egui::Pos2); 4] {
    DIRECTIONS.map(|direction| {
        let step = screen_step(direction);
        let half = egui::vec2(rect.width() / 2.0, rect.height() / 2.0);
        let gap = if over_rotate && direction == Direction::Up { ARROW_GAP_OVER_ROTATE } else { ARROW_GAP };
        (direction, rect.center() + turned(egui::vec2(step.x * (half.x + gap), step.y * (half.y + gap)), turn))
    })
}

/// `vector` (screen, y down) turned clockwise by `turn` radians: the arrows of a turned shape turn with it.
fn turned(vector: egui::Vec2, turn: f32) -> egui::Vec2 {
    let (sin, cos) = turn.sin_cos();
    egui::vec2(vector.x * cos - vector.y * sin, vector.x * sin + vector.y * cos)
}

/// The area in which the pointer keeps a shape's arrows shown: the shape and the room its arrows take.
fn arrow_area(rect: egui::Rect, over_rotate: bool, turn: f32) -> egui::Rect {
    arrow_places(rect, over_rotate, turn).iter().fold(rect, |area, (_, at)| area.union(egui::Rect::from_center_size(*at, egui::Vec2::splat(2.0 * ARROW_HIT))))
}

fn direction_words(direction: Direction) -> String {
    match direction {
        Direction::Right => crate::i18n::tr("connectors.to_the_right"),
        Direction::Left => crate::i18n::tr("connectors.to_the_left"),
        Direction::Up => crate::i18n::tr("connectors.above"),
        Direction::Down => crate::i18n::tr("connectors.below"),
    }
}

/// Why `target` cannot be the other end of the BPMN connection being drawn: `None` when it can.
pub(super) fn bpmn_block_reason(guide: &Value, target: &str) -> Option<String> {
    let entry = &guide["targets"][target];
    if entry.is_null() || entry["allowed"].as_bool() == Some(true) {
        return None;
    }
    Some(entry["reason"].as_str().filter(|reason| !reason.trim().is_empty()).unwrap_or("not a legal BPMN connection").to_string())
}

impl LayoutCraftApp {
    /// The BPMN connection advice for a drag from `from` (None: not a BPMN shape): the cached page guide when the same drag
    /// asks again, else a fresh `Engine::bpmn_connection_guide`. The cache is dropped when the drag ends.
    pub(super) fn ensure_bpmn_guide(&mut self, from: Option<&str>, connector: Option<&str>) -> Option<Value> {
        let Some(from) = from else {
            self.bpmn_guide = None;
            return None;
        };
        let revision = self.engine.revision();
        let same = self.bpmn_guide.as_ref().is_some_and(|guide| guide.page == self.page_index && guide.from == from && guide.connector.as_deref() == connector && guide.revision == revision);
        if !same {
            match self.engine.bpmn_connection_guide(self.page_index, from, connector) {
                Ok(data) if data["bpmn"].as_bool() == Some(true) => {
                    self.bpmn_guide = Some(BpmnGuide { page: self.page_index, from: from.to_string(), connector: connector.map(str::to_string), revision, data });
                }
                _ => self.bpmn_guide = None,
            }
        }
        self.bpmn_guide.as_ref().map(|guide| guide.data.clone())
    }

    /// A connector drag (connector tool or a connect arrow) from shape `from` (empty: from the empty page) at `start` was released at
    /// `end` (scene px). Each end is glued to the shape under it, else left loose there. One undo step.
    pub(super) fn commit_connector(&mut self, ctx: &egui::Context, from: &str, start: egui::Pos2, end: egui::Pos2) {
        let from_site = self.connect_from_site.take();
        let target = self.connect_target(end);
        let to = target.as_ref().map(|(id, _, _)| id.clone());
        if !from.is_empty() && to.as_deref() == Some(from) {
            self.status = crate::i18n::tr("connectors.release_on_a_different_shape_or");
            return;
        }
        if let (Some(to_id), Some(guide)) = (to.as_deref(), self.ensure_bpmn_guide(Some(from).filter(|from| !from.is_empty()), None)) {
            if let Some(reason) = bpmn_block_reason(&guide, to_id) {
                let reason = crate::i18n::engine(&reason);
                self.status = crate::i18n::trf("connectors.bpmn_not_allowed", &[("reason", &reason)]);
                return;
            }
        }
        if (from.is_empty() || to.is_none()) && (end - start).length() < MIN_SHAPE_PX {
            self.status = crate::i18n::tr("connectors.drag_a_longer_line");
            return;
        }
        let page_height = self.page_height_in;
        let loose = |point: egui::Pos2| EndTarget::Free(f64::from(point.x) / super::DPI, page_height - f64::from(point.y) / super::DPI);
        let begin = if from.is_empty() { loose(start) } else { EndTarget::Glue(from.to_string(), from_site) };
        let finish = match &to {
            Some(shape) => EndTarget::Glue(shape.clone(), target.as_ref().and_then(|(_, _, site)| *site)),
            None => loose(self.snapped_point(end)),
        };
        let words = |shape: Option<&str>| shape.map_or(crate::i18n::tr("connectors.the_page"), |id| crate::i18n::trf("connectors.shape_id", &[("id", &id.to_string())]));
        let done = crate::i18n::trf("connectors.drew_a_connector_from_to", &[("from", &(words((!from.is_empty()).then_some(from))).to_string()), ("as_deref", &(words(to.as_deref())).to_string())]);
        match self.engine.add_connector_between(self.page_index, &begin, &finish) {
            Ok(id) => {
                self.tool = Tool::Select;
                self.finish_edit(ctx, Ok(()), &done, Some(id));
            }
            Err(error) => self.status = crate::i18n::trf("connectors.could_not_connect", &[("error", &error.to_string())]),
        }
    }

    /// Whether shape `id` gets connect arrows: a shape of the page itself (no connector, no member of a group).
    fn takes_connect_arrows(&self, id: &str) -> bool {
        (self.doc_shape(id).is_some_and(|shape| shape.group.is_none()) && self.scene_shape(id).is_some()) || !self.group_members(id).is_empty()
    }

    /// The root of the group a shape is a part of (the shape itself when it is in none). The group's own shape need not be in the model: it draws nothing.
    fn arrow_root(&self, id: &str) -> String {
        self.doc_shape(id).and_then(|shape| shape.group.as_ref()?.get("rootId")?.as_str().map(str::to_string)).unwrap_or_else(|| id.to_string())
    }

    /// The drawn parts of the group `root` (every shape whose group says `root` is its root), empty for anything that is not a group.
    fn group_members(&self, root: &str) -> Vec<String> {
        let Some(document) = self.engine.document() else { return Vec::new() };
        let Some(page) = document.pages.get(self.page_index) else { return Vec::new() };
        page.shapes
            .iter()
            .filter(|shape| shape.group.as_ref().and_then(|group| group.get("rootId")).and_then(|id| id.as_str()) == Some(root))
            .filter_map(|shape| shape.visio_id.clone())
            .filter(|id| self.scene_shape(id).is_some())
            .collect()
    }

    fn connect_arrows_allowed(&self) -> bool {
        self.connect_arrows && self.tool == Tool::Select && !self.change_shape && !self.space_down && self.drag.is_none()
    }

    /// The box the connect arrows of shape `id` are placed around, in scene px: the shape's own frame, before the turn. The arrows are
    /// turned with the shape (`arrow_turn`), so each stays on its own side.
    pub(super) fn arrow_scene_rect(&self, id: &str) -> Option<egui::Rect> {
        // a group has no drawing of its own: its arrows go round the box that holds its parts (as Visio puts them round a group)
        if self.scene_shape(id).is_none() {
            return self.group_members(id).iter().filter_map(|member| self.scene_shape(member)).map(Self::selection_scene_rect).reduce(|all, one| all.union(one));
        }
        Some(Self::selection_scene_rect(self.scene_shape(id)?))
    }

    /// How far the shape is turned, clockwise, in radians (a group is not turned).
    pub(super) fn arrow_turn(&self, id: &str) -> f32 {
        self.scene_shape(id).map_or(0.0, |shape| shape.rot.to_radians() as f32)
    }

    /// The shape's rectangle on screen and whether its rotate handle is shown above it.
    fn arrow_frame(&self, id: &str, image_rect: egui::Rect) -> Option<(egui::Rect, bool, f32)> {
        let rect = self.scene_rect_to_screen(self.arrow_scene_rect(id)?, image_rect);
        Some((rect, self.selected.as_deref().is_some_and(|selected| selected == id || self.arrow_root(selected) == id), self.arrow_turn(id)))
    }

    /// The connect arrow under the screen point `pointer`, of the shape whose arrows are shown.
    pub(super) fn connect_arrow_at(&self, pointer: egui::Pos2, image_rect: egui::Rect) -> Option<(String, Direction)> {
        if !self.connect_arrows_allowed() {
            return None;
        }
        let id = self.arrow_shape.as_ref()?;
        let (rect, over_rotate, turn) = self.arrow_frame(id, image_rect)?;
        arrow_places(rect, over_rotate, turn).into_iter().find(|(_, at)| at.distance(pointer) <= ARROW_HIT).map(|(direction, _)| (id.clone(), direction))
    }

    /// A press on a connect arrow starts a connector from that side of its shape. `false`: no arrow there.
    pub(super) fn press_connect_arrow(&mut self, pointer: egui::Pos2, image_rect: egui::Rect) -> bool {
        let Some((id, direction)) = self.connect_arrow_at(pointer, image_rect) else { return false };
        let Some(rect) = self.arrow_scene_rect(&id) else { return false };
        // the connection point on that side when there is one near its middle, else the whole shape
        let step = screen_step(direction);
        let middle = rect.center() + turned(egui::vec2(step.x * rect.width() / 2.0, step.y * rect.height() / 2.0), self.arrow_turn(&id));
        let reach = rect.width().max(rect.height()) * 0.15;
        let site = self.sites_of(&id).into_iter().filter(|(_, at)| at.distance(middle) <= reach).min_by(|a, b| a.1.distance(middle).total_cmp(&b.1.distance(middle)));
        self.connect_from_site = site.map(|(n, _)| n);
        let at = site.map_or(middle, |(_, at)| at);
        let start = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
        self.drag = Some(DragState { visio_id: id, mode: DragMode::Connect, start_pointer: at, end_pointer: at, start_rect: start });
        self.preview = Some(start);
        self.status = crate::i18n::tr("connectors.release_on_a_shape_to_connect");
        true
    }

    /// A click on a connect arrow: the shape picked in the Shapes panel (else a copy of this one) is placed on that side and
    /// connected. `false`: no arrow there.
    pub(super) fn click_connect_arrow(&mut self, ctx: &egui::Context, pointer: egui::Pos2, image_rect: egui::Rect) -> bool {
        let Some((id, direction)) = self.connect_arrow_at(pointer, image_rect) else { return false };
        let picked = self.armed_master.take();
        self.place_neighbour(ctx, &id, direction, picked.as_ref().map(|(stencil, master, _)| (*stencil, master.as_str())));
        true
    }

    /// Place a shape (the master `pick`, else a copy of `id`) on that side of `id` and connect the two.
    pub(super) fn place_neighbour(&mut self, ctx: &egui::Context, id: &str, direction: Direction, pick: Option<(usize, &str)>) {
        match self.engine.connect_new_neighbour(self.page_index, id, direction, pick) {
            Ok(made) => {
                self.arrow_shape = None;
                self.arrow_picker = None;
                self.finish_edit(ctx, Ok(()), &crate::i18n::trf("connectors.placed_a_shape_and_connected_it", &[("direction", &direction_words(direction).to_string())]), Some(made));
                if let Some((stencil, master)) = pick {
                    self.remember_master(stencil, master);
                }
            }
            Err(error) => self.status = crate::i18n::trf("connectors.could_not_add_a_connected_shape", &[("error", &error.to_string())]),
        }
    }

    /// The shapes offered beside a connect arrow, the first ones of the open stencil: (stencil, master, name).
    fn quick_shapes(&self) -> Vec<(usize, String, String)> {
        let open = self.stencils.iter().find(|stencil| Some(stencil.index) == self.open_stencil_shown);
        open.map_or_else(Vec::new, |stencil| stencil.masters.iter().take(QUICK_SHAPES).map(|(master, name)| (stencil.index, master.clone(), name.clone())).collect())
    }

    /// Follow the pointer and draw the connect arrows of the shape under it.
    pub(super) fn show_connect_arrows(&mut self, response: &egui::Response, painter: &egui::Painter, image_rect: egui::Rect) {
        if !self.connect_arrows_allowed() {
            self.arrow_shape = None;
            self.arrow_picker = None;
            return;
        }
        // on the list of shapes, or on the way to it, the pointer keeps the list and its arrow (the list covers the canvas,
        // so the canvas itself is not hovered there)
        let on_picker = response.ctx.pointer_hover_pos().filter(|at| self.arrow_picker.as_ref().is_some_and(|picker| picker.area.expand(8.0).contains(*at)));
        // while a shape is dragged from the Shapes panel the canvas is not hovered, but the arrows show where it can be let go
        let dragged = response.ctx.pointer_latest_pos().filter(|at| self.pane_drag.is_some() && response.rect.contains(*at));
        let Some(pointer) = on_picker.or(dragged).or_else(|| response.hover_pos()) else {
            self.arrow_shape = None;
            self.arrow_picker = None;
            return;
        };
        // an arrow of the shown shape keeps it, even where it lies over a neighbour
        if on_picker.is_none() && self.connect_arrow_at(pointer, image_rect).is_none() {
            self.arrow_picker = None;
            // as in Visio the arrows belong to the selected shape (a click shows them); only a shape dragged in from the panel finds its target by the pointer
            let candidate = if self.pane_drag.is_some() { self.pick_shape(self.screen_to_scene(pointer, image_rect)) } else { self.selected.clone().filter(|_| self.extra_selected.is_empty()) };
            // a part of a group stands for the whole group: the arrows are the group's
            let candidate = candidate.map(|id| self.arrow_root(&id));
            let under = candidate.filter(|id| self.takes_connect_arrows(id));
            self.arrow_shape = under.or_else(|| {
                self.pane_drag.as_ref()?;
                let id = self.arrow_shape.take()?;
                let (rect, over_rotate, turn) = self.arrow_frame(&id, image_rect)?;
                (self.takes_connect_arrows(&id) && arrow_area(rect, over_rotate, turn).contains(pointer)).then_some(id)
            });
        }
        let Some(id) = self.arrow_shape.clone() else { return };
        let Some((rect, over_rotate, turn)) = self.arrow_frame(&id, image_rect) else { return };
        // a shape already being dragged needs no list of shapes
        let shapes = if self.pane_drag.is_some() { Vec::new() } else { self.quick_shapes() };
        let listed = on_picker.and(self.arrow_picker.as_ref().map(|picker| picker.direction));
        let mut offer = None;
        for (direction, at) in arrow_places(rect, over_rotate, turn) {
            // under the pointer an arrow grows as well as changing colour
            let hot = listed.map_or_else(|| at.distance(pointer) <= ARROW_HIT, |chosen| chosen == direction);
            if hot && !shapes.is_empty() {
                offer = Some((direction, at));
            }
            let size = if hot { ARROW_SIZE * 1.5 } else { ARROW_SIZE };
            let step = turned(screen_step(direction), turn);
            let side = egui::vec2(-step.y, step.x);
            let points = vec![at + step * size, at - step * size + side * size, at - step * size - side * size];
            let colour = if hot { super::appearance::mark::HOT_ARROW } else { super::appearance::mark::POINT };
            painter.add(egui::Shape::convex_polygon(points, colour, egui::Stroke::new(1.5, egui::Color32::WHITE)));
            if hot {
                response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                let what = if self.armed_master.is_some() { crate::i18n::tr("connectors.place_the_picked_shape") } else { crate::i18n::tr("connectors.copy_this_shape") };
                // the list of shapes takes the place of the hint, which would cover it
                if shapes.is_empty() && self.pane_drag.is_none() {
                    response.clone().on_hover_text_at_pointer(crate::i18n::trf("connectors.click_to_and_connect_them_drag", &[("what", &what.to_string()), ("direction", &direction_words(direction).to_string())]));
                }
            }
        }
        let Some((direction, at)) = offer else {
            self.arrow_picker = None;
            return;
        };
        let pivot = match direction {
            Direction::Right => egui::Align2::LEFT_CENTER,
            Direction::Left => egui::Align2::RIGHT_CENTER,
            Direction::Up => egui::Align2::CENTER_BOTTOM,
            Direction::Down => egui::Align2::CENTER_TOP,
        };
        let mut chosen = None;
        // not kept inside the window: that would push it over the arrow near an edge, and the arrow's click would pick a shape
        let list = egui::Area::new(egui::Id::unique("quick-shapes")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(at + turned(screen_step(direction), turn) * PICKER_GAP).constrain(false).show(&response.ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                for (stencil, master, name) in &shapes {
                    let hint = crate::i18n::trf("connectors.place_and_connect_it", &[("name", &name.to_string()), ("direction", &direction_words(direction).to_string())]);
                    if ui.add(egui::Button::new(name).wrap_mode(egui::TextWrapMode::Extend)).on_hover_text(hint).clicked() {
                        chosen = Some((*stencil, master.clone()));
                    }
                }
            });
        });
        self.arrow_picker = Some(ArrowPicker { id, direction, area: list.response.rect });
        if let Some((stencil, master)) = chosen {
            if let Some(picker) = self.arrow_picker.take() {
                self.armed_master = None;
                self.place_neighbour(&response.ctx, &picker.id, picker.direction, Some((stencil, &master)));
                // the click was on the list; the drawing keeps the keyboard
                self.canvas_keys = true;
            }
        }
    }

    /// The selected shapes that are connectors.
    pub(super) fn selected_connectors(&self) -> Vec<String> {
        let routes = self.connector_routes();
        self.all_selected().into_iter().filter(|id| routes.iter().any(|(other, _)| other == id)).collect()
    }

    /// Reverse the ends of every selected connector, as one undo step.
    pub(super) fn reverse_selected_ends(&mut self, ctx: &egui::Context) {
        let connectors = self.selected_connectors();
        if connectors.is_empty() {
            self.status = crate::i18n::tr("connectors.select_a_connector_first");
            return;
        }
        let depth = self.engine.undo_depth();
        let result = connectors.iter().try_for_each(|id| self.engine.reverse_ends(self.page_index, id));
        if self.engine.undo_depth() > depth {
            self.engine.collapse_history(depth);
        }
        let primary = self.selected.clone();
        self.finish_edit(ctx, result, &crate::i18n::tr("connectors.reversed_the_ends"), primary);
    }

    /// Whether a canvas item can carry line ends: anything selected that is on the page.
    pub(super) fn can_set_line_ends(&self) -> bool {
        self.texture.is_some() && (!self.selected_connectors().is_empty() || self.scene.as_ref().is_some_and(|scene| {
            scene.items.iter().any(|item| matches!(item, SceneItem::Shape(shape) if shape.visio_id.is_some() && shape.visio_id == self.selected))
        }))
    }

    /// Whether the Line ends menu is about new connectors: the Connector tool is in hand, or nothing is selected.
    fn line_ends_are_defaults(&self) -> bool {
        self.tool == Tool::Connector || self.selected.is_none()
    }

    /// The line ends new connectors get, in the shape of `Engine::style_info_json` so the menu reads it like a selection's.
    fn default_line_ends(&self) -> serde_json::Value {
        Self::ends_json(self.engine.connector_ends())
    }

    /// The "Line ends" menu: arrowheads and their sizes for the begin and the end of the selected lines, or, with the
    /// Connector tool in hand or nothing selected, the ends that every new connector gets.
    pub(super) fn line_ends_menu(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let defaults = self.line_ends_are_defaults();
        let enabled = self.texture.is_some() && (defaults || self.can_set_line_ends());
        ui.add_enabled_ui(enabled, |ui| {
            // a menu inside a menu draws its own arrow; the drop-down arrow is only for the one on the ribbon
            let title = if egui::containers::menu::is_in_menu(ui) { crate::i18n::tr("connectors.line_ends_2") } else { crate::i18n::tr("connectors.line_ends") };
            ui.menu_button(title, |ui| {
                if defaults {
                    ui.label(crate::i18n::tr("connectors.arrowheads_that_new_connectors_get"));
                    ui.separator();
                }
                let current = if defaults { self.default_line_ends() } else { self.current_line_ends() };
                for (title, style_key, size_key) in [(crate::i18n::tr("connectors.start"), "beginArrow", "beginArrowSize"), (crate::i18n::tr("connectors.end"), "endArrow", "endArrowSize")] {
                    ui.menu_button(crate::i18n::trf("connectors.title_arrowhead", &[("title", &title)]), |ui| {
                        for (number, name) in LINE_ENDS {
                            if ui.radio(current[style_key].as_f64() == Some(f64::from(number)), crate::i18n::named("lineend", name, name)).clicked() {
                                *action = Some(Self::line_ends_action(defaults, serde_json::json!({ style_key: number })));
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button(crate::i18n::trf("connectors.title_size", &[("title", &title)]), |ui| {
                        for (number, name) in LINE_END_SIZES.iter().enumerate() {
                            if ui.radio(current[size_key].as_f64() == Some(number as f64), crate::i18n::named("linesize", name, name)).clicked() {
                                *action = Some(Self::line_ends_action(defaults, serde_json::json!({ size_key: number })));
                                ui.close();
                            }
                        }
                    });
                }
                if defaults {
                    let standard = Self::ends_json(ConnectorEnds::default());
                    if current != standard {
                        ui.separator();
                        if ui.button(crate::i18n::tr("connectors.back_to_the_default_ends")).clicked() {
                            *action = Some(Action::ResetDefaultLineEnds);
                            ui.close();
                        }
                    }
                }
            })
            .response
            .on_hover_text(if defaults { crate::i18n::tr("connectors.arrowheads_that_new_connectors_get") } else { crate::i18n::tr("connectors.arrowheads_at_the_start_and_end") });
        });
    }

    /// The menu's change: the default for new connectors, or the selected lines.
    fn line_ends_action(defaults: bool, change: serde_json::Value) -> Action {
        if defaults {
            Action::DefaultLineEnds(change.to_string())
        } else {
            Action::StyleSelected(change.to_string())
        }
    }

    /// A `ConnectorEnds` in the shape `default_line_ends` gives the menu.
    fn ends_json(ends: ConnectorEnds) -> serde_json::Value {
        serde_json::json!({
            "beginArrow": ends.begin,
            "endArrow": ends.end,
            "beginArrowSize": ends.begin_size,
            "endArrowSize": ends.end_size,
        })
    }

    /// The line end values of the primary selection, read again only after an edit or a selection change.
    fn current_line_ends(&mut self) -> serde_json::Value {
        let Some(id) = self.selected.clone() else { return serde_json::Value::Null };
        let key = (self.page_index, id, self.engine.undo_depth());
        if let Some((known, value)) = &self.line_ends_read {
            if *known == key {
                return value.clone();
            }
        }
        let value: serde_json::Value = self.engine.style_info_json(key.0, &key.1).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        self.line_ends_read = Some((key, value.clone()));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Rect};

    /// Every arrow lies outside its shape, on its own side, clear of the resize handles, and inside the area that keeps them shown;
    /// the top arrow of the selected shape is clear of the rotate handle.
    #[test]
    fn every_arrowhead_and_colour_mode_name_is_in_the_english_table() {
        let ends = LINE_ENDS.iter().map(|(_, name)| (format!("lineend.{name}"), name.to_string()));
        let sizes = LINE_END_SIZES.iter().map(|name| (format!("linesize.{name}"), name.to_string()));
        let modes = crate::appearance::PALETTES.iter().map(|(_, name, _)| (format!("colourmode.{name}"), name.to_string()));
        crate::i18n::assert_english_has(ends.chain(sizes).chain(modes));
    }

    #[test]
    fn connect_arrows_sit_outside_the_shape_and_stay_reachable() {
        for size in [vec2(8.0, 6.0), vec2(120.0, 60.0)] {
            let rect = Rect::from_min_size(pos2(200.0, 200.0), size);
            for over_rotate in [false, true] {
                for (direction, at) in arrow_places(rect, over_rotate, 0.0) {
                    assert!(!rect.expand(ARROW_SIZE).contains(at), "{direction:?}");
                    assert!((at - rect.center()).dot(screen_step(direction)) > 0.0, "{direction:?}");
                    assert!(arrow_area(rect, over_rotate, 0.0).contains(at));
                }
            }
            let rotate_handle = pos2(rect.center().x, rect.top() - super::super::ROTATE_STEM);
            let top = arrow_places(rect, true, 0.0).into_iter().find(|(d, _)| *d == Direction::Up).unwrap().1;
            assert!(top.distance(rotate_handle) > ARROW_HIT + 9.0);
        }
    }

    /// The arrows of a turned shape turn with it: after a quarter turn clockwise the arrow of the right side is below the shape.
    #[test]
    fn connect_arrows_turn_with_the_shape() {
        let rect = Rect::from_min_size(pos2(200.0, 200.0), vec2(120.0, 60.0));
        let at = |direction, turn| arrow_places(rect, false, turn).into_iter().find(|(d, _)| *d == direction).unwrap().1;
        let (right, quarter) = (at(Direction::Right, 0.0), at(Direction::Right, std::f32::consts::FRAC_PI_2));
        assert!(right.x > rect.right() && (right.y - rect.center().y).abs() < 1e-3);
        assert!(quarter.y > rect.bottom() && (quarter.x - rect.center().x).abs() < 1e-3, "{quarter:?}");
    }
}
