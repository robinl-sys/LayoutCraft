//! The R2007 (AC1021) meta data (stage 1): the Reed-Solomon encoded file header and the compressed-header descriptor.
//! The page/section maps and the R21 decompressor are later stages; see `docs/64-dwg-reader.md`.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters
//! 5.2 (meta data and the RS-encoded file header), 5.13 (Reed-Solomon: system pages are (255, 239), factor 3) and 5.10
//! (the R21 decompression, which the header data uses).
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
    fn a_short_or_wrong_file_is_refused() {
        assert!(read_header(b"AC1021").is_err());
        assert!(!is_r2007(b"AC1018"));
        let mut file = vec![0u8; 0x80];
        file[..6].copy_from_slice(b"AC1021");
        assert!(read_header(&file).is_err(), "no encoded header");
    }
}
