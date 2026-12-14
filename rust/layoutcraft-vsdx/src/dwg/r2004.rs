//! The R2004+ (AC1018, and the R2010 and later files that share its header) container: the encrypted file header, the
//! section page map, the section map, the per-page decompression, and the object map/objects/classes sections the drawing
//! reader uses. R2010's objects use the R2007 string/stream layouts with the R2010 handle-size header, which the drawing
//! reader handles in `objects.rs` and `draw.rs`; see `docs/64-dwg-reader.md`.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters
//! 4.1 (file header and its XOR mask), 4.2 (the page checksum), 4.3 to 4.5 (system pages and the two maps), 4.6 (the
//! masked data page header) and 4.7 (the R2004 LZ77 compression).
use super::ObjectLocation;
use crate::{Error, Result};
use std::collections::BTreeMap;

const MAGIC_LEN: usize = 0x6c;
/// The default largest page of a section (chapter 4.5); each section carries its own value.
const DEFAULT_MAX_PAGE: u32 = 0x7400;
/// The system section page types.
const PAGE_MAP_TYPE: u32 = 0x4163_0e3b;
const SECTION_MAP_TYPE: u32 = 0x4163_003b;
const DATA_PAGE_TYPE: u32 = 0x4163_043b;

fn error(what: impl Into<String>) -> Error {
    Error(format!("DWG (R2004): {}", what.into()))
}

/// Whether the file starts with the R2004 version string (`AC1018`).
pub fn is_r2004(data: &[u8]) -> bool {
    data.get(..6) == Some(b"AC1018")
}

/// Whether the file starts with the R2010 version string (`AC1024`).
pub fn is_r2010(data: &[u8]) -> bool {
    data.get(..6) == Some(b"AC1024")
}

/// Whether the file starts with the R2013 version string (`AC1027`).
pub fn is_r2013(data: &[u8]) -> bool {
    data.get(..6) == Some(b"AC1027")
}

/// Whether the file starts with the R2018 version string (`AC1032`).
pub fn is_r2018(data: &[u8]) -> bool {
    data.get(..6) == Some(b"AC1032")
}

/// Whether the file uses the R2004+ encrypted header and page maps: R2004 (`AC1018`) or R2010 and later
/// (`AC1024`, `AC1027`, `AC1032`).
pub fn is_r2004_plus(data: &[u8]) -> bool {
    ["AC1018", "AC1024", "AC1027", "AC1032"].iter().any(|version| data.get(..6) == Some(version.as_bytes()))
}

/// The R2004 file header data, after the encrypted 0x6c bytes at 0x80 were unmasked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub section_page_map_id: u32,
    /// The physical address of the section page map (the stored address plus 0x100).
    pub section_page_map_address: u64,
    pub section_map_id: u32,
}

/// One page of the file, by page number: where it starts and how much it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub address: u64,
    pub size: u32,
}

/// One page of a section's local map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionPage {
    /// The page number, an index into the section page map.
    pub number: u32,
    /// The stored payload after the page header.
    pub data_size: u32,
    /// The page's logical offset in the decompressed section.
    pub start: u64,
}

/// One section of the file: the object data, the handles, the classes and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub size: u64,
    pub max_page: u32,
    pub compressed: bool,
    pub encrypted: u32,
    pub pages: Vec<SectionPage>,
}

/// The parts of an R2004 file the reader needs before it can look at the objects.
#[derive(Debug, Clone)]
pub struct Package {
    pub header: Header,
    pub pages: BTreeMap<u32, Page>,
    pub sections: Vec<Section>,
}

/// What an R2004 file's object sections hold: the object map, the object data, and the class table.
pub struct Objects {
    pub map: Vec<ObjectLocation>,
    /// The AcDb:AcDbObjects section; the map's offsets are relative to its first byte.
    pub objects: Vec<u8>,
    pub classes: Vec<u8>,
}

impl Package {
    /// The object map, the object data and the classes of the file.
    pub fn objects(&self, data: &[u8]) -> Result<Objects> {
        let handles = self.section_bytes(data, "AcDb:Handles")?.ok_or_else(|| error("no AcDb:Handles section"))?;
        let objects = self.section_bytes(data, "AcDb:AcDbObjects")?.ok_or_else(|| error("no AcDb:AcDbObjects section"))?;
        let classes = self.section_bytes(data, "AcDb:Classes")?.unwrap_or_default();
        Ok(Objects { map: super::container::object_map_entries(&handles)?, objects, classes })
    }

    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|section| section.name == name)
    }

    /// The decompressed bytes of the named section.
    pub fn section_bytes(&self, data: &[u8], name: &str) -> Result<Option<Vec<u8>>> {
        let Some(section) = self.section(name) else { return Ok(None) };
        section_bytes(data, section, &self.pages).map(Some)
    }
}

