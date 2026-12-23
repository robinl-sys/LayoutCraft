//! The colour picker (todo: a colour is not only a hex code): a ring of hues with a triangle for saturation and brightness inside it (the way
//! Photoshop's picker is drawn: the triangle turns with the hue, its corners are the pure colour, white and black), a before and after swatch,
//! sliders for red, green, blue, hue, saturation and brightness, and a code field. Everything works with the pointer; the sliders and the code field
//! are the way for the keyboard and for assistive technology (the ring and the triangle are pointer-only shortcuts to the same values).
//!
//! The picker keeps the hue, saturation and brightness it works with between frames (a grey has no hue of its own, and a drag must not lose it); a
//! colour changed from outside (a typed code) is taken over as it is.
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Color32, Pos2, Sense, Shape, Stroke, Ui};
use std::f32::consts::TAU;

const RING_OUTER: f32 = 92.0;
const RING_INNER: f32 = 72.0;
/// The triangle's corners lie on this circle, a little inside the ring.
const TRIANGLE_RADIUS: f32 = 66.0;

/// Hue (0..1), saturation (0..1), brightness (0..1) of an sRGB colour, as Photoshop and every paint program count them.
pub(crate) fn to_hsv([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    (hue, if max < 1e-6 { 0.0 } else { delta / max }, max)
}

/// The sRGB colour of a hue, saturation and brightness (each 0..1).
pub(crate) fn from_hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    let byte = |x: f32| (x * 255.0).round().clamp(0.0, 255.0) as u8;
    [byte(r), byte(g), byte(b)]
}

