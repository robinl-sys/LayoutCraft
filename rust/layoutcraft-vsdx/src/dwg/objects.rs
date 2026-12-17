//! One object of the object data (specification chapter 20, R13 and R14): the common envelope every object and entity starts with, and the
//! entities that draw lines, arcs and circles.

use super::bits::{BitReader, TextStream};
use super::container::DwgVersion;
use super::crc::crc16;
use crate::{Error, Result};
use std::ops::{Deref, DerefMut};

/// The object type numbers of the entities read here (chapter 20.3).
pub const TYPE_TEXT: i16 = 0x01;
pub const TYPE_ARC: i16 = 0x11;
pub const TYPE_CIRCLE: i16 = 0x12;
pub const TYPE_LINE: i16 = 0x13;

/// What only entities carry in their envelope (chapter 20.4.1).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityFields {
    /// 0 owner reference present, 1 paper space, 2 model space.
    pub mode: u8,
    pub linetype_by_layer: bool,
    /// The line type: 0 by layer, 1 by block, 2 continuous, 3 a handle in the handle stream (R13/R14: 0 or 3).
    pub linetype_flags: u8,
    /// Whether the previous/next entity links are left out.
    pub no_links: bool,
    /// The colour index: 256 by layer, 0 by block.
    pub color: i16,
    pub linetype_scale: f64,
    /// Bit 0 set: the entity is not shown.
    pub invisible: i16,
    /// The R2000+ line weight byte (29/28 by layer, 30 by block, 31 default, else an index into the line weight table).
    pub lineweight: Option<u8>,
    /// An R2004+ true colour (the ENC complex-colour form); the index is then ignored.
    pub rgb: Option<[u8; 3]>,
}

/// The start of an object: what every object carries before its own data (chapters 20.1, 20.2 and 20.4.1).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectEnvelope {
    /// The length of the object in bytes, not counting the check value.
    pub length: u32,
    pub object_type: i16,
    pub handle: u64,
    /// The size of the object data in bits, which ends where the handle references begin.
    pub data_bits: u32,
    /// The bit position of the object data after the length field (16 for the usual two-byte length).
    pub data_start: usize,
    pub reactors: i32,
    /// R2004+: set when the object has no extension dictionary, so the handle stream has no XDic handle.
    pub xdic_missing: bool,
    /// Present for entities only.
    pub entity: Option<EntityFields>,
    /// The file version, which decides where the common entity fields sit.
    pub version: DwgVersion,
}

/// Whether an object type number of the fixed table (chapter 20.3) is an entity. Types above 500 belong to classes (their class says).
pub fn builtin_entity(object_type: i16) -> bool {
    matches!(object_type, 1..=8 | 0x0A..=0x29 | 0x2B..=0x2F | 0x4A | 0x4D | 0x4E | 0x1F2)
}

/// The reader for one object's data: the fields in file order, and its strings.
///
/// R2007 moved the strings of an object out of the field order and into a stream at the end of its pre-handle data. This
/// reader hands out the numeric fields from the main stream (through `Deref`) and the next string from the object's
/// string stream, so the entity readers below need no version checks around every text field.
#[derive(Debug, Clone)]
pub struct ObjectReader<'a> {
    main: BitReader<'a>,
    text: TextSource<'a>,
}

#[derive(Debug, Clone)]
enum TextSource<'a> {
    /// The strings are part of the field data (R13 to R2004).
    Inline,
    /// The strings are in the object's R2007 string stream; `None` when the object has no stream.
    Stream(Option<TextStream<'a>>),
}

impl<'a> ObjectReader<'a> {
    /// T: the next string of the object.
    pub fn text(&mut self) -> Result<String> {
        match &mut self.text {
            TextSource::Inline => self.main.text(),
            TextSource::Stream(Some(stream)) => stream.text(),
            TextSource::Stream(None) => Ok(String::new()),
        }
    }
}

impl<'a> Deref for ObjectReader<'a> {
    type Target = BitReader<'a>;

    fn deref(&self) -> &Self::Target {
        &self.main
    }
}

impl<'a> DerefMut for ObjectReader<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.main
    }
}

