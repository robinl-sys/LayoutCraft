//! The R2007 (AC1021) container and objects: the Reed-Solomon encoded file header, its compressed-header descriptor, the
//! R21 decompressor, the page and section maps that lead to the sections, and the object map/objects/classes sections
//! (stages 1 to 4). See `docs/64-dwg-reader.md`.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters
//! 5.1 to 5.4 (the file header, page map and section map), 5.10 (the R21 decompression), 5.12 (the 64-bit CRC) and 5.13
//! (Reed-Solomon: system pages are (255, 239), section pages (255, 251)). An intact AC1021 file written by another product
//! was used to check the decompressor against its stored header size and file size, the maps and section bytes against
//! their sizes, names and block checks, and every stored 64-bit CRC.
//!
//! One damaged symbol in each RS codeword is corrected; a codeword with more than one error is refused. The file-header,
//! map and section-page CRCs of chapter 5.12 are checked as well.
use super::crc64;
use super::ObjectLocation;
use crate::{Error, Result};
use std::collections::BTreeMap;

/// The version string of an R2007 file.
pub fn is_r2007(data: &[u8]) -> bool {
    data.get(..6) == Some(b"AC1021")
}

/// The size of the RS-encoded header block: 3 codewords of 255 bytes.
const HEADER_ENCODED: usize = 3 * 255;
/// The data bytes of a system-page codeword.
const SYSTEM_K: usize = 239;
/// The encoded header codewords (factor 3).
const HEADER_BLOCKS: usize = 3;
/// The size of the file-header data after decompression (chapter 5.2).
pub const HEADER_DATA: usize = 0x110;

fn error(what: impl Into<String>) -> Error {
    Error(format!("DWG (R2007): {}", what.into()))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    bytes.get(at..at + 4).map_or_else(|| Err(error("cut short")), |slice| Ok(u32::from_le_bytes(slice.try_into().unwrap())))
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64> {
    bytes.get(at..at + 8).map_or_else(|| Err(error("cut short")), |slice| Ok(u64::from_le_bytes(slice.try_into().unwrap())))
}

fn i64_at(bytes: &[u8], at: usize) -> Result<i64> {
    bytes.get(at..at + 8).map_or_else(|| Err(error("cut short")), |slice| Ok(i64::from_le_bytes(slice.try_into().unwrap())))
}

/// The file header as far as the meta data goes: the descriptor of the compressed header, and that compressed header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub crc: u64,
    pub key: u64,
    pub compressed_crc: u64,
    /// Positive: `compressed` is R21-compressed; negative: it is the plain header data.
    pub compressed_len: i32,
    pub length2: u32,
    pub compressed: Vec<u8>,
}

impl Header {
    /// The decompressed file-header data: [`HEADER_DATA`] bytes, starting with the header size and the file size
    /// (chapter 5.2). A negative `compressed_len` means the stored data is the plain header (chapter 5.2).
    pub fn decompress(&self) -> Result<Vec<u8>> {
        if self.compressed_len <= 0 {
            return Ok(self.compressed.clone());
        }
        let data = decompress_r21(&self.compressed, HEADER_DATA)?;
        if data.len() != HEADER_DATA {
            return Err(error("the file header decompressed to the wrong size"));
        }
        Ok(data)
    }
}

/// The Galois field of one RS code, from its primitive polynomial (chapter 5.13).
struct RsField {
    alpha: [u8; 256],
    /// The exponent of each non-zero value; 255 marks zero.
    index: [u8; 256],
}

fn rs_field(data_len: usize) -> Result<RsField> {
    let polynomial: [u8; 8] = match data_len {
        239 => [1, 0, 0, 1, 0, 1, 1, 0],
        251 => [1, 0, 1, 1, 1, 0, 0, 0],
        _ => return Err(error("an RS codeword has an unknown data size")),
    };
    let mut alpha = [0u8; 256];
    let mut index = [0u8; 256];
    let mut mask = 1u16;
    for bit in 0..8 {
        alpha[bit] = mask as u8;
        index[mask as usize] = bit as u8;
        if polynomial[bit] != 0 {
            alpha[8] ^= mask as u8;
        }
        mask <<= 1;
    }
    index[alpha[8] as usize] = 8;
    mask >>= 1;
    for exponent in 9..255 {
        let previous = u16::from(alpha[exponent - 1]);
        let value = if previous >= mask {
            u16::from(alpha[8]) ^ ((previous ^ mask) << 1)
        } else {
            previous << 1
        };
        alpha[exponent] = value as u8;
        index[value as usize] = exponent as u8;
    }
    index[0] = 255;
    Ok(RsField { alpha, index })
}

fn rs_mul(field: &RsField, a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    field.alpha[(usize::from(field.index[usize::from(a)]) + usize::from(field.index[usize::from(b)])) % 255]
}

fn rs_div(field: &RsField, a: u8, b: u8) -> Result<u8> {
    if a == 0 {
        return Ok(0);
    }
    if b == 0 {
        return Err(error("an RS division by zero"));
    }
    Ok(field.alpha[(usize::from(field.index[usize::from(a)]) + 255 - usize::from(field.index[usize::from(b)])) % 255])
}

fn rs_syndromes(field: &RsField, codeword: &[u8], parity: usize) -> Vec<u8> {
    (1..=parity)
        .map(|root| {
            codeword
                .iter()
                .enumerate()
                .fold(0u8, |sum, (position, &byte)| sum ^ rs_mul(field, byte, field.alpha[(root * position) % 255]))
        })
        .collect()
}

/// Correct one damaged symbol of an RS codeword, or leave it alone when it is intact. More than one error is refused
/// (this is a single-error correction, enough for one damaged byte in a page).
fn rs_correct(field: &RsField, codeword: &mut [u8], data_len: usize) -> Result<()> {
    let parity = codeword.len().checked_sub(data_len).ok_or_else(|| error("an RS codeword is too short"))?;
    if parity < 2 {
        return Err(error("an RS codeword has too little parity"));
    }
    let syndromes = rs_syndromes(field, codeword, parity);
    if syndromes.iter().all(|syndrome| *syndrome == 0) {
        return Ok(());
    }
    if syndromes[0] == 0 {
        return Err(error("an RS codeword has more than one error"));
    }
    let ratio = rs_div(field, syndromes[1], syndromes[0])?;
    if ratio == 0 {
        return Err(error("an RS codeword has more than one error"));
    }
    let position = usize::from(field.index[usize::from(ratio)]);
    let magnitude = rs_div(field, syndromes[0], field.alpha[position])?;
    for (index, &syndrome) in syndromes.iter().enumerate() {
        if syndrome != rs_mul(field, magnitude, field.alpha[((index + 1) * position) % 255]) {
            return Err(error("an RS codeword has more than one error"));
        }
    }
    codeword[position] ^= magnitude;
    if rs_syndromes(field, codeword, parity).iter().any(|syndrome| *syndrome != 0) {
        return Err(error("an RS codeword could not be corrected"));
    }
    Ok(())
}