fn hex_of([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn parse_code(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([at(0)?, at(2)?, at(4)?])
}

/// The three corners of the triangle for hue `h`: the pure colour, white and black.
fn corners(centre: Pos2, h: f32) -> [Pos2; 3] {
    let angle = h * TAU;
    [0.0, 1.0, 2.0].map(|k| {
        let a = angle + k * TAU / 3.0;
        centre + vec2(a.cos(), a.sin()) * TRIANGLE_RADIUS
    })
}

/// The weights (pure colour, white, black) of the point `p` in the triangle `t`, kept inside it.
fn weights(t: [Pos2; 3], p: Pos2) -> [f32; 3] {
    let (v0, v1, v2) = (t[1] - t[0], t[2] - t[0], p - t[0]);
    let d = v0.x * v1.y - v1.x * v0.y;
    if d.abs() < 1e-6 {
        return [1.0, 0.0, 0.0];
    }
    let b = (v2.x * v1.y - v1.x * v2.y) / d;
    let c = (v0.x * v2.y - v2.x * v0.y) / d;
    let (b, c) = (b.max(0.0), c.max(0.0));
    let sum = b + c;
    let (b, c) = if sum > 1.0 { (b / sum, c / sum) } else { (b, c) };
    [1.0 - b - c, b, c]
}

/// What the picker remembers between frames.
#[derive(Clone, Copy)]
struct Memory {
    hsv: (f32, f32, f32),
    rgb: [u8; 3],
    /// What a press began on: the ring (true) or the triangle (false).
    on_ring: bool,
    /// A colour chosen while the pointer is down (or in this frame), kept until the gesture ends and then put in the recent list.
    pending: Option<[u8; 3]>,
}

/// The most recently chosen colours kept for the picker's Recent row.
const RECENT_MAX: usize = 12;

fn recent_id() -> egui::Id {
    egui::Id::unique("layoutcraft-recent-colours")
}

/// The recently chosen colours, newest first.
pub(crate) fn recent_colours(ctx: &egui::Context) -> Vec<[u8; 3]> {
    ctx.data(|data| data.get_temp::<Vec<[u8; 3]>>(recent_id())).unwrap_or_default()
}

/// Put `colour` first in the recent list, at most once, keeping `RECENT_MAX` of them.
fn remember_recent(ctx: &egui::Context, colour: [u8; 3]) {
    let mut list = recent_colours(ctx);
    list.retain(|known| *known != colour);
    list.insert(0, colour);
    list.truncate(RECENT_MAX);
    ctx.data_mut(|data| data.insert_temp(recent_id(), list));
}

fn paint_wheel(painter: &egui::Painter, centre: Pos2, hue: f32) {
    // the ring: 120 slices, each a quad whose two ends carry the hue at that angle
    let mut ring = Mesh::default();
    let steps = 120;
    for i in 0..=steps {
        let a = i as f32 / steps as f32 * TAU;
        let [r, g, b] = from_hsv(i as f32 / steps as f32, 1.0, 1.0);
        let colour = Color32::from_rgb(r, g, b);
        let dir = vec2(a.cos(), a.sin());
        ring.colored_vertex(centre + dir * RING_OUTER, colour);
        ring.colored_vertex(centre + dir * RING_INNER, colour);
        if i > 0 {
            let k = (i * 2) as u32;
            ring.add_triangle(k - 2, k - 1, k);
            ring.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(ring));
    // the triangle: pure colour, white, black at its corners; the colour inside is the mix, which is exactly saturation and brightness
    let t = corners(centre, hue);
    let [r, g, b] = from_hsv(hue, 1.0, 1.0);
    let mut triangle = Mesh::default();
    triangle.colored_vertex(t[0], Color32::from_rgb(r, g, b));
    triangle.colored_vertex(t[1], Color32::WHITE);
    triangle.colored_vertex(t[2], Color32::BLACK);
    triangle.add_triangle(0, 1, 2);
    painter.add(Shape::mesh(triangle));
}

fn marker(painter: &egui::Painter, at: Pos2) {
    painter.circle_stroke(at, 5.5, Stroke::new(2.0, Color32::BLACK));
    painter.circle_stroke(at, 4.0, Stroke::new(1.5, Color32::WHITE));
}

/// The colour a slider would give at `t` (0..1) of its travel: sliders 0 to 2 are red, green and blue, 3 to 5 hue,
/// saturation and brightness, with the other two values of the same kind kept.
fn slider_colour(slider: usize, t: f32, rgb: [u8; 3], (h, s, v): (f32, f32, f32)) -> [u8; 3] {
    match slider {
        0..=2 => {
            let mut colour = rgb;
            colour[slider] = (t * 255.0).round().clamp(0.0, 255.0) as u8;
            colour
        }
        // the hue slider ends a degree short of a full turn
        3 => from_hsv(t * 359.0 / 360.0, s, v),
        4 => from_hsv(h, t, v),
        _ => from_hsv(h, s, t),
    }
}

/// A strip under a slider showing the colours along its travel. It is a picture only: the slider is the control.
fn slider_strip(ui: &mut Ui, slider: usize, above: egui::Rect, rgb: [u8; 3], hsv: (f32, f32, f32)) {
    const STEPS: u32 = 24;
    let (space, _) = ui.allocate_exact_size(vec2(ui.spacing().slider_width, 6.0), Sense::hover());
    let rect = egui::Rect::from_min_size(pos2(above.left(), space.top()), space.size());
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let [r, g, b] = slider_colour(slider, t, rgb, hsv);
        let x = rect.left() + t * rect.width();
        mesh.colored_vertex(pos2(x, rect.top()), Color32::from_rgb(r, g, b));
        mesh.colored_vertex(pos2(x, rect.bottom()), Color32::from_rgb(r, g, b));
        if i > 0 {
            let k = i * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// The picker. `rgb` is the colour; returns whether it changed this frame.
pub(crate) fn picker(ui: &mut Ui, rgb: &mut [u8; 3]) -> bool {
    let id = ui.id().with("colour-picker");
    let before = *rgb;
    let mut memory: Memory = ui.ctx().data(|data| data.get_temp(id)).filter(|m: &Memory| m.rgb == *rgb).unwrap_or_else(|| {
        // a colour that is not the one the picker made last (first frame, a typed code): taken as it is, the hue kept for a grey
        let old: Option<Memory> = ui.ctx().data(|data| data.get_temp(id));
        let (mut h, s, v) = to_hsv(*rgb);
        if s < 1e-3 || v < 1e-3 {
            h = old.map_or(h, |m| m.hsv.0);
        }
        Memory { hsv: (h, s, v), rgb: *rgb, on_ring: false, pending: None }
    });

    ui.vertical(|ui| {
        let size = vec2(2.0 * RING_OUTER + 8.0, 2.0 * RING_OUTER + 8.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, crate::i18n::tr("colour.colour_wheel_and_triangle_the_sliders")));
        let centre = rect.center();
        let painter = ui.painter_at(rect);
        // a press picks what it is on (the ring or the triangle), a drag goes on with that
        if response.is_pointer_button_down_on() || response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                if ui.input(|input| input.pointer.primary_pressed()) {
                    memory.on_ring = (pointer - centre).length() > RING_INNER - 3.0;
                }
                if memory.on_ring {
                    let d = pointer - centre;
                    memory.hsv.0 = (d.y.atan2(d.x) / TAU).rem_euclid(1.0);
                } else {
                    let w = weights(corners(centre, memory.hsv.0), pointer);
                    let v = w[0] + w[1];
                    memory.hsv.2 = v;
                    memory.hsv.1 = if v > 1e-4 { w[0] / v } else { memory.hsv.1 };
                }
                *rgb = from_hsv(memory.hsv.0, memory.hsv.1, memory.hsv.2);
            }
        }
        paint_wheel(&painter, centre, memory.hsv.0);
        // the markers: on the ring at the hue, in the triangle at the saturation and brightness
        let a = memory.hsv.0 * TAU;
        marker(&painter, centre + vec2(a.cos(), a.sin()) * (RING_INNER + RING_OUTER) / 2.0);
        let (s, v) = (memory.hsv.1, memory.hsv.2);
        let t = corners(centre, memory.hsv.0);
        let w = [s * v, v * (1.0 - s), 1.0 - v];
        marker(&painter, pos2(t[0].x * w[0] + t[1].x * w[1] + t[2].x * w[2], t[0].y * w[0] + t[1].y * w[1] + t[2].y * w[2]));

        // before and after
        ui.horizontal(|ui| {
            for (name, colour) in [(crate::i18n::tr("colour.before"), before), (crate::i18n::tr("colour.now"), *rgb)] {
                let (rect, response) = ui.allocate_exact_size(vec2(60.0, 20.0), Sense::hover());
                ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(colour[0], colour[1], colour[2]));
                ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color), egui::StrokeKind::Inside);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, format!("{name}: {}", hex_of(colour))));
                response.on_hover_text(format!("{name}: {}", hex_of(colour)));
            }
        });
        // the recently chosen colours: a click takes the colour
        let recents = recent_colours(ui.ctx());
        if !recents.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(super::i18n::tr("colour.recent"));
                for colour in recents {
                    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(colour[0], colour[1], colour[2]));
                    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color), egui::StrokeKind::Inside);
                    let code = hex_of(colour);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::trf("colourpicker.recent_colour", &[("code", &code.to_string())])));
                    if response.on_hover_text(code).clicked() {
                        *rgb = colour;
                        memory.hsv = to_hsv(colour);
                    }
                }
            });
        }
        // sliders: the values a person can type or step with the keys
        let mut channel_changed = false;
        for (index, name) in [crate::i18n::tr("colour.red"), crate::i18n::tr("colour.green"), crate::i18n::tr("colour.blue")].into_iter().enumerate() {
            let mut value = i32::from(rgb[index]);
            let slider = ui.add(egui::Slider::new(&mut value, 0..=255).text(name));
            if slider.changed() {
                rgb[index] = value as u8;
                channel_changed = true;
            }
            slider_strip(ui, index, slider.rect, *rgb, memory.hsv);
        }
        if channel_changed {
            let (mut h, s, v) = to_hsv(*rgb);
            if s < 1e-3 || v < 1e-3 {
                h = memory.hsv.0;
            }
            memory.hsv = (h, s, v);
        }
        let mut hsv_changed = false;
        let mut degrees = (memory.hsv.0 * 360.0).round() as i32;
        let (mut sat, mut bright) = ((memory.hsv.1 * 100.0).round() as i32, (memory.hsv.2 * 100.0).round() as i32);
        for (index, value, top, name) in [(3, &mut degrees, 359, crate::i18n::tr("colour.hue")), (4, &mut sat, 100, crate::i18n::tr("colour.saturation")), (5, &mut bright, 100, crate::i18n::tr("colour.brightness"))] {
            let slider = ui.add(egui::Slider::new(value, 0..=top).text(name));
            hsv_changed |= slider.changed();
            slider_strip(ui, index, slider.rect, *rgb, memory.hsv);
        }
        if hsv_changed {
            memory.hsv = (degrees as f32 / 360.0, sat as f32 / 100.0, bright as f32 / 100.0);
            *rgb = from_hsv(memory.hsv.0, memory.hsv.1, memory.hsv.2);
        }
    });
    memory.rgb = *rgb;
    if *rgb != before {
        memory.pending = Some(*rgb);
    }
    // a drag records the colour it ends on, not every colour it passed
    if !ui.ctx().input(|input| input.pointer.any_down()) {
        if let Some(colour) = memory.pending.take() {
            remember_recent(ui.ctx(), colour);
        }
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, memory));
    *rgb != before
}