/// The object type: a bit-short from R13 to R2007; from R2010 a two-bit pair with a byte, a byte plus 0x1F0 or a raw
/// short (chapter 20.3 and the R2010 reader).
fn read_object_type(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<i16> {
    if version.r2010_plus() {
        Ok(match reader.bb()? {
            0 => i16::from(reader.rc()?),
            1 => 0x1F0 + i16::from(reader.rc()?),
            _ => reader.rs()? as i16,
        })
    } else {
        reader.bs()
    }
}

/// The envelope of the object that starts at `offset` in the file, with the check value of the whole object verified.
pub fn read_envelope(file: &[u8], offset: u64, is_entity: impl Fn(i16) -> bool, version: DwgVersion) -> Result<(ObjectEnvelope, ObjectReader<'_>)> {
    let start = usize::try_from(offset).map_err(|_| Error("DWG: an object offset outside the file".to_string()))?;
    let bytes = file.get(start..).ok_or_else(|| Error("DWG: an object offset outside the file".to_string()))?;
    let mut reader = BitReader::new(bytes);
    let length = reader.ms()?;
    // R2010+ stores the size of the handle stream in bits before the object data; the object size above then
    // counts from after that field.
    let handle_size = if version.r2010_plus() { Some(reader.mc()?) } else { None };
    let data_start = reader.position();
    let total = data_start / 8 + length as usize;
    let stored = bytes.get(total..total + 2).ok_or_else(|| Error("DWG: an object reaches past the end of the file".to_string()))?;
    if crc16(0xC0C1, &bytes[..total]) != u16::from_le_bytes([stored[0], stored[1]]) {
        return Err(Error("DWG: the check value of an object does not match".to_string()));
    }
    // read inside the object only (a damaged length must not lead into the next object)
    let mut reader = BitReader::new(&bytes[..total]);
    reader.ms()?;
    if version.r2010_plus() {
        reader.mc()?;
    }
    let object_type = read_object_type(&mut reader, version)?;
    // R2000+ writes the object data size before the handle; R13/R14 after the graphic flag
    let early_size = if version.r2000_plus() && !version.r2010_plus() { Some(reader.rl()?) } else { None };
    let (_, handle) = reader.handle()?;
    // extended entity data: sizes and bytes, ended by a size of 0 (their content is not needed to draw)
    loop {
        let size = reader.bs()?;
        if size == 0 {
            break;
        }
        reader.handle()?;
        for _ in 0..size {
            reader.rc()?;
        }
    }
    let entity = is_entity(object_type);
    if entity && reader.bit()? {
        // a graphic image: its size in bytes (a BLL from R2010, an RL before), then the bytes
        let size = if version.r2010_plus() {
            usize::try_from(reader.bll()?).map_err(|_| Error("DWG: a graphic image is too large".to_string()))?
        } else {
            reader.rl()? as usize
        };
        for _ in 0..size {
            reader.rc()?;
        }
    }
    let data_bits = if let Some(handle_size) = handle_size {
        let end = data_start.checked_add((length as usize).checked_mul(8).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?;
        let available = end.checked_sub(data_start).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?;
        u32::try_from(available.checked_sub(usize::try_from(handle_size).map_err(|_| Error("DWG: an object's handle stream is too large".to_string()))?).ok_or_else(|| Error("DWG: an object's handle stream is larger than its data".to_string()))?).map_err(|_| Error("DWG: an object's data size overflows".to_string()))?
    } else {
        match early_size {
            Some(bits) => bits,
            None => reader.rl()?,
        }
    };
    let (reactors, xdic_missing, entity) = if entity {
        let mode = reader.bb()?;
        let reactors = reader.bl()?;
        // the XDic missing flag is part of the R2004+ object header, after the reactors
        let xdic_missing = if version.r2004_plus() { reader.bit()? } else { false };
        if version.r2013_plus() {
            let _has_ds_binary_data = reader.bit()?;
        }
        let fields = if version.r2000_plus() {
            // R2004+ no longer stores the previous/next link flag (the links are always assumed)
            let no_links = if version.r2004_plus() { false } else { reader.bit()? };
            let (color, rgb) = read_colour(&mut reader, version)?;
            let linetype_scale = reader.bd()?;
            // the layer handle and an optional linetype handle are in the handle stream
            let linetype_flags = reader.bb()?;
            if version.r2007_plus() {
                // material flags (the handle, if any, is in the handle stream) and the shadow flags
                let _material_flags = reader.bb()?;
                let _shadow_flags = reader.rc()?;
            }
            // an optional plotstyle handle is also in the handle stream
            let _plotstyle_flags = reader.bb()?;
            if version.r2010_plus() {
                // three visual-style flags; their handles are in the handle stream
                let _ = reader.bit()?;
                let _ = reader.bit()?;
                let _ = reader.bit()?;
            }
            let invisible = reader.bs()?;
            let lineweight = reader.rc()?;
            EntityFields { mode, linetype_by_layer: false, linetype_flags, no_links, color, linetype_scale, invisible, lineweight: Some(lineweight), rgb }
        } else {
            let linetype_by_layer = reader.bit()?;
            let no_links = reader.bit()?;
            let color = reader.bs()?;
            let linetype_scale = reader.bd()?;
            let invisible = reader.bs()?;
            EntityFields { mode, linetype_by_layer, linetype_flags: if linetype_by_layer { 0 } else { 3 }, no_links, color, linetype_scale, invisible, lineweight: None, rgb: None }
        };
        (reactors, xdic_missing, Some(fields))
    } else {
        let reactors = reader.bl()?;
        // an object (not an entity) also carries the R2004+ XDic missing flag after its reactors
        let xdic_missing = if version.r2004_plus() { reader.bit()? } else { false };
        if version.r2013_plus() {
            let _has_ds_binary_data = reader.bit()?;
        }
        (reactors, xdic_missing, None)
    };
    let envelope = ObjectEnvelope { length, object_type, handle, data_bits, data_start, reactors, xdic_missing, entity, version };
    let text = if version.r2007_plus() {
        let end = data_start.checked_add(data_bits as usize).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?;
        TextSource::Stream(TextStream::at_end(&bytes[..total], end)?)
    } else {
        TextSource::Inline
    };
    Ok((envelope, ObjectReader { main: reader, text }))
}

/// The entity colour: a CMC bit-short before R2004, the ENC form (flags, optional RGB and transparency) in R2004+.
fn read_colour(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<(i16, Option<[u8; 3]>)> {
    if !version.r2004_plus() {
        return Ok((reader.bs()?, None));
    }
    let number = reader.bs()? as u16;
    let mut rgb = None;
    if number & 0x4000 != 0 {
        // an AcDbColor reference: the handle is in the handle stream, with no RGB value in the data
    } else if number & 0x8000 != 0 {
        let value = reader.bl()? as u32;
        rgb = Some([(value >> 16) as u8, (value >> 8) as u8, value as u8]);
    }
    if number & 0x2000 != 0 {
        let _transparency = reader.bl()?;
    }
    Ok(((number & 0x1FFF) as i16, rgb))
}

/// A line, arc or circle in the drawing's units (WCS for a default extrusion).
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    Line { start: (f64, f64, f64), end: (f64, f64, f64) },
    Arc { center: (f64, f64, f64), radius: f64, start_angle: f64, end_angle: f64, extrusion: (f64, f64, f64) },
    Circle { center: (f64, f64, f64), radius: f64, extrusion: (f64, f64, f64) },
}

/// The entity data of a line, arc or circle (R13/R14), read from the reader that `read_envelope` returned; `None` for other types.
pub fn read_primitive(envelope: &ObjectEnvelope, reader: &mut BitReader<'_>) -> Result<Option<Primitive>> {
    let version = envelope.version;
    Ok(match envelope.object_type {
        TYPE_LINE => {
            let (start, end) = if version.r2000_plus() {
                // a "Z's are zero" bit, then raw x/y/z with defaults for the second point
                let zero_z = reader.bit()?;
                let start_x = reader.rd()?;
                let end_x = reader.dd(start_x)?;
                let start_y = reader.rd()?;
                let end_y = reader.dd(start_y)?;
                let (start_z, end_z) = if zero_z {
                    (0.0, 0.0)
                } else {
                    let start_z = reader.rd()?;
                    (start_z, reader.dd(start_z)?)
                };
                ((start_x, start_y, start_z), (end_x, end_y, end_z))
            } else {
                (reader.bd3()?, reader.bd3()?)
            };
            skip_thickness_and_extrusion(reader, version)?;
            Some(Primitive::Line { start, end })
        }
        TYPE_CIRCLE => {
            let center = reader.bd3()?;
            let radius = reader.bd()?;
            let (_, extrusion) = thickness_and_extrusion(reader, version)?;
            Some(Primitive::Circle { center, radius, extrusion })
        }
        TYPE_ARC => {
            let center = reader.bd3()?;
            let radius = reader.bd()?;
            let (_, extrusion) = thickness_and_extrusion(reader, version)?;
            let start_angle = reader.bd()?;
            let end_angle = reader.bd()?;
            Some(Primitive::Arc { center, radius, start_angle, end_angle, extrusion })
        }
        _ => None,
    })
}

/// BT (a BD in R13/R14, a bit followed optionally by a BD in R2000+) and BE (3BD), chapters 2.8 and 2.10.
fn thickness(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<f64> {
    if version.r2000_plus() && reader.bit()? {
        Ok(0.0)
    } else {
        reader.bd()
    }
}

/// BE: a 3BD in R13/R14; in R2000+ one bit, set for the default (0, 0, 1), else a 3BD.
pub(crate) fn extrusion(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<(f64, f64, f64)> {
    if version.r2000_plus() && reader.bit()? {
        Ok((0.0, 0.0, 1.0))
    } else {
        reader.bd3()
    }
}

fn thickness_and_extrusion(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<(f64, (f64, f64, f64))> {
    Ok((thickness(reader, version)?, extrusion(reader, version)?))
}

fn skip_thickness_and_extrusion(reader: &mut BitReader<'_>, version: DwgVersion) -> Result<()> {
    thickness_and_extrusion(reader, version).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The R14 line, arc and circle of the worked examples in chapter 20.4 of the specification, written out from the printed dumps: the
    /// length, the object and its check value.
    const LINE: [u8; 57] = [
        0x35, 0x00, 0x44, 0xC0, 0x73, 0x22, 0xE8, 0x08, 0x00, 0x01, 0x13, 0x00, 0x6B, 0xB5, 0x95, 0xB2, 0xD9, 0x24, 0x08, 0x04, 0x88, 0x93, 0xFD, 0xFD, 0x9A, 0x00,
        0xFA, 0x04, 0x53, 0xE6, 0xF4, 0xDB, 0xB6, 0xB6, 0x90, 0x20, 0x12, 0x02, 0x4F, 0xF7, 0xF6, 0x68, 0x03, 0xE8, 0x15, 0x4E, 0x08, 0x11, 0x82, 0x88, 0x7A, 0x88, 0x9A,
        0x03, 0x06, 0xFA, 0xFE,
    ];
    const ARC: [u8; 62] = [
        0x3A, 0x00, 0x44, 0x40, 0x59, 0x24, 0xE8, 0x08, 0x00, 0x05, 0x5B, 0x0F, 0x61, 0xAA, 0x41, 0xEB, 0xF9, 0xA0, 0x88, 0x05, 0xDD, 0x50, 0x53, 0x3A, 0x0A, 0x70, 0xEA,
        0x04, 0x13, 0xB4, 0xFD, 0xAC, 0x6D, 0xCB, 0x7A, 0x9F, 0xD4, 0x88, 0x6D, 0xE1, 0xF9, 0xBC, 0xBC, 0x60, 0x08, 0x00, 0x27, 0x5B, 0x70, 0xE5, 0x02, 0x68, 0x7A, 0x01,
        0x82, 0x88, 0x7E, 0x08, 0x33, 0x05, 0x91, 0x5F,
    ];
    const CIRCLE: [u8; 47] = [
        0x2B, 0x00, 0x44, 0x80, 0x64, 0xA0, 0xC8, 0x08, 0x00, 0x05, 0x5B, 0x0A, 0x88, 0xA1, 0xBF, 0x90, 0x3F, 0xC3, 0x48, 0x00, 0x45, 0x2D, 0xC2, 0xC7, 0x6F, 0x28, 0xFA,
        0x04, 0x6A, 0x9D, 0xCD, 0x75, 0xA2, 0x1A, 0x72, 0x9F, 0xD4, 0x98, 0x28, 0x87, 0xE0, 0x96, 0x50, 0x86, 0x6D, 0x36, 0x1C,
    ];

    fn read(bytes: &[u8]) -> (ObjectEnvelope, Primitive, usize) {
        let (envelope, mut reader) = read_envelope(bytes, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        let primitive = read_primitive(&envelope, &mut reader).expect("data").expect("a primitive");
        (envelope, primitive, reader.position())
    }

    #[test]
    fn the_line_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&LINE);
        assert_eq!((envelope.object_type, envelope.handle, envelope.length), (TYPE_LINE, 0xCC, 0x35));
        // the entity data ends exactly where the envelope says the object data ends (the size field is not counted in that number)
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Line { start, end } = primitive else { panic!("a line") };
        assert!([start.0, start.1, start.2, end.0, end.1, end.2].iter().all(|v| v.is_finite()));
        assert_ne!(start, end);
    }

    #[test]
    fn the_arc_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&ARC);
        assert_eq!((envelope.object_type, envelope.handle), (TYPE_ARC, 0x64));
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Arc { radius, start_angle, end_angle, extrusion, .. } = primitive else { panic!("an arc") };
        assert!(radius > 0.0 && radius.is_finite());
        assert!(start_angle.is_finite() && end_angle.is_finite());
        assert_eq!(extrusion, (0.0, 0.0, 1.0));
    }

    #[test]
    fn the_circle_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&CIRCLE);
        assert_eq!((envelope.object_type, envelope.handle), (TYPE_CIRCLE, 0x92));
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Circle { radius, extrusion, .. } = primitive else { panic!("a circle") };
        assert!(radius > 0.0 && radius.is_finite());
        assert_eq!(extrusion, (0.0, 0.0, 1.0));
    }

    #[test]
    fn a_changed_object_is_refused_and_other_types_give_no_primitive() {
        let mut bad = LINE;
        bad[20] ^= 0x01;
        assert!(read_envelope(&bad, 0, builtin_entity, DwgVersion::R14).unwrap_err().0.contains("check value"));
        assert!(read_envelope(&LINE, 1000, builtin_entity, DwgVersion::R14).is_err(), "an offset outside the data");
        assert!(read_envelope(&LINE[..30], 0, builtin_entity, DwgVersion::R14).is_err(), "cut short");
        // the same bytes read as a non-entity give no primitive (the type is not a line of a drawing we know to be an entity)
        let (mut envelope, mut reader) = read_envelope(&CIRCLE, 0, builtin_entity, DwgVersion::R14).unwrap();
        envelope.object_type = 0x32;
        assert_eq!(read_primitive(&envelope, &mut reader).unwrap(), None);
    }

    /// Bits written most significant first, for a hand-made polyline.
    fn bits(parts: &[(u64, u32)]) -> Vec<u8> {
        let all: Vec<bool> = parts.iter().flat_map(|(v, n)| (0..*n).rev().map(move |i| v >> i & 1 == 1)).collect();
        all.chunks(8).map(|ch| (0..8).fold(0u8, |a, i| a << 1 | u8::from(ch.get(i).copied().unwrap_or(false)))).collect()
    }

    #[test]
    fn a_light_polyline_reads_its_points_and_a_wild_count_is_refused() {
        // flag 512 (closed) as a bitshort in the short form, 2 points as a bitlong in the char form (01 + byte), then two raw doubles each
        let one = 1.0f64.to_le_bytes();
        let two = 2.0f64.to_le_bytes();
        let mut parts: Vec<(u64, u32)> = vec![(0, 2), (512 & 0xFF, 8), (512 >> 8, 8), (1, 2), (2, 8)];
        for v in [one, two, two, one] {
            for b in v {
                parts.push((u64::from(b), 8));
            }
        }
        let data = bits(&parts);
        let polyline = read_light_polyline(&mut BitReader::new(&data)).unwrap();
        assert!(polyline.closed);
        assert_eq!(polyline.points, vec![(1.0, 2.0), (2.0, 1.0)]);
        // a count far beyond what the data holds is an error, not an allocation
        let wild = bits(&[(0, 2), (0, 8), (0, 8), (0, 2), (0x7FFF_FFFF, 32)]);
        assert!(read_light_polyline(&mut BitReader::new(&wild)).is_err());
    }

    /// The R14 layer DEFPOINTS of chapter 20.4.54, from the printed dump.
    const LAYER: [u8; 31] = [
        0x1B, 0x00, 0x4C, 0xC0, 0x66, 0x6A, 0x20, 0x00, 0x00, 0x09, 0x09, 0x44, 0x45, 0x46, 0x50, 0x4F, 0x49, 0x4E, 0x54, 0x53, 0xC0, 0x41, 0xD0, 0x40, 0x8C, 0x14, 0x14,
        0x45, 0x48, 0x34, 0x8F,
    ];

    #[test]
    fn the_layer_of_the_specification_reads_with_its_name() {
        let (envelope, mut reader) = read_envelope(&LAYER, 0, builtin_entity, DwgVersion::R14).expect("envelope");
        assert_eq!((envelope.object_type, envelope.handle), (0x33, 0x99));
        let layer = read_layer(&envelope, &mut reader, DwgVersion::R14).expect("layer");
        assert_eq!(layer.name, "DEFPOINTS");
        assert!(!layer.frozen && !layer.locked);
    }

    #[test]
    fn handle_references_resolve_to_absolute_handles() {
        assert_eq!(absolute_handle(100, 5, 7), Some(7));
        assert_eq!(absolute_handle(100, 6, 0), Some(101));
        assert_eq!(absolute_handle(100, 8, 0), Some(99));
        assert_eq!(absolute_handle(100, 0xA, 5), Some(105));
        assert_eq!(absolute_handle(100, 0xC, 5), Some(95));
        assert_eq!(absolute_handle(3, 0xC, 5), None);
        assert_eq!(absolute_handle(3, 9, 5), None);
    }

    #[test]
    fn the_built_in_entity_table_separates_entities_from_table_objects() {
        for entity in [1, 7, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE, 0x2C, 0x4D] {
            assert!(builtin_entity(entity), "{entity}");
        }
        for object in [0x2A, 0x30, 0x32, 0x33, 0x4F, 500] {
            assert!(!builtin_entity(object), "{object}");
        }
    }
}

