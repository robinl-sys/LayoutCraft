//! Drawing an embedded DWG (issue #297): the lines, arcs, circles, light polylines, texts and hatches the reader handles,
//! with their layer colours, fitted into the frame of the OLE shape that holds the file. Block inserts, line weights and
//! R2000 and later are not drawn yet; the OLE preview picture is used instead when this cannot read the file.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapter 20.4
//! (TEXT 20.4.3, MTEXT 20.4.46, HATCH 20.4.75) for the entity data, and chapter 2 for the bit-coded types (see `mod.rs` and
//! `docs/64-dwg-reader.md`). The colour table is the published AutoCAD Color Index scheme: 1-9 are the named colours, 250-255
//! the greys, and 10-249 are 24 hues in 15-degree steps with ten shades each.
use super::{
    builtin_entity, class_section, classes, entity_layer, object_map, read_envelope, read_header, read_layer, read_light_polyline, read_primitive,
    Layer, LightPolyline, Primitive, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE, TYPE_TEXT,
};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

/// The fixed object type of a layer table entry (specification chapter 20.4.54).
const TYPE_LAYER: i16 = 0x33;
/// Every DWG version starts with these four characters and a version number (`AC1012`, `AC1014`, ...).
const DWG_HEADER: &[u8] = b"AC10";
const CFB_MAGIC: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

/// The bytes of an embedded DWG: the part itself, or the `Contents` stream of the OLE compound file a `.vsdx` stores.
pub fn embedded_dwg(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.starts_with(DWG_HEADER) {
        return Some(bytes.to_vec());
    }
    if bytes.starts_with(&CFB_MAGIC) {
        let contents = crate::legacy::cfb::stream(bytes, "Contents").ok()?;
        return contents.starts_with(DWG_HEADER).then_some(contents);
    }
    None
}

#[derive(Debug, Clone)]
enum Kind {
    Primitive(Primitive),
    Polyline(LightPolyline),
    Text(TextEntity),
    MText(MTextEntity),
    Hatch(Hatch),
}

#[derive(Debug, Clone)]
struct TextEntity {
    insertion: (f64, f64),
    alignment: (f64, f64),
    height: f64,
    rotation: f64,
    width_factor: f64,
    text: String,
    h_align: i16,
    v_align: i16,
}

#[derive(Debug, Clone)]
struct MTextEntity {
    insertion: (f64, f64),
    rect_width: f64,
    height: f64,
    attachment: i16,
    text: String,
}

#[derive(Debug, Clone)]
struct Hatch {
    boundaries: Vec<Vec<HatchEdge>>,
    solid: bool,
    /// False when a boundary used an edge kind this stage cannot draw (an ellipse or a spline): the hatch is skipped whole.
    complete: bool,
}

#[derive(Debug, Clone)]
enum HatchEdge {
    Line((f64, f64), (f64, f64)),
    Arc { center: (f64, f64), radius: f64, start: f64, end: f64, ccw: bool },
    Polyline { points: Vec<(f64, f64)>, bulges: Vec<f64>, closed: bool },
    Unsupported,
}

#[derive(Debug, Clone)]
struct Entity {
    kind: Kind,
    layer: u64,
    /// The colour index: 256 by layer, 0 by block, else the index itself.
    colour: i16,
    invisible: bool,
}

/// The parts of a DWG that are read: entities and the layer table they point at.
#[derive(Debug, Default)]
pub struct Drawing {
    entities: Vec<Entity>,
    layers: BTreeMap<u64, Layer>,
}

/// One path to draw, in the box of the OLE shape (pixels, origin top-left). A path is stroked (a line, an arc, a circle, a
/// polyline) or filled (a hatch boundary); never both.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub d: String,
    pub stroke: Option<[u8; 3]>,
    pub width: f64,
    pub fill: Option<[u8; 3]>,
    pub fill_opacity: f64,
}

/// One text to draw, in the box of the OLE shape (pixels, origin top-left).
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub text: String,
    pub font_size: f64,
    /// Screen rotation in radians, clockwise positive.
    pub rotation: f64,
    pub colour: [u8; 3],
    pub fit_line: bool,
}

/// What an embedded DWG draws.
#[derive(Debug, Default)]
pub struct Drawn {
    pub paths: Vec<Path>,
    pub texts: Vec<Text>,
}