/// A swatch button that opens the picker in a small window, with the code field under it; `name` says what the colour is (for assistive
/// technology and the tooltip). Returns the button's response, marked changed when the colour changed.
pub(crate) fn button(ui: &mut Ui, rgb: &mut [u8; 3], name: &str) -> egui::Response {
    let popup_id = ui.auto_id_with("colour-popup");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let started_id = popup_id.with("started");
    let started: Option<[u8; 3]> = ui.ctx().data(|data| data.get_temp(started_id));
    if !open {
        if started.is_some() {
            remember_recent(ui.ctx(), *rgb);
            ui.ctx().data_mut(|data| data.remove::<[u8; 3]>(started_id));
        }
    }
    let start_colour = *rgb;
    let (rect, mut response) = ui.allocate_exact_size(ui.spacing().interact_size, Sense::click());
    let code = hex_of(*rgb);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, ui.is_enabled(), format!("{name}: {code}")));
    if ui.is_rect_visible(rect) {
        let visuals = if open { &ui.visuals().widgets.open } else { ui.style().interact(&response) };
        let rect = rect.expand(visuals.expansion);
        ui.painter().rect_filled(rect, visuals.corner_radius, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        ui.painter().rect_stroke(rect, visuals.corner_radius, visuals.fg_stroke, egui::StrokeKind::Inside);
    }
    response = response.on_hover_text(crate::i18n::trf("colourpicker.click_to_choose_another_colour", &[("name", &name.to_string()), ("code", &code.to_string())]));
    egui::Popup::menu(&response).id(popup_id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        if picker(ui, rgb) {
            response.mark_changed();
        }
        ui.horizontal(|ui| {
            let label = ui.label(super::i18n::tr("colour.code_label"));
            let mut text = hex_of(*rgb);
            let field = ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0)).labelled_by(label.id);
            if field.changed() {
                if let Some(typed) = parse_code(&text) {
                    *rgb = typed;
                    response.mark_changed();
                }
            }
        });
    });
    if egui::Popup::is_id_open(ui.ctx(), popup_id) && started.is_none() {
        ui.ctx().data_mut(|data| data.insert_temp(started_id, start_colour));
    }
    response
}