/// Take the `out_len` systematic data bytes out of `blocks` interleaved RS(255, `data_len`) codewords, correcting one
/// damaged symbol in each. The codewords are interleaved byte by byte: the first data byte of every codeword, then the
/// second, and so on. The last codeword may be partial.
fn rs_data(encoded: &[u8], out_len: usize, blocks: usize, data_len: usize) -> Result<Vec<u8>> {
    let needed = blocks.checked_mul(255).ok_or_else(|| error("an RS block count overflows"))?;
    if encoded.len() < needed {
        return Err(error("the RS-encoded data is cut short"));
    }
    if data_len > 255 || out_len > blocks.checked_mul(data_len).ok_or_else(|| error("an RS block count overflows"))? {
        return Err(error("the RS-encoded data has the wrong size"));
    }
    let field = rs_field(data_len)?;
    let mut out = Vec::with_capacity(out_len);
    let mut remaining = out_len;
    for block in 0..blocks {
        let mut codeword = [0u8; 255];
        for (position, byte) in codeword.iter_mut().enumerate() {
            *byte = encoded[block + position * blocks];
        }
        rs_correct(&field, &mut codeword, data_len)?;
        let size = remaining.min(data_len);
        out.extend_from_slice(&codeword[..size]);
        remaining -= size;
    }
    Ok(out)
}

/// Read the meta data: the RS-encoded header at 0x80 and its compressed-header descriptor.
pub fn read_header(data: &[u8]) -> Result<Header> {
    if !is_r2007(data) {
        return Err(error("not an R2007 file"));
    }
    let encoded = data.get(0x80..0x80 + HEADER_ENCODED).ok_or_else(|| error("the RS-encoded header is cut short"))?;
    let decoded = rs_data(encoded, HEADER_BLOCKS * SYSTEM_K, HEADER_BLOCKS, SYSTEM_K)?;
    let compressed_len = u32_at(&decoded, 0x18)? as i32;
    let length = compressed_len.unsigned_abs() as usize;
    let compressed = decoded.get(0x20..0x20 + length).ok_or_else(|| error("the compressed header is cut short"))?.to_vec();
    Ok(Header {
        crc: u64_at(&decoded, 0)?,
        key: u64_at(&decoded, 8)?,
        compressed_crc: u64_at(&decoded, 0x10)?,
        compressed_len,
        length2: u32_at(&decoded, 0x1c)?,
        compressed,
    })
}

/// The file data starts here; the page maps' offsets are relative to it (chapter 5.1).
const DATA_START: usize = 0x480;
/// A system page (a page map or the section map) is a run of RS(255, 239) codewords (chapter 5.13).
const SYSTEM_PAGE_DATA: usize = 239;
/// A section page whose section encoding is 4 is a run of RS(255, 251) codewords (chapter 5.4).
const SECTION_PAGE_DATA: usize = 251;
/// The section encoding that Reed-Solomon encodes each page.
const ENCODING_RS: u64 = 4;

/// The file-header metadata of chapter 5.2 after R21 decompression (0x110 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub header_size: u64,
    pub file_size: u64,
    pub pages_map_crc_compressed: u64,
    pub pages_map_correction: u64,
    pub pages_map_crc_seed: u64,
    pub map2_offset: u64,
    pub map2_id: u64,
    pub pages_map_offset: u64,
    pub pages_map_id: u64,
    pub header2_offset: u64,
    pub pages_map_size_compressed: u64,
    pub pages_map_size_uncompressed: u64,
    pub pages_amount: u64,
    pub pages_max_id: u64,
    pub pages_map_crc_uncompressed: u64,
    pub sections_amount: u64,
    pub sections_map_crc_uncompressed: u64,
    pub sections_map_size_compressed: u64,
    pub sections_map2_id: u64,
    pub sections_map_id: u64,
    pub sections_map_size_uncompressed: u64,
    pub sections_map_crc_compressed: u64,
    pub sections_map_correction: u64,
    pub sections_map_crc_seed: u64,
    pub stream_version: u64,
    pub crc_seed: u64,
    pub crc_seed_encoded: u64,
    pub random_seed: u64,
    pub header_crc: u64,
}

impl Metadata {
    fn read(data: &[u8]) -> Result<Self> {
        Ok(Self {
            header_size: u64_at(data, 0x00)?,
            file_size: u64_at(data, 0x08)?,
            pages_map_crc_compressed: u64_at(data, 0x10)?,
            pages_map_correction: u64_at(data, 0x18)?,
            pages_map_crc_seed: u64_at(data, 0x20)?,
            map2_offset: u64_at(data, 0x28)?,
            map2_id: u64_at(data, 0x30)?,
            pages_map_offset: u64_at(data, 0x38)?,
            pages_map_id: u64_at(data, 0x40)?,
            header2_offset: u64_at(data, 0x48)?,
            pages_map_size_compressed: u64_at(data, 0x50)?,
            pages_map_size_uncompressed: u64_at(data, 0x58)?,
            pages_amount: u64_at(data, 0x60)?,
            pages_max_id: u64_at(data, 0x68)?,
            pages_map_crc_uncompressed: u64_at(data, 0x80)?,
            sections_amount: u64_at(data, 0xa0)?,
            sections_map_crc_uncompressed: u64_at(data, 0xa8)?,
            sections_map_size_compressed: u64_at(data, 0xb0)?,
            sections_map2_id: u64_at(data, 0xb8)?,
            sections_map_id: u64_at(data, 0xc0)?,
            sections_map_size_uncompressed: u64_at(data, 0xc8)?,
            sections_map_crc_compressed: u64_at(data, 0xd0)?,
            sections_map_correction: u64_at(data, 0xd8)?,
            sections_map_crc_seed: u64_at(data, 0xe0)?,
            stream_version: u64_at(data, 0xe8)?,
            crc_seed: u64_at(data, 0xf0)?,
            crc_seed_encoded: u64_at(data, 0xf8)?,
            random_seed: u64_at(data, 0x100)?,
            header_crc: u64_at(data, 0x108)?,
        })
    }
}

impl Header {
    /// The decompressed file-header metadata (chapter 5.2), with its two 64-bit checks verified (chapter 5.12).
    pub fn metadata(&self) -> Result<Metadata> {
        let data = self.decompress()?;
        let compressed_crc = crc64::crc64(&self.compressed, crc64::seed2(0, self.compressed.len()), false);
        if compressed_crc != self.compressed_crc {
            return Err(error("the compressed header's CRC-64 does not match"));
        }
        let stored = u64_at(&data, 0x108)?;
        let mut checked = data.clone();
        checked[0x108..0x110].fill(0);
        if crc64::crc64(&checked, crc64::seed2(0, checked.len()), false) != stored {
            return Err(error("the file header's CRC-64 does not match"));
        }
        Metadata::read(&data)
    }
}

/// One page of the file by page id: where it starts (relative to [`DATA_START`]) and its stored size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub address: u64,
    pub size: u64,
}

/// One page of a section's local map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionPage {
    /// The page's logical offset in the decompressed section.
    pub offset: u64,
    /// The page's full uncompressed size; the last page may be shorter (`decompressed_size`).
    pub size: u64,
    /// The page's id in the file's page map.
    pub page: u64,
    pub decompressed_size: u64,
    pub compressed_size: u64,
    pub checksum: u64,
    pub crc: u64,
    /// A gap in the section, filled with zeroes; it has no stored page.
    pub empty: bool,
}

/// One section of the file: the object data, the handles, the classes and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    /// The section's total decompressed size.
    pub size: u64,
    /// The largest page size the writer used for the section.
    pub max_page: u64,
    pub encryption: u64,
    pub hash: u64,
    pub encoding: u64,
    pub pages: Vec<SectionPage>,
}

/// The parts of an R2007 file the reader needs before it can look at the objects.
#[derive(Debug, Clone)]
pub struct Package {
    pub metadata: Metadata,
    pub pages: BTreeMap<u64, Page>,
    pub sections: Vec<Section>,
}

