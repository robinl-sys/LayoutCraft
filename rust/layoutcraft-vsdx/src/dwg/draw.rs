//! Drawing an embedded DWG (issue #297): the lines, arcs, circles, light polylines, texts, hatches and block inserts the reader
//! handles, with their layer colours and, for R2000 and later, line weights, fitted into the frame of the OLE shape that
//! holds the file. No version newer than R2018 (AC1032) is read yet; the OLE preview picture is used instead when this cannot read the file.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapter 20.4
//! (TEXT 20.4.3, MTEXT 20.4.46, HATCH 20.4.75) for the entity data, and chapter 2 for the bit-coded types (see `mod.rs` and
//! `docs/64-dwg-reader.md`). The colour table is the published AutoCAD Color Index scheme: 1-9 are the named colours, 250-255
//! the greys, and 10-249 are 24 hues in 15-degree steps with ten shades each.
use super::{
    absolute_handle, builtin_entity, class_section, classes, classes_r2004, classes_r2007, classes_r2010, entity_layer, header_variables_section, object_handles, object_map,
    read_envelope, read_header, read_layer, read_light_polyline, read_primitive, ClassDefinition, Layer, LightPolyline, ObjectLocation, ObjectReader,
    Primitive, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE, TYPE_TEXT,
};
use super::DwgVersion;
use super::r2004;
use super::r2007;
use crate::Result;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

/// The fixed object type of a layer table entry (specification chapter 20.4.54).
const TYPE_LAYER: i16 = 0x33;
/// BLOCK, ENDBLK and INSERT (specification 20.4.6, 20.4.7 and 20.4.9) and the block header (20.4.52).
const TYPE_ATTRIB: i16 = 0x02;
/// MTEXT has a fixed type number (specification 20.4.46); the class table is not needed for it.
const TYPE_MTEXT: i16 = 0x2C;
const TYPE_BLOCK: i16 = 0x04;
const TYPE_ENDBLK: i16 = 0x05;
const TYPE_INSERT: i16 = 0x07;
const TYPE_MINSERT: i16 = 0x08;
const TYPE_BLOCK_HEADER: i16 = 0x31;
const TYPE_SEQEND: i16 = 0x06;
const TYPE_VERTEX_2D: i16 = 0x0A;
const TYPE_VERTEX_3D: i16 = 0x0B;
const TYPE_POLYLINE_2D: i16 = 0x0F;
const TYPE_POLYLINE_3D: i16 = 0x10;
const TYPE_POINT: i16 = 0x1B;
const TYPE_3DFACE: i16 = 0x1C;
const TYPE_SOLID: i16 = 0x1F;
const TYPE_TRACE: i16 = 0x20;
const TYPE_ELLIPSE: i16 = 0x23;
const TYPE_SPLINE: i16 = 0x24;
const TYPE_RAY: i16 = 0x28;
const TYPE_XLINE: i16 = 0x29;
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
    Insert(InsertEntity),
    Point((f64, f64)),
    /// A ray (`both` false) or an xline (`both` true); it is clipped to the drawing's box when drawn.
    Ray { start: (f64, f64), direction: (f64, f64), both: bool },
    /// A dimension, by the handle of the anonymous block that holds its lines, arrows and text.
    Dimension(u64),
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
struct InsertEntity {
    insertion: (f64, f64),
    scale: (f64, f64),
    rotation: f64,
    /// The handle of the BLOCK HEADER the insert names.
    block: u64,
    /// The handles of the entity, to find the block in.
    handles: Vec<u64>,
    /// MINSERT arrays the block in a grid; a plain INSERT is one column and one row.
    columns: u32,
    rows: u32,
    column_spacing: f64,
    row_spacing: f64,
}

#[derive(Debug, Clone)]
struct BlockRef {
    name: String,
    base: (f64, f64),
}

#[derive(Debug, Clone)]
struct Hatch {
    boundaries: Vec<Vec<HatchEdge>>,
    solid: bool,
    /// The R2004+ gradient description, when the hatch's gradient flag is on.
    gradient: Option<HatchGradient>,
    /// False when a boundary used an edge kind this stage cannot draw (an ellipse or a spline): the hatch is skipped whole.
    complete: bool,
}

/// The R2004+ HATCH gradient description (specification 20.4.75); the fields correspond to DXF group codes
/// 460 (angle), 461 (shift), 452 (one colour), 462 (tint), 453/463/63/421 (colour stops) and 470 (name).
#[derive(Debug, Clone, PartialEq)]
struct HatchGradient {
    /// Rotation in radians, in the drawing's coordinates (the same radians as DXF group 460).
    angle: f64,
    /// 1 for a one-colour gradient, 0 for two colours (DXF group 452).
    single_colour: i32,
    /// The tint of a one-colour gradient, 0..1 (DXF group 462).
    tint: f64,
    /// The blend between the built-in unshifted (0) and upper-left-shifted (1) definitions (DXF group 461).
    shift: f64,
    /// Colour stops: position 0..1 (DXF group 463) and true colour (DXF group 421).
    stops: Vec<(f64, [u8; 3])>,
    /// The preset name, e.g. `LINEAR` (DXF group 470).
    name: String,
}

#[derive(Debug, Clone)]
enum HatchEdge {
    Line((f64, f64), (f64, f64)),
    Arc { center: (f64, f64), radius: f64, start: f64, end: f64, ccw: bool },
    Polyline { points: Vec<(f64, f64)>, bulges: Vec<f64>, closed: bool },
    /// A sampled elliptical or spline boundary edge, in order.
    Curve(Vec<(f64, f64)>),
    Unsupported,
}

const TYPE_LEADER: i16 = 0x2D;

/// The most entities a drawing flattens to; the samples have a few thousand at most.
const MAX_ENTITIES: usize = 200_000;

/// The fixed object types of the seven DIMENSION forms (ordinate to diameter).
const TYPE_DIMENSIONS: std::ops::RangeInclusive<i16> = 0x14..=0x1A;

const TYPE_LTYPE: i16 = 0x39;

/// The line type of an entity.
#[derive(Debug, Clone, Default, PartialEq)]
enum LineType {
    #[default]
    ByLayer,
    ByBlock,
    Solid,
    /// The handles of the entity, one of which is its line type; resolved once the line type table is read.
    Handles(Vec<u64>),
    /// One of the model's dash names.
    Dash(&'static str),
}

/// The model's dash name closest to a line type's pattern: positive lengths are dashes, negative ones gaps and zero a dot.
fn dash_name(pattern: &[f64]) -> Option<&'static str> {
    if !pattern.iter().any(|length| *length < 0.0) {
        return None;
    }
    let dots = pattern.contains(&0.0);
    let dashes = pattern.iter().any(|length| *length > 0.0);
    Some(match (dashes, dots) {
        (true, true) => "pat4",
        (false, _) => "dotted",
        (true, false) => "dashed",
    })
}

/// LTYPE (specification 20.4.58): the dash and gap lengths of a line type, as the model's dash name.
fn read_line_type(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Option<&'static str>> {
    let _name = reader.text()?;
    if !version.r2007_plus() {
        let _64_flag = reader.bit()?;
    }
    let _xref_index = reader.bs()?;
    if !version.r2007_plus() {
        let _xdep = reader.bit()?;
    }
    let _description = reader.text()?;
    let _pattern_length = reader.bd()?;
    let _alignment = reader.rc()?;
    let count = reader.rc()?;
    let mut pattern = Vec::new();
    for _ in 0..count {
        pattern.push(reader.bd()?);
        let _shape_code = reader.bs()?;
        let _offset = (reader.rd()?, reader.rd()?);
        let _scale = reader.bd()?;
        let _rotation = reader.bd()?;
        let _shape_flag = reader.bs()?;
    }
    Ok(dash_name(&pattern))
}

/// Turn the line type handles of the entities into dash names, and find the dash of each layer.
fn resolve_line_types(drawing: &mut Drawing, line_types: &BTreeMap<u64, Option<&'static str>>, layer_handles: &BTreeMap<u64, Vec<u64>>) {
    let dash_of = |handles: &[u64]| handles.iter().find_map(|handle| line_types.get(handle).copied());
    drawing.layer_dashes = layer_handles.iter().filter_map(|(layer, handles)| Some((*layer, dash_of(handles)??))).collect();
    let all = drawing.entities.iter_mut().chain(drawing.paper.iter_mut()).chain(drawing.blocks.values_mut().flatten()).chain(drawing.owned.values_mut().flatten());
    for entity in all {
        if let LineType::Handles(handles) = &entity.line {
            entity.line = match dash_of(handles) {
                Some(Some(dash)) => LineType::Dash(dash),
                Some(None) => LineType::Solid,
                None => LineType::ByLayer,
            };
        }
    }
}

/// The line type an entity names by its flags.
fn line_type(envelope: &super::ObjectEnvelope, file: &[u8], offset: u64) -> LineType {
    match envelope.entity.as_ref().map_or(0, |fields| fields.linetype_flags) {
        1 => LineType::ByBlock,
        2 => LineType::Solid,
        3 => LineType::Handles(object_handles(envelope, file, offset).unwrap_or_default()),
        _ => LineType::ByLayer,
    }
}

#[derive(Debug, Clone)]
struct Entity {
    kind: Kind,
    layer: u64,
    /// The colour index: 256 by layer, 0 by block, else the index itself.
    colour: i16,
    /// The R2000+ line weight byte (29/28 by layer, 30 by block, 31 default, else a table index); `None` in R13/R14.
    lineweight: Option<u8>,
    /// An R2004+ true colour.
    rgb: Option<[u8; 3]>,
    invisible: bool,
    line: LineType,
}

/// The header (system) variables this reader understands (specification chapter 9). R2007 and later put the strings
/// and handles in their own streams; the fields read here come before the first handle.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderVariables {
    /// SPLINESEGS: how many segments AutoCAD uses to approximate a spline.
    pub splinesegs: i16,
    /// LTSCALE: the global linetype scale.
    pub ltscale: f64,
    /// LUNITS and LUPREC: the linear unit and its display precision.
    pub lunits: i16,
    pub luprec: i16,
    /// TEXTSIZE and THICKNESS: the defaults for new text and 3-D solids.
    pub textsize: f64,
    pub thickness: f64,
    /// CELTSCALE: the linetype scale of new entities.
    pub celtscale: f64,
    /// FACETRES: the tessellation of curved 3-D solids.
    pub facetres: f64,
}

/// The parts of a DWG that are read: entities and the layer table they point at.
#[derive(Debug, Default)]
pub struct Drawing {
    entities: Vec<Entity>,
    /// The entities of paper space (entity mode 1), drawn only when model space has nothing.
    paper: Vec<Entity>,
    layers: BTreeMap<u64, Layer>,
    /// The entities of each block, by block name (the block definitions).
    blocks: BTreeMap<String, Vec<Entity>>,
    /// The same entities by the handle of the block header that owns them. Anonymous blocks share a header name (`*D` for
    /// every dimension), so only the handle tells them apart.
    owned: BTreeMap<u64, Vec<Entity>>,
    /// The dash name of each layer whose line type is not continuous.
    layer_dashes: BTreeMap<u64, &'static str>,
    /// The BLOCK HEADER of each block by handle (what an INSERT names).
    headers: BTreeMap<u64, BlockRef>,
    /// The drawing's header variables, when the file version and section are supported and read.
    pub header: Option<HeaderVariables>,
}

/// A POLYLINE whose VERTEX objects are still to come (they follow it as separate objects).
struct PendingPolyline {
    entity: Entity,
    points: Vec<(f64, f64)>,
    bulges: Vec<f64>,
    block: Option<String>,
    paper: bool,
    owner: Option<u64>,
}

/// Paper space, by the entity mode of the common entity data.
const PAPER_SPACE: u8 = 1;

/// Set each INSERT's block: the first of its handles that is a block header. Which position that is differs between
/// versions (reactors, extension dictionary, layer and line type handles come around it).
fn resolve_inserts(drawing: &mut Drawing, block_headers: &BTreeSet<u64>) {
    let all = drawing.entities.iter_mut().chain(drawing.paper.iter_mut()).chain(drawing.blocks.values_mut().flatten()).chain(drawing.owned.values_mut().flatten());
    for entity in all {
        if let Kind::Insert(insert) = &mut entity.kind {
            if let Some(block) = insert.handles.iter().copied().find(|handle| block_headers.contains(handle)) {
                insert.block = block;
            }
        }
    }
}

/// Where an entity goes: into the block that is open, else into the space it lies in; and under its owner, when it names one.
fn collect(drawing: &mut Drawing, entity: Entity, block: Option<&String>, paper: bool, owner: Option<u64>) {
    if let Some(owner) = owner {
        drawing.owned.entry(owner).or_default().push(entity.clone());
    }
    match block {
        Some(name) => drawing.blocks.entry(name.clone()).or_default().push(entity),
        None if paper => drawing.paper.push(entity),
        None => drawing.entities.push(entity),
    }
}

/// The owner handle of an entity that stores one (entity mode 0, an entity of a block).
fn entity_owner(envelope: &super::ObjectEnvelope, file: &[u8], offset: u64) -> Option<u64> {
    if envelope.entity.as_ref()?.mode != 0 {
        return None;
    }
    object_handles(envelope, file, offset).ok()?.first().copied()
}

fn finish_polyline(pending: &mut Option<PendingPolyline>, drawing: &mut Drawing) {
    let Some(pending) = pending.take() else { return };
    let mut entity = pending.entity;
    if let Kind::Polyline(polyline) = &mut entity.kind {
        polyline.points = pending.points;
        polyline.bulges = pending.bulges;
    }
    collect(drawing, entity, pending.block.as_ref(), pending.paper, pending.owner);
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
    /// A linear gradient in the model's form (`angle` radians, `dir` 0, `stops`), when the hatch has one.
    pub fill_gradient: Option<Value>,
    /// The model's dash name of the stroke, when the line type has gaps.
    pub dash: Option<String>,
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

/// Where the TV strings of a header-variables section come from: inline in the bit stream before R2007, or the section's
/// UTF-16 string stream from R2007.
enum HeaderText<'a> {
    Inline,
    Stream(super::bits::TextStream<'a>),
}

impl HeaderText<'_> {
    fn next(&mut self, reader: &mut super::bits::BitReader<'_>) -> Result<String> {
        match self {
            HeaderText::Inline => reader.text(),
            HeaderText::Stream(stream) => stream.text(),
        }
    }
}

/// The fields of the header-variables section, in the specification's chapter 9 order, up to CELTSCALE.
fn read_header_fields(reader: &mut super::bits::BitReader<'_>, text: &mut HeaderText<'_>, version: DwgVersion) -> Result<HeaderVariables> {
    let r13_r14 = matches!(version, DwgVersion::R13 | DwgVersion::R14);
    // four unit-conversion ratios (the first is 412148564080.0) and their four names
    for _ in 0..4 {
        let _ = reader.bd()?;
    }
    for _ in 0..4 {
        let _ = text.next(reader)?;
    }
    let _ = reader.bl()?;
    let _ = reader.bl()?;
    if r13_r14 {
        let _ = reader.bs()?;
    }
    if !version.r2004_plus() {
        // the current viewport entity header handle (inline before R2004)
        let _ = reader.handle()?;
    }
    let _ = reader.bit()?; // DIMASO
    let _ = reader.bit()?; // DIMSHO
    if r13_r14 {
        let _ = reader.bit()?; // DIMSAV
    }
    for _ in 0..7 {
        let _ = reader.bit()?; // PLINEGEN, ORTHOMODE, REGENMODE, FILLMODE, QTEXTMODE, PSLTSCALE, LIMCHECK
    }
    if r13_r14 {
        let _ = reader.bit()?; // BLIPMODE
    }
    if version.r2004_plus() {
        let _ = reader.bit()?; // an undocumented bit added in R2004
    }
    for _ in 0..4 {
        let _ = reader.bit()?; // USRTIMER, SKPOLY, ANGDIR, SPLFRAME
    }
    if r13_r14 {
        let _ = reader.bit()?; // ATTREQ
        let _ = reader.bit()?; // ATTDIA
    }
    let _ = reader.bit()?; // MIRRTEXT
    let _ = reader.bit()?; // WORLDVIEW
    if r13_r14 {
        let _ = reader.bit()?; // WIREFRAME
    }
    for _ in 0..3 {
        let _ = reader.bit()?; // TILEMODE, PLIMCHECK, VISRETAIN
    }
    if r13_r14 {
        let _ = reader.bit()?; // DELOBJ
    }
    let _ = reader.bit()?; // DISPSILH
    let _ = reader.bit()?; // PELLIPSE
    let _ = reader.bs()?; // PROXYGRAPHICS
    if r13_r14 {
        let _ = reader.bs()?; // DRAGMODE
    }
    let _ = reader.bs()?; // TREEDEPTH
    let lunits = reader.bs()?;
    let luprec = reader.bs()?;
    let _ = reader.bs()?; // AUNITS
    let _ = reader.bs()?; // AUPREC
    if r13_r14 {
        let _ = reader.bs()?; // OSMODE
    }
    let _ = reader.bs()?; // ATTMODE
    if r13_r14 {
        let _ = reader.bs()?; // COORDS
    }
    let _ = reader.bs()?; // PDMODE
    if r13_r14 {
        let _ = reader.bs()?; // PICKSTYLE
    }
    if version.r2004_plus() {
        for _ in 0..3 {
            let _ = reader.bl()?; // undocumented longs added in R2004
        }
    }
    for _ in 0..5 {
        let _ = reader.bs()?; // USERI1 to USERI5
    }
    let splinesegs = reader.bs()?;
    for _ in 0..13 {
        let _ = reader.bs()?; // SURFU, SURFV, SURFTYPE, SURFTAB1, SURFTAB2, SPLINETYPE, SHADEDGE, SHADEDIF,
                              // UNITMODE, MAXACTVP, ISOLINES, CMLJUST, TEXTQLTY
    }
    let ltscale = reader.bd()?;
    let textsize = reader.bd()?;
    let _ = reader.bd()?; // TRACEWID
    let _ = reader.bd()?; // SKETCHINC
    let _ = reader.bd()?; // FILLETRAD
    let thickness = reader.bd()?;
    let _ = reader.bd()?; // ANGBASE
    let _ = reader.bd()?; // PDSIZE
    let _ = reader.bd()?; // PLINEWID
    for _ in 0..5 {
        let _ = reader.bd()?; // USERR1 to USERR5
    }
    for _ in 0..4 {
        let _ = reader.bd()?; // CHAMFERA to CHAMFERD
    }
    let facetres = reader.bd()?;
    let _ = reader.bd()?; // CMLSCALE
    let celtscale = reader.bd()?;
    Ok(HeaderVariables { splinesegs, ltscale, lunits, luprec, textsize, thickness, celtscale, facetres })
}