/// A colour field made of text: the code in a text field, and a swatch button for the picker. `value` is kept as text ("" is no colour).
pub(crate) fn field(ui: &mut Ui, value: &mut String, hint: &str, name: &str, label_id: egui::Id) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(90.0)).labelled_by(label_id);
        let mut rgb = parse_code(value).unwrap_or([0, 0, 0]);
        if button(ui, &mut rgb, name).changed() {
            *value = hex_of(rgb);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_and_rgb_go_back_and_forth_for_every_colour_we_try() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let (h, s, v) = to_hsv([r as u8, g as u8, b as u8]);
                    assert_eq!(from_hsv(h, s, v), [r as u8, g as u8, b as u8], "{r} {g} {b}");
                }
            }
        }
        assert_eq!(from_hsv(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(from_hsv(1.0 / 3.0, 1.0, 1.0), [0, 255, 0]);
        assert_eq!(from_hsv(0.5, 0.0, 0.5), [128, 128, 128], "no saturation is a grey");
    }

    #[test]
    fn the_triangle_gives_the_pure_colour_white_and_black_at_its_corners_and_stays_inside() {
        let centre = pos2(100.0, 100.0);
        let t = corners(centre, 0.25);
        assert_eq!(weights(t, t[0]).map(|w| (w * 100.0).round()), [100.0, 0.0, 0.0]);
        assert_eq!(weights(t, t[1]).map(|w| (w * 100.0).round()), [0.0, 100.0, 0.0]);
        assert_eq!(weights(t, t[2]).map(|w| (w * 100.0).round()), [0.0, 0.0, 100.0]);
        let far = weights(t, pos2(900.0, -400.0));
        assert!(far.iter().all(|w| (-1e-4..=1.0001).contains(w)) && (far.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{far:?}");
    }

    #[test]
    fn recent_colours_keep_the_newest_once_and_are_capped() {
        let ctx = egui::Context::default();
        for n in 0..14u8 {
            remember_recent(&ctx, [n, 0, 0]);
        }
        let list = recent_colours(&ctx);
        assert_eq!(list.len(), RECENT_MAX, "only the newest are kept");
        assert_eq!(list[0], [13, 0, 0], "newest first");
        remember_recent(&ctx, [5, 0, 0]);
        assert_eq!(recent_colours(&ctx)[0], [5, 0, 0], "a colour used again goes first");
        assert_eq!(recent_colours(&ctx).iter().filter(|colour| **colour == [5, 0, 0]).count(), 1, "once only");
    }

    #[test]
    fn a_recent_swatch_can_be_clicked_in_the_picker() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        remember_recent(&ctx, [1, 2, 3]);
        let mut rgb = [255, 255, 255];
        let frame = |ctx: &egui::Context, rgb: &mut [u8; 3], events: Vec<egui::Event>| {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 700.0))), events, ..Default::default() };
            let output = ctx.run_ui(raw, |ui| {
                ui.vertical(|ui| {
                    picker(ui, rgb);
                });
            });
            let swatch = output.platform_output.accesskit_update.as_ref().and_then(|update| {
                update.nodes.iter().find_map(|(_, node)| {
                    let label = node.label()?;
                    (label == "Recent colour #010203").then_some(node.bounds()?)
                })
            });
            std::mem::forget(output);
            swatch
        };
        let bounds = frame(&ctx, &mut rgb, Vec::new()).expect("the recent swatch is named for assistive technology");
        let at = pos2(((bounds.x0 + bounds.x1) / 2.0) as f32, ((bounds.y0 + bounds.y1) / 2.0) as f32);
        frame(&ctx, &mut rgb, vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }, egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
        assert_eq!(rgb, [1, 2, 3], "clicking the recent swatch picks its colour");
    }

    #[test]
    fn a_slider_strip_shows_what_moving_the_slider_would_give() {
        let rgb = [200, 100, 50];
        let hsv = to_hsv(rgb);
        for channel in 0..3 {
            let (low, high) = (slider_colour(channel, 0.0, rgb, hsv), slider_colour(channel, 1.0, rgb, hsv));
            assert_eq!((low[channel], high[channel]), (0, 255));
            assert!((0..3).filter(|other| *other != channel).all(|other| low[other] == rgb[other] && high[other] == rgb[other]));
        }
        let grey = slider_colour(4, 0.0, rgb, hsv);
        assert!(grey[0] == grey[1] && grey[1] == grey[2], "no saturation is a grey: {grey:?}");
        assert_eq!(slider_colour(5, 0.0, rgb, hsv), [0, 0, 0], "no brightness is black");
        assert_ne!(slider_colour(3, 0.0, rgb, hsv), slider_colour(3, 0.5, rgb, hsv), "the hue strip changes hue");
    }

    #[test]
    fn a_code_is_six_hex_digits_with_or_without_the_hash() {
        assert_eq!(parse_code("#00ff80"), Some([0, 255, 128]));
        assert_eq!(parse_code("00FF80"), Some([0, 255, 128]));
        assert_eq!(parse_code("#00ff8"), None);
        assert_eq!(parse_code("blue"), None);
    }
}