/// A lightweight polyline (chapter 20.4.85, R13/R14 form): 2D points with optional bulges (the tangent of a quarter of the arc's angle).
#[derive(Debug, Clone, PartialEq)]
pub struct LightPolyline {
    pub closed: bool,
    pub points: Vec<(f64, f64)>,
    /// One per point when present, else empty.
    pub bulges: Vec<f64>,
}

/// The data of a lightweight polyline, from the reader `read_envelope` returned. Its type number is not fixed: it is the number of the
/// class whose DXF name is `LWPOLYLINE`.
pub fn read_light_polyline(reader: &mut BitReader<'_>) -> Result<LightPolyline> {
    let flag = reader.bs()?;
    if flag & 4 != 0 {
        reader.bd()?; // constant width
    }
    if flag & 8 != 0 {
        reader.bd()?; // elevation
    }
    if flag & 2 != 0 {
        reader.bd()?; // thickness
    }
    if flag & 1 != 0 {
        reader.bd3()?; // normal
    }
    let count = reader.bl()?;
    let bulge_count = if flag & 16 != 0 { reader.bl()? } else { 0 };
    let width_count = if flag & 32 != 0 { reader.bl()? } else { 0 };
    // every point takes at least 2 bits per coordinate; refuse counts the data cannot hold
    let limit = reader.remaining() as i64 / 4;
    if [count, bulge_count, width_count].iter().any(|n| *n < 0 || i64::from(*n) > limit) {
        return Err(Error("DWG: a polyline claims more points than its data holds".to_string()));
    }
    let mut points = Vec::with_capacity(count as usize);
    for _ in 0..count {
        points.push(reader.rd2()?);
    }
    let mut bulges = Vec::with_capacity(bulge_count as usize);
    for _ in 0..bulge_count {
        bulges.push(reader.bd()?);
    }
    Ok(LightPolyline { closed: flag & 512 != 0, points, bulges })
}