/// The header variables of R13 to R2004, whose strings are inline in the framed section data.
fn read_header_variables(data: &[u8], version: DwgVersion) -> Result<HeaderVariables> {
    let mut reader = super::bits::BitReader::new(data);
    read_header_fields(&mut reader, &mut HeaderText::Inline, version)
}

/// The header variables of R2007 and later: the section starts with the RL total size in bits (after an extra 4-byte
/// high half of the section size from R2010) and ends with the UTF-16 string stream and, after that, the handle stream.
/// Only the fields up to CELTSCALE are read, and none of them is a handle.
fn read_header_variables_merged(section: &[u8], version: DwgVersion, maintenance: u8) -> Result<HeaderVariables> {
    // the extra 4-byte high half of the section size is there from R2018 or when an R2010/R2013 maintenance version is above 3
    let extra = matches!(version, DwgVersion::R2018) || (version.r2010_plus() && maintenance > 3);
    let rl_offset = if extra { 24 } else { 20 };
    let total_bits = u32::from_le_bytes(
        section
            .get(rl_offset..rl_offset + 4)
            .ok_or_else(|| crate::Error("DWG: the header variables are cut short".to_string()))?
            .try_into()
            .unwrap(),
    ) as usize;
    let main_start = rl_offset + 4;
    let mut reader = super::bits::BitReader::new(
        section.get(main_start..).ok_or_else(|| crate::Error("DWG: the header variables are cut short".to_string()))?,
    );
    if version.r2013_plus() {
        let _required_versions = reader.bll()?;
    }
    // the text-present flag is the last bit of the RL-sized merged stream, and the 16-bit size before it gives the start
    let flag = rl_offset
        .checked_mul(8)
        .and_then(|bits| bits.checked_add(total_bits.checked_sub(1)?))
        .ok_or_else(|| crate::Error("DWG: the header variables' text stream is cut short".to_string()))?;
    let stream = super::bits::TextStream::at_flag(section, flag)?.ok_or_else(|| crate::Error("DWG: the header variables have no string stream".to_string()))?;
    read_header_fields(&mut reader, &mut HeaderText::Stream(stream), version)
}

/// Read the lines, arcs, circles, light polylines, texts and hatches of a DWG (R13 to R2018).
pub fn read(file: &[u8]) -> Result<Drawing> {
    let maintenance = file.get(11).copied().unwrap_or(0);
    if r2007::is_r2007(file) {
        let package = r2007::load(file)?;
        let objects = package.objects(file)?;
        let class_list = classes_r2007(&objects.classes).unwrap_or_default();
        let mut drawing = parse_objects(&objects.objects, &objects.map, &class_list, DwgVersion::R2007)?;
        if let Ok(Some(section)) = package.section_bytes(file, "AcDb:Header") {
            drawing.header = read_header_variables_merged(&section, DwgVersion::R2007, maintenance).ok();
        }
        return Ok(drawing);
    }
    if r2004::is_r2018(file) {
        let package = r2004::load(file)?;
        let objects = package.objects(file)?;
        let class_list = classes_r2010(&objects.classes).unwrap_or_default();
        let mut drawing = parse_objects(&objects.objects, &objects.map, &class_list, DwgVersion::R2018)?;
        if let Ok(Some(section)) = package.section_bytes(file, "AcDb:Header") {
            drawing.header = read_header_variables_merged(&section, DwgVersion::R2018, maintenance).ok();
        }
        return Ok(drawing);
    }
    if r2004::is_r2013(file) {
        let package = r2004::load(file)?;
        let objects = package.objects(file)?;
        let class_list = classes_r2010(&objects.classes).unwrap_or_default();
        let mut drawing = parse_objects(&objects.objects, &objects.map, &class_list, DwgVersion::R2013)?;
        if let Ok(Some(section)) = package.section_bytes(file, "AcDb:Header") {
            drawing.header = read_header_variables_merged(&section, DwgVersion::R2013, maintenance).ok();
        }
        return Ok(drawing);
    }
    if r2004::is_r2010(file) {
        let package = r2004::load(file)?;
        let objects = package.objects(file)?;
        let class_list = classes_r2010(&objects.classes).unwrap_or_default();
        let mut drawing = parse_objects(&objects.objects, &objects.map, &class_list, DwgVersion::R2010)?;
        if let Ok(Some(section)) = package.section_bytes(file, "AcDb:Header") {
            drawing.header = read_header_variables_merged(&section, DwgVersion::R2010, maintenance).ok();
        }
        return Ok(drawing);
    }
    if r2004::is_r2004(file) {
        let package = r2004::load(file)?;
        let objects = package.objects(file)?;
        let class_list = classes_r2004(&objects.classes).unwrap_or_default();
        let mut drawing = parse_objects(&objects.objects, &objects.map, &class_list, DwgVersion::R2004)?;
        if let Ok(Some(section)) = package.section_bytes(file, "AcDb:Header") {
            if let Ok(data) = super::container::header_variables_data(&section) {
                drawing.header = read_header_variables(data, DwgVersion::R2004).ok();
            }
        }
        return Ok(drawing);
    }
    let header = read_header(file)?;
    let locations = object_map(file, &header)?;
    let class_list = class_section(file, &header).and_then(classes).unwrap_or_default();
    let mut drawing = parse_objects(file, &locations, &class_list, header.version)?;
    if let Ok(data) = header_variables_section(file, &header) {
        drawing.header = read_header_variables(data, header.version).ok();
    }
    Ok(drawing)
}

/// The objects of a drawing, whether they come from an R13-R2000 file or from the AcDbObjects section of an R2004 or R2007 file.
fn parse_objects(file: &[u8], locations: &[ObjectLocation], class_list: &[ClassDefinition], version: DwgVersion) -> Result<Drawing> {
    let class_entities: BTreeSet<i16> = class_list.iter().filter(|class| class.is_entity()).map(|class| class.number).collect();
    let class_number = |name: &str| class_list.iter().find(|class| class.dxf_name.eq_ignore_ascii_case(name)).map(|class| class.number);
    let (light_polyline, hatch) = (class_number("LWPOLYLINE"), class_number("HATCH"));
    let is_entity = |object_type: i16| builtin_entity(object_type) || class_entities.contains(&object_type);
    let mut drawing = Drawing::default();
    // entities are top-level until a BLOCK entity opens a definition, and so on until ENDBLK
    let mut current_block: Option<String> = None;
    let mut pending_polyline: Option<PendingPolyline> = None;
    let mut block_headers = BTreeSet::new();
    let (mut line_types, mut layer_handles) = (BTreeMap::new(), BTreeMap::new());
    for location in locations {
        let Ok((envelope, mut reader)) = read_envelope(file, location.offset, is_entity, version) else { continue };
        let object_type = envelope.object_type;
        let is_polyline = object_type == TYPE_POLYLINE_2D || object_type == TYPE_POLYLINE_3D;
        let is_vertex = object_type == TYPE_VERTEX_2D || object_type == TYPE_VERTEX_3D;
        // a POLYLINE and its VERTEX objects are consecutive; anything else closes it
        if !is_polyline && !is_vertex && object_type != TYPE_SEQEND {
            finish_polyline(&mut pending_polyline, &mut drawing);
        }
        if is_polyline {
            finish_polyline(&mut pending_polyline, &mut drawing);
            let Ok(closed) = read_polyline_closed(&mut reader, object_type) else { continue };
            let Some(fields) = envelope.entity.as_ref() else { continue };
            let layer = entity_layer(&envelope, file, location.offset).unwrap_or(0);
            pending_polyline = Some(PendingPolyline {
                entity: Entity {
                    kind: Kind::Polyline(LightPolyline { closed, points: Vec::new(), bulges: Vec::new() }),
                    layer,
                    colour: fields.color,
                    lineweight: fields.lineweight,
                    rgb: fields.rgb,
                    invisible: fields.invisible != 0,
                    line: line_type(&envelope, file, location.offset),
                },
                points: Vec::new(),
                bulges: Vec::new(),
                block: current_block.clone(),
                paper: fields.mode == PAPER_SPACE,
                owner: entity_owner(&envelope, file, location.offset),
            });
            continue;
        }
        if is_vertex {
            if let Some(pending) = &mut pending_polyline {
                if let Ok((x, y, bulge)) = read_vertex(&mut reader, object_type, version) {
                    pending.points.push((x, y));
                    pending.bulges.push(bulge);
                }
            }
            continue;
        }
        if object_type == TYPE_SEQEND {
            finish_polyline(&mut pending_polyline, &mut drawing);
            continue;
        }
        if envelope.object_type == TYPE_LTYPE && envelope.entity.is_none() {
            // a line type that cannot be read is still one, drawn solid
            line_types.insert(envelope.handle, read_line_type(&mut reader, version).unwrap_or(None));
            continue;
        }
        if envelope.object_type == TYPE_LAYER && envelope.entity.is_none() {
            layer_handles.insert(envelope.handle, object_handles(&envelope, file, location.offset).unwrap_or_default());
            if let Ok(layer) = read_layer(&envelope, &mut reader, version) {
                drawing.layers.insert(layer.handle, layer);
            }
            continue;
        }
        if envelope.object_type == TYPE_BLOCK_HEADER {
            block_headers.insert(envelope.handle);
            if let Ok(header) = read_block_header(&mut reader, version) {
                drawing.headers.insert(envelope.handle, header);
            }
            continue;
        }
        if envelope.object_type == TYPE_BLOCK {
            current_block = read_block_name(&mut reader).ok();
            continue;
        }
        if envelope.object_type == TYPE_ENDBLK {
            current_block = None;
            continue;
        }
        let Some(fields) = envelope.entity.as_ref() else { continue };
        let layer = entity_layer(&envelope, file, location.offset).unwrap_or(0);
        let colour = fields.color;
        let lineweight = fields.lineweight;
        let rgb = fields.rgb;
        let invisible = fields.invisible != 0;
        let paper = fields.mode == PAPER_SPACE;
        let owner = entity_owner(&envelope, file, location.offset);
        let line = line_type(&envelope, file, location.offset);
        if envelope.object_type == TYPE_INSERT || envelope.object_type == TYPE_MINSERT {
            let parsed = if envelope.object_type == TYPE_INSERT { read_insert(&envelope, &mut reader) } else { read_minsert(&envelope, &mut reader) };
            if let Ok(insert) = parsed {
                let mut handles = object_handles(&envelope, file, location.offset).unwrap_or_default();
                if fields.mode == 0 && !handles.is_empty() {
                    handles.remove(0); // the owner is a block header too, and not the one inserted
                }
                let entity = Entity { kind: Kind::Insert(InsertEntity { handles, ..insert }), layer, colour, lineweight, rgb, invisible, line };
                collect(&mut drawing, entity, current_block.as_ref(), paper, owner);
            }
            continue;
        }
        let kind = match envelope.object_type {
            // the block is the last handle of a dimension, after the dimension style
            object_type if TYPE_DIMENSIONS.contains(&object_type) => {
                object_handles(&envelope, file, location.offset).ok().and_then(|handles| handles.last().copied()).map(Kind::Dimension)
            }
            TYPE_LINE | TYPE_ARC | TYPE_CIRCLE => read_primitive(&envelope, &mut reader).ok().flatten().map(Kind::Primitive),
            TYPE_TEXT => read_text(&mut reader, version).ok().map(Kind::Text),
            TYPE_ATTRIB => read_attrib(&mut reader, version).ok().flatten().map(Kind::Text),
            object_type if Some(object_type) == light_polyline => read_light_polyline(&mut reader).ok().map(Kind::Polyline),
            TYPE_MTEXT => read_mtext(&mut reader, version).ok().map(Kind::MText),
            object_type if Some(object_type) == hatch => read_hatch(&mut reader, version).ok().map(Kind::Hatch),
            TYPE_POINT => read_point(&mut reader, version).ok().map(Kind::Point),
            TYPE_SOLID | TYPE_TRACE => read_solid(&mut reader, version).ok().map(Kind::Hatch),
            TYPE_3DFACE => read_3dface(&mut reader, version).ok().map(Kind::Hatch),
            TYPE_LEADER => read_leader(&mut reader).ok().map(Kind::Polyline),
            TYPE_ELLIPSE => read_ellipse(&mut reader).ok().map(Kind::Polyline),
            TYPE_SPLINE => read_spline(&mut reader).ok().flatten().map(Kind::Polyline),
            TYPE_RAY | TYPE_XLINE => read_ray(&mut reader)
                .ok()
                .map(|(start, direction)| Kind::Ray { start, direction, both: envelope.object_type == TYPE_XLINE }),
            _ => None,
        };
        if let Some(kind) = kind {
            let entity = Entity { kind, layer, colour, lineweight, rgb, invisible, line };
            collect(&mut drawing, entity, current_block.as_ref(), paper, owner);
        }
    }
    finish_polyline(&mut pending_polyline, &mut drawing);
    resolve_inserts(&mut drawing, &block_headers);
    resolve_line_types(&mut drawing, &line_types, &layer_handles);
    // a layout's frame and title block do not belong among the model's shapes; a drawing with nothing but those is drawn
    if drawing.entities.is_empty() {
        drawing.entities = std::mem::take(&mut drawing.paper);
    }
    // an INSERT names its block through the block header; the block's entities are flattened into the page here
    drawing.entities = flatten_all(&drawing);
    Ok(drawing)
}

/// Read and fit `file` into a `width` x `height` box.
pub fn read_drawn(file: &[u8], width: f64, height: f64) -> Result<Drawn> {
    Ok(drawn(&read(file)?, width, height))
}

