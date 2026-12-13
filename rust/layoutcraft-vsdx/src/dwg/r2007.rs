//! The R2007 (AC1021) meta data: the Reed-Solomon encoded file header, its compressed-header descriptor and the R21
//! decompressor that expands that descriptor (stages 1 and 2). The page/section maps are a later stage; see
//! `docs/64-dwg-reader.md`.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters
//! 5.2 (meta data and the RS-encoded file header), 5.13 (Reed-Solomon: system pages are (255, 239), factor 3) and 5.10
//! (the R21 decompression, which the header data uses). An intact AC1021 file written by another product was used to
//! check the decompressor against its stored header size and file size.
//!
//! The RS data is read **without error correction**: an intact file stores the 239 data bytes of every codeword first, so
//! they can be taken out of the interleaved stream directly. Correcting a damaged page is a later stage.
use crate::{Error, Result};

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

/// Take the systematic data bytes out of an interleaved RS(255, 239) stream (factor `blocks`).
fn rs_data_interleaved(encoded: &[u8], blocks: usize, k: usize) -> Result<Vec<u8>> {
    let needed = blocks.checked_mul(255).ok_or_else(|| error("an RS block count overflows"))?;
    if encoded.len() < needed {
        return Err(error("the RS-encoded header is cut short"));
    }
    let mut out = Vec::with_capacity(blocks * k);
    for block in 0..blocks {
        for index in 0..k {
            out.push(encoded[blocks * index + block]);
        }
    }
    Ok(out)
}

/// Read the meta data: the RS-encoded header at 0x80 and its compressed-header descriptor.
pub fn read_header(data: &[u8]) -> Result<Header> {
    if !is_r2007(data) {
        return Err(error("not an R2007 file"));
    }
    let encoded = data.get(0x80..0x80 + HEADER_ENCODED).ok_or_else(|| error("the RS-encoded header is cut short"))?;
    let decoded = rs_data_interleaved(encoded, HEADER_BLOCKS, SYSTEM_K)?;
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

/// Decompress one R21 (R2007) block (chapter 5.10) to at most `out_len` bytes.
///
/// The block is an LZ77 stream: a literal run, then a back-reference, then again. A run of literals is stored in
/// 32-byte chunks whose four 8-byte blocks are in reverse order, with a table of copy shapes for the remainder of 1 to
/// 31 bytes; this is why the literal copy is not a plain `copy_from_slice`. A back-reference copies forward from the
/// already decompressed output, so overlapping copies repeat the preceding bytes.
pub fn decompress_r21(source: &[u8], out_len: usize) -> Result<Vec<u8>> {
    let mut out = vec![0u8; out_len];
    let written = Reader::new(source).run(&mut out)?;
    out.truncate(written);
    Ok(out)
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

    fn run(mut self, out: &mut [u8]) -> Result<usize> {
        let Some(first) = self.source.first().copied() else {
            return Err(error("the R21 block is empty"));
        };
        self.op_code = first;
        self.at = 1;
        if self.at >= self.end {
            return Ok(0);
        }
        // A first opcode of 0x2? carries the length of the first continuation in its fourth byte.
        if self.op_code >> 4 == 2 {
            let marker = *self.source.get(3).ok_or_else(|| error("the R21 data is cut short"))?;
            self.at = 4;
            self.length = usize::from(marker & 0x07);
        }
        let mut dest = 0;
        while self.at < self.end {
            if self.length == 0 {
                self.read_literal_length()?;
            }
            copy_literals(self.source, self.at, out, dest, self.length)?;
            self.at += self.length;
            dest += self.length;
            if self.at >= self.end {
                break;
            }
            dest = self.copy_matches(out, dest)?;
        }
        Ok(dest)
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
    fn copy_matches(&mut self, out: &mut [u8], mut dest: usize) -> Result<usize> {
        self.length = 0;
        self.op_code = self.byte()?;
        self.read_match()?;
        loop {
            let from = dest.checked_sub(self.offset).ok_or_else(|| error("the R21 back-reference is out of range"))?;
            let end = dest.checked_add(self.length).ok_or_else(|| error("the R21 data expands too far"))?;
            if end > out.len() {
                return Err(error("the R21 data expands past its size"));
            }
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

    /// Interleave three synthetic codewords: the data bytes in the systematic form, parity filled with a marker.
    fn encoded(data: &[u8]) -> Vec<u8> {
        assert!(data.len() <= HEADER_BLOCKS * SYSTEM_K);
        let mut blocks = vec![vec![0u8; 255]; HEADER_BLOCKS];
        for (index, byte) in data.iter().enumerate() {
            blocks[index / SYSTEM_K][index % SYSTEM_K] = *byte;
        }
        for block in &mut blocks {
            for (index, parity) in block.iter_mut().enumerate().skip(SYSTEM_K) {
                *parity = 0xa0 | (index as u8 & 0x0f);
            }
        }
        let mut out = Vec::with_capacity(HEADER_ENCODED);
        for index in 0..255 {
            for block in &blocks {
                out.push(block[index]);
            }
        }
        out
    }

    #[test]
    fn the_meta_data_header_is_read_without_error_correction() {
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
        let hash = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3));
        assert_eq!(hash, 0x16e1_a975_0867_ff0c);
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
