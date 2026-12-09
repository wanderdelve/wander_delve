//! The base64 digits world files keep numbers in (client/src/v2/digits.js).

use crate::{Result, bail};

pub const DIGIT_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const fn digit_values() -> [i8; 128] {
    let mut v = [-1i8; 128];
    let mut i = 0;
    while i < 64 {
        v[DIGIT_CHARS[i] as usize] = i as i8;
        i += 1;
    }
    v
}

static DIGIT_VALUE: [i8; 128] = digit_values();

/// Reads `count` digits from `at` in text, most significant first.
pub fn read_digits(text: &[u8], at: usize, count: usize) -> Result<i64> {
    if at + count > text.len() {
        bail!("digits past the end at {at}");
    }
    let mut n = 0i64;
    for k in 0..count {
        let c = text[at + k];
        let v = if c < 128 { DIGIT_VALUE[c as usize] } else { -1 };
        if v < 0 {
            bail!("not a digit: {:?} at {}", c as char, at + k);
        }
        n = n * 64 + v as i64;
    }
    Ok(n)
}

/// Reads bytes kept as digits, 3 bytes to 4 digits, the last group short.
pub fn digits_to_bytes(text: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for group in text.chunks(4) {
        let mut full = [b'A'; 4];
        full[..group.len()].copy_from_slice(group);
        let n = read_digits(&full, 0, 4)?;
        for k in 0..group.len().saturating_sub(1) {
            out.push((n >> (16 - 8 * k)) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_digits_and_bytes() {
        assert_eq!(read_digits(b"BA", 0, 2).unwrap(), 64);
        assert!(read_digits(b"B?", 0, 2).is_err());
        assert!(read_digits(b"B", 0, 2).is_err());
        // "hi!" is aGkh in base64.
        assert_eq!(digits_to_bytes(b"aGkh").unwrap(), b"hi!");
        assert_eq!(digits_to_bytes(b"aGk").unwrap(), b"hi");
    }
}