/// Read the lines, arcs, circles, light polylines, texts and hatches of an R13/R14 DWG.
pub fn read(file: &[u8]) -> Result<Drawing> {
    let header = read_header(file)?;
    let locations = object_map(file, &header)?;
    let class_list = class_section(file, &header).and_then(classes).unwrap_or_default();
    let class_entities: BTreeSet<i16> = class_list.iter().filter(|class| class.is_entity()).map(|class| class.number).collect();
    let class_number = |name: &str| class_list.iter().find(|class| class.dxf_name.eq_ignore_ascii_case(name)).map(|class| class.number);
    let (light_polyline, mtext, hatch) = (class_number("LWPOLYLINE"), class_number("MTEXT"), class_number("HATCH"));
    let is_entity = |object_type: i16| builtin_entity(object_type) || class_entities.contains(&object_type);
    let mut drawing = Drawing::default();
    for location in &locations {
        let Ok((envelope, mut reader)) = read_envelope(file, location.offset, is_entity) else { continue };
        if envelope.object_type == TYPE_LAYER && envelope.entity.is_none() {
            if let Ok(layer) = read_layer(&envelope, &mut reader) {
                drawing.layers.insert(layer.handle, layer);
            }
            continue;
        }
        let Some(fields) = envelope.entity.as_ref() else { continue };
        let kind = match envelope.object_type {
            TYPE_LINE | TYPE_ARC | TYPE_CIRCLE => read_primitive(&envelope, &mut reader).ok().flatten().map(Kind::Primitive),
            TYPE_TEXT => read_text(&mut reader).ok().map(Kind::Text),
            object_type if Some(object_type) == light_polyline => read_light_polyline(&mut reader).ok().map(Kind::Polyline),
            object_type if Some(object_type) == mtext => read_mtext(&mut reader).ok().map(Kind::MText),
            object_type if Some(object_type) == hatch => read_hatch(&mut reader).ok().map(Kind::Hatch),
            _ => None,
        };
        if let Some(kind) = kind {
            drawing.entities.push(Entity {
                kind,
                layer: entity_layer(&envelope, file, location.offset).unwrap_or(0),
                colour: fields.color,
                invisible: fields.invisible != 0,
            });
        }
    }
    Ok(drawing)
}

/// Read and fit `file` into a `width` x `height` box.
pub fn read_drawn(file: &[u8], width: f64, height: f64) -> Result<Drawn> {
    Ok(drawn(&read(file)?, width, height))
}

/// The paths and texts of a drawing fitted into a `width` x `height` box (pixels, origin top-left). The drawing keeps its
/// aspect ratio and is centred; a 1 px margin is left free.
pub fn drawn(drawing: &Drawing, width: f64, height: f64) -> Drawn {
    let visible: Vec<&Entity> = drawing
        .entities
        .iter()
        .filter(|entity| !entity.invisible && drawing.layers.get(&entity.layer).is_none_or(Layer::visible))
        .collect();
    let mut min = (f64::INFINITY, f64::INFINITY);
    let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |x: f64, y: f64| {
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    };
    for entity in &visible {
        for (x, y) in kind_points(&entity.kind) {
            add(x, y);
        }
    }
    if !min.0.is_finite() || !max.0.is_finite() {
        return Drawn::default();
    }
    let extent = (max.0 - min.0, max.1 - min.1);
    if extent.0 < 1e-9 && extent.1 < 1e-9 {
        return Drawn::default();
    }
    let pad = 1.0f64;
    let box_size = ((width - 2.0 * pad).max(1.0), (height - 2.0 * pad).max(1.0));
    let scale_x = if extent.0 > 1e-9 { box_size.0 / extent.0 } else { f64::INFINITY };
    let scale_y = if extent.1 > 1e-9 { box_size.1 / extent.1 } else { f64::INFINITY };
    let scale = scale_x.min(scale_y);
    if !scale.is_finite() {
        return Drawn::default();
    }
    let used = (extent.0 * scale, extent.1 * scale);
    let fit = Fit {
        origin: (pad + (box_size.0 - used.0) / 2.0, pad + (box_size.1 - used.1) / 2.0),
        min_x: min.0,
        max_y: max.1,
        scale,
    };
    let mut result = Drawn::default();
    for entity in visible {
        let colour = colour(entity, &drawing.layers);
        match &entity.kind {
            Kind::Primitive(Primitive::Line { start, end }) => result.paths.push(stroke(
                format!("M {} {} L {} {}", num(fit.x(start.0)), num(fit.y(start.1)), num(fit.x(end.0)), num(fit.y(end.1))),
                colour,
            )),
            Kind::Primitive(Primitive::Circle { center, radius, .. }) => result.paths.push(stroke(circle(center.0, center.1, *radius, &fit), colour)),
            Kind::Primitive(Primitive::Arc { center, radius, start_angle, end_angle, .. }) => result.paths.push(stroke(arc(center.0, center.1, *radius, *start_angle, *end_angle, &fit), colour)),
            Kind::Polyline(poly) => result.paths.push(stroke(polyline(poly, &fit), colour)),
            Kind::Text(text) => {
                if let Some(drawn) = text_out(text, &fit, colour) {
                    result.texts.push(drawn);
                }
            }
            Kind::MText(text) => {
                if let Some(drawn) = mtext_out(text, &fit, colour) {
                    result.texts.push(drawn);
                }
            }
            Kind::Hatch(hatch) => {
                if hatch.complete {
                    if let Some(d) = hatch_path(hatch, &fit) {
                        result.paths.push(Path {
                            d,
                            stroke: None,
                            width: 0.0,
                            fill: Some(colour),
                            // a pattern hatch is approximated by a light fill; a solid one is its own colour
                            fill_opacity: if hatch.solid { 1.0 } else { 0.25 },
                        });
                    }
                }
            }
        }
    }
    result
}

/// The paths only, for the geometry tests.
pub fn paths(drawing: &Drawing, width: f64, height: f64) -> Vec<Path> {
    drawn(drawing, width, height).paths
}

fn stroke(d: String, colour: [u8; 3]) -> Path {
    Path { d, stroke: Some(colour), width: 1.0, fill: None, fill_opacity: 1.0 }
}