/// Read the metadata, the page map and the section map of an R2007 file (chapters 5.1 to 5.4).
pub fn load(data: &[u8]) -> Result<Package> {
    let header = read_header(data)?;
    let metadata = header.metadata()?;
    let pages = read_page_map(data, &metadata)?;
    let sections = read_sections(data, &metadata, &pages)?;
    Ok(Package { metadata, pages, sections })
}

/// What an R2007 file's object sections hold: the object map, the object data and the class table.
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

    /// The decompressed bytes of the named section, or `None` when the file has no such section.
    pub fn section_bytes(&self, data: &[u8], name: &str) -> Result<Option<Vec<u8>>> {
        let Some(section) = self.section(name) else { return Ok(None) };
        let mut out = Vec::new();
        for page in &section.pages {
            if page.empty {
                let zeros = to_usize(page.decompressed_size)?;
                out.resize(out.len().checked_add(zeros).ok_or_else(|| error("a section is too large"))?, 0);
                continue;
            }
            let record = self.pages.get(&page.page).ok_or_else(|| error(format!("no page {} for section {}", page.page, section.name)))?;
            let at = DATA_START.checked_add(to_usize(record.address)?).ok_or_else(|| error("a page offset overflows"))?;
            let size = to_usize(record.size)?;
            let end = at.checked_add(size).ok_or_else(|| error("a section page is cut short"))?;
            let raw = data.get(at..end).ok_or_else(|| error("a section page is cut short"))?;
            let compressed = to_usize(page.compressed_size)?;
            let decompressed = to_usize(page.decompressed_size)?;
            let bytes = if section.encoding == ENCODING_RS {
                let aligned = compressed.checked_add(7).ok_or_else(|| error("a section page size overflows"))? & !7;
                let blocks = aligned.div_ceil(SECTION_PAGE_DATA);
                let decoded_len = blocks.checked_mul(SECTION_PAGE_DATA).ok_or_else(|| error("a section page size overflows"))?;
                let decoded = rs_data(raw, decoded_len, blocks, SECTION_PAGE_DATA)?;
                let source = decoded.get(..compressed).ok_or_else(|| error("a section page is cut short"))?;
                if crc64::crc64(source, crc64::seed1(0, compressed), true) != page.crc {
                    return Err(error("a section page's CRC-64 does not match"));
                }
                expand_page(source, compressed, decompressed)?
            } else {
                let source = raw.get(..compressed).ok_or_else(|| error("a section page is cut short"))?;
                if crc64::crc64(source, crc64::seed1(0, compressed), true) != page.crc {
                    return Err(error("a section page's CRC-64 does not match"));
                }
                expand_page(source, compressed, decompressed)?
            };
            out.extend_from_slice(&bytes);
        }
        Ok(Some(out))
    }
}

/// The page map of chapter 5.3: a sequence of `size | id` pairs, the address accumulating from the first pair.
fn read_page_map(data: &[u8], metadata: &Metadata) -> Result<BTreeMap<u64, Page>> {
    let (map, compressed) = page_bytes(
        data,
        metadata.pages_map_offset,
        metadata.pages_map_size_compressed,
        metadata.pages_map_size_uncompressed,
        metadata.pages_map_correction,
        SYSTEM_PAGE_DATA,
    )?;
    if crc64::crc64(&map, crc64::seed1(0, map.len()), true) != metadata.pages_map_crc_uncompressed {
        return Err(error("the page map's CRC-64 does not match"));
    }
    if crc64::crc64(&compressed, crc64::seed1(0, compressed.len()), true) != metadata.pages_map_crc_compressed {
        return Err(error("the compressed page map's CRC-64 does not match"));
    }
    parse_page_records(&map, data.len())
}

fn parse_page_records(map: &[u8], file_len: usize) -> Result<BTreeMap<u64, Page>> {
    if !map.len().is_multiple_of(16) {
        return Err(error("the page map ends in a partial record"));
    }
    let mut pages = BTreeMap::new();
    let mut address = 0u64;
    for record in map.as_chunks::<16>().0 {
        let size = i64_at(record, 0)?;
        let id = i64_at(record, 8)?;
        if size < 0 {
            return Err(error("a page has a negative size"));
        }
        let size = size as u64;
        let end = address.checked_add(size).ok_or_else(|| error("a page address overflows"))?;
        if end.checked_add(DATA_START as u64).is_none_or(|end| end > file_len as u64) {
            return Err(error("a page lies past the end of the file"));
        }
        // A negative page id marks a copy of a page; the page map index is its absolute value.
        pages.insert(id.unsigned_abs(), Page { address, size });
        address = end;
    }
    Ok(pages)
}

/// The section map of chapter 5.4, kept in the page named by `SectionsMapId`.
fn read_sections(data: &[u8], metadata: &Metadata, pages: &BTreeMap<u64, Page>) -> Result<Vec<Section>> {
    let record = pages.get(&metadata.sections_map_id).ok_or_else(|| error("no page for the section map"))?;
    let (map, compressed) = page_bytes(
        data,
        record.address,
        metadata.sections_map_size_compressed,
        metadata.sections_map_size_uncompressed,
        metadata.sections_map_correction,
        SYSTEM_PAGE_DATA,
    )?;
    if crc64::crc64(&map, crc64::seed1(0, map.len()), true) != metadata.sections_map_crc_uncompressed {
        return Err(error("the section map's CRC-64 does not match"));
    }
    if crc64::crc64(&compressed, crc64::seed1(0, compressed.len()), true) != metadata.sections_map_crc_compressed {
        return Err(error("the compressed section map's CRC-64 does not match"));
    }
    parse_section_map(&map)
}

fn parse_section_map(map: &[u8]) -> Result<Vec<Section>> {
    let mut sections = Vec::new();
    let mut at = 0usize;
    while at < map.len() {
        let size = take_u64(map, &mut at)?;
        let max_page = take_u64(map, &mut at)?;
        let encryption = take_u64(map, &mut at)?;
        let hash = take_u64(map, &mut at)?;
        let name_len = take_i64(map, &mut at)?;
        let _unknown = take_u64(map, &mut at)?;
        let encoding = take_u64(map, &mut at)?;
        let page_count = take_u64(map, &mut at)?;
        if name_len < 0 {
            return Err(error("a section name has a negative length"));
        }
        let name_len = to_usize(name_len as u64)?;
        let end = at.checked_add(name_len).ok_or_else(|| error("a section name is cut short"))?;
        let name_bytes = map.get(at..end).ok_or_else(|| error("a section name is cut short"))?;
        at = end;
        let name = utf16_name(name_bytes)?;
        if name.is_empty() {
            // The empty trailer ends the map.
            break;
        }
        let page_count = to_usize(page_count)?;
        if page_count > (map.len() - at) / 56 {
            return Err(error("the section page list is cut short"));
        }
        let mut pages = Vec::with_capacity(page_count);
        let mut offset = 0u64;
        for _ in 0..page_count {
            let page_offset = take_u64(map, &mut at)?;
            let page_size = take_i64(map, &mut at)?;
            let page_id = take_i64(map, &mut at)?;
            let decompressed_size = take_u64(map, &mut at)?;
            let compressed_size = take_u64(map, &mut at)?;
            let checksum = take_u64(map, &mut at)?;
            let crc = take_u64(map, &mut at)?;
            if page_size < 0 {
                return Err(error("a section page has a negative size"));
            }
            if offset < page_offset {
                // A gap is a page of zeroes that the writer did not store.
                pages.push(SectionPage {
                    offset,
                    size: page_offset - offset,
                    page: 0,
                    decompressed_size: page_offset - offset,
                    compressed_size: 0,
                    checksum: 0,
                    crc: 0,
                    empty: true,
                });
            } else if offset > page_offset {
                return Err(error("a section page overlaps the one before it"));
            }
            pages.push(SectionPage {
                offset: page_offset,
                size: page_size as u64,
                page: page_id.unsigned_abs(),
                decompressed_size,
                compressed_size,
                checksum,
                crc,
                empty: false,
            });
            offset = page_offset.checked_add(decompressed_size).ok_or_else(|| error("a section offset overflows"))?;
        }
        sections.push(Section { name, size, max_page, encryption, hash, encoding, pages });
    }
    Ok(sections)
}