/// Resolve a handle reference to an absolute handle (chapter 2.13): codes 2 to 5 are absolute, 6 and 8 are the handle of the object
/// itself plus or minus one, 0xA and 0xC plus or minus the stored value.
pub fn absolute_handle(own: u64, code: u8, value: u64) -> Option<u64> {
    match code {
        0..=5 => Some(value),
        6 => own.checked_add(1),
        8 => own.checked_sub(1),
        0xA => own.checked_add(value),
        0xC => own.checked_sub(value),
        _ => None,
    }
}

/// The handle of the layer an entity is drawn on (R13/R14: the handle stream follows the object data).
pub fn entity_layer(envelope: &ObjectEnvelope, file: &[u8], offset: u64) -> Result<u64> {
    let entity = envelope.entity.as_ref().ok_or_else(|| Error("DWG: an object that is not an entity has no layer".to_string()))?;
    let (_, mut reader) = read_envelope(file, offset, |_| true, envelope.version)?;
    // the handle stream starts where the object data ends (the size counts from after the length field)
    reader.skip_to(envelope.data_start.checked_add(envelope.data_bits as usize).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?)?;
    if entity.mode == 0 {
        reader.handle()?; // owner
    }
    for _ in 0..envelope.reactors.max(0) {
        reader.handle()?;
    }
    if !envelope.xdic_missing {
        reader.handle()?; // the extension dictionary (a null handle when there is none)
    }
    let (code, value) = reader.handle()?;
    absolute_handle(envelope.handle, code, value).ok_or_else(|| Error("DWG: a layer reference of an unknown kind".to_string()))
}

