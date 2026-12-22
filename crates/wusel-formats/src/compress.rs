//! The compressed chunks of maps, savegames and `.lib` archives (`wusel-lzhl`).

use crate::{Error, Result};
use wusel_lzhl::{Error as Damage, Limits};

/// Decompress `input` into exactly `out_len` bytes. Files that other
/// people's tools wrote may hold too little (the rest is zero) or something
/// after their end (ignored); other damage is an error.
pub fn decompress(input: &[u8], out_len: usize) -> Result<Vec<u8>> {
    let (mut out, damage) = wusel_lzhl::decompress_lossy(input, out_len, Limits::default());
    match damage {
        None => return Ok(out),
        Some(d) if out.len() == out_len && out_len > 0 => log::warn!("decompress: complete, but then: {d}"),
        Some(d @ (Damage::Truncated | Damage::TooShort { .. })) => log::warn!("decompress: {} of {out_len} bytes: {d}", out.len()),
        Some(d) => return Err(Error::Invalid(format!("decompress: {d}"))),
    }
    out.resize(out_len, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Short and overlong data still gives a usable chunk, broken codes do not.
    #[test]
    fn tolerant_where_it_is_safe() {
        let data: Vec<u8> = (0..5000u32).map(|i| (i * i >> 7) as u8).collect();
        let packed = wusel_lzhl::compress(&data);
        assert_eq!(decompress(&packed, data.len()).unwrap(), data);
        let short = decompress(&packed[..packed.len() / 2], data.len()).unwrap();
        assert_eq!(short.len(), data.len());
        let n = short.iter().zip(&data).take_while(|(a, b)| a == b).count();
        assert!(n > 1000, "{n} good bytes");
        let mut long = packed.clone();
        long.extend([0x55, 0xAA, 0]);
        assert_eq!(decompress(&long, data.len()).unwrap(), data);
        assert!(decompress(&packed, usize::MAX).is_err());
    }
}