/// Read the header, the two maps and the section list.
pub fn load(data: &[u8]) -> Result<Package> {
    let header = read_header(data)?;
    let pages = read_page_map(data, &header)?;
    let sections = read_sections(data, &header, &pages)?;
    Ok(Package { header, pages, sections })
}

/// The mask the file header's 0x6c bytes are XOR'ed with: a linear congruential generator (chapter 4.1).
fn magic_sequence() -> [u8; MAGIC_LEN] {
    let mut seed: u32 = 1;
    let mut out = [0u8; MAGIC_LEN];
    for byte in &mut out {
        seed = seed.wrapping_mul(0x0003_43fd).wrapping_add(0x0026_9ec3);
        *byte = (seed >> 0x10) as u8;
    }
    out
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    bytes.get(at..at.checked_add(4).ok_or_else(|| error("cut short"))?).map_or_else(|| Err(error("cut short")), |slice| Ok(u32::from_le_bytes(slice.try_into().unwrap())))
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64> {
    bytes.get(at..at.checked_add(8).ok_or_else(|| error("cut short"))?).map_or_else(|| Err(error("cut short")), |slice| Ok(u64::from_le_bytes(slice.try_into().unwrap())))
}

/// Decrypt and read the R2004+ file header data.
pub fn read_header(data: &[u8]) -> Result<Header> {
    if !is_r2004_plus(data) {
        return Err(error("not an R2004+ file"));
    }
    let encrypted = data.get(0x80..0x80 + MAGIC_LEN).ok_or_else(|| error("the encrypted header is cut short"))?;
    let decrypted: Vec<u8> = encrypted.iter().zip(magic_sequence()).map(|(byte, mask)| byte ^ mask).collect();
    if decrypted.get(..11) != Some(b"AcFssFcAJMB") {
        return Err(error("the file header does not decrypt to its signature"));
    }
    Ok(Header {
        section_page_map_id: u32_at(&decrypted, 0x50)?,
        section_page_map_address: u64_at(&decrypted, 0x54)?.saturating_add(0x100),
        section_map_id: u32_at(&decrypted, 0x5c)?,
    })
}

/// The page checksum of chapter 4.2: two sums modulo 0xFFF1.
fn checksum(seed: u32, data: &[u8]) -> u32 {
    let mut sum1 = seed & 0xffff;
    let mut sum2 = seed >> 0x10;
    for chunk in data.chunks(0x15b0) {
        for byte in chunk {
            sum1 = sum1.wrapping_add(u32::from(*byte));
            sum2 = sum2.wrapping_add(sum1);
        }
        sum1 %= 0xFFF1;
        sum2 %= 0xFFF1;
    }
    (sum2 << 0x10) | (sum1 & 0xffff)
}

/// A cursor over a compressed or plain byte stream.
struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn byte(&mut self) -> Result<u8> {
        let byte = *self.data.get(self.at).ok_or_else(|| error("the compressed stream is cut short"))?;
        self.at += 1;
        Ok(byte)
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(count).ok_or_else(|| error("the compressed stream is cut short"))?;
        let bytes = self.data.get(self.at..end).ok_or_else(|| error("the compressed stream is cut short"))?;
        self.at = end;
        Ok(bytes)
    }
}

/// The literal length of chapter 4.7: the low nibble, with 0 reading continuation bytes (a 0x00 adds 0xFF), then
/// three more bytes. A high nibble set means the byte is an opcode, so the caller checks that first.
fn literal_count(code: u8, cursor: &mut Cursor<'_>) -> Result<usize> {
    let mut low = usize::from(code & 0x0f);
    if low == 0 {
        low = 0x0f;
        loop {
            let byte = cursor.byte()?;
            if byte == 0 {
                low += 0xff;
            } else {
                low += usize::from(byte);
                break;
            }
        }
    }
    Ok(low + 3)
}

