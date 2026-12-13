//! Drawing an embedded DWG (issue #297, stage 1): the lines, arcs, circles and light polylines the reader above handles,
//! with their layer colours, fitted into the frame of the OLE shape that holds the file. Text, hatches, block inserts,
//! line weights and R2000 and later are not drawn yet; the OLE preview picture is used instead when this cannot read the file.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance for the
//! entity and layer data (see `mod.rs` and `docs/64-dwg-reader.md`). The colour table is the published AutoCAD Color Index
//! scheme: 1-9 are the named colours, 250-255 the greys, and 10-249 are 24 hues in 15-degree steps with ten shades each.
use super::{
    builtin_entity, class_section, classes, entity_layer, object_map, read_envelope, read_header, read_layer, read_light_polyline, read_primitive,
    Layer, LightPolyline, Primitive, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE,
};
use crate::{Result};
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

/// One path to draw, in the box of the OLE shape (pixels, origin top-left).
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub d: String,
    pub colour: [u8; 3],
    pub width: f64,
}

/// Read the lines, arcs, circles and light polylines of an R13/R14 DWG.
pub fn read(file: &[u8]) -> Result<Drawing> {
    let header = read_header(file)?;
    let locations = object_map(file, &header)?;
    let class_list = class_section(file, &header).and_then(classes).unwrap_or_default();
    let class_entities: BTreeSet<i16> = class_list.iter().filter(|class| class.is_entity()).map(|class| class.number).collect();
    let light_polyline = class_list.iter().find(|class| class.dxf_name.eq_ignore_ascii_case("LWPOLYLINE")).map(|class| class.number);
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
            object_type if Some(object_type) == light_polyline => read_light_polyline(&mut reader).ok().map(Kind::Polyline),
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
pub fn read_paths(file: &[u8], width: f64, height: f64) -> Result<Vec<Path>> {
    Ok(paths(&read(file)?, width, height))
}

/// The paths of a drawing fitted into a `width` x `height` box (pixels, origin top-left), one for each visible entity.
/// The drawing keeps its aspect ratio and is centred; a 1 px margin is left free.
pub fn paths(drawing: &Drawing, width: f64, height: f64) -> Vec<Path> {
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
        match &entity.kind {
            Kind::Primitive(Primitive::Line { start, end }) => {
                add(start.0, start.1);
                add(end.0, end.1);
            }
            Kind::Primitive(Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius, .. }) => {
                add(center.0 - radius, center.1 - radius);
                add(center.0 + radius, center.1 + radius);
            }
            Kind::Polyline(polyline) => {
                for point in &polyline.points {
                    add(point.0, point.1);
                }
            }
        }
    }
    if !min.0.is_finite() || !max.0.is_finite() {
        return Vec::new();
    }
    let extent = (max.0 - min.0, max.1 - min.1);
    if extent.0 < 1e-9 && extent.1 < 1e-9 {
        return Vec::new();
    }
    let pad = 1.0f64;
    let box_size = ((width - 2.0 * pad).max(1.0), (height - 2.0 * pad).max(1.0));
    let scale_x = if extent.0 > 1e-9 { box_size.0 / extent.0 } else { f64::INFINITY };
    let scale_y = if extent.1 > 1e-9 { box_size.1 / extent.1 } else { f64::INFINITY };
    let scale = scale_x.min(scale_y);
    if !scale.is_finite() {
        return Vec::new();
    }
    let used = (extent.0 * scale, extent.1 * scale);
    let fit = Fit {
        origin: (pad + (box_size.0 - used.0) / 2.0, pad + (box_size.1 - used.1) / 2.0),
        min_x: min.0,
        max_y: max.1,
        scale,
    };
    let mut paths = Vec::new();
    for entity in visible {
        let d = match &entity.kind {
            Kind::Primitive(Primitive::Line { start, end }) => {
                format!("M {} {} L {} {}", num(fit.x(start.0)), num(fit.y(start.1)), num(fit.x(end.0)), num(fit.y(end.1)))
            }
            Kind::Primitive(Primitive::Circle { center, radius, .. }) => circle(center.0, center.1, *radius, &fit),
            Kind::Primitive(Primitive::Arc { center, radius, start_angle, end_angle, .. }) => arc(center.0, center.1, *radius, *start_angle, *end_angle, &fit),
            Kind::Polyline(poly) => polyline(poly, &fit),
        };
        if !d.is_empty() {
            paths.push(Path { d, colour: colour(entity, &drawing.layers), width: 1.0 });
        }
    }
    paths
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
    format!("M {} {} A {r} {r} 0 {large} 0 {} {}", num(fit.x(sx)), num(fit.y(sy)), num(fit.x(ex)), num(fit.y(ey)))
}

fn polyline(polyline: &LightPolyline, fit: &Fit) -> String {
    let points = &polyline.points;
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
        segment(&mut d, points[index - 1], points[index], polyline.bulges.get(index - 1).copied().unwrap_or(0.0));
    }
    if polyline.closed {
        let last = points[points.len() - 1];
        segment(&mut d, last, *first, polyline.bulges.get(points.len() - 1).copied().unwrap_or(0.0));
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
        assert_eq!(paths[0].colour, [0, 0, 0], "colour 7 is black on white");
        // a horizontal line is centred in the height and has the box width less the 1 px margins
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
        assert_eq!(paths[0].colour, [255, 0, 0]);
        assert_eq!(paths[1].d.matches('A').count(), 1, "{}", paths[1].d);
        assert_eq!(paths[1].colour, [255, 255, 0]);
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
}