/// The paths and texts of a drawing fitted into a `width` x `height` box (pixels, origin top-left). The drawing keeps its
/// aspect ratio and is centred; a 1 px margin is left free.
pub fn drawn(drawing: &Drawing, width: f64, height: f64) -> Drawn {
    let flattened = flatten_all(drawing);
    let visible: Vec<&Entity> = flattened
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
        let linewidth = line_width(entity, &drawing.layers);
        let first_path = result.paths.len();
        match &entity.kind {
            Kind::Primitive(Primitive::Line { start, end }) => result.paths.push(stroke(
                format!("M {} {} L {} {}", num(fit.x(start.0)), num(fit.y(start.1)), num(fit.x(end.0)), num(fit.y(end.1))),
                colour,
                linewidth,
            )),
            Kind::Primitive(Primitive::Circle { center, radius, .. }) => result.paths.push(stroke(circle(center.0, center.1, *radius, &fit), colour, linewidth)),
            Kind::Primitive(Primitive::Arc { center, radius, start_angle, end_angle, .. }) => result.paths.push(stroke(arc(center.0, center.1, *radius, *start_angle, *end_angle, &fit), colour, linewidth)),
            Kind::Polyline(poly) => result.paths.push(stroke(polyline(poly, &fit), colour, linewidth)),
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
            Kind::Insert(_) | Kind::Dimension(_) => {}
            Kind::Point((x, y)) => {
                let r = 2.0 / fit.scale.max(1e-9);
                let line = |a: (f64, f64), b: (f64, f64)| {
                    format!("M {} {} L {} {}", num(fit.x(a.0)), num(fit.y(a.1)), num(fit.x(b.0)), num(fit.y(b.1)))
                };
                result.paths.push(stroke(line((x - r, y - r), (x + r, y + r)), colour, linewidth));
                result.paths.push(stroke(line((x - r, y + r), (x + r, y - r)), colour, linewidth));
            }
            Kind::Ray { start, direction, both } => {
                if let Some((a, b)) = clip_ray(*start, *direction, *both, min, max) {
                    result.paths.push(stroke(
                        format!("M {} {} L {} {}", num(fit.x(a.0)), num(fit.y(a.1)), num(fit.x(b.0)), num(fit.y(b.1))),
                        colour,
                        linewidth,
                    ));
                }
            }
            Kind::Hatch(hatch) => {
                if hatch.complete {
                    if let Some(d) = hatch_path(hatch, &fit) {
                        let gradient = hatch.gradient.as_ref().and_then(|gradient| gradient_json(gradient, colour));
                        let fill = hatch
                            .gradient
                            .as_ref()
                            .and_then(|gradient| gradient.stops.iter().min_by(|a, b| a.0.total_cmp(&b.0)))
                            .map_or(colour, |(_, colour)| *colour);
                        result.paths.push(Path {
                            d,
                            stroke: None,
                            width: 0.0,
                            fill: Some(fill),
                            // a pattern hatch is approximated by a light fill; a solid or gradient one is its own colour
                            fill_opacity: if hatch.solid || hatch.gradient.is_some() { 1.0 } else { 0.25 },
                            fill_gradient: gradient,
                            dash: None,
                        });
                    }
                }
            }
        }
        let dash = match &entity.line {
            LineType::Dash(dash) => Some(*dash),
            LineType::ByLayer => drawing.layer_dashes.get(&entity.layer).copied(),
            _ => None,
        };
        for path in result.paths[first_path..].iter_mut().filter(|path| path.stroke.is_some()) {
            path.dash = dash.map(str::to_string);
        }
    }
    result
}

/// The paths only, for the geometry tests.
pub fn paths(drawing: &Drawing, width: f64, height: f64) -> Vec<Path> {
    drawn(drawing, width, height).paths
}

/// A block insert's placement: scale, then turn, then move (the block's base point lands on the insertion point).
#[derive(Clone, Copy)]
struct Transform {
    offset: (f64, f64),
    rotation: f64,
    scale: (f64, f64),
}

impl Transform {
    const IDENTITY: Self = Self { offset: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0) };

    fn point(&self, point: (f64, f64)) -> (f64, f64) {
        let (sin, cos) = self.rotation.sin_cos();
        let (x, y) = (point.0 * self.scale.0, point.1 * self.scale.1);
        (self.offset.0 + x * cos - y * sin, self.offset.1 + x * sin + y * cos)
    }

    fn compose(&self, inner: &Self) -> Self {
        Self { offset: self.point(inner.offset), rotation: self.rotation + inner.rotation, scale: (self.scale.0 * inner.scale.0, self.scale.1 * inner.scale.1) }
    }

    /// The scale a radius or a font size takes. A non-uniform insert scale is approximated by the average.
    fn average_scale(&self) -> f64 {
        ((self.scale.0.abs() + self.scale.1.abs()) / 2.0).max(1e-9)
    }
}

fn insert_transform(insert: &InsertEntity, base: (f64, f64)) -> Transform {
    let (sin, cos) = insert.rotation.sin_cos();
    let (x, y) = (base.0 * insert.scale.0, base.1 * insert.scale.1);
    let (turned_x, turned_y) = (x * cos - y * sin, x * sin + y * cos);
    Transform { offset: (insert.insertion.0 - turned_x, insert.insertion.1 - turned_y), rotation: insert.rotation, scale: insert.scale }
}

/// Every entity of the drawing with the block inserts flattened into it, in the order they are drawn.
/// What a member of a block takes from the reference: layer, colour, line weight and line type.
type Inherited = (u64, i16, Option<u8>, LineType);

fn flatten_all(drawing: &Drawing) -> Vec<Entity> {
    let mut out = Vec::new();
    for entity in &drawing.entities {
        flatten_entity(entity, drawing, Transform::IDENTITY, None, 0, &mut out);
    }
    out
}

fn flatten_entity(
    entity: &Entity,
    drawing: &Drawing,
    transform: Transform,
    inherited: Option<Inherited>,
    depth: usize,
    out: &mut Vec<Entity>,
) {
    // a block can name another block; a cycle is left out rather than followed forever, and the nested references of a
    // damaged or hostile file cannot grow the page without end
    if depth > 16 || out.len() >= MAX_ENTITIES {
        return;
    }
    let mut entity = entity.clone();
    // an entity on layer 0 or with colour "by block" takes the insert's layer and colour, as AutoCAD does
    if entity.layer == 0 {
        if let Some((layer, ..)) = inherited {
            entity.layer = layer;
        }
    }
    if entity.colour == 0 {
        if let Some((_, colour, ..)) = inherited {
            entity.colour = colour;
        }
    }
    if entity.lineweight == Some(30) {
        if let Some((_, _, lineweight, _)) = inherited {
            entity.lineweight = lineweight;
        }
    }
    if entity.line == LineType::ByBlock {
        if let Some((.., line)) = &inherited {
            entity.line = line.clone();
        }
    }
    if let Kind::Dimension(block) = entity.kind {
        let inherited = Some((entity.layer, entity.colour, entity.lineweight, entity.line.clone()));
        for member in drawing.owned.get(&block).into_iter().flatten() {
            // the points of a dimension block mark where it was measured; they are not part of the picture
            if !matches!(member.kind, Kind::Point(_)) {
                flatten_entity(member, drawing, transform, inherited.clone(), depth + 1, out);
            }
        }
        return;
    }
    if let Kind::Insert(insert) = &entity.kind {
        let Some(header) = drawing.headers.get(&insert.block) else { return };
        let Some(block) = drawing.owned.get(&insert.block).or_else(|| drawing.blocks.get(&header.name)) else { return };
        let cells = u64::from(insert.columns.max(1)).saturating_mul(u64::from(insert.rows.max(1)));
        // a damaged array count must not explode the page; 64 x 64 cells is already far beyond a drawing's use
        if cells > 4096 {
            return;
        }
        let local = insert_transform(insert, header.base);
        let inherited = Some((entity.layer, entity.colour, entity.lineweight, entity.line.clone()));
        let (sin, cos) = insert.rotation.sin_cos();
        for row in 0..insert.rows.max(1) {
            for column in 0..insert.columns.max(1) {
                // the grid steps along the insert's own axes
                let (x, y) = (f64::from(column) * insert.column_spacing, f64::from(row) * insert.row_spacing);
                let mut cell = local;
                cell.offset.0 += x * cos - y * sin;
                cell.offset.1 += x * sin + y * cos;
                let composed = transform.compose(&cell);
                for member in block {
                    flatten_entity(member, drawing, composed, inherited.clone(), depth + 1, out);
                }
            }
        }
        return;
    }
    entity.kind = transform_kind(&entity.kind, &transform);
    out.push(entity);
}

fn transform_kind(kind: &Kind, transform: &Transform) -> Kind {
    let average = transform.average_scale();
    match kind {
        Kind::Primitive(Primitive::Line { start, end }) => {
            let (sx, sy) = transform.point((start.0, start.1));
            let (ex, ey) = transform.point((end.0, end.1));
            Kind::Primitive(Primitive::Line { start: (sx, sy, start.2), end: (ex, ey, end.2) })
        }
        Kind::Primitive(Primitive::Circle { center, radius, extrusion }) => {
            let (cx, cy) = transform.point((center.0, center.1));
            Kind::Primitive(Primitive::Circle { center: (cx, cy, center.2), radius: radius * average, extrusion: *extrusion })
        }
        Kind::Primitive(Primitive::Arc { center, radius, start_angle, end_angle, extrusion }) => {
            let (cx, cy) = transform.point((center.0, center.1));
            Kind::Primitive(Primitive::Arc {
                center: (cx, cy, center.2),
                radius: radius * average,
                start_angle: start_angle + transform.rotation,
                end_angle: end_angle + transform.rotation,
                extrusion: *extrusion,
            })
        }
        Kind::Polyline(polyline) => Kind::Polyline(LightPolyline {
            closed: polyline.closed,
            points: polyline.points.iter().map(|point| transform.point(*point)).collect(),
            bulges: polyline.bulges.clone(),
        }),
        Kind::Text(text) => {
            let mut text = text.clone();
            text.insertion = transform.point(text.insertion);
            text.alignment = transform.point(text.alignment);
            text.height *= average;
            text.rotation += transform.rotation;
            Kind::Text(text)
        }
        Kind::MText(text) => {
            let mut text = text.clone();
            text.insertion = transform.point(text.insertion);
            text.height *= average;
            text.rect_width *= transform.scale.0;
            Kind::MText(text)
        }
        Kind::Hatch(hatch) => {
            let mut hatch = hatch.clone();
            for boundary in &mut hatch.boundaries {
                for edge in boundary {
                    *edge = match edge {
                        HatchEdge::Line(a, b) => HatchEdge::Line(transform.point(*a), transform.point(*b)),
                        HatchEdge::Arc { center, radius, start, end, ccw } => HatchEdge::Arc {
                            center: transform.point(*center),
                            radius: *radius * average,
                            start: *start + transform.rotation,
                            end: *end + transform.rotation,
                            ccw: *ccw,
                        },
                        HatchEdge::Polyline { points, bulges, closed } => HatchEdge::Polyline {
                            points: points.iter().map(|point| transform.point(*point)).collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        HatchEdge::Curve(points) => HatchEdge::Curve(points.iter().map(|point| transform.point(*point)).collect()),
                        HatchEdge::Unsupported => HatchEdge::Unsupported,
                    };
                }
            }
            Kind::Hatch(hatch)
        }
        Kind::Point(point) => Kind::Point(transform.point(*point)),
        Kind::Ray { start, direction, both } => {
            let (sx, sy) = transform.point(*start);
            let (dx, dy) = transform.point((start.0 + direction.0, start.1 + direction.1));
            Kind::Ray { start: (sx, sy), direction: (dx - sx, dy - sy), both: *both }
        }
        // an INSERT is resolved by the caller; one that reaches here draws nothing
        Kind::Dimension(block) => Kind::Dimension(*block),
        Kind::Insert(_) => Kind::Insert(InsertEntity {
            insertion: (0.0, 0.0),
            scale: (1.0, 1.0),
            rotation: 0.0,
            block: 0,
            handles: Vec::new(),
            columns: 1,
            rows: 1,
            column_spacing: 0.0,
            row_spacing: 0.0,
        }),
    }
}

/// One channel of a colour blended towards white; `amount` 0 leaves it, 1 makes it white.
fn tint_channel(value: u8, amount: f64) -> u8 {
    (f64::from(value) + (255.0 - f64::from(value)) * amount).round() as u8
}

/// A colour blended towards white by a one-colour gradient's tint (DXF group 462).
fn tint(colour: [u8; 3], amount: f64) -> [u8; 3] {
    let amount = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.5 };
    colour.map(|value| tint_channel(value, amount))
}

/// The nine AutoCAD gradient presets and whether the preset inverts its colours (the `INV` names).
#[derive(Clone, Copy, PartialEq)]
enum GradientShape {
    Linear,
    Cylinder,
    Curved,
    Spherical,
    Hemispherical,
}

fn gradient_shape(name: &str) -> Option<(GradientShape, bool)> {
    let upper = name.trim().to_ascii_uppercase();
    Some(match upper.as_str() {
        "" | "LINEAR" => (GradientShape::Linear, false),
        "CYLINDER" => (GradientShape::Cylinder, false),
        "INVCYLINDER" => (GradientShape::Cylinder, true),
        "CURVED" => (GradientShape::Curved, false),
        "INVCURVED" => (GradientShape::Curved, true),
        "SPHERICAL" => (GradientShape::Spherical, false),
        "INVSPHERICAL" => (GradientShape::Spherical, true),
        "HEMISPHERICAL" => (GradientShape::Hemispherical, false),
        "INVHEMISPHERICAL" => (GradientShape::Hemispherical, true),
        _ => return None,
    })
}

/// Reverse the colours of a gradient while keeping its stop positions.
fn reverse_colours(stops: &mut [(f64, [u8; 3])]) {
    let colours: Vec<[u8; 3]> = stops.iter().rev().map(|(_, colour)| *colour).collect();
    for (stop, colour) in stops.iter_mut().zip(colours) {
        stop.1 = colour;
    }
}

/// The radial origin closest to the gradient's screen direction, for a hemispherical gradient. The model has seven
/// radial origins (corners, the centre and the middle of the top and bottom edges); the hemisphere's focus lies on the
/// boundary in the direction of the gradient angle.
fn hemisphere_dir(angle: f64) -> u32 {
    let (sin, cos) = (-angle).sin_cos();
    let origins: [(f64, f64, u32); 6] = [(0.5, 0.0, 4), (0.5, 1.0, 5), (1.0, 0.0, 6), (1.0, 1.0, 1), (0.0, 0.0, 7), (0.0, 1.0, 2)];
    let mut best = (f64::NEG_INFINITY, 3u32);
    for (x, y, dir) in origins {
        let (dx, dy) = (x - 0.5, y - 0.5);
        let length = (dx * dx + dy * dy).sqrt();
        if length < 1e-9 {
            continue;
        }
        let dot = (dx * cos + dy * sin) / length;
        if dot > best.0 {
            best = (dot, dir);
        }
    }
    best.1
}

/// The model's gradient form for a HATCH gradient, when the model can draw it.
///
/// The nine presets map to the closest form the model has. `LINEAR` and `CURVED` are linear (the curved profile is
/// approximated by the linear ramp); `CYLINDER` is a linear gradient that runs from the first colour through the second
/// at mid-way back to the first; `SPHERICAL` is a centred radial gradient; `HEMISPHERICAL` is a radial gradient whose
/// focus is the corner or edge centre nearest the gradient's direction. The `INV` names reverse the colours. A one-colour
/// gradient with fewer than two stored stops gets its missing endpoint by tinting towards white, because the file does
/// not record whether the slider was in its tint (white) or shade (black) half. The DWG stores the angle in radians in the
/// hatch's y-up coordinates; the model's angle is measured clockwise in the screen's y-down coordinates, so the sign flips.
fn gradient_json(gradient: &HatchGradient, fallback: [u8; 3]) -> Option<Value> {
    let (shape, inverted) = gradient_shape(&gradient.name)?;
    let mut stops: Vec<(f64, [u8; 3])> = gradient.stops.iter().copied().filter(|(position, _)| position.is_finite()).collect();
    if stops.len() < 2 {
        if gradient.single_colour == 0 {
            return None;
        }
        let base = stops.first().map_or(fallback, |(_, colour)| *colour);
        stops = vec![(0.0, base), (1.0, tint(base, gradient.tint))];
    }
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (dir, stops) = match shape {
        GradientShape::Cylinder => {
            let first = stops[0].1;
            let last = stops[stops.len() - 1].1;
            let (start, middle) = if inverted { (last, first) } else { (first, last) };
            (0, vec![(0.0, start), (0.5, middle), (1.0, start)])
        }
        GradientShape::Linear | GradientShape::Curved => {
            if inverted {
                reverse_colours(&mut stops);
            }
            (0, stops)
        }
        GradientShape::Spherical => {
            if inverted {
                reverse_colours(&mut stops);
            }
            (3, stops)
        }
        GradientShape::Hemispherical => {
            if inverted {
                reverse_colours(&mut stops);
            }
            (hemisphere_dir(gradient.angle), stops)
        }
    };
    let stops: Vec<Value> = stops
        .iter()
        .map(|(position, colour)| {
            json!({
                "color": format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2]),
                "opacity": 1.0,
                "position": position.clamp(0.0, 1.0),
            })
        })
        .collect();
    Some(json!({
        "angle": -gradient.angle,
        "dir": dir,
        "stops": stops,
        "smooth": true,
        "shift": gradient.shift.clamp(0.0, 1.0),
    }))
}

fn stroke(d: String, colour: [u8; 3], width: f64) -> Path {
    Path { d, stroke: Some(colour), width, fill: None, fill_opacity: 1.0, fill_gradient: None, dash: None }
}

/// The AutoCAD line weight table, in hundredths of a millimetre: index 0..23.
const LINEWEIGHTS: [u8; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// The line width in pixels: the R2000+ line weight (by layer or by block resolved), or the 1 px hairline of R13/R14.
fn line_width(entity: &Entity, layers: &BTreeMap<u64, Layer>) -> f64 {
    let Some(lineweight) = entity.lineweight else { return 1.0 };
    let index = match lineweight {
        // by layer (28 is also seen), by block (resolved to the insert's value while flattening) and default
        28 | 29 => layers.get(&entity.layer).and_then(|layer| layer.lineweight),
        _ => Some(lineweight),
    };
    let hundredths = index
        .filter(|index| (*index as usize) < LINEWEIGHTS.len())
        .map_or(25, |index| LINEWEIGHTS[index as usize]);
    // hundredths of a millimetre at 96 dpi; a zero weight stays a hairline
    (f64::from(hundredths) / 100.0 * 96.0 / 25.4).max(0.05)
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
        Kind::Insert(_) | Kind::Dimension(_) => {}
        Kind::Point(point) => points.push(*point),
        // a ray reaches to the drawing's edge; the edge is known only after the other points are collected
        Kind::Ray { .. } => {}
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
                        HatchEdge::Curve(poly) => points.extend(poly.iter().copied()),
                        HatchEdge::Unsupported => {}
                    }
                }
            }
        }
    }
    points
}