/// The compressed-byte count of chapter 4.7: some low bits, a continuation form when they are zero, then two more.
fn compressed_bytes(code: u8, valid: u8, cursor: &mut Cursor<'_>) -> Result<usize> {
    let mut count = usize::from(code & valid);
    if count == 0 {
        loop {
            let byte = cursor.byte()?;
            if byte == 0 {
                count += 0xff;
            } else {
                count += usize::from(byte) + usize::from(valid);
                break;
            }
        }
    }
    Ok(count + 2)
}

/// The two-byte offset of chapter 4.7: the first byte's low two bits are the literal count. Returns that first byte.
fn two_byte_offset(offset: &mut usize, added: usize, cursor: &mut Cursor<'_>) -> Result<u8> {
    let first = cursor.byte()?;
    *offset |= usize::from(first) >> 2;
    *offset |= usize::from(cursor.byte()?) << 6;
    *offset += added;
    Ok(first)
}

/// Decompress an R2004 LZ77 stream (chapter 4.7) to at most `expected` bytes.
pub fn decompress(input: &[u8], expected: usize) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(input);
    let mut out = Vec::with_capacity(expected.min(1 << 20));
    let mut opcode = cursor.byte()?;
    // A first opcode above 0x11 is itself a literal run of that many bytes less 17.
    if opcode > 0x11 {
        out.extend_from_slice(cursor.take(usize::from(opcode) - 17)?);
        opcode = cursor.byte()?;
    }
    if opcode & 0xf0 == 0 {
        let literals = literal_count(opcode, &mut cursor)?;
        out.extend_from_slice(cursor.take(literals)?);
        opcode = cursor.byte()?;
    }
    while opcode != 0x11 {
        let (compressed, offset) = if !(0x10..0x40).contains(&opcode) {
            let compressed = usize::from(opcode >> 4) - 1;
            let second = cursor.byte()?;
            let offset = usize::from((opcode >> 2) & 0x03) + (usize::from(second) << 2) + 1;
            (compressed, offset)
        } else if opcode < 0x20 {
            let compressed = compressed_bytes(opcode, 0x07, &mut cursor)?;
            let mut offset = (usize::from(opcode) & 0x08) << 11;
            opcode = two_byte_offset(&mut offset, 0x4000, &mut cursor)?;
            (compressed, offset)
        } else {
            let compressed = compressed_bytes(opcode, 0x1f, &mut cursor)?;
            let mut offset = 0;
            opcode = two_byte_offset(&mut offset, 1, &mut cursor)?;
            (compressed, offset)
        };
        if offset == 0 || offset > out.len() {
            return Err(error("a compressed reference points before the output"));
        }
        // the copy may overlap its own output, so copy one byte at a time
        for _ in 0..compressed {
            let byte = out[out.len() - offset];
            out.push(byte);
            if out.len() > expected {
                return Err(error("the decompressed data is larger than its page"));
            }
        }
        let mut literals = usize::from(opcode & 0x03);
        if literals == 0 {
            opcode = cursor.byte()?;
            if opcode & 0xf0 == 0 {
                literals = literal_count(opcode, &mut cursor)?;
            }
        }
        if literals > 0 {
            out.extend_from_slice(cursor.take(literals)?);
            opcode = cursor.byte()?;
            if out.len() > expected {
                return Err(error("the decompressed data is larger than its page"));
            }
        }
    }
    Ok(out)
}

/// A decoded system section page: its type, the size before compression and the decompressed data.
fn system_page(data: &[u8], address: u64) -> Result<Vec<u8>> {
    let at = usize::try_from(address).map_err(|_| error("a page address outside the file"))?;
    let header = data.get(at..at + 0x14).ok_or_else(|| error("a system page is cut short"))?;
    let kind = u32_at(header, 0)?;
    if kind != PAGE_MAP_TYPE && kind != SECTION_MAP_TYPE {
        return Err(error("a system page has an unknown type"));
    }
    let decompressed = u32_at(header, 4)? as usize;
    let compressed = u32_at(header, 8)? as usize;
    let compression = u32_at(header, 0x0c)?;
    let payload = data.get(at + 0x14..at + 0x14 + compressed).ok_or_else(|| error("a system page is cut short"))?;
    match compression {
        1 => Ok(payload.to_vec()),
        2 => decompress(payload, decompressed),
        other => Err(error(format!("a system page uses unknown compression {other}"))),
    }
}

