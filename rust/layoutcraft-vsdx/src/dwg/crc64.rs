//! The 64-bit checks of the R2007 container (specification chapter 5.12): the ECMA-182 table for the file-header data,
//! its bit-mirrored form for the system pages, and the two seed updates.
//!
//! The 32-bit CRC of chapter 2.14 lives in `crc.rs`; this one covers the R2007 header and page/section maps.

/// The ECMA-182 polynomial, used most significant bit first.
const POLY: u64 = 0x42F0_E1EB_A9EA_3693;
/// The mirrored polynomial, used least significant bit first.
const POLY_MIRRORED: u64 = 0x95AC_9329_AC4B_C9B5;

const fn table(poly: u64, mirrored: bool) -> [u64; 256] {
    let mut out = [0u64; 256];
    let mut index = 0;
    while index < 256 {
        let mut value = if mirrored { index as u64 } else { (index as u64) << 56 };
        let mut bit = 0;
        while bit < 8 {
            value = if mirrored {
                if value & 1 == 1 {
                    (value >> 1) ^ poly
                } else {
                    value >> 1
                }
            } else if value & 0x8000_0000_0000_0000 != 0 {
                (value << 1) ^ poly
            } else {
                value << 1
            };
            bit += 1;
        }
        out[index] = value;
        index += 1;
    }
    out
}

static NORMAL: [u64; 256] = table(POLY, false);
static MIRRORED: [u64; 256] = table(POLY_MIRRORED, true);

/// The CRC of `data`, starting from `seed`. The mirrored form is used for the system pages; the normal form for the
/// file-header data. The bytes of each eight-byte block are taken as 6, 7, 4, 5, 2, 3, 0, 1 (chapter 5.12).
pub fn crc64(data: &[u8], seed: u64, mirrored: bool) -> u64 {
    let table = if mirrored { &MIRRORED } else { &NORMAL };
    let update = |crc: u64, byte: u8| {
        if mirrored {
            table[((crc ^ u64::from(byte)) & 0xFF) as usize] ^ (crc >> 8)
        } else {
            table[(((crc >> 56) ^ u64::from(byte)) & 0xFF) as usize] ^ (crc << 8)
        }
    };
    let mut crc = seed;
    let (chunks, rest) = data.as_chunks::<8>();
    for chunk in chunks {
        for index in [6, 7, 4, 5, 2, 3, 0, 1] {
            crc = update(crc, chunk[index]);
        }
    }
    let order: &[usize] = match rest.len() {
        0 => &[],
        1 => &[0],
        2 => &[0, 1],
        3 => &[0, 1, 2],
        4 => &[2, 3, 0, 1],
        5 => &[2, 3, 0, 1, 4],
        6 => &[2, 3, 0, 1, 4, 5],
        7 => &[2, 3, 0, 1, 4, 5, 6],
        _ => unreachable!(),
    };
    for &index in order {
        crc = update(crc, rest[index]);
    }
    if mirrored {
        crc
    } else {
        !crc
    }
}

/// The first seed update: for the mirrored CRC of the system pages, with `len` the data length in bytes (chapter 5.12).
pub fn seed1(seed: u64, len: usize) -> u64 {
    let mut value = seed.wrapping_add(len as u64).wrapping_mul(0x343FD).wrapping_add(0x269EC3);
    value |= value.wrapping_mul(0x343FD_u64 << 32).wrapping_add(0x269EC3_u64 << 32);
    !value
}

/// The second seed update: for the normal CRC of the file-header data (chapter 5.12).
pub fn seed2(seed: u64, len: usize) -> u64 {
    let value = seed.wrapping_add(len as u64).wrapping_mul(0x343FD).wrapping_add(0x269EC3);
    !value.wrapping_mul(0x1_0003_43FD).wrapping_add(len as u64).wrapping_add(0x269EC3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_updates_follow_the_published_examples() {
        // chapter 5.12's worked values
        assert_eq!(seed1(0, 20), 0x9A20_50D1_FF98_1178);
        assert_eq!(seed1(5, 3), 0x91F5_313D_FFBF_4154);
        assert_eq!(seed2(0, 20), 0xFF98_1025_9A20_50BD);
    }

    #[test]
    fn an_empty_crc_returns_the_seed_in_the_form_of_the_table() {
        assert_eq!(crc64(&[], 0x1122_3344_5566_7788, true), 0x1122_3344_5566_7788);
        assert_eq!(crc64(&[], 0x1122_3344_5566_7788, false), !0x1122_3344_5566_7788);
    }

    #[test]
    fn the_crcs_follow_the_published_samples() {
        // the 20-byte sample of chapter 5.12, in both forms and with both seed updates
        let data: [u8; 20] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
        assert_eq!(crc64(&data, 0, false), 0xE089_27EA_6A41_CAE0);
        assert_eq!(crc64(&data, seed2(0, data.len()), false), 0x29ED_5F58_EA9D_8769);
        assert_eq!(crc64(&data, 0, true), 0x38D0_E7E6_4EC0_40BC);
        assert_eq!(crc64(&data, seed1(0, data.len()), true), 0x7812_143F_2D60_B4E3);
    }
}