/// Every point the drawing occupies, for the fit: text boxes and the boundary points of hatches as well as the entities.
fn kind_points(kind: &Kind) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    match kind {
        Kind::Primitive(Primitive::Line { start, end }) => {
            points.push((start.0, start.1));
            points.push((end.0, end.1));
        }
        Kind::Primitive(Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius, .. }) => {
            points.push((center.0 - radius, center.1 - radius));
            points.push((center.0 + radius, center.1 + radius));
        }
        Kind::Polyline(polyline) => points.extend(polyline.points.iter().copied()),
        Kind::Text(text) => {
            let (left, bottom, right, top) = text_box(text);
            points.extend([(left, bottom), (right, top)]);
        }
        Kind::MText(text) => {
            let (left, bottom, right, top) = mtext_box(text);
            points.extend([(left, bottom), (right, top)]);
        }
        Kind::Hatch(hatch) => {
            for boundary in &hatch.boundaries {
                for edge in boundary {
                    match edge {
                        HatchEdge::Line(a, b) => points.extend([*a, *b]),
                        HatchEdge::Arc { center, radius, .. } => {
                            points.push((center.0 - radius, center.1 - radius));
                            points.push((center.0 + radius, center.1 + radius));
                        }
                        HatchEdge::Polyline { points: poly, .. } => points.extend(poly.iter().copied()),
                        HatchEdge::Unsupported => {}
                    }
                }
            }
        }
    }
    points
}

/// The drawing's coordinates as pixels in the shape's box: `x`/`y` map a point, `scale` sizes lengths.
struct Fit {
    origin: (f64, f64),
    min_x: f64,
    max_y: f64,
    scale: f64,
}

impl Fit {
    fn x(&self, value: f64) -> f64 {
        self.origin.0 + (value - self.min_x) * self.scale
    }

    fn y(&self, value: f64) -> f64 {
        self.origin.1 + (self.max_y - value) * self.scale
    }
}

fn num(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{rounded}")
}

fn circle(cx: f64, cy: f64, radius: f64, fit: &Fit) -> String {
    let r = num(radius * fit.scale);
    let (left, right) = (fit.x(cx - radius), fit.x(cx + radius));
    format!("M {} {} A {r} {r} 0 1 0 {} {} A {r} {r} 0 1 0 {} {} Z", num(left), num(fit.y(cy)), num(right), num(fit.y(cy)), num(left), num(fit.y(cy)))
}

fn arc(cx: f64, cy: f64, radius: f64, start: f64, end: f64, fit: &Fit) -> String {
    let mut sweep = end - start;
    while sweep <= 0.0 {
        sweep += TAU;
    }
    if sweep >= TAU - 1e-9 {
        return circle(cx, cy, radius, fit);
    }
    let large = u8::from(sweep > PI);
    let (sx, sy) = (cx + radius * start.cos(), cy + radius * start.sin());
    let (ex, ey) = (cx + radius * end.cos(), cy + radius * end.sin());
    let r = num(radius * fit.scale);
    // a counter-clockwise arc in the file turns the other way once y is flipped for the screen
    format!("M {} {} A {r} {r} 0 {large} 0 {} {}", num(fit.x(sx)), num(fit.y(sy)), num(fit.x(ex)), num(fit.y(ey)))
}

fn polyline(polyline: &LightPolyline, fit: &Fit) -> String {
    polyline_path(&polyline.points, &polyline.bulges, polyline.closed, fit)
}

fn polyline_path(points: &[(f64, f64)], bulges: &[f64], closed: bool, fit: &Fit) -> String {
    let Some(first) = points.first() else { return String::new() };
    let mut d = format!("M {} {}", num(fit.x(first.0)), num(fit.y(first.1)));
    let segment = |d: &mut String, from: (f64, f64), to: (f64, f64), bulge: f64| {
        if bulge.abs() < 1e-9 {
            d.push_str(&format!(" L {} {}", num(fit.x(to.0)), num(fit.y(to.1))));
        } else {
            d.push_str(&bulge_arc(from, to, bulge, fit));
        }
    };
    for index in 1..points.len() {
        segment(&mut d, points[index - 1], points[index], bulges.get(index - 1).copied().unwrap_or(0.0));
    }
    if closed {
        let last = points[points.len() - 1];
        segment(&mut d, last, *first, bulges.get(points.len() - 1).copied().unwrap_or(0.0));
        d.push_str(" Z");
    }
    d
}

/// The SVG arc of a polyline segment with a bulge (`tan` of a quarter of the included angle).
fn bulge_arc(from: (f64, f64), to: (f64, f64), bulge: f64, fit: &Fit) -> String {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let chord = (dx * dx + dy * dy).sqrt();
    if chord < 1e-9 {
        return String::new();
    }
    let theta = 4.0 * bulge.atan();
    let radius = chord / (2.0 * (theta / 2.0).sin().abs());
    let large = u8::from(theta.abs() > PI);
    let sweep = u8::from(bulge > 0.0);
    let r = num(radius * fit.scale);
    format!("A {r} {r} 0 {large} {sweep} {} {}", num(fit.x(to.0)), num(fit.y(to.1)))
}