/// The bytes of one section page after its page-level RS decoding and R21 decompression.
fn expand_page(source: &[u8], compressed: usize, decompressed: usize) -> Result<Vec<u8>> {
    if compressed == decompressed {
        return source.get(..decompressed).map(<[u8]>::to_vec).ok_or_else(|| error("a section page is cut short"));
    }
    let out = decompress_r21(source, decompressed)?;
    if out.len() != decompressed {
        return Err(error("a section page decompressed to the wrong size"));
    }
    Ok(out)
}

/// A system page's decompressed bytes and the compressed bytes the R21 decompressor read (what its CRC covers).
fn page_bytes(data: &[u8], offset: u64, compressed: u64, uncompressed: u64, correction: u64, data_len: usize) -> Result<(Vec<u8>, Vec<u8>)> {
    let compressed = to_usize(compressed)?;
    let uncompressed = to_usize(uncompressed)?;
    let correction = to_usize(correction)?;
    let aligned = compressed.checked_add(7).ok_or_else(|| error("a system page size overflows"))? & !7;
    let total = aligned.checked_mul(correction).ok_or_else(|| error("a system page size overflows"))?;
    let blocks = total.div_ceil(data_len);
    let length = blocks.checked_mul(255).ok_or_else(|| error("a system page size overflows"))?;
    let at = DATA_START.checked_add(to_usize(offset)?).ok_or_else(|| error("a system page offset overflows"))?;
    let end = at.checked_add(length).ok_or_else(|| error("a system page is cut short"))?;
    let encoded = data.get(at..end).ok_or_else(|| error("a system page is cut short"))?;
    let decoded = rs_data(encoded, total, blocks, data_len)?;
    let source = decoded.get(..compressed).ok_or_else(|| error("a system page is cut short"))?;
    let out = decompress_r21(source, uncompressed)?;
    if out.len() != uncompressed {
        return Err(error("a system page decompressed to the wrong size"));
    }
    Ok((out, source.to_vec()))
}

fn take_u64(bytes: &[u8], at: &mut usize) -> Result<u64> {
    let value = u64_at(bytes, *at)?;
    *at = at.checked_add(8).ok_or_else(|| error("a record is cut short"))?;
    Ok(value)
}

fn take_i64(bytes: &[u8], at: &mut usize) -> Result<i64> {
    let value = i64_at(bytes, *at)?;
    *at = at.checked_add(8).ok_or_else(|| error("a record is cut short"))?;
    Ok(value)
}

fn utf16_name(bytes: &[u8]) -> Result<String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(error("a section name has an odd length"));
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let name = String::from_utf16(&units).map_err(|_| error("a section name is not valid UTF-16"))?;
    Ok(name.replace('\0', ""))
}

fn to_usize(value: u64) -> Result<usize> {
    usize::try_from(value).map_err(|_| error("a size is too large for this machine"))
}

/// Decompress one R21 (R2007) block (chapter 5.10) to at most `max_len` bytes.
///
/// The block is an LZ77 stream: a literal run, then a back-reference, then again. A run of literals is stored in
/// 32-byte chunks whose four 8-byte blocks are in reverse order, with a table of copy shapes for the remainder of 1 to
/// 31 bytes; this is why the literal copy is not a plain `copy_from_slice`. A back-reference copies forward from the
/// already decompressed output, so overlapping copies repeat the preceding bytes. The output grows as the stream is
/// read, and a stream that would pass `max_len` is refused.
pub fn decompress_r21(source: &[u8], max_len: usize) -> Result<Vec<u8>> {
    Reader::new(source).run(max_len)
}

/// A cursor over one R21 block, with the pending literal or back-reference length and offset.
struct Reader<'a> {
    source: &'a [u8],
    /// The next source byte to read.
    at: usize,
    /// The end of the block: the source is not read past it.
    end: usize,
    op_code: u8,
    length: usize,
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(source: &'a [u8]) -> Self {
        Self { source, at: 0, end: source.len(), op_code: 0, length: 0, offset: 0 }
    }

    fn byte(&mut self) -> Result<u8> {
        if self.at >= self.end {
            return Err(error("the R21 data is cut short"));
        }
        let byte = *self.source.get(self.at).ok_or_else(|| error("the R21 data is cut short"))?;
        self.at += 1;
        Ok(byte)
    }

    fn run(mut self, max_len: usize) -> Result<Vec<u8>> {
        let Some(first) = self.source.first().copied() else {
            return Err(error("the R21 block is empty"));
        };
        self.op_code = first;
        self.at = 1;
        let mut out = Vec::new();
        if self.at >= self.end {
            return Ok(out);
        }
        // A first opcode of 0x2? carries the length of the first continuation in its fourth byte.
        if self.op_code >> 4 == 2 {
            let marker = *self.source.get(3).ok_or_else(|| error("the R21 data is cut short"))?;
            self.at = 4;
            self.length = usize::from(marker & 0x07);
        }
        let mut dest = 0usize;
        while self.at < self.end {
            if self.length == 0 {
                self.read_literal_length()?;
            }
            let end = dest.checked_add(self.length).ok_or_else(|| error("the R21 data expands too far"))?;
            if end > max_len {
                return Err(error("the R21 data expands past its size"));
            }
            out.resize(end, 0);
            copy_literals(self.source, self.at, &mut out, dest, self.length)?;
            self.at += self.length;
            dest = end;
            if self.at >= self.end {
                break;
            }
            dest = self.copy_matches(&mut out, dest, max_len)?;
        }
        Ok(out)
    }

    /// The length of a literal run: the opcode plus 8, extended at 0x17 and by 16-bit words at 0xff.
    fn read_literal_length(&mut self) -> Result<()> {
        let mut length = usize::from(self.op_code) + 8;
        if length == 0x17 {
            let mut next = usize::from(self.byte()?);
            length = length.checked_add(next).ok_or_else(|| error("the R21 literal length overflows"))?;
            if next == 0xff {
                loop {
                    next = usize::from(self.byte()?) | (usize::from(self.byte()?) << 8);
                    length = length.checked_add(next).ok_or_else(|| error("the R21 literal length overflows"))?;
                    if next != 0xffff {
                        break;
                    }
                }
            }
        }
        self.length = length;
        Ok(())
    }

    /// Copy a back-reference from the output, then the next one when the stream does not end there.
    fn copy_matches(&mut self, out: &mut Vec<u8>, mut dest: usize, max_len: usize) -> Result<usize> {
        self.length = 0;
        self.op_code = self.byte()?;
        self.read_match()?;
        loop {
            let from = dest.checked_sub(self.offset).ok_or_else(|| error("the R21 back-reference is out of range"))?;
            let end = dest.checked_add(self.length).ok_or_else(|| error("the R21 data expands too far"))?;
            if end > max_len {
                return Err(error("the R21 data expands past its size"));
            }
            out.resize(end, 0);
            // Byte by byte, so that an overlapping match repeats the bytes it has just written.
            for index in 0..self.length {
                out[dest + index] = out[from + index];
            }
            dest = end;
            self.length = usize::from(self.op_code & 0x07);
            if self.length != 0 || self.at >= self.end {
                break;
            }
            self.op_code = self.byte()?;
            let high = self.op_code >> 4;
            if high == 0 {
                break;
            }
            if high == 15 {
                self.op_code &= 0x0f;
            }
            self.read_match()?;
        }
        Ok(dest)
    }

    /// Read the length and offset of one back-reference from the opcode and the bytes after it (chapter 5.10).
    fn read_match(&mut self) -> Result<()> {
        let op_code = self.op_code;
        let (length, offset) = match op_code >> 4 {
            0 => {
                let low = usize::from(self.byte()?);
                self.op_code = self.byte()?;
                let length = usize::from(op_code & 0x0f) + 0x13 + usize::from((self.op_code >> 3) & 0x10);
                let offset = (usize::from(self.op_code & 0x78) << 5) + 1 + low;
                (length, offset)
            }
            1 => {
                let low = usize::from(self.byte()?);
                self.op_code = self.byte()?;
                let length = usize::from(op_code & 0x0f) + 3;
                let offset = (usize::from(self.op_code & 0xf8) << 5) + 1 + low;
                (length, offset)
            }
            2 => {
                let low = usize::from(self.byte()?);
                let high = usize::from(self.byte()?);
                let mut offset = (high << 8) | low;
                let mut length = usize::from(op_code & 0x07);
                if op_code & 0x08 == 0 {
                    self.op_code = self.byte()?;
                    length += usize::from(self.op_code & 0xf8);
                } else {
                    offset += 1;
                    length += usize::from(self.byte()?) << 3;
                    self.op_code = self.byte()?;
                    length = (usize::from(self.op_code & 0xf8) << 8) + length + 0x100;
                }
                (length, offset)
            }
            _ => {
                let low = usize::from(op_code & 0x0f);
                self.op_code = self.byte()?;
                let length = usize::from(op_code >> 4);
                let offset = (usize::from(self.op_code & 0xf8) << 1) + low + 1;
                (length, offset)
            }
        };
        self.length = length;
        self.offset = offset;
        Ok(())
    }
}

