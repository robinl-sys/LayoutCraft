//! The class section (specification chapter 10.1, R13 to R15): the table of object classes a drawing defines. Entities and objects that are
//! not built in refer to these by class number.

use super::bits::{BitReader, TextStream};
use crate::{Error, Result};

/// The start and end sentinels of the class section (chapter 10.1).
const START: [u8; 16] = [0x8D, 0xA1, 0xC4, 0xB8, 0xC4, 0xA9, 0xF8, 0xC5, 0xC0, 0xDC, 0xF4, 0x5F, 0xE7, 0xCF, 0xB6, 0x8A];
const END: [u8; 16] = [0x72, 0x5E, 0x3B, 0x47, 0x3B, 0x56, 0x07, 0x3A, 0x3F, 0x23, 0x0B, 0xA0, 0x18, 0x30, 0x49, 0x75];

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    data.get(at..at + 4).map_or_else(|| Err(Error("DWG: the class section is cut short".to_string())), |slice| Ok(u32::from_le_bytes(slice.try_into().unwrap())))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDefinition {
    pub number: i16,
    /// In R14 a flag whether objects of the class can be moved, edited and so on.
    pub version: i16,
    pub application_name: String,
    pub cplusplus_name: String,
    pub dxf_name: String,
    pub was_a_zombie: bool,
    /// 0x1F2 for classes that produce entities, 0x1F3 for classes that produce objects.
    pub item_class_id: i16,
}

impl ClassDefinition {
    /// Whether objects of this class are entities (they can be drawn).
    pub fn is_entity(&self) -> bool {
        self.item_class_id == 0x1F2
    }
}

/// The classes in the data of the class section (what `class_section` returns).
pub fn classes(data: &[u8]) -> Result<Vec<ClassDefinition>> {
    let mut reader = BitReader::new(data);
    let mut out = Vec::new();
    // a class takes at least 2 + 2 + 3 * 2 + 1 + 2 bits; the data ends with the padding of its last byte
    while reader.remaining() >= 16 {
        out.push(ClassDefinition {
            number: reader.bs()?,
            version: reader.bs()?,
            application_name: reader.text()?,
            cplusplus_name: reader.text()?,
            dxf_name: reader.text()?,
            was_a_zombie: reader.bit()?,
            item_class_id: reader.bs()?,
        });
    }
    Ok(out)
}

/// The classes in the decompressed `AcDb:Classes` section of an R2007 file (chapter 10.1 and the R2007 section
/// layout): the records are at the start, their strings in a string stream at the end of the record data.
pub fn classes_r2007(data: &[u8]) -> Result<Vec<ClassDefinition>> {
    classes_with_string_stream(data, false)
}

/// The classes in the AC1024 (R2010) class section: the R2007 layout with one more bitlong (the high 32 bits of the size,
/// or an unknown) before the string-stream offset.
pub fn classes_r2010(data: &[u8]) -> Result<Vec<ClassDefinition>> {
    classes_with_string_stream(data, true)
}

fn classes_with_string_stream(data: &[u8], r2010: bool) -> Result<Vec<ClassDefinition>> {
    if data.get(..16) != Some(&START) {
        return Err(Error("DWG: the class section does not start with its sentinel".to_string()));
    }
    let size = usize::try_from(u32_at(data, 16)?).map_err(|_| Error("DWG: the class section is too large".to_string()))?;
    // R2010 inserts one more bitlong after the size; the string-stream offset follows it.
    let (offset_at, records_at) = if r2010 { (24, 28) } else { (20, 24) };
    let relative = usize::try_from(u32_at(data, offset_at)?).map_err(|_| Error("DWG: the class section is too large".to_string()))?;
    let flag = (offset_at * 8).checked_add(relative).and_then(|value| value.checked_sub(1)).ok_or_else(|| Error("DWG: the class string stream offset overflows".to_string()))?;
    let mut text = TextStream::at_flag(data, flag)?;
    let end = text.as_ref().map_or(flag, TextStream::start);
    let crc_at = flag.checked_add(1).ok_or_else(|| Error("DWG: the class string stream offset overflows".to_string()))?.div_ceil(8);
    if !r2010 && 20usize.checked_add(size) != Some(crc_at) {
        return Err(Error("DWG: the class section size and its end do not agree".to_string()));
    }
    if r2010 && 20usize.checked_add(size).is_none_or(|end| end > data.len()) {
        return Err(Error("DWG: the class section is cut short".to_string()));
    }
    if data.get(crc_at + 2..crc_at + 18) != Some(&END) {
        return Err(Error("DWG: the class section does not end with its sentinel".to_string()));
    }
    let mut reader = BitReader::new(data);
    reader.skip_to(records_at * 8)?;
    // A bitlong and a bit precede the records in R2007; their values are not used.
    reader.bl()?;
    reader.bit()?;
    let mut out = Vec::new();
    while reader.position() < end {
        let number = reader.bs()?;
        let version = reader.bs()?;
        let application_name = next_class_text(&mut text)?;
        let cplusplus_name = next_class_text(&mut text)?;
        let dxf_name = next_class_text(&mut text)?;
        let was_a_zombie = reader.bit()?;
        let item_class_id = reader.bs()?;
        // R2004+ adds five bitlongs (instance count, writing version, maintenance version and two unknown values).
        for _ in 0..5 {
            reader.bl()?;
        }
        out.push(ClassDefinition { number, version, application_name, cplusplus_name, dxf_name, was_a_zombie, item_class_id });
    }
    Ok(out)
}