/// The handles of an object, from where its handle stream starts to the end of the object.
pub fn object_handles(envelope: &ObjectEnvelope, file: &[u8], offset: u64) -> Result<Vec<u64>> {
    let (_, mut reader) = read_envelope(file, offset, |_| true, envelope.version)?;
    reader.skip_to(envelope.data_start.checked_add(envelope.data_bits as usize).ok_or_else(|| Error("DWG: an object's data size overflows".to_string()))?)?;
    let mut handles = Vec::new();
    // far more than the handles of an entity, so that damaged data cannot run on
    while handles.len() < 64 {
        let Ok((code, value)) = reader.handle() else { break };
        handles.extend(absolute_handle(envelope.handle, code, value));
    }
    Ok(handles)
}

/// One entry of the layer table (chapter 20.4.54, R13/R14).
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub handle: u64,
    pub name: String,
    pub frozen: bool,
    pub locked: bool,
    /// The colour index as stored; negative when the layer is switched off.
    pub color: i16,
    /// The R2000+ line weight index (0..23); `None` in R13/R14, which have no line weight.
    pub lineweight: Option<u8>,
    /// An R2004+ true colour from the CMC form.
    pub rgb: Option<[u8; 3]>,
}

impl Layer {
    pub fn visible(&self) -> bool {
        !self.frozen && self.color >= 0
    }
}