/// The filled path of every boundary of a hatch, as one even-odd path. `None` when a boundary cannot be followed.
fn hatch_path(hatch: &Hatch, fit: &Fit) -> Option<String> {
    let mut d = String::new();
    for boundary in &hatch.boundaries {
        let mut current: Option<(f64, f64)> = None;
        let mut closed = false;
        let mut started = false;
        for edge in boundary {
            let piece = match edge {
                HatchEdge::Line(from, to) => {
                    let mut piece = String::new();
                    if current != Some(*from) {
                        piece.push_str(&format!("M {} {}", num(fit.x(from.0)), num(fit.y(from.1))));
                    }
                    piece.push_str(&format!(" L {} {}", num(fit.x(to.0)), num(fit.y(to.1))));
                    current = Some(*to);
                    piece
                }
                HatchEdge::Arc { center, radius, start, end, ccw } => {
                    let (sx, sy) = (center.0 + radius * start.cos(), center.1 + radius * start.sin());
                    let (ex, ey) = (center.0 + radius * end.cos(), center.1 + radius * end.sin());
                    let mut piece = String::new();
                    if current != Some((sx, sy)) {
                        piece.push_str(&format!("M {} {}", num(fit.x(sx)), num(fit.y(sy))));
                    }
                    let mut sweep = end - start;
                    if *ccw {
                        while sweep <= 0.0 {
                            sweep += TAU;
                        }
                    } else {
                        while sweep >= 0.0 {
                            sweep -= TAU;
                        }
                    }
                    let large = u8::from(sweep.abs() > PI);
                    let direction = u8::from(!*ccw);
                    piece.push_str(&format!(
                        " A {} {} 0 {large} {direction} {} {}",
                        num(radius * fit.scale),
                        num(radius * fit.scale),
                        num(fit.x(ex)),
                        num(fit.y(ey))
                    ));
                    current = Some((ex, ey));
                    piece
                }
                HatchEdge::Polyline { points, bulges, closed: is_closed } => {
                    if points.len() < 2 {
                        return None;
                    }
                    let mut piece = String::new();
                    piece.push_str(&polyline_path(points, bulges, *is_closed, fit));
                    current = Some(if *is_closed { points[0] } else { points[points.len() - 1] });
                    closed = *is_closed;
                    piece
                }
                HatchEdge::Unsupported => return None,
            };
            if !piece.is_empty() {
                started = true;
                d.push_str(&piece);
            }
        }
        if started && !closed {
            d.push_str(" Z");
        }
    }
    (!d.is_empty()).then_some(d)
}

/// The source-coordinate box of a TEXT: (left, bottom, right, top), y up.
fn text_box(text: &TextEntity) -> (f64, f64, f64, f64) {
    let anchor = if text.h_align != 0 || text.v_align != 0 { text.alignment } else { text.insertion };
    let width = text_width(&text.text, text.height) * text.width_factor.abs().max(0.1);
    let height = text.height.max(1e-6);
    let left = match text.h_align {
        1 | 4 => anchor.0 - width / 2.0,
        2 => anchor.0 - width,
        _ => anchor.0,
    };
    let (bottom, top) = match text.v_align {
        3 => (anchor.1 - height, anchor.1),
        2 => (anchor.1 - height / 2.0, anchor.1 + height / 2.0),
        _ => (anchor.1, anchor.1 + height),
    };
    (left, bottom, left + width, top)
}

/// The source-coordinate box of an MTEXT: (left, bottom, right, top), y up.
fn mtext_box(text: &MTextEntity) -> (f64, f64, f64, f64) {
    let cleaned = clean_mtext(&text.text);
    let lines = cleaned.lines().count().max(1) as f64;
    let height = (text.height * lines).max(1e-6);
    let width = if text.rect_width > 0.0 { text.rect_width } else { text_width(&cleaned, text.height) };
    // attachment: 1-3 top (left, centre, right), 4-6 middle, 7-9 bottom
    let column = (text.attachment - 1).rem_euclid(3);
    let row = (text.attachment - 1).div_euclid(3);
    let left = match column {
        1 => text.insertion.0 - width / 2.0,
        2 => text.insertion.0 - width,
        _ => text.insertion.0,
    };
    let (bottom, top) = match row {
        0 => (text.insertion.1 - height, text.insertion.1),
        1 => (text.insertion.1 - height / 2.0, text.insertion.1 + height / 2.0),
        _ => (text.insertion.1, text.insertion.1 + height),
    };
    (left, bottom, left + width, top)
}

fn text_width(text: &str, height: f64) -> f64 {
    let characters = text.lines().map(|line| line.chars().count()).max().unwrap_or(1).max(1) as f64;
    characters * height * 0.6
}

fn text_out(text: &TextEntity, fit: &Fit, colour: [u8; 3]) -> Option<Text> {
    if text.text.trim().is_empty() {
        return None;
    }
    let (left, bottom, right, top) = text_box(text);
    Some(Text {
        x: fit.x(left),
        y: fit.y(top),
        w: (fit.x(right) - fit.x(left)).max(1.0),
        h: (fit.y(bottom) - fit.y(top)).max(1.0),
        text: clean_text(&text.text),
        font_size: (text.height * fit.scale).max(1.0),
        rotation: -text.rotation,
        colour,
        fit_line: !text.text.contains(['\n', '\r']),
    })
}

fn mtext_out(text: &MTextEntity, fit: &Fit, colour: [u8; 3]) -> Option<Text> {
    let cleaned = clean_mtext(&text.text);
    if cleaned.trim().is_empty() {
        return None;
    }
    let (left, bottom, right, top) = mtext_box(text);
    Some(Text {
        x: fit.x(left),
        y: fit.y(top),
        w: (fit.x(right) - fit.x(left)).max(1.0),
        h: (fit.y(bottom) - fit.y(top)).max(1.0),
        text: cleaned,
        font_size: (text.height * fit.scale).max(1.0),
        rotation: 0.0,
        colour,
        fit_line: false,
    })
}