fn next_class_text(text: &mut Option<TextStream<'_>>) -> Result<String> {
    match text {
        Some(stream) => stream.text(),
        None => Ok(String::new()),
    }
}

/// The classes in the decompressed `AcDb:Classes` section of an R2004 file (chapter 10.1 and the R2004 section
/// layout): the section's sentinels and size frame the bit-coded records; each record adds five bitlongs.
pub fn classes_r2004(data: &[u8]) -> Result<Vec<ClassDefinition>> {
    if data.get(..16) != Some(&START) {
        return Err(Error("DWG: the class section does not start with its sentinel".to_string()));
    }
    let size = u32_at(data, 16)? as usize;
    let end = 20usize.checked_add(size).ok_or_else(|| Error("DWG: the class section is too large".to_string()))?;
    let sentinel_end = end.checked_add(18).ok_or_else(|| Error("DWG: the class section is too large".to_string()))?;
    if data.get(end + 2..sentinel_end) != Some(&END) {
        return Err(Error("DWG: the class section does not end with its sentinel".to_string()));
    }
    let mut reader = BitReader::new(data.get(20..end).ok_or_else(|| Error("DWG: the class section is cut short".to_string()))?);
    // R2004 starts the records with the maximum class number, two zero bytes and a bit.
    reader.bs()?;
    reader.rc()?;
    reader.rc()?;
    reader.bit()?;
    let end = (end - 20) * 8;
    let mut out = Vec::new();
    // a class takes at least a class number, a version and the bits around them
    while reader.position() + 16 <= end {
        out.push(ClassDefinition {
            number: reader.bs()?,
            version: reader.bs()?,
            application_name: reader.text()?,
            cplusplus_name: reader.text()?,
            dxf_name: reader.text()?,
            was_a_zombie: reader.bit()?,
            item_class_id: reader.bs()?,
        });
        // R2004 adds five bitlongs (instance count, writing version, maintenance version and two unknown values).
        for _ in 0..5 {
            reader.bl()?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bits written the way the format writes them: a tiny writer for the tests.
    #[derive(Default)]
    struct Writer {
        bits: Vec<bool>,
    }

    impl Writer {
        fn push(&mut self, value: u64, count: u32) {
            for i in (0..count).rev() {
                self.bits.push(value >> i & 1 == 1);
            }
        }
        fn short(&mut self, value: i16) {
            // the short form always works (chapter 2.2)
            self.push(0, 2);
            self.push(u64::from(value as u16 & 0xFF), 8);
            self.push(u64::from(value as u16 >> 8), 8);
        }
        fn text(&mut self, value: &str) {
            self.short(value.len() as i16 + 1);
            for byte in value.bytes().chain([0]) {
                self.push(u64::from(byte), 8);
            }
        }
        fn bytes(&self) -> Vec<u8> {
            self.bits.chunks(8).map(|chunk| (0..8).fold(0u8, |acc, i| acc << 1 | u8::from(chunk.get(i).copied().unwrap_or(false)))).collect()
        }
    }

    #[test]
    fn classes_are_read_until_the_data_ends() {
        let mut writer = Writer::default();
        for (number, app, cpp, dxf, entity) in [(500, "ObjectDBX Classes", "AcDbDictionaryWithDefault", "ACDBDICTIONARYWDFLT", false), (501, "AutoCAD", "AcDbHatch", "HATCH", true)] {
            writer.short(number);
            writer.short(0);
            writer.text(app);
            writer.text(cpp);
            writer.text(dxf);
            writer.push(0, 1);
            writer.short(if entity { 0x1F2 } else { 0x1F3 });
        }
        let read = classes(&writer.bytes()).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!((read[0].number, read[0].cplusplus_name.as_str(), read[0].is_entity()), (500, "AcDbDictionaryWithDefault", false));
        assert_eq!((read[1].number, read[1].dxf_name.as_str(), read[1].is_entity()), (501, "HATCH", true));
    }

    #[test]
    fn r2004_classes_are_framed_and_add_the_five_bitlongs() {
        // the R2004 preamble, then one class with its inline strings and five bitlongs
        let mut records = Writer::default();
        records.short(500); // maximum class number
        records.push(0, 8); // RC 0
        records.push(0, 8); // RC 0
        records.push(1, 1); // B true
        records.short(500);
        records.short(0);
        records.text("AutoCAD");
        records.text("AcDbHatch");
        records.text("HATCH");
        records.push(0, 1); // not a zombie
        records.short(0x1F2); // an entity class
        for _ in 0..5 {
            records.push(2, 2); // BL 0
        }
        let data = records.bytes();
        let mut section = Vec::new();
        section.extend_from_slice(&START);
        section.extend_from_slice(&(data.len() as u32).to_le_bytes());
        section.extend_from_slice(&data);
        section.extend_from_slice(&[0, 0]); // the CRC is not checked here
        section.extend_from_slice(&END);
        let classes = classes_r2004(&section).expect("classes");
        assert_eq!(classes.len(), 1);
        assert_eq!((classes[0].number, classes[0].dxf_name.as_str(), classes[0].is_entity()), (500, "HATCH", true));

        section[0] = 0;
        assert!(classes_r2004(&section).is_err(), "a wrong start sentinel");
    }

    #[test]
    fn no_classes_is_an_empty_list_and_a_cut_class_is_an_error() {
        assert!(classes(&[]).unwrap().is_empty());
        let mut writer = Writer::default();
        writer.short(500);
        writer.short(0);
        writer.text("AutoCAD");
        let mut bytes = writer.bytes();
        bytes.truncate(bytes.len() - 3);
        assert!(classes(&bytes).is_err());
    }
}