/// The global section page map: page number to file address and size (chapter 4.4).
fn read_page_map(data: &[u8], header: &Header) -> Result<BTreeMap<u32, Page>> {
    let bytes = system_page(data, header.section_page_map_address)?;
    let mut pages = BTreeMap::new();
    let mut address = 0x100u64;
    let mut at = 0usize;
    while let Some(number) = bytes.get(at..at + 4) {
        let number = i32::from_le_bytes(number.try_into().unwrap());
        let Some(size) = bytes.get(at + 4..at + 8) else { break };
        let size = u32::from_le_bytes(size.try_into().unwrap());
        if number > 0 {
            pages.insert(number as u32, Page { address, size });
            at += 8;
        } else {
            // a gap: parent, left, right and a zero follow the size
            at += 8 + 16;
        }
        address = address.saturating_add(u64::from(size));
    }
    Ok(pages)
}

/// The section map: what sections the file holds and which pages each uses (chapter 4.5).
fn read_sections(data: &[u8], header: &Header, pages: &BTreeMap<u32, Page>) -> Result<Vec<Section>> {
    let address = pages.get(&header.section_map_id).ok_or_else(|| error("the section map page is not in the page map"))?.address;
    let bytes = system_page(data, address)?;
    let count = u32_at(&bytes, 0)? as usize;
    let mut sections = Vec::new();
    let mut at = 0x14usize;
    for _ in 0..count {
        let size = u64_at(&bytes, at)?;
        let page_count = u32_at(&bytes, at + 8)? as usize;
        let max_page = u32_at(&bytes, at + 0x0c).unwrap_or(DEFAULT_MAX_PAGE);
        let compressed = u32_at(&bytes, at + 0x14)? == 2;
        let encrypted = u32_at(&bytes, at + 0x1c)?;
        let name_bytes = bytes.get(at + 0x20..at + 0x60).ok_or_else(|| error("a section description is cut short"))?;
        let name = String::from_utf8_lossy(name_bytes.split(|byte| *byte == 0).next().unwrap_or(&[])).to_string();
        at += 0x60;
        let mut section_pages = Vec::with_capacity(page_count);
        for _ in 0..page_count {
            section_pages.push(SectionPage {
                number: u32_at(&bytes, at)?,
                data_size: u32_at(&bytes, at + 4)?,
                start: u64_at(&bytes, at + 8)?,
            });
            at += 16;
        }
        sections.push(Section { name, size, max_page, compressed, encrypted, pages: section_pages });
    }
    Ok(sections)
}

/// A decoded data section page header (chapter 4.6).
struct PageHeader {
    data_size: u32,
    page_size: u32,
    start: u64,
    header_checksum: u32,
    data_checksum: u32,
    raw: [u8; 32],
}

fn data_page_header(raw: &[u8], address: u32) -> Result<PageHeader> {
    if raw.len() < 32 {
        return Err(error("a data page header is cut short"));
    }
    let mask = 0x4164_536b ^ address;
    let mut words = [0u32; 8];
    let mut bytes = [0u8; 32];
    for (index, word) in words.iter_mut().enumerate() {
        let at = index * 4;
        *word = u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) ^ mask;
        bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
    }
    if words[0] != DATA_PAGE_TYPE {
        return Err(error("a data page has an unknown type"));
    }
    Ok(PageHeader {
        data_size: words[2],
        page_size: words[3],
        start: u64::from(words[4]) | (u64::from(words[5]) << 32),
        header_checksum: words[6],
        data_checksum: words[7],
        raw: bytes,
    })
}