/// DXF/TEXT control sequences: `%%d` degree, `%%c` diameter, `%%p` plus/minus, `%%%` percent.
fn clean_text(text: &str) -> String {
    text.replace("%%d", "°").replace("%%D", "°").replace("%%c", "⌀").replace("%%C", "⌀").replace("%%p", "±").replace("%%P", "±").replace("%%%", "%")
}

/// The plain text of an MTEXT: `\P` is a paragraph break, `\~` a space, `\U+XXXX` a character; other formatting codes
/// (`\f`, `\H`, `\C`, `\S`, ...) and their braces are left out. An approximation, like the rest of this stage.
fn clean_mtext(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('U') => {
                    if chars.next() == Some('+') {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Some(character) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                            out.push(character);
                        }
                    }
                }
                Some(code) if "fFhHcCwWqQtTaAsS".contains(code) => {
                    // a formatting code runs to its semicolon
                    for next in chars.by_ref() {
                        if next == ';' {
                            break;
                        }
                    }
                }
                Some(other) => out.push(other),
                None => {}
            },
            other => out.push(other),
        }
    }
    out
}

fn colour(entity: &Entity, layers: &BTreeMap<u64, Layer>) -> [u8; 3] {
    let layer = layers.get(&entity.layer);
    let index = match entity.colour {
        0 | 256 => layer.map_or(7, |layer| if layer.color.abs() == 0 { 7 } else { layer.color.abs() }),
        value if value > 0 => value,
        _ => 7,
    };
    aci(index)
}

/// The published AutoCAD Color Index as RGB: 1-9 named, 250-255 greys, 10-249 24 hues with ten shades each.
fn aci(index: i16) -> [u8; 3] {
    match index {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 => [0, 0, 0],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        250..=255 => {
            const GREYS: [u8; 6] = [51, 80, 105, 130, 190, 255];
            [GREYS[(index - 250) as usize]; 3]
        }
        10..=249 => {
            let hue = ((index - 10) / 10) as f64 * 15.0;
            let shade = ((index - 10) % 10) as usize;
            const SHADES: [(f64, f64); 10] = [(1.0, 1.0), (0.5, 1.0), (1.0, 0.65), (0.5, 0.65), (1.0, 0.5), (0.5, 0.5), (1.0, 0.3), (0.5, 0.3), (1.0, 0.15), (0.5, 0.15)];
            let (saturation, value) = SHADES[shade];
            hsv(hue, saturation, value)
        }
        _ => [0, 0, 0],
    }
}