/// The part of a ray inside the drawing's box, or `None` when it misses it. `both` is set for an xline, which runs both
/// ways from its start; a ray runs only forwards.
fn clip_ray(start: (f64, f64), direction: (f64, f64), both: bool, min: (f64, f64), max: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    if direction.0.abs() < 1e-12 && direction.1.abs() < 1e-12 {
        return None;
    }
    let mut enter = if both { f64::NEG_INFINITY } else { 0.0 };
    let mut leave = f64::INFINITY;
    for (point, step, low, high) in [(start.0, direction.0, min.0, max.0), (start.1, direction.1, min.1, max.1)] {
        if step.abs() < 1e-12 {
            if point < low || point > high {
                return None;
            }
        } else {
            let (a, b) = ((low - point) / step, (high - point) / step);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
    }
    if enter > leave || !enter.is_finite() || !leave.is_finite() {
        return None;
    }
    let at = |t: f64| (start.0 + direction.0 * t, start.1 + direction.1 * t);
    Some((at(enter), at(leave)))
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
                HatchEdge::Curve(points) => {
                    if points.len() < 2 {
                        return None;
                    }
                    let mut piece = String::new();
                    if current != Some(points[0]) {
                        piece.push_str(&format!("M {} {}", num(fit.x(points[0].0)), num(fit.y(points[0].1))));
                    }
                    for point in &points[1..] {
                        piece.push_str(&format!(" L {} {}", num(fit.x(point.0)), num(fit.y(point.1))));
                    }
                    current = Some(points[points.len() - 1]);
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
    if let Some(rgb) = entity.rgb {
        return rgb;
    }
    if matches!(entity.colour, 0 | 256) {
        if let Some(rgb) = layer.and_then(|layer| layer.rgb) {
            return rgb;
        }
    }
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

/// BLOCK (specification 20.4.6): the name of the block the following entities belong to.
fn read_block_name(reader: &mut ObjectReader<'_>) -> Result<String> {
    reader.text()
}

/// INSERT (specification 20.4.9), R13/R14 layout: placement and the handle of the block header.
fn read_insert(envelope: &super::ObjectEnvelope, reader: &mut super::BitReader<'_>) -> Result<InsertEntity> {
    let (insertion, scale_x, scale_y, rotation) = if envelope.version.r2000_plus() {
        let insertion = reader.bd3()?;
        let flags = reader.bb()?;
        let (x, y) = match flags {
            0b11 => (1.0, 1.0),
            0b01 => (1.0, reader.dd(1.0)?),
            0b10 => {
                let x = reader.rd()?;
                (x, x)
            }
            _ => {
                let x = reader.rd()?;
                (x, reader.dd(x)?)
            }
        };
        let rotation = reader.bd()?;
        let _extrusion = reader.bd3()?;
        let _has_attribs = reader.bit()?;
        (insertion, x, y, rotation)
    } else {
        let insertion = reader.bd3()?;
        let x = reader.bd()?;
        let y = reader.bd()?;
        let _z = reader.bd()?;
        let rotation = reader.bd()?;
        let _extrusion = reader.bd3()?;
        let _has_attribs = reader.bit()?;
        (insertion, x, y, rotation)
    };
    reader.skip_to(envelope.data_start + envelope.data_bits as usize)?;
    let (code, value) = reader.handle()?;
    let block = absolute_handle(envelope.handle, code, value).ok_or_else(|| crate::Error("DWG: an insert without a block header".to_string()))?;
    Ok(InsertEntity { insertion: (insertion.0, insertion.1), scale: (scale_x, scale_y), rotation, block, handles: Vec::new(), columns: 1, rows: 1, column_spacing: 0.0, row_spacing: 0.0 })
}

/// MINSERT (specification 20.4.10), R13/R14 layout: an INSERT repeated in a grid of columns and rows.
fn read_minsert(envelope: &super::ObjectEnvelope, reader: &mut super::BitReader<'_>) -> Result<InsertEntity> {
    let (insertion, scale_x, scale_y, rotation) = if envelope.version.r2000_plus() {
        let insertion = reader.bd3()?;
        let flags = reader.bb()?;
        let (x, y) = match flags {
            0b11 => (1.0, 1.0),
            0b01 => (1.0, reader.dd(1.0)?),
            0b10 => {
                let x = reader.rd()?;
                (x, x)
            }
            _ => {
                let x = reader.rd()?;
                (x, reader.dd(x)?)
            }
        };
        let rotation = reader.bd()?;
        let _extrusion = reader.bd3()?;
        let _has_attribs = reader.bit()?;
        (insertion, x, y, rotation)
    } else {
        let insertion = reader.bd3()?;
        let x = reader.bd()?;
        let y = reader.bd()?;
        let _z = reader.bd()?;
        let rotation = reader.bd()?;
        let _extrusion = reader.bd3()?;
        let _has_attribs = reader.bit()?;
        (insertion, x, y, rotation)
    };
    let columns = reader.bs()?.max(0) as u32;
    let rows = reader.bs()?.max(0) as u32;
    let column_spacing = reader.bd()?;
    let row_spacing = reader.bd()?;
    reader.skip_to(envelope.data_start + envelope.data_bits as usize)?;
    let (code, value) = reader.handle()?;
    let block = absolute_handle(envelope.handle, code, value).ok_or_else(|| crate::Error("DWG: an insert without a block header".to_string()))?;
    Ok(InsertEntity {
        insertion: (insertion.0, insertion.1),
        scale: (scale_x, scale_y),
        rotation,
        block,
        handles: Vec::new(),
        columns: columns.max(1),
        rows: rows.max(1),
        column_spacing,
        row_spacing,
    })
}

/// ATTRIB (specification 20.4.4), R13/R14 layout: the common TEXT data, then the tag, the field length and the flags.
/// `None` for an invisible attribute (flags bit 1).
fn read_attrib(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Option<TextEntity>> {
    let text = read_text(reader, version)?;
    let _tag = reader.text()?;
    let _field_length = reader.bs()?;
    let flags = reader.rc()?;
    if flags & 1 != 0 {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

/// BLOCK HEADER (specification 20.4.52), R13/R14 layout: the name and base point, before the handle references.
fn read_block_header(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<BlockRef> {
    let name = reader.text()?;
    // R2007 folded the two flag bits around the xref index into it
    if !version.r2007_plus() {
        let _64_flag = reader.bit()?;
    }
    let _xref_index = reader.bs()?;
    if !version.r2007_plus() {
        let _xdep = reader.bit()?;
    }
    let _anonymous = reader.bit()?;
    let _hasatts = reader.bit()?;
    let is_xref = reader.bit()?;
    let overlaid = reader.bit()?;
    if version.r2000_plus() {
        let _loaded = reader.bit()?;
    }
    if version.r2004_plus() && !is_xref && !overlaid {
        let _owned_count = reader.bl()?;
    }
    let base = reader.bd3()?;
    let _xref_name = reader.text()?;
    Ok(BlockRef { name, base: (base.0, base.1) })
}

/// LEADER (specification 20.4.47): the vertices of its line. The arrowhead comes from the dimension style and is not drawn.
fn read_leader(reader: &mut ObjectReader<'_>) -> Result<LightPolyline> {
    let _unknown = reader.bit()?;
    let _annotation_type = reader.bs()?;
    let _path_type = reader.bs()?;
    let count = reader.bl()?;
    // far more than a leader has, so that a damaged count cannot reserve the memory of the machine
    if !(2..=4096).contains(&count) {
        return Err(crate::Error("DWG: a leader with an unlikely number of points".to_string()));
    }
    let mut points = Vec::new();
    for _ in 0..count {
        let point = reader.bd3()?;
        points.push((point.0, point.1));
    }
    let bulges = vec![0.0; points.len()];
    Ok(LightPolyline { closed: false, points, bulges })
}

/// TEXT (specification 20.4.3), R13/R14 and R2000+ layouts.
fn read_text(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<TextEntity> {
    if version.r2000_plus() {
        // a byte of flags says which of the optional fields are present
        let flags = reader.rc()?;
        let _elevation = if flags & 0x01 == 0 { reader.rd()? } else { 0.0 };
        let insertion = reader.rd2()?;
        let alignment = if flags & 0x02 == 0 {
            (reader.dd(insertion.0)?, reader.dd(insertion.1)?)
        } else {
            insertion
        };
        let _extrusion = super::objects::extrusion(reader, version)?;
        let _thickness = thickness(reader, version)?;
        let _oblique = if flags & 0x04 == 0 { reader.rd()? } else { 0.0 };
        let rotation = if flags & 0x08 == 0 { reader.rd()? } else { 0.0 };
        let height = reader.rd()?;
        let width_factor = if flags & 0x10 == 0 { reader.rd()? } else { 1.0 };
        let text = reader.text()?;
        let _generation = if flags & 0x20 == 0 { reader.bs()? } else { 0 };
        let h_align = if flags & 0x40 == 0 { reader.bs()? } else { 0 };
        let v_align = if flags & 0x80 == 0 { reader.bs()? } else { 0 };
        return Ok(TextEntity { insertion, alignment, height, rotation, width_factor, text, h_align, v_align });
    }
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

/// BT: a BD in R13/R14, a bit followed optionally by a BD in R2000+ (specification 2.10).
fn thickness(reader: &mut super::BitReader<'_>, version: DwgVersion) -> Result<f64> {
    if version.r2000_plus() && reader.bit()? {
        Ok(0.0)
    } else {
        reader.bd()
    }
}

/// MTEXT (specification 20.4.46), R13/R14 layout (the fields before the style handle).
fn read_mtext(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<MTextEntity> {
    let insertion = reader.bd3()?;
    let _extrusion = reader.bd3()?;
    let _x_axis = reader.bd3()?;
    let rect_width = reader.bd()?;
    if version.r2007_plus() {
        // R2007+ adds a reference rectangle height before the text height
        let _rect_height = reader.bd()?;
    }
    let height = reader.bd()?;
    let attachment = reader.bs()?;
    let _drawing_direction = reader.bs()?;
    let _extents_height = reader.bd()?;
    let _extents_width = reader.bd()?;
    let text = reader.text()?;
    Ok(MTextEntity { insertion: (insertion.0, insertion.1), rect_width, height, attachment, text })
}

/// HATCH (specification 20.4.75), the common part of the R13/R14 layout (no R2004 gradient fields).
fn read_hatch(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Hatch> {
    // the R2004+ gradient description comes before the common hatch data
    let mut gradient = None;
    if version.r2004_plus() {
        let is_gradient = reader.bl()?;
        let _reserved = reader.bl()?;
        let angle = reader.bd()?;
        let shift = reader.bd()?; // DXF group 461
        let single_colour = reader.bl()?;
        let tint = reader.bd()?; // DXF group 462; only a one-colour gradient has one

        let colours = reader.bl()?.max(0);
        let mut stops = Vec::new();
        for _ in 0..colours {
            let position = reader.bd()?;
            let _colour_index = reader.bs()?;
            let rgb = reader.bl()? as u32;
            stops.push((position, [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]));
            let _ignored = reader.rc()?;
        }
        let name = reader.text()?;
        // AutoCAD leaves gradient settings in a hatch that is not a gradient; the flag decides, the rest is stale data.
        if is_gradient != 0 {
            gradient = Some(HatchGradient { angle, single_colour, tint, shift, stops, name });
        }
    }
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
                        // elliptical arc: centre, major axis endpoint, minor/major ratio, parameter range, direction
                        let center = reader.rd2()?;
                        let major_end = reader.rd2()?;
                        let ratio = reader.bd()?.clamp(1e-9, 1.0);
                        let start = reader.bd()?;
                        let end = reader.bd()?;
                        let ccw = reader.bit()?;
                        let major = (major_end.0 - center.0, major_end.1 - center.1);
                        if major.0.hypot(major.1) < 1e-9 {
                            edges.push(HatchEdge::Unsupported);
                            complete = false;
                        } else {
                            let minor = (-major.1 * ratio, major.0 * ratio);
                            let mut sweep = end - start;
                            if ccw {
                                while sweep <= 0.0 {
                                    sweep += TAU;
                                }
                            } else {
                                while sweep >= 0.0 {
                                    sweep -= TAU;
                                }
                            }
                            let segments = 64;
                            let points = (0..=segments)
                                .map(|index| {
                                    let parameter = start + sweep * f64::from(index) / f64::from(segments);
                                    let (sin, cos) = parameter.sin_cos();
                                    (center.0 + major.0 * cos + minor.0 * sin, center.1 + major.1 * cos + minor.1 * sin)
                                })
                                .collect();
                            edges.push(HatchEdge::Curve(points));
                        }
                    }
                    4 => {
                        // spline: degree, flags, knots, control points and, when rational, their weights
                        let degree = reader.bl()?;
                        let rational = reader.bit()?;
                        let _periodic = reader.bit()?;
                        let knot_count = reader.bl()?.max(0) as usize;
                        let control_count = reader.bl()?.max(0) as usize;
                        let unsupported = degree < 0
                            || knot_count > reader.remaining() / 8
                            || control_count > reader.remaining() / 4;
                        if unsupported {
                            edges.push(HatchEdge::Unsupported);
                            complete = false;
                        } else {
                            let degree = degree as usize;
                            let mut knots = Vec::with_capacity(knot_count);
                            for _ in 0..knot_count {
                                knots.push(reader.bd()?);
                            }
                            let mut controls = Vec::with_capacity(control_count);
                            for _ in 0..control_count {
                                let point = reader.rd2()?;
                                let weight = if rational { reader.bd()? } else { 1.0 };
                                controls.push((point.0, point.1, weight));
                            }
                            let points = if degree == 0 || controls.len() < degree + 1 || knots.len() < controls.len() + degree + 1 {
                                None
                            } else {
                                let (first, last) = (knots[degree], knots[controls.len()]);
                                (last > first).then(|| {
                                    let segments = 64;
                                    (0..=segments)
                                        .filter_map(|index| {
                                            let parameter = first + (last - first) * f64::from(index) / f64::from(segments);
                                            de_boor(&knots, &controls, degree, parameter)
                                        })
                                        .collect::<Vec<_>>()
                                })
                            };
                            match points.filter(|points| points.len() >= 2) {
                                Some(points) => edges.push(HatchEdge::Curve(points)),
                                None => {
                                    edges.push(HatchEdge::Unsupported);
                                    complete = false;
                                }
                            }
                        }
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
            return Ok(Hatch { boundaries: Vec::new(), solid, gradient, complete: false });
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
    Ok(Hatch { boundaries, solid, gradient, complete: true })
}

/// POLYLINE (chapter 20.4): the closed flag; its vertices follow as separate objects.
fn read_polyline_closed(reader: &mut ObjectReader<'_>, object_type: i16) -> Result<bool> {
    if object_type == TYPE_POLYLINE_3D {
        let _spline_flags = reader.rc()?;
        Ok(reader.rc()? & 1 != 0)
    } else {
        Ok(reader.bs()? & 1 != 0)
    }
}

/// A VERTEX of a polyline: the point and its bulge (the tangent of a quarter of the arc's angle).
fn read_vertex(reader: &mut ObjectReader<'_>, object_type: i16, version: DwgVersion) -> Result<(f64, f64, f64)> {
    let _flags = reader.rc()?;
    let point = reader.bd3()?;
    if object_type == TYPE_VERTEX_3D {
        return Ok((point.0, point.1, 0.0));
    }
    let width = reader.bd()?;
    if width >= 0.0 {
        let _end_width = reader.bd()?;
    }
    let bulge = reader.bd()?;
    if version.r2010_plus() {
        let _id = reader.bl()?;
    }
    let _tangent = reader.bd()?;
    Ok((point.0, point.1, bulge))
}

/// POINT (chapter 20.4): a location, thickness, extrusion and rotation.
fn read_point(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<(f64, f64)> {
    let location = reader.bd3()?;
    let _thickness = thickness(reader, version)?;
    let _extrusion = super::objects::extrusion(reader, version)?;
    let _rotation = reader.bd()?;
    Ok((location.0, location.1))
}

/// A filled polygon from its corners, drawn as a solid hatch.
fn filled(points: Vec<(f64, f64)>) -> Hatch {
    Hatch { boundaries: vec![vec![HatchEdge::Polyline { points, bulges: Vec::new(), closed: true }]], solid: true, gradient: None, complete: true }
}

/// SOLID and TRACE (chapter 20.4): four 2D corners, in the file's 1-2-4-3 order.
fn read_solid(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Hatch> {
    let _thickness = thickness(reader, version)?;
    let _elevation = reader.bd()?;
    let first = reader.rd2()?;
    let second = reader.rd2()?;
    let third = reader.rd2()?;
    let fourth = reader.rd2()?;
    let _extrusion = super::objects::extrusion(reader, version)?;
    let mut points = vec![first, second, fourth, third];
    if points.last() == points.get(2) {
        points.pop();
    }
    Ok(filled(points))
}

/// 3DFACE (chapter 20.4): four corners, the fourth often repeating the third for a triangle.
fn read_3dface(reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Hatch> {
    let (first, second, third, fourth) = if version.r2000_plus() {
        let _no_flags = reader.bit()?;
        let z_zero = reader.bit()?;
        let x = reader.rd()?;
        let y = reader.rd()?;
        let z = if z_zero { 0.0 } else { reader.rd()? };
        let first = (x, y, z);
        let second = (reader.dd(first.0)?, reader.dd(first.1)?, reader.dd(first.2)?);
        let third = (reader.dd(second.0)?, reader.dd(second.1)?, reader.dd(second.2)?);
        let fourth = (reader.dd(third.0)?, reader.dd(third.1)?, reader.dd(third.2)?);
        let _flags = if _no_flags { 0 } else { reader.bs()? };
        (first, second, third, fourth)
    } else {
        let first = reader.bd3()?;
        let second = reader.bd3()?;
        let third = reader.bd3()?;
        let fourth = reader.bd3()?;
        let _flags = reader.bs()?;
        (first, second, third, fourth)
    };
    let mut points = vec![(first.0, first.1), (second.0, second.1), (third.0, third.1), (fourth.0, fourth.1)];
    if points.last() == points.get(2) {
        points.pop();
    }
    Ok(filled(points))
}

/// ELLIPSE (chapter 20.4): the centre, the semi-major axis vector, the axis ratio and the parameter range.
/// The curve is sampled into a polyline.
fn read_ellipse(reader: &mut ObjectReader<'_>) -> Result<LightPolyline> {
    let center = reader.bd3()?;
    let major = reader.bd3()?;
    let _extrusion = reader.bd3()?;
    let ratio = reader.bd()?.clamp(1e-9, 1.0);
    let start = reader.bd()?;
    let mut end = reader.bd()?;
    if end <= start {
        end += TAU;
    }
    let full = end - start >= TAU - 1e-9;
    let minor = (-major.1 * ratio, major.0 * ratio);
    let segments = 64;
    let points = (0..=segments)
        .map(|index| {
            let parameter = start + (end - start) * f64::from(index) / f64::from(segments);
            let (sin, cos) = parameter.sin_cos();
            (center.0 + major.0 * cos + minor.0 * sin, center.1 + major.1 * cos + minor.1 * sin)
        })
        .collect();
    Ok(LightPolyline { closed: full, points, bulges: Vec::new() })
}

/// One de Boor evaluation of a rational B-spline (the control points carry an optional weight).
fn de_boor(knots: &[f64], controls: &[(f64, f64, f64)], degree: usize, parameter: f64) -> Option<(f64, f64)> {
    let count = controls.len();
    if degree == 0 || count < degree + 1 || knots.len() < count + degree + 1 {
        return None;
    }
    let mut span = degree;
    while span < count && parameter >= knots[span + 1] {
        span += 1;
    }
    if span >= count {
        span = count - 1;
    }
    let mut points: Vec<(f64, f64, f64)> = (0..=degree)
        .map(|index| {
            let control = controls[span - degree + index];
            (control.0 * control.2, control.1 * control.2, control.2)
        })
        .collect();
    for round in 1..=degree {
        for index in (round..=degree).rev() {
            let at = span - degree + index;
            let denominator = knots[at + degree + 1 - round] - knots[at];
            let alpha = if denominator.abs() < 1e-12 { 0.0 } else { (parameter - knots[at]) / denominator };
            let lower = points[index - 1];
            let upper = points[index];
            points[index] = (
                (1.0 - alpha) * lower.0 + alpha * upper.0,
                (1.0 - alpha) * lower.1 + alpha * upper.1,
                (1.0 - alpha) * lower.2 + alpha * upper.2,
            );
        }
    }
    let (x, y, weight) = points[degree];
    if weight.abs() < 1e-12 {
        None
    } else {
        Some((x / weight, y / weight))
    }
}

/// SPLINE (chapter 20.4): the control points, knots and weights, or the fit points. The curve is sampled into a
/// polyline; fit points are joined as they are stored.
fn read_spline(reader: &mut ObjectReader<'_>) -> Result<Option<LightPolyline>> {
    let scenario = reader.bl()?;
    let degree = reader.bl()?;
    if degree < 0 {
        return Ok(None);
    }
    let degree = degree as usize;
    match scenario {
        1 => {
            let _rational = reader.bit()?;
            let closed = reader.bit()?;
            let _periodic = reader.bit()?;
            let _knot_tolerance = reader.bd()?;
            let _control_tolerance = reader.bd()?;
            let knot_count = reader.bl()?.max(0) as usize;
            let control_count = reader.bl()?.max(0) as usize;
            let weight_flag = reader.bit()?;
            if knot_count > reader.remaining() / 8 || control_count > reader.remaining() / 4 {
                return Ok(None);
            }
            let mut knots = Vec::with_capacity(knot_count);
            for _ in 0..knot_count {
                knots.push(reader.bd()?);
            }
            let mut controls = Vec::with_capacity(control_count);
            for _ in 0..control_count {
                let point = reader.bd3()?;
                let weight = if weight_flag { reader.bd()? } else { 1.0 };
                controls.push((point.0, point.1, weight));
            }
            if controls.len() < degree + 1 || knots.len() < controls.len() + degree + 1 {
                return Ok(Some(LightPolyline { closed, points: controls.iter().map(|control| (control.0, control.1)).collect(), bulges: Vec::new() }));
            }
            let (first, last) = (knots[degree], knots[controls.len()]);
            if last <= first {
                return Ok(None);
            }
            let segments = 64;
            let points = (0..=segments)
                .filter_map(|index| {
                    let parameter = first + (last - first) * f64::from(index) / f64::from(segments);
                    de_boor(&knots, &controls, degree, parameter)
                })
                .collect::<Vec<_>>();
            Ok(Some(LightPolyline { closed, points, bulges: Vec::new() }))
        }
        2 => {
            let _fit_tolerance = reader.bd()?;
            let _start_tangent = reader.bd3()?;
            let _end_tangent = reader.bd3()?;
            let fit_count = reader.bl()?.max(0) as usize;
            if fit_count > reader.remaining() / 8 {
                return Ok(None);
            }
            let mut points = Vec::with_capacity(fit_count);
            for _ in 0..fit_count {
                let point = reader.bd3()?;
                points.push((point.0, point.1));
            }
            Ok((points.len() >= 2).then_some(LightPolyline { closed: false, points, bulges: Vec::new() }))
        }
        _ => Ok(None),
    }
}

/// RAY and XLINE (chapter 20.4): a start and a direction; the direction runs both ways for an xline.
fn read_ray(reader: &mut ObjectReader<'_>) -> Result<((f64, f64), (f64, f64))> {
    let start = reader.bd3()?;
    let direction = reader.bd3()?;
    Ok(((start.0, start.1), (direction.0, direction.1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dwg::DwgVersion;

    fn layer(handle: u64, color: i16) -> Layer {
        Layer { handle, name: String::new(), frozen: false, locked: false, color, lineweight: None, rgb: None }
    }

    fn line(start: (f64, f64, f64), end: (f64, f64, f64)) -> Entity {
        Entity { kind: Kind::Primitive(Primitive::Line { start, end }), layer: 1, colour: 256, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }
    }

    #[test]
    fn a_line_is_fitted_into_the_box_without_its_aspect_ratio_changing() {
        let drawing = Drawing { entities: vec![line((0.0, 0.0, 0.0), (10.0, 0.0, 0.0))], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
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
        let circle = Entity { kind: Kind::Primitive(Primitive::Circle { center: (5.0, 5.0, 0.0), radius: 2.0, extrusion: (0.0, 0.0, 1.0) }), layer: 1, colour: 1, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer };
        let arc = Entity { kind: Kind::Primitive(Primitive::Arc { center: (5.0, 5.0, 0.0), radius: 3.0, start_angle: 0.0, end_angle: PI / 2.0, extrusion: (0.0, 0.0, 1.0) }), layer: 1, colour: 2, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer };
        let drawing = Drawing { entities: vec![circle, arc], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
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
            ..Default::default()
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
            gradient: None,
            complete: true,
        };
        let drawing = Drawing { entities: vec![Entity { kind: Kind::Hatch(hatch), layer: 1, colour: 3, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
        let paths = paths(&drawing, 100.0, 100.0);
        assert_eq!(paths.len(), 1);
        assert!(paths[0].d.starts_with('M') && paths[0].d.ends_with(" Z"), "{}", paths[0].d);
        assert_eq!(paths[0].fill, Some([0, 255, 0]));
        assert_eq!(paths[0].fill_opacity, 1.0);
        assert_eq!(paths[0].stroke, None);
    }

    fn square_hatch(gradient: HatchGradient) -> Hatch {
        Hatch {
            boundaries: vec![vec![HatchEdge::Polyline { points: vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)], bulges: Vec::new(), closed: true }]],
            solid: true,
            gradient: Some(gradient),
            complete: true,
        }
    }

    fn hatch_paths(hatch: Hatch) -> Vec<Path> {
        let drawing = Drawing { entities: vec![Entity { kind: Kind::Hatch(hatch), layer: 1, colour: 3, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
        paths(&drawing, 100.0, 100.0)
    }

    fn gradient_stops(paths: &[Path]) -> Vec<(String, f64)> {
        let gradient = paths[0].fill_gradient.as_ref().expect("a gradient");
        gradient["stops"].as_array().expect("stops").iter().map(|stop| (stop["color"].as_str().unwrap().to_string(), stop["position"].as_f64().unwrap())).collect()
    }

    #[test]
    fn a_linear_two_colour_gradient_hatch_draws_as_a_gradient() {
        let paths = hatch_paths(square_hatch(HatchGradient {
            angle: std::f64::consts::FRAC_PI_6,
            single_colour: 0,
            tint: 0.0,
            shift: 0.25,
            stops: vec![(1.0, [0x44, 0x55, 0x66]), (0.0, [0x11, 0x22, 0x33])],
            name: "LINEAR".to_string(),
        }));
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].fill, Some([0x11, 0x22, 0x33]), "the first stop is the fallback colour");
        let gradient = paths[0].fill_gradient.as_ref().expect("a gradient");
        assert_eq!(gradient["dir"], 0);
        assert_eq!(gradient["shift"].as_f64(), Some(0.25), "the shift reaches the model");
        assert_eq!(gradient["angle"], -std::f64::consts::FRAC_PI_6, "the y flip turns the drawing's angle around");
        let stops = gradient["stops"].as_array().expect("stops");
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0]["color"], "#112233");
        assert_eq!(stops[0]["position"], 0.0);
        assert_eq!(stops[1]["color"], "#445566");
        assert_eq!(stops[1]["position"], 1.0);
    }

    #[test]
    fn a_one_colour_gradient_draws_its_stored_stops_or_a_tinted_endpoint() {
        let stops = |paths: &[Path]| {
            let gradient = paths[0].fill_gradient.as_ref().expect("a gradient");
            gradient["stops"].as_array().expect("stops").iter().map(|stop| (stop["color"].as_str().unwrap().to_string(), stop["position"].as_f64().unwrap())).collect::<Vec<_>>()
        };
        // AutoCAD stored both ends of this one-colour gradient: draw them as they are.
        let two = hatch_paths(square_hatch(HatchGradient {
            angle: 0.0,
            single_colour: 1,
            tint: 0.9,
            shift: 0.0,
            stops: vec![(0.0, [0x11, 0x22, 0x33]), (1.0, [0x44, 0x55, 0x66])],
            name: "LINEAR".to_string(),
        }));
        assert_eq!(stops(&two), vec![("#112233".to_string(), 0.0), ("#445566".to_string(), 1.0)]);
        // One stored end only: the other is the colour tinted towards white by group 462.
        let one = hatch_paths(square_hatch(HatchGradient {
            angle: 0.0,
            single_colour: 1,
            tint: 0.25,
            shift: 0.0,
            stops: vec![(0.0, [0x11, 0x22, 0x33])],
            name: "LINEAR".to_string(),
        }));
        assert_eq!(stops(&one), vec![("#112233".to_string(), 0.0), ("#4d5966".to_string(), 1.0)]);
        // No stored end at all: the hatch's own colour is the start, tinted towards white.
        let none = hatch_paths(square_hatch(HatchGradient {
            angle: 0.0,
            single_colour: 1,
            tint: 0.5,
            shift: 0.0,
            stops: Vec::new(),
            name: "LINEAR".to_string(),
        }));
        assert_eq!(none[0].fill, Some([0, 255, 0]), "the hatch's colour is the fallback");
        assert_eq!(stops(&none), vec![("#00ff00".to_string(), 0.0), ("#80ff80".to_string(), 1.0)]);
    }

    fn two_colour(name: &str, angle: f64) -> Vec<Path> {
        hatch_paths(square_hatch(HatchGradient {
            angle,
            single_colour: 0,
            tint: 0.0,
            shift: 0.0,
            stops: vec![(0.0, [0x11, 0x22, 0x33]), (1.0, [0x44, 0x55, 0x66])],
            name: name.to_string(),
        }))
    }

    #[test]
    fn a_spherical_gradient_maps_to_a_centred_radial() {
        let paths = two_colour("SPHERICAL", 0.0);
        let gradient = paths[0].fill_gradient.as_ref().expect("a gradient");
        assert_eq!(gradient["dir"], 3, "a sphere radiates from the centre");
        assert_eq!(gradient_stops(&paths), vec![("#112233".to_string(), 0.0), ("#445566".to_string(), 1.0)]);
    }

    #[test]
    fn a_cylinder_gradient_runs_from_its_colour_through_the_other_and_back() {
        let paths = two_colour("CYLINDER", 0.0);
        let gradient = paths[0].fill_gradient.as_ref().expect("a gradient");
        assert_eq!(gradient["dir"], 0);
        assert_eq!(
            gradient_stops(&paths),
            vec![("#112233".to_string(), 0.0), ("#445566".to_string(), 0.5), ("#112233".to_string(), 1.0)]
        );
        let inverted = two_colour("INVCYLINDER", 0.0);
        assert_eq!(
            gradient_stops(&inverted),
            vec![("#445566".to_string(), 0.0), ("#112233".to_string(), 0.5), ("#445566".to_string(), 1.0)]
        );
    }

    #[test]
    fn an_inverted_gradient_reverses_its_colours() {
        let paths = two_colour("INVSPHERICAL", 0.0);
        assert_eq!(paths[0].fill_gradient.as_ref().expect("a gradient")["dir"], 3);
        assert_eq!(gradient_stops(&paths), vec![("#445566".to_string(), 0.0), ("#112233".to_string(), 1.0)]);
        let curved = two_colour("CURVED", 0.0);
        assert_eq!(curved[0].fill_gradient.as_ref().expect("a gradient")["dir"], 0);
        let inverse = two_colour("INVCURVED", 0.0);
        assert_eq!(gradient_stops(&inverse), vec![("#445566".to_string(), 0.0), ("#112233".to_string(), 1.0)]);
    }

    #[test]
    fn a_hemispherical_gradient_focuses_with_the_angle() {
        let down = two_colour("HEMISPHERICAL", -std::f64::consts::FRAC_PI_2);
        assert_eq!(down[0].fill_gradient.as_ref().expect("a gradient")["dir"], 5, "the screen direction is down");
        let up = two_colour("HEMISPHERICAL", std::f64::consts::FRAC_PI_2);
        assert_eq!(up[0].fill_gradient.as_ref().expect("a gradient")["dir"], 4, "the screen direction is up");
        let inverted = two_colour("INVHEMISPHERICAL", -std::f64::consts::FRAC_PI_2);
        assert_eq!(gradient_stops(&inverted), vec![("#445566".to_string(), 0.0), ("#112233".to_string(), 1.0)]);
    }

    #[test]
    fn an_unknown_gradient_preset_stays_a_solid_fill_of_its_first_colour() {
        let paths = two_colour("FOURIER", 0.0);
        assert_eq!(paths[0].fill_gradient, None, "an unknown preset is not guessed");
        assert_eq!(paths[0].fill, Some([0x11, 0x22, 0x33]));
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
        let drawing = Drawing { entities: vec![Entity { kind: Kind::Text(text), layer: 1, colour: 2, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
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
        let (envelope, mut reader) = read_envelope(TEXT, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, TYPE_TEXT);
        let text = read_text(&mut reader, DwgVersion::R14).expect("text");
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

        fn rd(&mut self, value: f64) {
            for byte in value.to_le_bytes() {
                self.rc(byte);
            }
        }

        fn dd(&mut self, value: f64) {
            self.bb(3); // a full raw double follows
            self.rd(value);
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

        /// A TV string of an R2007 string stream: UTF-16 code units.
        fn text_utf16(&mut self, text: &str) {
            let units: Vec<u16> = text.encode_utf16().collect();
            self.bs(units.len() as i16);
            for unit in units {
                self.rs(unit);
            }
        }

        /// Patch a raw long (little-endian bytes, each MSB first, like `rl`).
        fn patch_rl(&mut self, at: usize, value: u32) {
            for (index, byte) in value.to_le_bytes().iter().enumerate() {
                for bit in 0..8 {
                    self.bits[at + index * 8 + bit] = (byte >> (7 - bit)) & 1 == 1;
                }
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
    fn packed(fields: Writer) -> Vec<u8> {
        let body = fields.bytes();
        let mut full = vec![(body.len() & 0xFF) as u8, ((body.len() >> 8) & 0xFF) as u8];
        full.extend(body);
        let check = super::super::crc16(0xC0C1, &full);
        full.extend(check.to_le_bytes());
        full
    }

    /// An entity object with its envelope, data and the handle references that follow it.
    fn object_with_handles(object_type: i16, data: impl FnOnce(&mut Writer), handles: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut fields = Writer::new();
        data(&mut fields);
        let mut body = Writer::new();
        body.bs(object_type);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        let data_bits_at = body.bits.len();
        body.rl(0); // the object data size, patched below
        body.bb(2); // mode
        body.bl(0); // reactors
        body.bit(false); // linetype by layer
        body.bit(false); // links
        body.bs(7); // colour
        body.bd(0.0); // linetype scale
        body.bs(0); // invisible
        body.bits.extend(fields.bits.iter().copied());
        let data_bits = body.bits.len() as u32;
        body.patch_rl(data_bits_at, data_bits);
        handles(&mut body);
        packed(body)
    }

    fn object(object_type: i16, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        object_with_handles(object_type, data, |_| {})
    }

    /// A POINT entity of R13/R14 written in the given space (the entity mode).
    fn point_in_space(mode: u8, x: f64) -> Vec<u8> {
        let mut body = Writer::new();
        body.bs(TYPE_POINT);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        let data_bits_at = body.bits.len();
        body.rl(0);
        body.bb(mode);
        body.bl(0); // reactors
        body.bit(false); // linetype by layer
        body.bit(false); // links
        body.bs(7); // colour
        body.bd(0.0); // linetype scale
        body.bs(0); // invisible
        body.bd3(x, 0.0, 0.0);
        body.bd(0.0); // thickness
        body.bd3(0.0, 0.0, 1.0);
        body.bd(0.0); // rotation
        let data_bits = body.bits.len() as u32;
        body.patch_rl(data_bits_at, data_bits);
        packed(body)
    }

    #[test]
    fn a_dimension_draws_the_members_of_its_own_block_but_not_its_points() {
        let line_at = |y: f64| line((0.0, y, 0.0), (1.0, y, 0.0));
        let point = Entity { kind: Kind::Point((0.0, 0.0)), ..line_at(0.0) };
        let dimension = Entity { kind: Kind::Dimension(7), colour: 1, ..line_at(0.0) };
        // two dimension blocks, which a DWG both names `*D`: only the handle tells them apart
        let drawing = Drawing {
            entities: vec![dimension],
            owned: BTreeMap::from([(7, vec![Entity { colour: 0, ..line_at(2.0) }, point]), (8, vec![line_at(5.0)])]),
            ..Default::default()
        };
        let drawn = flatten_all(&drawing);
        assert_eq!(drawn.len(), 1, "one line, no definition point and nothing of the other block");
        assert_eq!(drawn[0].colour, 1, "a by-block member takes the dimension's colour");
    }

    #[test]
    fn an_insert_takes_the_handle_that_is_a_block_header() {
        // as in an R2000+ entity: a reactor and the layer stand before the block header in the handle stream
        let insert = InsertEntity { insertion: (0.0, 0.0), scale: (1.0, 1.0), rotation: 0.0, block: 3, handles: vec![3, 4, 7], columns: 1, rows: 1, column_spacing: 0.0, row_spacing: 0.0 };
        let mut drawing = Drawing { entities: vec![Entity { kind: Kind::Insert(insert), ..line((0.0, 0.0, 0.0), (1.0, 0.0, 0.0)) }], ..Default::default() };
        resolve_inserts(&mut drawing, &BTreeSet::from([7, 9]));
        let Kind::Insert(insert) = &drawing.entities[0].kind else { panic!("an insert") };
        assert_eq!(insert.block, 7);
    }

    #[test]
    fn a_leader_reads_as_an_open_line_through_its_points() {
        let bytes = object(TYPE_LEADER, |w| {
            w.bit(false);
            w.bs(0); // annotation type
            w.bs(0); // straight segments
            w.bl(2);
            w.bd3(1.0, 2.0, 0.0);
            w.bd3(3.0, 4.0, 0.0);
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let line = read_leader(&mut reader).expect("leader");
        assert_eq!(line.points, vec![(1.0, 2.0), (3.0, 4.0)]);
        assert!(!line.closed);
    }

    #[test]
    fn a_line_type_becomes_a_dash_by_entity_by_layer_and_by_block() {
        assert_eq!(dash_name(&[]), None, "continuous");
        assert_eq!(dash_name(&[0.5, -0.25]), Some("dashed"));
        assert_eq!(dash_name(&[0.0, -0.25]), Some("dotted"));
        assert_eq!(dash_name(&[0.5, -0.25, 0.0, -0.25]), Some("pat4"));

        let base = |line_type| Entity { line: line_type, ..line((0.0, 0.0, 0.0), (1.0, 1.0, 0.0)) };
        // a block whose member takes the line type of the reference
        let mut drawing = Drawing {
            entities: vec![base(LineType::Handles(vec![3, 20])), base(LineType::ByLayer), base(LineType::Solid), Entity { kind: Kind::Dimension(7), ..base(LineType::Handles(vec![21])) }],
            owned: BTreeMap::from([(7, vec![base(LineType::ByBlock)])]),
            layers: BTreeMap::from([(1, layer(1, 7))]),
            ..Default::default()
        };
        resolve_line_types(&mut drawing, &BTreeMap::from([(20, Some("dashed")), (21, Some("dotted")), (22, Some("pat4"))]), &BTreeMap::from([(1, vec![9, 22])]));
        drawing.entities = flatten_all(&drawing);
        let dashes: Vec<Option<String>> = drawn(&drawing, 100.0, 100.0).paths.into_iter().map(|path| path.dash).collect();
        let named = |name: &str| Some(name.to_string());
        assert_eq!(dashes, vec![named("dashed"), named("pat4"), None, named("dotted")]);
    }

    #[test]
    fn paper_space_is_drawn_only_when_model_space_is_empty() {
        let points = |objects: &[Vec<u8>]| {
            let mut file = Vec::new();
            let mut locations = Vec::new();
            for bytes in objects {
                locations.push(ObjectLocation { handle: 0, offset: file.len() as u64 });
                file.extend_from_slice(bytes);
            }
            let drawing = parse_objects(&file, &locations, &[], DwgVersion::R14).expect("drawing");
            drawing.entities.iter().filter_map(|entity| if let Kind::Point((x, _)) = entity.kind { Some(x) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(points(&[point_in_space(PAPER_SPACE, 1.0), point_in_space(2, 2.0)]), vec![2.0]);
        assert_eq!(points(&[point_in_space(PAPER_SPACE, 1.0)]), vec![1.0]);
    }

    /// An R2000+ entity: the object data size comes before the handle, and the common fields carry the line weight.
    fn object_r2000_with_handles(
        object_type: i16,
        lineweight: u8,
        data: impl FnOnce(&mut Writer),
        handles: impl FnOnce(&mut Writer),
    ) -> Vec<u8> {
        let mut fields = Writer::new();
        data(&mut fields);
        let mut body = Writer::new();
        body.bs(object_type);
        let size_at = body.bits.len();
        body.rl(0); // patched below
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        body.bb(2); // mode
        body.bl(0); // reactors
        body.bit(false); // no links
        body.bs(7); // colour
        body.bd(0.0); // linetype scale
        body.bb(0); // linetype flags
        body.bb(0); // plot style flags
        body.bs(0); // invisible
        body.rc(lineweight);
        body.bits.extend(fields.bits.iter().copied());
        let size = body.bits.len() as u32;
        body.patch_rl(size_at, size);
        handles(&mut body);
        packed(body)
    }

    fn object_r2000(object_type: i16, lineweight: u8, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        object_r2000_with_handles(object_type, lineweight, data, |_| {})
    }

    /// An R2004+ entity: like R2000 but with the XDic missing flag and the ENC colour.
    fn object_r2004_with_colour(object_type: i16, lineweight: u8, colour: impl FnOnce(&mut Writer), data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut fields = Writer::new();
        data(&mut fields);
        let mut body = Writer::new();
        body.bs(object_type);
        let size_at = body.bits.len();
        body.rl(0);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        body.bb(2); // mode
        body.bl(0); // reactors
        body.bit(false); // XDic missing flag
        colour(&mut body);
        body.bd(0.0); // linetype scale
        body.bb(0); // linetype flags
        body.bb(0); // plot style flags
        body.bs(0); // invisible
        body.rc(lineweight);
        body.bits.extend(fields.bits.iter().copied());
        let size = body.bits.len() as u32;
        body.patch_rl(size_at, size);
        packed(body)
    }

    fn object_r2004(object_type: i16, lineweight: u8, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        object_r2004_with_colour(object_type, lineweight, |w| w.bs(7), data)
    }

    /// An R2007 entity: the common fields of this version and its strings in the end-of-data string stream.
    fn object_r2007(object_type: i16, data: impl FnOnce(&mut Writer), strings: &[&str]) -> Vec<u8> {
        let mut body = Writer::new();
        body.bs(object_type);
        let size_at = body.bits.len();
        body.rl(0);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bit(false); // no graphic
        body.bb(2); // mode
        body.bl(0); // reactors
        body.bit(true); // the XDic is missing
        body.bs(7); // colour
        body.bd(0.0); // linetype scale
        body.bb(0); // linetype flags
        body.bb(0); // material flags
        body.rc(0); // shadow flags
        body.bb(0); // plotstyle flags
        body.bs(0); // invisible
        body.rc(7); // lineweight
        let mut fields = Writer::new();
        data(&mut fields);
        body.bits.extend(fields.bits);
        // the string stream at the end of the pre-handle data
        let start = body.bits.len();
        let mut text = Writer::new();
        for string in strings {
            text.text_utf16(string);
        }
        body.bits.extend(text.bits);
        let size = body.bits.len() - start;
        body.rs(size as u16); // its size in bits
        body.bit(true); // and its presence flag
        let data_bits = body.bits.len() as u32;
        body.patch_rl(size_at, data_bits);
        body.raw(2, 4); // the layer, a hard pointer
        body.raw(1, 4);
        body.rc(0x10);
        packed(body)
    }

    /// An R2004+ object (not an entity), with the XDic missing flag before its data.
    fn object_data_r2004(object_type: i16, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut fields = Writer::new();
        data(&mut fields);
        let mut body = Writer::new();
        body.bs(object_type);
        let size_at = body.bits.len();
        body.rl(0);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        body.bl(0); // reactors
        body.bit(false); // XDic missing flag
        body.bits.extend(fields.bits.iter().copied());
        let size = body.bits.len() as u32;
        body.patch_rl(size_at, size);
        packed(body)
    }

    #[test]
    fn a_r2004_hatch_reads_its_gradient_prefix() {
        let bytes = object_r2004(501, 7, |w| {
            w.bl(1); // a gradient fill
            w.bl(0); // reserved
            w.bd(std::f64::consts::FRAC_PI_6); // angle, radians
            w.bd(0.25); // shift
            w.bl(0); // two colours
            w.bd(0.5); // tint
            w.bl(2); // two gradient colours
            w.bd(0.0); // position
            w.bs(0); // colour index
            w.bl(0x11_2233); // RGB
            w.rc(0); // ignored byte
            w.bd(1.0); // position
            w.bs(0); // colour index
            w.bl(0x44_5566); // RGB
            w.rc(0); // ignored byte
            w.text("LINEAR"); // gradient name
            w.bd(0.0); // z
            w.bd3(0.0, 0.0, 1.0);
            w.text("SOLID");
            w.bit(true); // solid fill
            w.bit(false); // not associative
            w.bl(0); // no boundaries
            w.bs(0); // style
            w.bs(1); // pattern type
            w.bl(0); // seed points
        });
        let (_, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R2004).expect("envelope");
        let hatch = read_hatch(&mut reader, DwgVersion::R2004).expect("hatch");
        assert!(hatch.solid && hatch.complete);
        assert_eq!(
            hatch.gradient,
            Some(HatchGradient {
                angle: std::f64::consts::FRAC_PI_6,
                single_colour: 0,
                tint: 0.5,
                shift: 0.25,
                stops: vec![(0.0, [0x11, 0x22, 0x33]), (1.0, [0x44, 0x55, 0x66])],
                name: "LINEAR".to_string(),
            })
        );
    }

    #[test]
    fn a_hatch_whose_gradient_flag_is_off_keeps_its_stale_gradient_fields_out() {
        let bytes = object_r2004(504, 7, |w| {
            w.bl(0); // not a gradient fill
            w.bl(0); // reserved
            w.bd(0.0); // angle
            w.bd(0.0); // shift
            w.bl(0); // two colours
            w.bd(0.5); // tint
            w.bl(1); // a stale colour stop
            w.bd(0.0);
            w.bs(0);
            w.bl(0x12_3456);
            w.rc(0);
            w.text("LINEAR");
            w.bd(0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.text("SOLID");
            w.bit(true);
            w.bit(false);
            w.bl(0);
            w.bs(0);
            w.bs(1);
            w.bl(0);
        });
        let (_, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R2004).expect("envelope");
        let hatch = read_hatch(&mut reader, DwgVersion::R2004).expect("hatch");
        assert_eq!(hatch.gradient, None, "the flag, not the leftover settings, decides");
    }

    #[test]
    fn a_r2004_entity_reads_the_xdic_flag_and_a_true_colour() {
        let bytes = object_r2004_with_colour(
            TYPE_LINE,
            7,
            |w| {
                w.bs(-32768); // the complex-colour flag
                w.bl(0x12_3456); // the RGB value in the last 24 bits
            },
            |w| {
                w.bit(true); // z zero
                w.rd(0.0);
                w.dd(10.0);
                w.rd(5.0);
                w.dd(10.0);
                w.bit(true); // thickness: none
                w.bit(true); // extrusion: the default (0, 0, 1)
            },
        );
        let (envelope, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R2004).expect("envelope");
        let fields = envelope.entity.as_ref().expect("an entity");
        assert_eq!(fields.lineweight, Some(7));
        assert_eq!(fields.rgb, Some([0x12, 0x34, 0x56]));
        let _ = read_primitive(&envelope, &mut reader).expect("line");
    }

    #[test]
    fn an_r2007_text_reads_its_string_from_the_end_stream() {
        let bytes = object_r2007(
            TYPE_TEXT,
            |w| {
                w.rc(0xff); // every optional field is absent
                w.rd2(3.0, 4.0); // insertion
                w.bit(true); // extrusion: the default (0, 0, 1)
                w.bit(true); // thickness: none
                w.rd(2.0); // height
            },
            &["R2007"],
        );
        let (envelope, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R2007).expect("envelope");
        assert_eq!(envelope.data_start, 16);
        let text = read_text(&mut reader, DwgVersion::R2007).expect("text");
        assert_eq!((text.text.as_str(), text.height, text.insertion), ("R2007", 2.0, (3.0, 4.0)));
    }

    #[test]
    fn a_r2004_layer_reads_its_cmc_colour() {
        let bytes = object_data_r2004(0x33, |w| {
            w.text("L");
            w.bit(false); // 64 flag
            w.bs(0); // xref index
            w.bit(false); // depends on an xref
            w.bs(0xE0); // on, and line weight index 7
            w.bs(0); // the CMC index
            w.bl(0x12_3456); // RGB
            w.rc(0); // no colour names
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R2004).expect("envelope");
        let layer = read_layer(&envelope, &mut reader, DwgVersion::R2004).expect("layer");
        assert_eq!(layer.lineweight, Some(7));
        assert_eq!(layer.rgb, Some([0x12, 0x34, 0x56]));
        assert!(layer.visible());
    }

    /// An object (not an entity): no entity fields and no graphic bit.
    fn object_data(object_type: i16, data: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut fields = Writer::new();
        data(&mut fields);
        let mut body = Writer::new();
        body.bs(object_type);
        body.raw(0, 4);
        body.raw(1, 4);
        body.rc(0x42);
        body.bs(0); // extended data
        let data_bits_at = body.bits.len();
        body.rl(0); // the object data size, patched below
        body.bl(0); // reactors
        body.bits.extend(fields.bits.iter().copied());
        let data_bits = body.bits.len() as u32;
        body.patch_rl(data_bits_at, data_bits);
        packed(body)
    }

    #[test]
    fn an_insert_reads_its_placement_and_block_header() {
        let bytes = object_with_handles(
            7,
            |w| {
                w.bd3(10.0, 20.0, 0.0);
                w.bd(2.0);
                w.bd(3.0);
                w.bd(1.0);
                w.bd(0.5);
                w.bd3(0.0, 0.0, 1.0);
                w.bit(false); // no ATTRIBs
            },
            |w| {
                w.raw(2, 4); // a hard pointer
                w.raw(1, 4); // one byte
                w.rc(0x42);
            },
        );
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        let insert = read_insert(&envelope, &mut reader).expect("insert");
        assert_eq!(insert.insertion, (10.0, 20.0));
        assert_eq!(insert.scale, (2.0, 3.0));
        assert!((insert.rotation - 0.5).abs() < 1e-9);
        assert_eq!(insert.block, 0x42);
    }

    #[test]
    fn a_block_header_reads_its_name_and_base_point() {
        let bytes = object_data(0x31, |w| {
            w.text("B");
            w.bit(false); // 64 flag
            w.bs(0); // xref index
            for _ in 0..5 {
                w.bit(false); // xdep, anonymous, hasatts, blkisxref, xrefoverlaid
            }
            w.bd3(1.0, 2.0, 0.0);
            w.text(""); // xref pathname
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, 0x31);
        let header = read_block_header(&mut reader, DwgVersion::R14).expect("header");
        assert_eq!(header.name, "B");
        assert_eq!(header.base, (1.0, 2.0));
    }

    #[test]
    fn a_minsert_reads_its_grid_and_spacing() {
        let bytes = object_with_handles(
            8,
            |w| {
                w.bd3(40.0, 50.0, 0.0);
                w.bd(1.0);
                w.bd(1.0);
                w.bd(1.0);
                w.bd(0.0);
                w.bd3(0.0, 0.0, 1.0);
                w.bit(false); // no ATTRIBs
                w.bs(2); // columns
                w.bs(3); // rows
                w.bd(10.0); // column spacing
                w.bd(5.0); // row spacing
            },
            |w| {
                w.raw(2, 4); // a hard pointer
                w.raw(1, 4);
                w.rc(0x42);
            },
        );
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        let insert = read_minsert(&envelope, &mut reader).expect("minsert");
        assert_eq!((insert.columns, insert.rows), (2, 3));
        assert_eq!((insert.column_spacing, insert.row_spacing), (10.0, 5.0));
        assert_eq!(insert.block, 0x42);
    }

    #[test]
    fn a_minsert_repeats_its_block_in_a_grid() {
        let line = Entity {
            kind: Kind::Primitive(Primitive::Line { start: (0.0, 0.0, 0.0), end: (1.0, 0.0, 0.0) }),
            layer: 1,
            colour: 256,
            lineweight: None,
            rgb: None,
            invisible: false,
            line: LineType::ByLayer,
        };
        let insert = Entity {
            kind: Kind::Insert(InsertEntity {
                insertion: (10.0, 10.0),
                scale: (1.0, 1.0),
                rotation: 0.0,
                block: 7,
                handles: Vec::new(),
                columns: 2,
                rows: 2,
                column_spacing: 10.0,
                row_spacing: 5.0,
            }),
            layer: 1,
            colour: 256,
            lineweight: None,
            rgb: None,
            invisible: false,
            line: LineType::ByLayer,
        };
        let drawing = Drawing {
            entities: vec![insert],
            layers: BTreeMap::from([(1, layer(1, 7))]),
            blocks: BTreeMap::from([("B".to_string(), vec![line])]),
            headers: BTreeMap::from([(7, BlockRef { name: "B".to_string(), base: (0.0, 0.0) })]),
            ..Default::default()
        };
        let flat = flatten_all(&drawing);
        let starts: Vec<(f64, f64)> = flat
            .iter()
            .filter_map(|entity| match &entity.kind {
                Kind::Primitive(Primitive::Line { start, .. }) => Some((start.0, start.1)),
                _ => None,
            })
            .collect();
        assert_eq!(starts, [(10.0, 10.0), (20.0, 10.0), (10.0, 15.0), (20.0, 15.0)]);
    }

    #[test]
    fn line_weights_follow_the_index_table_and_resolve_by_layer() {
        let mut drawing = Drawing::default();
        drawing.layers.insert(1, Layer { lineweight: Some(7), ..layer(1, 7) }); // 0.25 mm
        let mut entity = line((0.0, 0.0, 0.0), (1.0, 0.0, 0.0));
        assert_eq!(line_width(&entity, &drawing.layers), 1.0, "R13/R14 has no line weight");
        entity.layer = 1;
        entity.lineweight = Some(7);
        assert!((line_width(&entity, &drawing.layers) - 0.25 * 96.0 / 25.4).abs() < 1e-9);
        entity.lineweight = Some(29); // by layer
        assert!((line_width(&entity, &drawing.layers) - 0.25 * 96.0 / 25.4).abs() < 1e-9);
        entity.lineweight = Some(31); // default
        assert!((line_width(&entity, &drawing.layers) - 0.25 * 96.0 / 25.4).abs() < 1e-9);
        entity.lineweight = Some(0); // 0.00 mm stays a hairline
        assert!(line_width(&entity, &drawing.layers) >= 0.05);
    }

    #[test]
    fn a_point_solid_and_3dface_read() {
        let bytes = object(TYPE_POINT, |w| {
            w.bd3(1.0, 2.0, 0.0);
            w.bd(0.0); // thickness
            w.bd3(0.0, 0.0, 1.0);
            w.bd(0.0); // rotation
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        assert_eq!(read_point(&mut reader, DwgVersion::R14).expect("point"), (1.0, 2.0));

        let bytes = object(TYPE_SOLID, |w| {
            w.bd(0.0); // thickness
            w.bd(0.0); // elevation
            w.rd2(0.0, 0.0);
            w.rd2(1.0, 0.0);
            w.rd2(1.0, 1.0);
            w.rd2(0.0, 1.0);
            w.bd3(0.0, 0.0, 1.0);
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let solid = read_solid(&mut reader, DwgVersion::R14).expect("solid");
        let HatchEdge::Polyline { points, closed, .. } = &solid.boundaries[0][0] else { panic!("a polygon") };
        assert!(solid.solid && *closed);
        assert_eq!(points, &vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);

        let bytes = object(TYPE_3DFACE, |w| {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                w.bd3(x, y, 0.0);
            }
            w.bs(0); // invisible edges
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let face = read_3dface(&mut reader, DwgVersion::R14).expect("face");
        let HatchEdge::Polyline { points, .. } = &face.boundaries[0][0] else { panic!("a polygon") };
        assert_eq!(points.len(), 4);
    }

    #[test]
    fn a_polyline_collects_its_vertices_until_seqend() {
        let polyline = object(TYPE_POLYLINE_2D, |w| {
            w.bs(1); // closed
        });
        let vertex = |x: f64, y: f64| {
            object(TYPE_VERTEX_2D, |w| {
                w.rc(0); // flags
                w.bd3(x, y, 0.0);
                w.bd(0.0); // start width
                w.bd(0.0); // end width
                w.bd(0.5); // bulge
                w.bd(0.0); // tangent
            })
        };
        let (first, second) = (vertex(1.0, 2.0), vertex(3.0, 4.0));
        let seqend = object(TYPE_SEQEND, |_| {});
        let mut file = Vec::new();
        let mut locations = Vec::new();
        for bytes in [&polyline, &first, &second, &seqend] {
            locations.push(ObjectLocation { handle: 0, offset: file.len() as u64 });
            file.extend_from_slice(bytes);
        }
        let drawing = parse_objects(&file, &locations, &[], DwgVersion::R14).expect("drawing");
        let polylines: Vec<&LightPolyline> = drawing
            .entities
            .iter()
            .filter_map(|entity| if let Kind::Polyline(polyline) = &entity.kind { Some(polyline) } else { None })
            .collect();
        assert_eq!(polylines.len(), 1);
        assert!(polylines[0].closed);
        assert_eq!(polylines[0].points, vec![(1.0, 2.0), (3.0, 4.0)]);
        assert_eq!(polylines[0].bulges, vec![0.5, 0.5]);
    }

    #[test]
    fn an_ellipse_ray_and_spline_read() {
        let bytes = object(TYPE_ELLIPSE, |w| {
            w.bd3(0.0, 0.0, 0.0); // centre
            w.bd3(2.0, 0.0, 0.0); // semi-major axis
            w.bd3(0.0, 0.0, 1.0); // extrusion
            w.bd(0.5); // axis ratio
            w.bd(0.0); // start parameter
            w.bd(TAU); // end parameter
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let ellipse = read_ellipse(&mut reader).expect("ellipse");
        assert!(ellipse.closed);
        assert!(ellipse.points.len() > 32);
        assert!((ellipse.points[0].0 - 2.0).abs() < 1e-9 && ellipse.points[0].1.abs() < 1e-9);
        assert!(ellipse.points.iter().any(|point| (point.1 - 1.0).abs() < 1e-3), "the minor axis");

        let bytes = object(TYPE_RAY, |w| {
            w.bd3(0.0, 0.0, 0.0);
            w.bd3(1.0, 0.0, 0.0);
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        assert_eq!(read_ray(&mut reader).expect("ray"), ((0.0, 0.0), (1.0, 0.0)));
        assert_eq!(clip_ray((0.0, 0.0), (1.0, 0.0), false, (-1.0, -1.0), (1.0, 1.0)), Some(((0.0, 0.0), (1.0, 0.0))));
        assert_eq!(clip_ray((0.0, 0.0), (1.0, 0.0), true, (-1.0, -1.0), (1.0, 1.0)), Some(((-1.0, 0.0), (1.0, 0.0))));

        // a fit-point spline (scenario 2)
        let bytes = object(TYPE_SPLINE, |w| {
            w.bl(2); // fit points only
            w.bl(2); // degree
            w.bd(0.0); // fit tolerance
            w.bd3(0.0, 0.0, 0.0); // start tangent
            w.bd3(0.0, 0.0, 0.0); // end tangent
            w.bl(3);
            for (x, y) in [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)] {
                w.bd3(x, y, 0.0);
            }
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let spline = read_spline(&mut reader).expect("spline").expect("a spline");
        assert_eq!(spline.points, vec![(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)]);

        // a control-point spline of degree 1 (scenario 1): the segment from (0, 0) to (2, 0)
        let bytes = object(TYPE_SPLINE, |w| {
            w.bl(1); // control points and knots
            w.bl(1); // degree
            w.bit(false); // rational
            w.bit(false); // closed
            w.bit(false); // periodic
            w.bd(0.0); // knot tolerance
            w.bd(0.0); // control tolerance
            w.bl(4); // knots
            w.bl(2); // control points
            w.bit(false); // no weights
            for knot in [0.0, 0.0, 1.0, 1.0] {
                w.bd(knot);
            }
            w.bd3(0.0, 0.0, 0.0);
            w.bd3(2.0, 0.0, 0.0);
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let spline = read_spline(&mut reader).expect("spline").expect("a spline");
        assert!(spline.points.len() > 32);
        assert!(spline.points.first().is_some_and(|point| point.0.abs() < 1e-9 && point.1.abs() < 1e-9));
        assert!(spline.points.last().is_some_and(|point| (point.0 - 2.0).abs() < 1e-9 && point.1.abs() < 1e-9));
    }

    #[test]
    fn an_r2000_line_reads_its_lineweight_and_its_z_flags() {
        let bytes = object_r2000(TYPE_LINE, 7, |w| {
            w.bit(true); // z is zero
            w.rd(0.0); // start x
            w.dd(10.0); // end x
            w.rd(5.0); // start y
            w.dd(10.0); // end y
            w.bit(true); // thickness: none
            w.bit(true); // extrusion: the default (0, 0, 1)
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R2000).expect("envelope");
        assert_eq!(envelope.entity.as_ref().and_then(|entity| entity.lineweight), Some(7));
        let primitive = read_primitive(&envelope, &mut reader).expect("data").expect("a line");
        let Primitive::Line { start, end } = primitive else { panic!("a line") };
        assert_eq!((start.0, start.1, start.2), (0.0, 5.0, 0.0));
        assert_eq!((end.0, end.1, end.2), (10.0, 10.0, 0.0));
    }

    #[test]
    fn a_r2000_text_reads_its_data_flags_and_raw_fields() {
        let bytes = object_r2000(TYPE_TEXT, 7, |w| {
            w.rc(0); // every optional field is present
            w.rd(0.0); // elevation
            w.rd2(5.0, 10.0);
            w.dd(5.0); // alignment x
            w.dd(10.0); // alignment y
            w.bit(true); // extrusion: the default (0, 0, 1)
            w.bit(false);
            w.bd(0.0); // thickness: a bit then a BD
            w.rd(0.0); // oblique
            w.rd(0.5); // rotation
            w.rd(2.0); // height
            w.rd(1.0); // width factor
            w.text("R2000");
            w.bs(0); // generation
            w.bs(0); // horizontal alignment
            w.bs(0); // vertical alignment
        });
        let (_, mut reader) = read_envelope(&bytes, 0, builtin_entity, DwgVersion::R2000).expect("envelope");
        let text = read_text(&mut reader, DwgVersion::R2000).expect("text");
        assert_eq!(text.text, "R2000");
        assert!((text.height - 2.0).abs() < 1e-9);
        assert!((text.rotation - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_r2000_insert_reads_the_scale_variants() {
        let bytes = object_r2000_with_handles(
            TYPE_INSERT,
            7,
            |w| {
                w.bd3(1.0, 2.0, 0.0);
                w.bb(0b10); // the x scale is an RD and y = z = x
                w.rd(2.0);
                w.bd(0.5);
                w.bd3(0.0, 0.0, 1.0);
                w.bit(false); // no ATTRIBs
            },
            |w| {
                w.raw(2, 4);
                w.raw(1, 4);
                w.rc(0x42);
            },
        );
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R2000).expect("envelope");
        let insert = read_insert(&envelope, &mut reader).expect("insert");
        assert_eq!(insert.insertion, (1.0, 2.0));
        assert_eq!(insert.scale, (2.0, 2.0));
        assert!((insert.rotation - 0.5).abs() < 1e-9);
        assert_eq!(insert.block, 0x42);
    }

    #[test]
    fn an_attrib_reads_its_text_and_tag_and_an_invisible_one_is_left_out() {
        let bytes = object(2, |w| {
            w.bd(0.0); // elevation
            w.rd2(5.0, 10.0);
            w.rd2(0.0, 0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.bd(0.0); // thickness
            w.bd(0.0); // oblique
            w.bd(0.0); // rotation
            w.bd(2.0); // height
            w.bd(1.0); // width factor
            w.text("Value");
            w.bs(0); // generation
            w.bs(0); // horizontal alignment
            w.bs(0); // vertical alignment
            w.text("TAG");
            w.bs(0); // field length
            w.rc(0); // flags: visible
        });
        let (_, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        let attrib = read_attrib(&mut reader, DwgVersion::R14).expect("attrib").expect("visible");
        assert_eq!(attrib.text, "Value");
        assert_eq!(attrib.height, 2.0);

        let invisible = object(2, |w| {
            w.bd(0.0);
            w.rd2(5.0, 10.0);
            w.rd2(0.0, 0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.bd(0.0);
            w.bd(0.0);
            w.bd(0.0);
            w.bd(2.0);
            w.bd(1.0);
            w.text("Hidden");
            w.bs(0);
            w.bs(0);
            w.bs(0);
            w.text("TAG");
            w.bs(0);
            w.rc(1); // flags: invisible
        });
        let (_, mut reader) = read_envelope(&invisible, 0, |_| true, DwgVersion::R14).expect("envelope");
        assert!(read_attrib(&mut reader, DwgVersion::R14).expect("attrib").is_none());
    }

    #[test]
    fn an_insert_places_its_blocks_entities() {
        let line = Entity {
            kind: Kind::Primitive(Primitive::Line { start: (0.0, 0.0, 0.0), end: (1.0, 0.0, 0.0) }),
            layer: 1,
            colour: 256,
            lineweight: None,
            rgb: None,
            invisible: false,
            line: LineType::ByLayer,
        };
        let insert = Entity {
            kind: Kind::Insert(InsertEntity { insertion: (10.0, 10.0), scale: (2.0, 2.0), rotation: 0.0, block: 7, handles: Vec::new(), columns: 1, rows: 1, column_spacing: 0.0, row_spacing: 0.0 }),
            layer: 1,
            colour: 256,
            lineweight: None,
            rgb: None,
            invisible: false,
            line: LineType::ByLayer,
        };
        let drawing = Drawing {
            entities: vec![insert],
            layers: BTreeMap::from([(1, layer(1, 7))]),
            blocks: BTreeMap::from([("B".to_string(), vec![line])]),
            headers: BTreeMap::from([(7, BlockRef { name: "B".to_string(), base: (0.0, 0.0) })]),
            ..Default::default()
        };
        let flat = flatten_all(&drawing);
        assert_eq!(flat.len(), 1);
        match &flat[0].kind {
            Kind::Primitive(Primitive::Line { start, end }) => {
                assert_eq!((start.0, start.1), (10.0, 10.0));
                assert_eq!((end.0, end.1), (12.0, 10.0));
            }
            other => panic!("the block's line, not {other:?}"),
        }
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
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, 501);
        let hatch = read_hatch(&mut reader, DwgVersion::R14).expect("hatch");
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
    fn an_elliptical_hatch_edge_is_sampled_into_the_filled_path() {
        let bytes = object(502, |w| {
            w.bd(0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.text("SOLID");
            w.bit(true); // solid fill
            w.bit(false); // associative
            w.bl(1); // paths
            w.bl(0); // the path is a list of edges
            w.bl(1); // one edge
            w.rc(3); // an elliptical arc
            w.rd2(0.0, 0.0); // centre
            w.rd2(2.0, 0.0); // semi-major axis endpoint
            w.bd(0.5); // minor/major ratio
            w.bd(0.0); // start parameter
            w.bd(TAU); // end parameter
            w.bit(true); // counter-clockwise
            w.bl(0); // boundary handles
            w.bs(0); // style
            w.bs(1); // predefined pattern
            w.bl(0); // seed points
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, 502);
        let hatch = read_hatch(&mut reader, DwgVersion::R14).expect("hatch");
        assert!(hatch.complete, "a sampled curve makes the hatch drawable");
        let HatchEdge::Curve(points) = &hatch.boundaries[0][0] else { panic!("a sampled ellipse, not {:?}", hatch.boundaries[0][0]) };
        assert_eq!(points.len(), 65, "a full ellipse is sampled into 64 segments");
        assert!((points[0].0 - 2.0).abs() < 1e-9 && points[0].1.abs() < 1e-9, "the first point is on the major axis: {:?}", points[0]);
        let quarter = points[16];
        assert!(quarter.0.abs() < 1e-9 && (quarter.1 - 1.0).abs() < 1e-9, "the minor axis is half the major one: {quarter:?}");

        let drawing = Drawing { entities: vec![Entity { kind: Kind::Hatch(hatch), layer: 1, colour: 3, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
        let paths = paths(&drawing, 100.0, 100.0);
        assert_eq!(paths.len(), 1, "the curved boundary is one filled path");
        assert!(paths[0].d.ends_with(" Z") && paths[0].d.matches(" L ").count() >= 64, "{}", paths[0].d);
    }

    #[test]
    fn a_spline_hatch_edge_is_sampled_into_the_filled_path() {
        let bytes = object(503, |w| {
            w.bd(0.0);
            w.bd3(0.0, 0.0, 1.0);
            w.text("SOLID");
            w.bit(true); // solid fill
            w.bit(false); // associative
            w.bl(1); // paths
            w.bl(0); // the path is a list of edges
            w.bl(1); // one edge
            w.rc(4); // a spline
            w.bl(2); // degree
            w.bit(false); // rational
            w.bit(false); // periodic
            w.bl(6); // knots
            w.bl(3); // control points
            for knot in [0.0, 0.0, 0.0, 1.0, 1.0, 1.0] {
                w.bd(knot);
            }
            for (x, y) in [(0.0, 0.0), (1.0, 2.0), (2.0, 0.0)] {
                w.rd2(x, y);
            }
            w.bl(0); // boundary handles
            w.bs(0); // style
            w.bs(1); // predefined pattern
            w.bl(0); // seed points
        });
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, 503);
        let hatch = read_hatch(&mut reader, DwgVersion::R14).expect("hatch");
        assert!(hatch.complete, "a sampled curve makes the hatch drawable");
        let HatchEdge::Curve(points) = &hatch.boundaries[0][0] else { panic!("a sampled spline, not {:?}", hatch.boundaries[0][0]) };
        assert_eq!(points.len(), 65, "the spline is sampled into 64 segments");
        assert!(points[0].0.abs() < 1e-9 && points[0].1.abs() < 1e-9, "the spline starts at its first control point: {:?}", points[0]);
        let middle = points[32];
        assert!((middle.0 - 1.0).abs() < 1e-9 && (middle.1 - 1.0).abs() < 1e-9, "the quadratic curve passes through its middle: {middle:?}");

        let drawing = Drawing { entities: vec![Entity { kind: Kind::Hatch(hatch), layer: 1, colour: 3, lineweight: None, rgb: None, invisible: false, line: LineType::ByLayer }], layers: BTreeMap::from([(1, layer(1, 7))]), ..Default::default() };
        let paths = paths(&drawing, 100.0, 100.0);
        assert_eq!(paths.len(), 1, "the curved boundary is one filled path");
        assert!(paths[0].d.ends_with(" Z") && paths[0].d.matches(" L ").count() >= 64, "{}", paths[0].d);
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
        let (envelope, mut reader) = read_envelope(&bytes, 0, |_| true, DwgVersion::R14).expect("envelope");
        assert_eq!(envelope.object_type, 500);
        let text = read_mtext(&mut reader, DwgVersion::R14).expect("mtext");
        assert_eq!((text.insertion, text.height, text.attachment), ((5.0, 10.0), 2.0, 1));
        assert_eq!(text.text, "Hi\\Pthere");
        assert_eq!(clean_mtext(&text.text), "Hi\nthere");
    }

    fn assert_header_values(drawing: &Drawing) {
        let header = drawing.header.as_ref().expect("the header variables are read");
        assert_eq!((header.splinesegs, header.lunits, header.luprec), (8, 2, 4), "the header variables are read");
        assert!((header.ltscale - 1.0).abs() < 1e-9 && (header.celtscale - 1.0).abs() < 1e-9, "{header:?}");
        assert!((header.textsize - 0.5).abs() < 1e-9 && (header.facetres - 0.5).abs() < 1e-9, "{header:?}");
    }

    /// A real AC1018 file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1018_file_reads_and_draws_its_entities() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1018/sample_AC1018.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let drawing = read(&file).expect("drawing");
        assert_header_values(&drawing);
        let layers: Vec<&str> = drawing.layers.values().map(|layer| layer.name.as_str()).collect();
        for name in ["0", "Layer_Off", "Layer_Freeze", "Layer_true_color"] {
            assert!(layers.contains(&name), "the {name} layer is read, got {layers:?}");
        }
        assert!(drawing.layers.values().any(|layer| layer.name == "Layer_Off" && !layer.visible()), "the off layer is off");
        assert!(drawing.layers.values().any(|layer| layer.name == "Layer_Freeze" && !layer.visible()), "the frozen layer is frozen");
        assert!(drawing.blocks.len() >= 3 && drawing.headers.len() >= 3, "the blocks are read");

        let (mut lines, mut circles, mut texts, mut mtexts, mut points, mut solids) = (0, 0, 0, 0, 0, 0);
        for entity in &drawing.entities {
            match &entity.kind {
                Kind::Primitive(Primitive::Line { .. }) => lines += 1,
                Kind::Primitive(Primitive::Circle { .. }) => circles += 1,
                Kind::Text(_) => texts += 1,
                Kind::MText(_) => mtexts += 1,
                Kind::Point(_) => points += 1,
                Kind::Hatch(_) => solids += 1,
                _ => {}
            }
        }
        assert!(lines >= 50, "the lines are read, got {lines}");
        assert!(circles >= 5, "the circles are read, got {circles}");
        assert!(texts >= 20, "the texts are read, got {texts}");
        assert!(mtexts >= 20, "the multi-line texts are read, got {mtexts}");
        assert!(points >= 20, "the points are read, got {points}");
        assert!(solids >= 5, "the solids are read, got {solids}");

        let drawn = read_drawn(&file, 800.0, 600.0).expect("drawn");
        assert!(drawn.paths.len() >= 50, "the paths are drawn, got {}", drawn.paths.len());
        let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
        for drawn_text in ["Hello this is a single line text", "this is a Mtext\nwith multiple lines in it", "Multileader sample"] {
            assert!(texts.contains(&drawn_text), "the {drawn_text:?} text is drawn, got {texts:?}");
        }
    }

    /// A real AC1032 (R2018) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1032_file_reads_and_draws_its_entities() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1032/sample_AC1032.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = r2004::load(&file).expect("package");
        let objects = package.objects(&file).expect("objects");
        let classes = classes_r2010(&objects.classes).expect("classes");
        assert_eq!(classes.len(), 50);
        assert!(classes.iter().any(|class| class.dxf_name == "MULTILEADER" && class.is_entity()), "the entity classes are read");

        let drawing = read(&file).expect("drawing");
        assert_header_values(&drawing);
        let layers: Vec<&str> = drawing.layers.values().map(|layer| layer.name.as_str()).collect();
        assert!(layers.contains(&"0"), "the default layer is read, got {layers:?}");
        assert!(layers.len() >= 5, "the layer table is read, got {layers:?}");
        assert!(drawing.blocks.len() >= 3 && drawing.headers.len() >= 3, "the blocks are read");

        let (mut lines, mut circles, mut texts, mut mtexts, mut points, mut solids) = (0, 0, 0, 0, 0, 0);
        for entity in &drawing.entities {
            match &entity.kind {
                Kind::Primitive(Primitive::Line { .. }) => lines += 1,
                Kind::Primitive(Primitive::Circle { .. }) => circles += 1,
                Kind::Text(_) => texts += 1,
                Kind::MText(_) => mtexts += 1,
                Kind::Point(_) => points += 1,
                Kind::Hatch(_) => solids += 1,
                _ => {}
            }
        }
        assert!(lines >= 50, "the lines are read, got {lines}");
        assert!(circles >= 5, "the circles are read, got {circles}");
        assert!(texts >= 20, "the texts are read, got {texts}");
        assert!(mtexts >= 20, "the multi-line texts are read, got {mtexts}");
        assert!(points >= 20, "the points are read, got {points}");
        assert!(solids >= 5, "the solids are read, got {solids}");

        let drawn = read_drawn(&file, 800.0, 600.0).expect("drawn");
        assert!(drawn.paths.len() >= 50, "the paths are drawn, got {}", drawn.paths.len());
        let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
        for drawn_text in ["Hello this is a single line text", "this is a Mtext\nwith multiple lines in it", "Multileader sample"] {
            assert!(texts.contains(&drawn_text), "the {drawn_text:?} text is drawn, got {texts:?}");
        }
    }

    /// A real AC1027 (R2013) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1027_file_reads_and_draws_its_entities() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1027/sample_AC1027.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = r2004::load(&file).expect("package");
        let objects = package.objects(&file).expect("objects");
        let classes = classes_r2010(&objects.classes).expect("classes");
        assert_eq!(classes.len(), 50);
        assert!(classes.iter().any(|class| class.dxf_name == "MULTILEADER" && class.is_entity()), "the entity classes are read");

        let drawing = read(&file).expect("drawing");
        assert_header_values(&drawing);
        let layers: Vec<&str> = drawing.layers.values().map(|layer| layer.name.as_str()).collect();
        assert!(layers.contains(&"0"), "the default layer is read, got {layers:?}");
        assert!(layers.len() >= 5, "the layer table is read, got {layers:?}");
        assert!(drawing.blocks.len() >= 3 && drawing.headers.len() >= 3, "the blocks are read");

        let (mut lines, mut circles, mut texts, mut mtexts, mut points, mut solids) = (0, 0, 0, 0, 0, 0);
        for entity in &drawing.entities {
            match &entity.kind {
                Kind::Primitive(Primitive::Line { .. }) => lines += 1,
                Kind::Primitive(Primitive::Circle { .. }) => circles += 1,
                Kind::Text(_) => texts += 1,
                Kind::MText(_) => mtexts += 1,
                Kind::Point(_) => points += 1,
                Kind::Hatch(_) => solids += 1,
                _ => {}
            }
        }
        assert!(lines >= 50, "the lines are read, got {lines}");
        assert!(circles >= 5, "the circles are read, got {circles}");
        assert!(texts >= 20, "the texts are read, got {texts}");
        assert!(mtexts >= 20, "the multi-line texts are read, got {mtexts}");
        assert!(points >= 20, "the points are read, got {points}");
        assert!(solids >= 5, "the solids are read, got {solids}");

        let drawn = read_drawn(&file, 800.0, 600.0).expect("drawn");
        assert!(drawn.paths.len() >= 50, "the paths are drawn, got {}", drawn.paths.len());
        let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
        for drawn_text in ["Hello this is a single line text", "this is a Mtext\nwith multiple lines in it", "Multileader sample"] {
            assert!(texts.contains(&drawn_text), "the {drawn_text:?} text is drawn, got {texts:?}");
        }
    }

    /// A real AC1024 (R2010) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1024_file_reads_and_draws_its_entities() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1024/sample_AC1024.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = r2004::load(&file).expect("package");
        let objects = package.objects(&file).expect("objects");
        let classes = classes_r2010(&objects.classes).expect("classes");
        assert_eq!(classes.len(), 50);
        assert!(classes.iter().any(|class| class.dxf_name == "MULTILEADER" && class.is_entity()), "the entity classes are read");

        let drawing = read(&file).expect("drawing");
        assert_header_values(&drawing);
        let layers: Vec<&str> = drawing.layers.values().map(|layer| layer.name.as_str()).collect();
        assert!(layers.contains(&"0"), "the default layer is read, got {layers:?}");
        assert!(layers.len() >= 5, "the layer table is read, got {layers:?}");
        assert!(drawing.blocks.len() >= 3 && drawing.headers.len() >= 3, "the blocks are read");

        let (mut lines, mut circles, mut texts, mut mtexts, mut points, mut solids) = (0, 0, 0, 0, 0, 0);
        for entity in &drawing.entities {
            match &entity.kind {
                Kind::Primitive(Primitive::Line { .. }) => lines += 1,
                Kind::Primitive(Primitive::Circle { .. }) => circles += 1,
                Kind::Text(_) => texts += 1,
                Kind::MText(_) => mtexts += 1,
                Kind::Point(_) => points += 1,
                Kind::Hatch(_) => solids += 1,
                _ => {}
            }
        }
        assert!(lines >= 50, "the lines are read, got {lines}");
        assert!(circles >= 5, "the circles are read, got {circles}");
        assert!(texts >= 20, "the texts are read, got {texts}");
        assert!(mtexts >= 20, "the multi-line texts are read, got {mtexts}");
        assert!(points >= 20, "the points are read, got {points}");
        assert!(solids >= 5, "the solids are read, got {solids}");

        let drawn = read_drawn(&file, 800.0, 600.0).expect("drawn");
        assert!(drawn.paths.len() >= 50, "the paths are drawn, got {}", drawn.paths.len());
        let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
        for drawn_text in ["Hello this is a single line text", "this is a Mtext\nwith multiple lines in it", "Multileader sample"] {
            assert!(texts.contains(&drawn_text), "the {drawn_text:?} text is drawn, got {texts:?}");
        }
    }

    /// A real AC1021 file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1021_file_reads_and_draws_its_entities() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1021/sample_AC1021.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = r2007::load(&file).expect("package");
        let objects = package.objects(&file).expect("objects");
        let classes = classes_r2007(&objects.classes).expect("classes");
        assert_eq!(classes.len(), 50);
        assert!(classes.iter().any(|class| class.dxf_name == "MULTILEADER" && class.is_entity()), "the entity classes are read");
        assert!(classes.iter().any(|class| class.dxf_name == "LAYOUT" && !class.is_entity()), "the object classes are read");

        let drawing = read(&file).expect("drawing");
        assert_header_values(&drawing);
        let layers: Vec<&str> = drawing.layers.values().map(|layer| layer.name.as_str()).collect();
        assert!(layers.contains(&"0"), "the default layer is read, got {layers:?}");
        assert!(layers.len() >= 5, "the layer table is read, got {layers:?}");

        let (mut lines, mut circles, mut points, mut solids) = (0, 0, 0, 0);
        for entity in &drawing.entities {
            match &entity.kind {
                Kind::Primitive(Primitive::Line { .. }) => lines += 1,
                Kind::Primitive(Primitive::Circle { .. }) => circles += 1,
                Kind::Point(_) => points += 1,
                Kind::Hatch(_) => solids += 1,
                _ => {}
            }
        }
        assert!(lines >= 50, "the lines are read, got {lines}");
        assert!(circles >= 5, "the circles are read, got {circles}");
        assert!(points >= 20, "the points are read, got {points}");
        assert!(solids >= 5, "the solids are read, got {solids}");

        let drawn = read_drawn(&file, 800.0, 600.0).expect("drawn");
        assert!(drawn.paths.len() >= 50, "the paths are drawn, got {}", drawn.paths.len());
        let texts: Vec<&str> = drawn.texts.iter().map(|text| text.text.as_str()).collect();
        assert!(texts.contains(&"Hello this is a single line text"), "the single-line text is drawn, got {texts:?}");
        assert!(texts.iter().any(|text| text.contains("this is a Mtext")), "the multi-line text is drawn, got {texts:?}");
    }
}