pub fn read_layer(envelope: &ObjectEnvelope, reader: &mut ObjectReader<'_>, version: DwgVersion) -> Result<Layer> {
    let name = reader.text()?;
    reader.bit()?; // the 64 flag
    reader.bs()?; // xref index + 1
    reader.bit()?; // depends on an xref
    if version.r2000_plus() {
        // the flags are one bitshort: frozen 1, off 2, frozen-new 4, locked 8, plotting 16, line weight bits 5-9
        let values = reader.bs()?;
        let on = values & 2 == 0;
        let (mut color, rgb) = if version.r2004_plus() {
            // the R2004+ layer colour is CMC: a zero index, an RGB value and a flags byte with optional names
            let _index = reader.bs()?;
            let value = reader.bl()? as u32;
            let flags = reader.rc()?;
            if flags & 1 != 0 {
                let _name = reader.text()?;
            }
            if flags & 2 != 0 {
                let _book = reader.text()?;
            }
            (7, Some([(value >> 16) as u8, (value >> 8) as u8, value as u8]))
        } else {
            (reader.bs()?, None)
        };
        if !on {
            color = -color.abs();
        }
        return Ok(Layer {
            handle: envelope.handle,
            name,
            frozen: values & 1 != 0,
            locked: values & 8 != 0,
            color,
            lineweight: Some(((values >> 5) & 0x1F) as u8),
            rgb,
        });
    }
    let frozen = reader.bit()?;
    reader.bit()?; // the on flag: not reliable, the sign of the colour says whether the layer is off
    reader.bit()?; // frozen in new viewports
    let locked = reader.bit()?;
    let color = reader.bs()?;
    Ok(Layer { handle: envelope.handle, name, frozen, locked, color, lineweight: None, rgb: None })
}