/// The decompressed bytes of a section, from its pages.
fn section_bytes(data: &[u8], section: &Section, pages: &BTreeMap<u32, Page>) -> Result<Vec<u8>> {
    if section.encrypted == 1 {
        return Err(error(format!("the section {} is encrypted", section.name)));
    }
    let mut out: Vec<u8> = Vec::with_capacity(usize::try_from(section.size).unwrap_or(0));
    for page in &section.pages {
        let map = pages.get(&page.number).ok_or_else(|| error("a section page is not in the page map"))?;
        let at = usize::try_from(map.address).map_err(|_| error("a page address outside the file"))?;
        let raw = data.get(at..at + 32).ok_or_else(|| error("a data page is cut short"))?;
        let header = data_page_header(raw, map.address as u32)?;
        if header.data_size != page.data_size {
            return Err(error("a data page's size does not match its section map"));
        }
        if header.start != page.start {
            return Err(error("a data page's start offset does not match its section map"));
        }
        if header.page_size < header.data_size.saturating_add(32) {
            return Err(error("a data page is smaller than its payload"));
        }
        let payload = data.get(at + 32..at + 32 + header.data_size as usize).ok_or_else(|| error("a data page is cut short"))?;
        if checksum(0, payload) != header.data_checksum {
            return Err(error("a data page's check value does not match"));
        }
        // the header check uses the data check as its seed, with its own check field zeroed
        let mut header_without_check = header.raw;
        header_without_check[0x18..0x1c].fill(0);
        if checksum(header.data_checksum, &header_without_check) != header.header_checksum {
            return Err(error("a data page header's check value does not match"));
        }
        let body = if section.compressed { decompress(payload, section.max_page as usize)? } else { payload.to_vec() };
        if out.len() < page.start as usize {
            out.resize(page.start as usize, 0);
        }
        out.extend_from_slice(&body);
        if out.len() > section.size as usize && section.size > 0 {
            out.truncate(section.size as usize);
        }
    }
    if section.size > 0 {
        out.resize(section.size as usize, 0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real AC1032 (R2018) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1032_file_container_reads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1032/sample_AC1032.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        for (name, size, pages) in [
            ("AcDb:AcDbObjects", 1_192_851, 41),
            ("AcDb:Handles", 2_642, 1),
            ("AcDb:Classes", 6_296, 1),
            ("AcDb:Header", 870, 1),
        ] {
            let section = package.section(name).expect(name);
            assert_eq!((section.size, section.pages.len()), (size, pages), "{name}");
        }
        let objects = package.objects(&file).expect("objects");
        assert_eq!(objects.map.len(), 842);
        assert_eq!(objects.objects.len(), 1_192_851);
        assert_eq!(objects.classes.len(), 6_296);
        assert_eq!(crate::dwg::classes_r2010(&objects.classes).expect("classes").len(), 50);
    }

    /// A real AC1027 (R2013) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1027_file_container_reads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1027/sample_AC1027.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        for (name, size, pages) in [
            ("AcDb:AcDbObjects", 1_196_380, 41),
            ("AcDb:Handles", 2_725, 1),
            ("AcDb:Classes", 6_296, 1),
            ("AcDb:Header", 870, 1),
        ] {
            let section = package.section(name).expect(name);
            assert_eq!((section.size, section.pages.len()), (size, pages), "{name}");
        }
        let objects = package.objects(&file).expect("objects");
        assert_eq!(objects.map.len(), 865);
        assert_eq!(objects.objects.len(), 1_196_380);
        assert_eq!(objects.classes.len(), 6_296);
        assert_eq!(crate::dwg::classes_r2010(&objects.classes).expect("classes").len(), 50);
    }

    /// A real AC1024 (R2010) file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    /// R2010 uses the R2004 encrypted header and maps, so the container reads even though its objects do not yet.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1024_file_container_reads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1024/sample_AC1024.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        for (name, size, pages) in [
            ("AcDb:AcDbObjects", 1_589_684, 54),
            ("AcDb:Handles", 2_972, 1),
            ("AcDb:Classes", 6_296, 1),
            ("AcDb:Header", 869, 1),
        ] {
            let section = package.section(name).expect(name);
            assert_eq!((section.size, section.pages.len()), (size, pages), "{name}");
        }
        let objects = package.objects(&file).expect("objects");
        assert_eq!(objects.map.len(), 923);
        assert_eq!(objects.objects.len(), 1_589_684);
        assert_eq!(objects.classes.len(), 6_296);
    }

    /// A real AC1018 file from another product, kept private (`docs/38-private-fixtures.md`); skipped when absent.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1018_file_reads_its_container_classes_and_sections() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1018/sample_AC1018.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        let objects = package.objects(&file).expect("objects");
        assert_eq!(objects.map.len(), 1_014);
        assert_eq!(objects.objects.len(), 1_298_807);
        let classes = crate::dwg::classes_r2004(&objects.classes).expect("classes");
        assert_eq!(classes.len(), 51);
        for name in ["MULTILEADER", "MESH", "DATATABLE", "LAYOUT"] {
            assert!(classes.iter().any(|class| class.dxf_name == name), "the {name} class is read");
        }
        for (name, size) in [("AcDb:Handles", 3_236), ("AcDb:AcDbObjects", 1_298_807), ("AcDb:Classes", 3_720), ("AcDb:Header", 630)] {
            let bytes = package.section_bytes(&file, name).expect("read").expect("section");
            assert_eq!(bytes.len(), size, "{name}");
        }
    }

    #[test]
    fn the_mask_and_the_header_fields_are_read() {
        let magic = magic_sequence();
        assert_eq!(&magic[..4], &[0x29, 0x23, 0xbe, 0x84], "the published mask");
        let mut file = vec![0u8; 0x80 + MAGIC_LEN];
        file[..6].copy_from_slice(b"AC1018");
        let mut header = [0u8; MAGIC_LEN];
        header[..11].copy_from_slice(b"AcFssFcAJMB");
        header[0x50..0x54].copy_from_slice(&7u32.to_le_bytes());
        header[0x54..0x5c].copy_from_slice(&0x1234u64.to_le_bytes());
        header[0x5c..0x60].copy_from_slice(&9u32.to_le_bytes());
        for index in 0..MAGIC_LEN {
            file[0x80 + index] = header[index] ^ magic[index];
        }
        let read = read_header(&file).expect("header");
        assert_eq!(read.section_page_map_id, 7);
        assert_eq!(read.section_page_map_address, 0x1234 + 0x100);
        assert_eq!(read.section_map_id, 9);
        file[0x80] ^= 1;
        assert!(read_header(&file).is_err());
    }

    #[test]
    fn literals_and_a_back_reference_decompress() {
        // four literals "abcd", then a copy of four bytes from four bytes back, and the end opcode
        // opcode 0x5C copies four bytes; its low offset bits and a zero byte give offset 4, then 0x11 ends
        let stream = [0x01, b'a', b'b', b'c', b'd', 0x5c, 0x00, 0x11];
        assert_eq!(decompress(&stream, 8).unwrap(), b"abcdabcd");
        let literal = [0x02, b'h', b'e', b'l', b'l', b'o', 0x11];
        assert_eq!(decompress(&literal, 5).unwrap(), b"hello");
        assert!(decompress(&[0x02, b'a', b'b'], 2).is_err(), "cut short");
    }

    #[test]
    fn a_system_page_map_and_its_pages_are_read() {
        // a page map with page 1 (size 0x40) and page 2 (a gap of 0x20), all as plain data
        let mut map = Vec::new();
        map.extend_from_slice(&1i32.to_le_bytes());
        map.extend_from_slice(&0x40u32.to_le_bytes());
        map.extend_from_slice(&(-2i32).to_le_bytes());
        map.extend_from_slice(&0x20u32.to_le_bytes());
        map.extend_from_slice(&[0u8; 16]); // the gap's parent/left/right/zero
        map.extend_from_slice(&2i32.to_le_bytes());
        map.extend_from_slice(&0x10u32.to_le_bytes());
        let file = system_page_bytes(PAGE_MAP_TYPE, &map);
        let header = Header { section_page_map_id: 1, section_page_map_address: 0, section_map_id: 2 };
        let pages = read_page_map(&file, &header).expect("pages");
        assert_eq!(pages.get(&1).unwrap().address, 0x100);
        assert_eq!(pages.get(&1).unwrap().size, 0x40);
        assert_eq!(pages.get(&2).unwrap().address, 0x100 + 0x40 + 0x20);
        assert_eq!(pages.get(&2).unwrap().size, 0x10);
    }

    #[test]
    fn a_masked_data_page_header_is_decoded() {
        let address = 0x400u32;
        let mut header = [0u8; 32];
        for (index, word) in [DATA_PAGE_TYPE, 3, 0x30, 0x50, 0, 0, 0, 0].iter().enumerate() {
            header[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        let mask = 0x4164_536b ^ address;
        let mut raw = [0u8; 32];
        for index in 0..8 {
            let word = u32::from_le_bytes(header[index * 4..index * 4 + 4].try_into().unwrap()) ^ mask;
            raw[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        let decoded = data_page_header(&raw, address).expect("header");
        assert_eq!((decoded.data_size, decoded.page_size, decoded.start), (0x30, 0x50, 0));
    }

    fn system_page_bytes(kind: u32, data: &[u8]) -> Vec<u8> {
        let mut page = Vec::new();
        page.extend_from_slice(&kind.to_le_bytes());
        page.extend_from_slice(&(data.len() as u32).to_le_bytes());
        page.extend_from_slice(&(data.len() as u32).to_le_bytes());
        page.extend_from_slice(&1u32.to_le_bytes()); // not compressed
        page.extend_from_slice(&0u32.to_le_bytes());
        page.extend_from_slice(data);
        page
    }
}