fn hsv(hue: f64, saturation: f64, value: f64) -> [u8; 3] {
    let channel = |n: f64| {
        let k = (n + hue / 60.0) % 6.0;
        let f = value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0);
        // the published table truncates (a half shade of red is 127, not 128)
        (f * 255.0).floor() as u8
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

// ---- reading the entity data -------------------------------------------------------------------------------------------------

/// TEXT (specification 20.4.3), R13/R14 layout.
fn read_text(reader: &mut super::BitReader<'_>) -> Result<TextEntity> {
    let _elevation = reader.bd()?;
    let insertion = reader.rd2()?;
    let alignment = reader.rd2()?;
    let _extrusion = reader.bd3()?;
    let _thickness = reader.bd()?;
    let _oblique = reader.bd()?;
    let rotation = reader.bd()?;
    let height = reader.bd()?;
    let width_factor = reader.bd()?;
    let text = reader.text()?;
    let _generation = reader.bs()?;
    let h_align = reader.bs()?;
    let v_align = reader.bs()?;
    Ok(TextEntity { insertion, alignment, height, rotation, width_factor, text, h_align, v_align })
}

/// MTEXT (specification 20.4.46), R13/R14 layout (the fields before the style handle).
fn read_mtext(reader: &mut super::BitReader<'_>) -> Result<MTextEntity> {
    let insertion = reader.bd3()?;
    let _extrusion = reader.bd3()?;
    let _x_axis = reader.bd3()?;
    let rect_width = reader.bd()?;
    let height = reader.bd()?;
    let attachment = reader.bs()?;
    let _drawing_direction = reader.bs()?;
    let _extents_height = reader.bd()?;
    let _extents_width = reader.bd()?;
    let text = reader.text()?;
    Ok(MTextEntity { insertion: (insertion.0, insertion.1), rect_width, height, attachment, text })
}

/// HATCH (specification 20.4.75), the common part of the R13/R14 layout (no R2004 gradient fields).
fn read_hatch(reader: &mut super::BitReader<'_>) -> Result<Hatch> {
    let _elevation = reader.bd()?;
    let _extrusion = reader.bd3()?;
    let _name = reader.text()?;
    let solid = reader.bit()?;
    let _associative = reader.bit()?;
    let path_count = reader.bl()?;
    let mut boundaries = Vec::new();
    let mut any_pixels = false;
    for _ in 0..path_count.max(0) {
        let flags = reader.bl()?;
        any_pixels |= flags & 4 != 0;
        let mut edges = Vec::new();
        let mut complete = true;
        if flags & 2 == 0 {
            let segments = reader.bl()?;
            for _ in 0..segments.max(0) {
                match reader.rc()? {
                    1 => {
                        let a = reader.rd2()?;
                        let b = reader.rd2()?;
                        edges.push(HatchEdge::Line(a, b));
                    }
                    2 => {
                        let center = reader.rd2()?;
                        let radius = reader.bd()?;
                        let start = reader.bd()?;
                        let end = reader.bd()?;
                        let ccw = reader.bit()?;
                        edges.push(HatchEdge::Arc { center, radius, start, end, ccw });
                    }
                    3 => {
                        // elliptical arc: centre, major axis endpoint, minor/major ratio, angles, direction
                        let _center = reader.rd2()?;
                        let _major = reader.rd2()?;
                        let _ratio = reader.bd()?;
                        let _start = reader.bd()?;
                        let _end = reader.bd()?;
                        let _ccw = reader.bit()?;
                        edges.push(HatchEdge::Unsupported);
                        complete = false;
                    }
                    4 => {
                        // spline: degree, flags, knots, control points, weights (the fit-point block is R24 and later)
                        let _degree = reader.bl()?;
                        let rational = reader.bit()?;
                        let _periodic = reader.bit()?;
                        let knots = reader.bl()?;
                        let control_points = reader.bl()?;
                        for _ in 0..knots.max(0) {
                            let _ = reader.bd()?;
                        }
                        for _ in 0..control_points.max(0) {
                            let _ = reader.rd2()?;
                            if rational {
                                let _ = reader.bd()?;
                            }
                        }
                        edges.push(HatchEdge::Unsupported);
                        complete = false;
                    }
                    _ => return Err(crate::Error("DWG: a hatch boundary edge of an unknown type".to_string())),
                }
            }
        } else {
            let bulges_present = reader.bit()?;
            let closed = reader.bit()?;
            let count = reader.bl()?;
            let mut points = Vec::new();
            let mut bulges = Vec::new();
            for _ in 0..count.max(0) {
                points.push(reader.rd2()?);
                if bulges_present {
                    bulges.push(reader.bd()?);
                }
            }
            edges.push(HatchEdge::Polyline { points, bulges, closed });
        }
        let _boundary_handles = reader.bl()?;
        boundaries.push(edges);
        if !complete {
            // one unsupported edge makes the whole hatch unsafe to fill
            return Ok(Hatch { boundaries: Vec::new(), solid, complete: false });
        }
    }
    let _style = reader.bs()?;
    let _pattern_type = reader.bs()?;
    if !solid {
        let _angle = reader.bd()?;
        let _scale = reader.bd()?;
        let _double = reader.bit()?;
        let lines = reader.bs()?;
        for _ in 0..lines.max(0) {
            let _angle = reader.bd()?;
            let _through = reader.bd2()?;
            let _offset = reader.bd2()?;
            let dashes = reader.bs()?;
            for _ in 0..dashes.max(0) {
                let _ = reader.bd()?;
            }
        }
    }
    if any_pixels {
        let _pixel_size = reader.bd()?;
    }
    let seed_count = reader.bl()?;
    for _ in 0..seed_count.max(0) {
        let _ = reader.rd2()?;
    }
    Ok(Hatch { boundaries, solid, complete: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(handle: u64, color: i16) -> Layer {
        Layer { handle, name: String::new(), frozen: false, locked: false, color }
    }

    fn line(start: (f64, f64, f64), end: (f64, f64, f64)) -> Entity {
        Entity { kind: Kind::Primitive(Primitive::Line { start, end }), layer: 1, colour: 256, invisible: false }
    }

    #[test]
    fn a_line_is_fitted_into_the_box_without_its_aspect_ratio_changing() {
        let drawing = Drawing { entities: vec![line((0.0, 0.0, 0.0), (10.0, 0.0, 0.0))], layers: BTreeMap::from([(1, layer(1, 7))]) };
        let paths = paths(&drawing, 100.0, 50.0);
        assert_eq!(paths.len(), 1);
        assert!(paths[0].d.starts_with('M') && paths[0].d.contains(" L "), "{}", paths[0].d);
        assert_eq!(paths[0].stroke, Some([0, 0, 0]), "colour 7 is black on white");
        assert_eq!(paths[0].fill, None);
        let numbers: Vec<f64> = paths[0].d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|part| part.parse().ok()).collect();
        assert!((numbers[0] - 1.0).abs() < 0.01 && (numbers[2] - 99.0).abs() < 0.01, "{numbers:?}");
        assert!((numbers[1] - numbers[3]).abs() < 0.01, "level: {numbers:?}");
        assert!((numbers[1] - 25.0).abs() < 0.01, "centred: {numbers:?}");
    }

    #[test]
    fn circles_and_arcs_use_svg_arc_commands() {
        let circle = Entity { kind: Kind::Primitive(Primitive::Circle { center: (5.0, 5.0, 0.0), radius: 2.0, extrusion: (0.0, 0.0, 1.0) }), layer: 1, colour: 1, invisible: false };
        let arc = Entity { kind: Kind::Primitive(Primitive::Arc { center: (5.0, 5.0, 0.0), radius: 3.0, start_angle: 0.0, end_angle: PI / 2.0, extrusion: (0.0, 0.0, 1.0) }), layer: 1, colour: 2, invisible: false };
        let drawing = Drawing { entities: vec![circle, arc], layers: BTreeMap::from([(1, layer(1, 7))]) };
        let paths = paths(&drawing, 100.0, 100.0);
        assert_eq!(paths.len(), 2);
        assert!(paths[0].d.matches('A').count() >= 2 && paths[0].d.ends_with(" Z"), "{}", paths[0].d);
        assert_eq!(paths[0].stroke, Some([255, 0, 0]));
        assert_eq!(paths[1].d.matches('A').count(), 1, "{}", paths[1].d);
        assert_eq!(paths[1].stroke, Some([255, 255, 0]));
    }

    #[test]
    fn an_invisible_layer_or_entity_is_left_out() {
        let mut hidden = line((0.0, 0.0, 0.0), (1.0, 1.0, 0.0));
        hidden.invisible = true;
        let drawing = Drawing {
            entities: vec![line((0.0, 0.0, 0.0), (1.0, 0.0, 0.0)), hidden],
            layers: BTreeMap::from([(1, Layer { frozen: true, ..layer(1, 7) })]),
        };
        assert!(paths(&drawing, 100.0, 100.0).is_empty(), "a frozen layer draws nothing");
    }

    #[test]
    fn the_colour_table_has_the_named_colours_and_the_hues() {
        assert_eq!(aci(1), [255, 0, 0]);
        assert_eq!(aci(5), [0, 0, 255]);
        assert_eq!(aci(7), [0, 0, 0]);
        assert_eq!(aci(10), [255, 0, 0], "the first hue is red");
        assert_eq!(aci(11), [255, 127, 127], "the second shade of red");
        assert_eq!(aci(90), [0, 255, 0], "120 degrees is green");
        assert_eq!(aci(250), [51, 51, 51]);
        assert_eq!(aci(255), [255, 255, 255]);
    }

    #[test]
    fn only_a_dwg_or_an_ole_contents_stream_is_accepted() {
        assert!(embedded_dwg(b"AC1014 not really a drawing").is_some());
        assert!(embedded_dwg(b"not a drawing").is_none());
        assert!(embedded_dwg(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0, 0]).is_none(), "a broken compound file");
    }

    #[test]
    fn a_solid_hatch_boundary_is_a_filled_even_odd_path() {
        let hatch = Hatch {
            boundaries: vec![vec![HatchEdge::Polyline { points: vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)], bulges: Vec::new(), closed: true }]],
            solid: true,
            complete: true,
        };
        let drawing = Drawing { entities: vec![Entity { kind: Kind::Hatch(hatch), layer: 1, colour: 3, invisible: false }], layers: BTreeMap::from([(1, layer(1, 7))]) };
        let paths = paths(&drawing, 100.0, 100.0);
        assert_eq!(paths.len(), 1);
        assert!(paths[0].d.starts_with('M') && paths[0].d.ends_with(" Z"), "{}", paths[0].d);
        assert_eq!(paths[0].fill, Some([0, 255, 0]));
        assert_eq!(paths[0].fill_opacity, 1.0);
        assert_eq!(paths[0].stroke, None);
    }

    #[test]
    fn text_is_placed_by_its_height_and_alignment() {
        let text = TextEntity {
            insertion: (5.0, 5.0),
            alignment: (5.0, 5.0),
            height: 2.0,
            rotation: 0.0,
            width_factor: 1.0,
            text: "Hello".to_string(),
            h_align: 0,
            v_align: 0,
        };
        let drawing = Drawing { entities: vec![Entity { kind: Kind::Text(text), layer: 1, colour: 2, invisible: false }], layers: BTreeMap::from([(1, layer(1, 7))]) };
        let drawn = drawn(&drawing, 200.0, 100.0);
        assert_eq!(drawn.texts.len(), 1);
        let text = &drawn.texts[0];
        assert_eq!(text.text, "Hello");
        assert_eq!(text.colour, [255, 255, 0]);
        assert!(text.font_size > 0.0 && text.w > text.font_size && text.h > 0.0, "{text:?}");
    }

    #[test]
    fn mtext_codes_become_plain_text() {
        assert_eq!(clean_mtext("one\\Ptwo {\\fArial|b0;plain}"), "one\ntwo plain");
        assert_eq!(clean_mtext("\\U+00B0 and %%d"), "\u{b0} and %%d");
        assert_eq!(clean_text("45%%d%%c%%p"), "45°⌀±");
    }

    /// The TEXT of the specification's R14 worked example (chapter 20.4.3.1), written out from the printed dump.
    const TEXT: &[u8] = &[
        0x49, 0x00,
        0x40, 0x40, 0x53, 0x20, 0x58, 0x10, 0x00, 0x05,
        0x5B, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02,
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x14, 0xD4, 0x4D, 0x4C, 0xCC, 0xCC, 0xCC,
        0xCC, 0xE4, 0x9F, 0xA8, 0x63, 0xA3, 0x43, 0x4B,
        0x99, 0x03, 0x4B, 0x99, 0x03, 0xA3, 0x2B, 0xC3,
        0xA5, 0x46, 0x0A, 0x21, 0xE8, 0x08, 0x0A, 0x22,
        0x00,
        0xC9, 0x72,
    ];

    #[test]
    fn the_text_of_the_specification_reads_with_its_height_and_text() {
        let (envelope, mut reader) = read_envelope(TEXT, 0, builtin_entity).expect("envelope");
        assert_eq!(envelope.object_type, TYPE_TEXT);
        let text = read_text(&mut reader).expect("text");
        assert!(text.height > 0.0, "{text:?}");
        assert_eq!(text.text, "this is text");
    }

    /// A minimal bit writer for the entity tests: the same encodings `BitReader` reads, so an object can be built from
    /// the fields the specification lists.
    struct Writer {
        bits: Vec<bool>,
    }

    impl Writer {
        fn new() -> Self {
            Self { bits: Vec::new() }
        }

        fn bit(&mut self, value: bool) {
            self.bits.push(value);
        }

        fn raw(&mut self, value: u32, count: u32) {
            for index in (0..count).rev() {
                self.bit((value >> index) & 1 == 1);
            }
        }

        fn rc(&mut self, value: u8) {
            self.raw(u32::from(value), 8);
        }

        fn rs(&mut self, value: u16) {
            self.rc(value as u8);
            self.rc((value >> 8) as u8);
        }

        fn rl(&mut self, value: u32) {
            for byte in value.to_le_bytes() {
                self.rc(byte);
            }
        }

        fn bb(&mut self, value: u8) {
            self.raw(u32::from(value), 2);
        }

        fn bl(&mut self, value: i32) {
            match value {
                0 => self.bb(2),
                1..=255 => {
                    self.bb(1);
                    self.rc(value as u8);
                }
                _ => {
                    self.bb(0);
                    self.rl(value as u32);
                }
            }
        }

        fn bs(&mut self, value: i16) {
            match value {
                0 => self.bb(2),
                1..=255 => {
                    self.bb(1);
                    self.rc(value as u8);
                }
                _ => {
                    self.bb(0);
                    self.rs(value as u16);
                }
            }
        }

        fn bd(&mut self, value: f64) {
            if value == 0.0 {
                self.bb(2);
            } else if value == 1.0 {
                self.bb(1);
            } else {
                self.bb(0);
                for byte in value.to_le_bytes() {
                    self.rc(byte);
                }
            }
        }

        fn bd3(&mut self, a: f64, b: f64, c: f64) {
            for value in [a, b, c] {
                self.bd(value);
            }
        }

        fn rd2(&mut self, a: f64, b: f64) {
            for value in [a, b] {
                for byte in value.to_le_bytes() {
                    self.rc(byte);
                }
            }
        }

        fn text(&mut self, text: &str) {
            self.bs(text.len() as i16);
            for byte in text.bytes() {
                self.rc(byte);
            }
        }

        fn bytes(&self) -> Vec<u8> {
            let mut bytes = vec![0u8; self.bits.len().div_ceil(8)];
            for (index, bit) in self.bits.iter().enumerate() {
                if *bit {
                    bytes[index / 8] |= 1 << (7 - index % 8);
                }
            }
            bytes
        }
    }

    /// An entity object with its envelope, check value and data, the way the file stores one.
    fn object(object_type: i16, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut body = Writer::new();
        body.bs(object_type);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        body.rl(0); // data bits
        body.bb(2); // mode
        body.bl(0); // reactors
        body.bit(false); // linetype by layer
        body.bit(false); // links
        body.bs(7); // colour
        body.bd(0.0); // linetype scale
        body.bs(0); // invisible
        data(&mut body);
        let data = body.bytes();
        let mut full = vec![(data.len() & 0xFF) as u8, ((data.len() >> 8) & 0xFF) as u8];
        full.extend(data);
        let check = super::super::crc16(0xC0C1, &full);
        full.extend(check.to_le_bytes());
        full
    }

    #[test]
    fn a_solid_hatch_of_one_polyline_boundary_reads() {
        let bytes = object(501, |w| {
            w.bd(0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.text("SOLID");
            w.bit(true); // solid fill
            w.bit(false); // associative
            w.bl(1); // paths
            w.bl(2); // a polyline path
            w.bit(false); // no bulges
            w.bit(true); // closed
            w.bl(4); // points
            for (x, y) in [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)] {
                w.rd2(x, y);
            }
            w.bl(0); // boundary handles
            w.bs(0); // style
            w.bs(1); // predefined pattern
            w.bl(0); // seed points
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true).expect("envelope");
        assert_eq!(envelope.object_type, 501);
        let hatch = read_hatch(&mut reader).expect("hatch");
        assert!(hatch.solid && hatch.complete);
        assert_eq!(hatch.boundaries.len(), 1);
        match &hatch.boundaries[0][0] {
            HatchEdge::Polyline { points, closed, .. } => {
                assert!(*closed);
                assert_eq!(points.len(), 4);
            }
            other => panic!("a polyline path, not {other:?}"),
        }
    }

    #[test]
    fn an_mtext_reads_its_insertion_height_and_text() {
        let bytes = object(500, |w| {
            w.bd3(5.0, 10.0, 0.0); // insertion
            w.bd3(0.0, 0.0, 1.0); // extrusion
            w.bd3(1.0, 0.0, 0.0); // x-axis
            w.bd(0.0); // rectangle width
            w.bd(2.0); // text height
            w.bs(1); // top-left attachment
            w.bs(1); // left to right
            w.bd(2.0); // extents height
            w.bd(10.0); // extents width
            w.text("Hi\\Pthere");
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true).expect("envelope");
        assert_eq!(envelope.object_type, 500);
        let text = read_mtext(&mut reader).expect("mtext");
        assert_eq!((text.insertion, text.height, text.attachment), ((5.0, 10.0), 2.0, 1));
        assert_eq!(text.text, "Hi\\Pthere");
        assert_eq!(clean_mtext(&text.text), "Hi\nthere");
    }
}