fn copy_in_order(source: &[u8], at: usize, out: &mut [u8], to: usize, count: usize) -> Result<()> {
    let from = source.get(at..at.checked_add(count).ok_or_else(|| error("the R21 data is cut short"))?).ok_or_else(|| error("the R21 data is cut short"))?;
    let into = out.get_mut(to..to.checked_add(count).ok_or_else(|| error("the R21 data expands past its size"))?).ok_or_else(|| error("the R21 data expands past its size"))?;
    into.copy_from_slice(from);
    Ok(())
}

fn copy_reversed(source: &[u8], at: usize, out: &mut [u8], to: usize, count: usize) -> Result<()> {
    let end = at.checked_add(count).ok_or_else(|| error("the R21 data is cut short"))?;
    for index in 0..count {
        let byte = *source.get(end - 1 - index).ok_or_else(|| error("the R21 data is cut short"))?;
        *out.get_mut(to + index).ok_or_else(|| error("the R21 data expands past its size"))? = byte;
    }
    Ok(())
}

/// Copy a literal run: 32-byte chunks of reversed 8-byte blocks, then a remainder of 1 to 31 bytes in the shape the
/// format stores it (chapter 5.10). The chunks and remainders use the same copy forms, so a run that is not a multiple
/// of 32 still ends in the right bytes.
fn copy_literals(source: &[u8], mut at: usize, out: &mut [u8], mut to: usize, mut count: usize) -> Result<()> {
    while count >= 32 {
        copy_in_order(source, at + 24, out, to, 4)?;
        copy_in_order(source, at + 28, out, to + 4, 4)?;
        copy_in_order(source, at + 16, out, to + 8, 4)?;
        copy_in_order(source, at + 20, out, to + 12, 4)?;
        copy_in_order(source, at + 8, out, to + 16, 4)?;
        copy_in_order(source, at + 12, out, to + 20, 4)?;
        copy_in_order(source, at, out, to + 24, 4)?;
        copy_in_order(source, at + 4, out, to + 28, 4)?;
        at += 32;
        to += 32;
        count -= 32;
    }
    match count {
        0 => {}
        1 => copy_in_order(source, at, out, to, 1)?,
        2 => copy_reversed(source, at, out, to, 2)?,
        3 => copy_reversed(source, at, out, to, 3)?,
        4 => copy_in_order(source, at, out, to, 4)?,
        5 => {
            copy_in_order(source, at + 4, out, to, 1)?;
            copy_in_order(source, at, out, to + 1, 4)?;
        }
        6 => {
            copy_in_order(source, at + 5, out, to, 1)?;
            copy_in_order(source, at + 1, out, to + 1, 4)?;
            copy_in_order(source, at, out, to + 5, 1)?;
        }
        7 => {
            copy_reversed(source, at + 5, out, to, 2)?;
            copy_in_order(source, at + 1, out, to + 2, 4)?;
            copy_in_order(source, at, out, to + 6, 1)?;
        }
        8 => copy_in_order(source, at, out, to, 8)?,
        9 => {
            copy_in_order(source, at + 8, out, to, 1)?;
            copy_in_order(source, at, out, to + 1, 8)?;
        }
        10 => {
            copy_in_order(source, at + 9, out, to, 1)?;
            copy_in_order(source, at + 1, out, to + 1, 8)?;
            copy_in_order(source, at, out, to + 9, 1)?;
        }
        11 => {
            copy_reversed(source, at + 9, out, to, 2)?;
            copy_in_order(source, at + 1, out, to + 2, 8)?;
            copy_in_order(source, at, out, to + 10, 1)?;
        }
        12 => {
            copy_in_order(source, at + 8, out, to, 4)?;
            copy_in_order(source, at, out, to + 4, 8)?;
        }
        13 => {
            copy_in_order(source, at + 12, out, to, 1)?;
            copy_in_order(source, at + 8, out, to + 1, 4)?;
            copy_in_order(source, at, out, to + 5, 8)?;
        }
        14 => {
            copy_in_order(source, at + 13, out, to, 1)?;
            copy_in_order(source, at + 9, out, to + 1, 4)?;
            copy_in_order(source, at + 1, out, to + 5, 8)?;
            copy_in_order(source, at, out, to + 13, 1)?;
        }
        15 => {
            copy_reversed(source, at + 13, out, to, 2)?;
            copy_in_order(source, at + 9, out, to + 2, 4)?;
            copy_in_order(source, at + 1, out, to + 6, 8)?;
            copy_in_order(source, at, out, to + 14, 1)?;
        }
        16 => {
            // The specification's 16-byte copy writes the second 8-byte half first.
            copy_in_order(source, at + 8, out, to, 8)?;
            copy_in_order(source, at, out, to + 8, 8)?;
        }
        17 => {
            copy_in_order(source, at + 9, out, to, 8)?;
            copy_in_order(source, at + 8, out, to + 8, 1)?;
            copy_in_order(source, at, out, to + 9, 8)?;
        }
        18 => {
            copy_in_order(source, at + 17, out, to, 1)?;
            copy_in_order(source, at + 9, out, to + 1, 8)?;
            copy_in_order(source, at + 1, out, to + 9, 8)?;
            copy_in_order(source, at, out, to + 17, 1)?;
        }
        19 => {
            copy_reversed(source, at + 16, out, to, 3)?;
            copy_in_order(source, at + 8, out, to + 3, 8)?;
            copy_in_order(source, at, out, to + 11, 8)?;
        }
        20 => {
            copy_in_order(source, at + 16, out, to, 4)?;
            copy_in_order(source, at + 8, out, to + 4, 8)?;
            copy_in_order(source, at, out, to + 12, 8)?;
        }
        21 => {
            copy_in_order(source, at + 20, out, to, 1)?;
            copy_in_order(source, at + 16, out, to + 1, 4)?;
            copy_in_order(source, at + 8, out, to + 5, 8)?;
            copy_in_order(source, at, out, to + 13, 8)?;
        }
        22 => {
            copy_reversed(source, at + 20, out, to, 2)?;
            copy_in_order(source, at + 16, out, to + 2, 4)?;
            copy_in_order(source, at + 8, out, to + 6, 8)?;
            copy_in_order(source, at, out, to + 14, 8)?;
        }
        23 => {
            copy_reversed(source, at + 20, out, to, 3)?;
            copy_in_order(source, at + 16, out, to + 3, 4)?;
            copy_in_order(source, at + 8, out, to + 7, 8)?;
            copy_in_order(source, at, out, to + 15, 8)?;
        }
        24 => {
            copy_in_order(source, at + 16, out, to, 8)?;
            copy_in_order(source, at + 8, out, to + 8, 8)?;
            copy_in_order(source, at, out, to + 16, 8)?;
        }
        25 => {
            copy_in_order(source, at + 17, out, to, 8)?;
            copy_in_order(source, at + 16, out, to + 8, 1)?;
            copy_in_order(source, at + 8, out, to + 9, 8)?;
            copy_in_order(source, at, out, to + 17, 8)?;
        }
        26 => {
            copy_in_order(source, at + 25, out, to, 1)?;
            copy_in_order(source, at + 17, out, to + 1, 8)?;
            copy_in_order(source, at + 16, out, to + 9, 1)?;
            copy_in_order(source, at + 8, out, to + 10, 8)?;
            copy_in_order(source, at, out, to + 18, 8)?;
        }
        27 => {
            copy_reversed(source, at + 25, out, to, 2)?;
            copy_in_order(source, at + 17, out, to + 2, 8)?;
            copy_in_order(source, at + 16, out, to + 10, 1)?;
            copy_in_order(source, at + 8, out, to + 11, 8)?;
            copy_in_order(source, at, out, to + 19, 8)?;
        }
        28 => {
            copy_in_order(source, at + 24, out, to, 4)?;
            copy_in_order(source, at + 16, out, to + 4, 8)?;
            copy_in_order(source, at + 8, out, to + 12, 8)?;
            copy_in_order(source, at, out, to + 20, 8)?;
        }
        29 => {
            copy_in_order(source, at + 28, out, to, 1)?;
            copy_in_order(source, at + 24, out, to + 1, 4)?;
            copy_in_order(source, at + 16, out, to + 5, 8)?;
            copy_in_order(source, at + 8, out, to + 13, 8)?;
            copy_in_order(source, at, out, to + 21, 8)?;
        }
        30 => {
            copy_reversed(source, at + 28, out, to, 2)?;
            copy_in_order(source, at + 24, out, to + 2, 4)?;
            copy_in_order(source, at + 16, out, to + 6, 8)?;
            copy_in_order(source, at + 8, out, to + 14, 8)?;
            copy_in_order(source, at, out, to + 22, 8)?;
        }
        31 => {
            copy_in_order(source, at + 30, out, to, 1)?;
            copy_in_order(source, at + 26, out, to + 1, 4)?;
            copy_in_order(source, at + 18, out, to + 5, 8)?;
            copy_in_order(source, at + 10, out, to + 13, 8)?;
            copy_in_order(source, at + 2, out, to + 21, 8)?;
            copy_reversed(source, at, out, to + 29, 2)?;
        }
        _ => return Err(error("the R21 literal length is out of range")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generator polynomial of the code, in log form, as chapter 5.13 builds it.
    fn rs_generator(field: &RsField, parity: usize) -> Vec<u8> {
        let mut generator = vec![0u8; parity + 1];
        generator[0] = 2;
        generator[1] = 1;
        for i in 2..=parity {
            generator[i] = 1;
            for j in (1..i).rev() {
                generator[j] = if generator[j] != 0 {
                    generator[j - 1] ^ field.alpha[(usize::from(field.index[usize::from(generator[j])]) + i) % 255]
                } else {
                    generator[j - 1]
                };
            }
            generator[0] = field.alpha[(usize::from(field.index[usize::from(generator[0])]) + i) % 255];
        }
        for value in &mut generator {
            *value = field.index[usize::from(*value)];
        }
        generator
    }

    /// Encode one codeword (a test helper; the reader only corrects).
    fn rs_encode(field: &RsField, data: &[u8]) -> Vec<u8> {
        let parity = 255 - data.len();
        let generator = rs_generator(field, parity);
        let mut parity_bytes = vec![0u8; parity];
        for data_index in (0..data.len()).rev() {
            let feedback = field.index[usize::from(data[data_index] ^ parity_bytes[parity - 1])];
            if feedback != 255 {
                for j in (1..parity).rev() {
                    parity_bytes[j] = if generator[j] != 255 {
                        parity_bytes[j - 1] ^ field.alpha[(usize::from(generator[j]) + usize::from(feedback)) % 255]
                    } else {
                        parity_bytes[j - 1]
                    };
                }
                parity_bytes[0] = field.alpha[(usize::from(generator[0]) + usize::from(feedback)) % 255];
            } else {
                for j in (1..parity).rev() {
                    parity_bytes[j] = parity_bytes[j - 1];
                }
                parity_bytes[0] = 0;
            }
        }
        let mut codeword = Vec::with_capacity(255);
        codeword.extend_from_slice(data);
        codeword.extend_from_slice(&parity_bytes);
        codeword
    }

    /// Interleave three valid codewords, with the data split over them.
    fn encoded(data: &[u8]) -> Vec<u8> {
        assert!(data.len() <= HEADER_BLOCKS * SYSTEM_K);
        let field = rs_field(SYSTEM_K).expect("field");
        let mut codewords = Vec::with_capacity(HEADER_BLOCKS);
        for block in 0..HEADER_BLOCKS {
            let mut chunk = [0u8; SYSTEM_K];
            let start = block * SYSTEM_K;
            let end = (start + SYSTEM_K).min(data.len());
            if start < data.len() {
                chunk[..end - start].copy_from_slice(&data[start..end]);
            }
            codewords.push(rs_encode(&field, &chunk));
        }
        let mut out = Vec::with_capacity(HEADER_ENCODED);
        for index in 0..255 {
            for codeword in &codewords {
                out.push(codeword[index]);
            }
        }
        out
    }

    /// The three interleaved codewords of a synthetic stream, built from the first `data` bytes.
    fn interleaved(data: &[u8], blocks: usize, data_len: usize) -> Vec<u8> {
        let field = rs_field(data_len).expect("field");
        let mut codewords = Vec::with_capacity(blocks);
        for block in 0..blocks {
            let mut chunk = vec![0u8; data_len];
            let start = block * data_len;
            let end = (start + data_len).min(data.len());
            if start < data.len() {
                chunk[..end - start].copy_from_slice(&data[start..end]);
            }
            codewords.push(rs_encode(&field, &chunk));
        }
        let mut out = vec![0u8; blocks * 255];
        for index in 0..255 {
            for block in 0..blocks {
                out[index * blocks + block] = codewords[block][index];
            }
        }
        out
    }

    #[test]
    fn the_meta_data_header_is_read_from_its_rs_codewords() {
        let mut data = vec![0u8; HEADER_BLOCKS * SYSTEM_K];
        data[0..8].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        data[8..16].copy_from_slice(&7u64.to_le_bytes());
        data[0x10..0x18].copy_from_slice(&0x99u64.to_le_bytes());
        data[0x18..0x1c].copy_from_slice(&(-3i32).to_le_bytes());
        data[0x1c..0x20].copy_from_slice(&9u32.to_le_bytes());
        data[0x20..0x23].copy_from_slice(b"abc");
        let mut file = vec![0u8; 0x80];
        file[..6].copy_from_slice(b"AC1021");
        file.extend(encoded(&data));
        let header = read_header(&file).expect("header");
        assert_eq!(header.crc, 0x1122_3344_5566_7788);
        assert_eq!(header.key, 7);
        assert_eq!(header.compressed_crc, 0x99);
        assert_eq!((header.compressed_len, header.length2), (-3, 9));
        assert_eq!(header.compressed, b"abc");
    }

    #[test]
    fn a_literal_run_is_copied_in_the_stored_order() {
        // An opcode of 0x18 asks for 32 literal bytes: four 8-byte blocks, stored last block first.
        let mut compressed = vec![0x18];
        compressed.extend(0..32u8);
        let data = decompress_r21(&compressed, 32).expect("decompress");
        let expected: Vec<u8> = (24..32).chain(16..24).chain(8..16).chain(0..8).collect();
        assert_eq!(data, expected);

        // 0x0f and the extension byte 0x11 ask for 40 bytes: one 32-byte chunk and an 8-byte remainder.
        let mut compressed = vec![0x0f, 0x11];
        compressed.extend(0..40u8);
        let data = decompress_r21(&compressed, 40).expect("decompress");
        let expected: Vec<u8> = (24..32).chain(16..24).chain(8..16).chain(0..8).chain(32..40).collect();
        assert_eq!(data, expected);
    }

    #[test]
    fn a_back_reference_repeats_earlier_literals() {
        // Eight literal bytes, then an 8-byte match 8 bytes back in the two-byte offset form.
        let mut compressed = vec![0x00];
        compressed.extend_from_slice(b"abcdefgh");
        compressed.extend_from_slice(&[0x20, 0x08, 0x00, 0x08]);
        assert_eq!(decompress_r21(&compressed, 16).expect("decompress"), b"abcdefghabcdefgh");

        // The one-byte offset form, a 3-byte match 8 bytes back.
        let mut compressed = vec![0x00];
        compressed.extend_from_slice(b"abcdefgh");
        compressed.extend_from_slice(&[0x37, 0x00]);
        assert_eq!(decompress_r21(&compressed, 11).expect("decompress"), b"abcdefghabc");
    }

    #[test]
    fn a_cut_short_or_overlong_block_is_refused() {
        assert!(decompress_r21(&[], 8).is_err(), "no opcode");
        assert!(decompress_r21(&[0x02, 0, 0], 8).is_err(), "the 0x2? prefix is cut short");
        assert!(decompress_r21(&[0x18, 1, 2, 3], 32).is_err(), "the literals are cut short");
        let mut compressed = vec![0x18];
        compressed.extend(0..32u8);
        assert!(decompress_r21(&compressed, 16).is_err(), "the output is too small");
    }

    /// A real AC1021 file from another product is private validation material (`docs/38-private-fixtures.md`); the test
    /// is skipped when it is absent. Its decompressed header stores its own size and the file's size (chapter 5.2); the
    /// hash pins the whole 0x110 bytes so that every copy shape the header exercises is checked.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1021_file_header_decompresses() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1021/sample_AC1021.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let header = read_header(&file).expect("header");
        let data = header.decompress().expect("decompress");
        assert_eq!(data.len(), HEADER_DATA);
        assert_eq!(u32_at(&data, 0).expect("header size"), 0x70);
        assert_eq!(u64::from(u32_at(&data, 0x08).expect("file size")), file.len() as u64);
        assert_eq!(hash(&data), 0x16e1_a975_0867_ff0c);
    }

    fn hash(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3))
    }

    #[test]
    fn the_system_page_data_is_taken_out_of_the_interleaved_rs_stream() {
        // Two full codewords and two bytes of a third, with valid parity.
        let blocks = 3;
        let total = 2 * SYSTEM_PAGE_DATA + 2;
        let data: Vec<u8> = (0..total).map(|index| (index % 251) as u8).collect();
        let encoded = interleaved(&data, blocks, SYSTEM_PAGE_DATA);
        assert_eq!(rs_data(&encoded, total, blocks, SYSTEM_PAGE_DATA).expect("data"), data);
        assert!(rs_data(&encoded[..blocks * 255 - 1], total, blocks, SYSTEM_PAGE_DATA).is_err());
    }

    #[test]
    fn the_page_map_records_give_each_page_an_address_and_a_size() {
        let mut map = Vec::new();
        for (size, id) in [(0x140i64, 39i64), (0x200, -2), (0x20, 40)] {
            map.extend_from_slice(&size.to_le_bytes());
            map.extend_from_slice(&id.to_le_bytes());
        }
        let pages = parse_page_records(&map, DATA_START + 0x360).expect("records");
        assert_eq!(pages.get(&39), Some(&Page { address: 0, size: 0x140 }));
        assert_eq!(pages.get(&2), Some(&Page { address: 0x140, size: 0x200 }), "a negative id is its absolute value");
        assert_eq!(pages.get(&40), Some(&Page { address: 0x340, size: 0x20 }));
        assert!(parse_page_records(&map, DATA_START + 0x35f).is_err(), "a page past the file");
        assert!(parse_page_records(&map[..15], DATA_START + 0x360).is_err(), "a partial record");
        map[..8].copy_from_slice(&(-1i64).to_le_bytes());
        assert!(parse_page_records(&map, DATA_START + 0x360).is_err(), "a negative size");
    }

    #[test]
    fn the_section_map_names_sections_and_their_pages() {
        let name: Vec<u16> = "AcDb:Test".encode_utf16().collect();
        let mut map = Vec::new();
        for value in [0x123u64, 0x100, 0, 0xbeef, (name.len() * 2) as u64, 0, 4, 2] {
            map.extend_from_slice(&value.to_le_bytes());
        }
        for unit in &name {
            map.extend_from_slice(&unit.to_le_bytes());
        }
        // The first page starts at 0; the second at 0x180, so a gap of 0x80 must become a zero page.
        for value in [0u64, 0x100, 7, 0x100, 0x90, 0x11, 0x22, 0x180, 0x100, 8, 0x40, 0x30, 0, 0] {
            map.extend_from_slice(&value.to_le_bytes());
        }
        for value in [0u64, 0, 0, 0, 0, 0, 4, 0] {
            map.extend_from_slice(&value.to_le_bytes());
        }
        let sections = parse_section_map(&map).expect("section map");
        assert_eq!(sections.len(), 1);
        let section = &sections[0];
        assert_eq!((section.name.as_str(), section.size, section.max_page, section.encoding), ("AcDb:Test", 0x123, 0x100, 4));
        assert_eq!(section.pages.len(), 3);
        assert_eq!(section.pages[0], SectionPage { offset: 0, size: 0x100, page: 7, decompressed_size: 0x100, compressed_size: 0x90, checksum: 0x11, crc: 0x22, empty: false });
        assert!(section.pages[1].empty);
        assert_eq!((section.pages[1].offset, section.pages[1].decompressed_size), (0x100, 0x80));
        assert_eq!((section.pages[2].offset, section.pages[2].page, section.pages[2].decompressed_size), (0x180, 8, 0x40));
    }

    #[test]
    fn a_system_page_is_rs_decoded_and_decompressed() {
        // A one-record page map: eight-byte size, eight-byte id. Its 16-byte literal run is stored with the halves swapped.
        let mut map = Vec::new();
        map.extend_from_slice(&8i64.to_le_bytes());
        map.extend_from_slice(&1i64.to_le_bytes());
        let mut compressed = vec![0x08];
        compressed.extend_from_slice(&map[8..16]);
        compressed.extend_from_slice(&map[0..8]);
        let field = rs_field(SYSTEM_PAGE_DATA).expect("field");
        let mut chunk = [0u8; SYSTEM_PAGE_DATA];
        chunk[..compressed.len()].copy_from_slice(&compressed);
        let encoded = rs_encode(&field, &chunk);
        let mut file = vec![0u8; DATA_START];
        file.extend_from_slice(&encoded);
        let page = page_bytes(&file, 0, compressed.len() as u64, 16, 1, SYSTEM_PAGE_DATA).expect("system page").0;
        assert_eq!(page, map);
        assert!(page_bytes(&file[..file.len() - 1], 0, compressed.len() as u64, 16, 1, SYSTEM_PAGE_DATA).is_err(), "cut short");
    }

    /// The real AC1021 file with one damaged symbol in its RS header: the correction restores the intact header.
    #[cfg(private_fixtures)]
    #[test]
    fn a_damaged_real_header_is_corrected() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1021/sample_AC1021.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let intact = read_header(&file).expect("intact header");
        let mut damaged = file.clone();
        damaged[0x80 + 3 * 100 + 1] ^= 0x5a;
        let corrected = read_header(&damaged).expect("corrected header");
        assert_eq!((corrected.crc, corrected.key, corrected.compressed_crc), (intact.crc, intact.key, intact.compressed_crc));
        assert_eq!(corrected.compressed, intact.compressed);
    }

    /// The real AC1021 file with one damaged symbol in an RS-encoded section page: the page is corrected and its bytes
    /// match the intact section.
    #[cfg(private_fixtures)]
    #[test]
    fn a_damaged_real_section_page_is_corrected() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1021/sample_AC1021.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        let section = package.section("AcDb:AcDbObjects").expect("section");
        let page_id = section.pages.first().expect("a page").page;
        let address = package.pages.get(&page_id).expect("page record").address;
        let original = package.section_bytes(&file, "AcDb:AcDbObjects").expect("read").expect("section");
        let mut damaged = file.clone();
        let at = DATA_START + usize::try_from(address).expect("address");
        damaged[at + 0x30] ^= 0x5a;
        let package = load(&damaged).expect("package after damage");
        let corrected = package.section_bytes(&damaged, "AcDb:AcDbObjects").expect("read").expect("section");
        assert_eq!(corrected.len(), original.len());
        assert_eq!(corrected, original);
    }

    /// The same real AC1021 file: its page and section maps, and the decoded section bytes that the next stage reads.
    #[cfg(private_fixtures)]
    #[test]
    fn a_real_ac1021_file_page_and_section_maps_read() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/downloaded/ac1021/sample_AC1021.dwg");
        let Ok(file) = std::fs::read(path) else { return };
        let package = load(&file).expect("package");
        assert_eq!((package.metadata.header_size, package.metadata.file_size), (0x70, file.len() as u64));
        assert_eq!(package.pages.len(), 37);
        for id in [3u64, 9, 35, 39, 40] {
            assert!(package.pages.contains_key(&id), "page {id}");
        }
        for name in ["AcDb:AcDbObjects", "AcDb:Handles", "AcDb:Classes", "AcDb:Header", "AcDb:Preview", "AcDb:AppInfo"] {
            assert!(package.section(name).is_some(), "section {name}");
        }
        assert_eq!(package.section("AcDb:AcDbObjects").expect("section").pages.len(), 21);

        let handles = package.section_bytes(&file, "AcDb:Handles").expect("read").expect("section");
        assert_eq!((handles.len(), hash(&handles)), (2_988, 0x9e56_3b46_0079_9bfe));
        // The R2007 handles section uses the same block map as R2004; every block's check value matches.
        let map = crate::dwg::container::object_map_entries(&handles).expect("object map");
        assert_eq!(map.len(), 925);
        let objects = package.section_bytes(&file, "AcDb:AcDbObjects").expect("read").expect("section");
        assert_eq!((objects.len(), hash(&objects)), (1_365_372, 0x6f7a_0221_22a1_15fc));
        assert!(map.iter().all(|entry| entry.offset < objects.len() as u64), "every object lies in the objects section");
        let info = package.section_bytes(&file, "AcDb:AppInfo").expect("read").expect("section");
        assert_eq!((info.len(), hash(&info)), (718, 0x5095_2a89_3af6_53e7));
        let summary = package.section_bytes(&file, "AcDb:SummaryInfo").expect("read").expect("section");
        assert_eq!((summary.len(), hash(&summary)), (76, 0x785b_8b20_8f03_06e0));
    }

    #[test]
    fn a_single_damaged_rs_symbol_is_corrected() {
        for data_len in [239, 251] {
            let field = rs_field(data_len).expect("field");
            let mut codeword = [0u8; 255];
            codeword[100] = 0x5a;
            rs_correct(&field, &mut codeword, data_len).expect("one symbol");
            assert!(codeword.iter().all(|byte| *byte == 0), "data_len {data_len}");

            let mut two = [0u8; 255];
            two[10] = 0x11;
            two[20] = 0x22;
            assert!(rs_correct(&field, &mut two, data_len).is_err(), "two errors are not corrected for data_len {data_len}");
        }
    }

    #[test]
    fn the_header_and_compressed_header_crcs_are_checked() {
        let mut data = vec![0u8; HEADER_DATA];
        data[0..8].copy_from_slice(&0x70u64.to_le_bytes());
        data[8..16].copy_from_slice(&1234u64.to_le_bytes());
        let mut checked = data.clone();
        checked[0x108..0x110].fill(0);
        let header_crc = crc64::crc64(&checked, crc64::seed2(0, checked.len()), false);
        data[0x108..0x110].copy_from_slice(&header_crc.to_le_bytes());
        // the compressed-header CRC covers the data including the header CRC written above
        let compressed_crc = crc64::crc64(&data, crc64::seed2(0, data.len()), false);
        let header = Header { crc: 0, key: 0, compressed_crc, compressed_len: -1, length2: 0, compressed: data.clone() };
        assert!(header.metadata().is_ok(), "{:?}", header.metadata());

        // a changed compressed header byte is refused (the stored compressed CRC no longer covers it)
        let mut changed = data.clone();
        changed[0x10] ^= 1;
        let bad_header = Header { crc: 0, key: 0, compressed_crc, compressed_len: -1, length2: 0, compressed: changed };
        assert!(bad_header.metadata().is_err(), "the compressed header's CRC covers the changed byte");

        // a changed file-header byte is refused even when the compressed CRC is recomputed over it
        let mut changed = data.clone();
        changed[0x20] ^= 1;
        let compressed_crc = crc64::crc64(&changed, crc64::seed2(0, changed.len()), false);
        let bad_header = Header { crc: 0, key: 0, compressed_crc, compressed_len: -1, length2: 0, compressed: changed };
        assert!(bad_header.metadata().is_err(), "the file-header CRC-64 covers the changed byte");
    }

    #[test]
    fn a_short_or_wrong_file_is_refused() {
        assert!(read_header(b"AC1021").is_err());
        assert!(!is_r2007(b"AC1018"));
        let mut file = vec![0u8; 0x80];
        file[..6].copy_from_slice(b"AC1021");
        assert!(read_header(&file).is_err(), "no encoded header");
    }
}
