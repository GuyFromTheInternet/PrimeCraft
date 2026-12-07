//! Gzip and zlib, read as Java's `GZIPInputStream` and `InflaterInputStream` read them under `NbtIo`, and written as
//! `GZIPOutputStream` and `DeflaterOutputStream` write them.
//!
//! Java inflates lazily: the NBT reader pulls bytes until the tag is complete and then stops. Damage the reader never
//! reaches (a bad gzip trailer, a broken block after the tag's last byte) goes unnoticed. Here the whole stream is
//! inflated first, as far as it goes, and the reason it stopped is kept; the NBT reader reports that reason only if
//! it needs a byte past the point where inflating stopped. The outcome is Java's, for every input.
//!
//! The compressed bytes need not equal Java's (b1.7.3 reads any valid stream), but the format is the same: gzip with
//! Java's header (no name, time 0, OS 255), zlib at the default level.

use crate::error::NbtError;
use flate2::{Compression, Crc, Decompress, FlushDecompress, Status};
use std::io::Write;

/// `InflaterInputStream.read`'s message for bad data: zlib's own (zlib-rs keeps zlib's texts), or "Invalid ZLIB
/// data format" when zlib gave none.
fn zlib_message(e: &flate2::DecompressError) -> String {
    let text = e.to_string();
    match text.strip_prefix("deflate decompression error") {
        Some(rest) => match rest.strip_prefix(": ") {
            Some(m) if !m.is_empty() => m.to_owned(),
            _ => "Invalid ZLIB data format".to_owned(),
        },
        None => text,
    }
}

/// Why inflating stopped before the end of the data, reported if the NBT reader needs more.
#[derive(Clone, Debug)]
pub(crate) enum Stop {
    /// The input ended inside the stream (Java: `EOFException`, "Unexpected end of ZLIB input stream").
    Truncated,
    /// The stream is damaged at this point (Java: `ZipException`), with its message.
    Corrupt(String),
    /// The output reached the reader's limit.
    Limit(usize),
}

impl Stop {
    pub(crate) fn to_error(&self) -> NbtError {
        match self {
            Stop::Truncated => NbtError::Compression("Unexpected end of ZLIB input stream".into()),
            Stop::Corrupt(m) => NbtError::Compression(m.clone()),
            Stop::Limit(n) => NbtError::TooLarge(*n),
        }
    }
}

/// Inflated bytes and, if the stream did not end cleanly, why.
pub(crate) struct Inflated {
    pub data: Vec<u8>,
    pub stop: Option<Stop>,
}

/// Inflates one deflate stream from `input` onto `out`. Returns the input bytes used and how it ended
/// (`None` for the stream's end).
fn inflate(d: &mut Decompress, input: &[u8], out: &mut Vec<u8>, limit: usize) -> (usize, Option<Stop>) {
    let start_in = d.total_in();
    loop {
        if out.len() == out.capacity() {
            if out.len() >= limit {
                return ((d.total_in() - start_in) as usize, Some(Stop::Limit(limit)));
            }
            let grow = out.len().max(4096).min(limit - out.len());
            out.reserve_exact(grow);
        }
        let used = (d.total_in() - start_in) as usize;
        let (in_before, out_before) = (d.total_in(), d.total_out());
        let status = d.decompress_vec(&input[used..], out, FlushDecompress::None);
        let used = (d.total_in() - start_in) as usize;
        match status {
            Ok(Status::StreamEnd) => return (used, None),
            Ok(_) => {
                let progressed = d.total_in() != in_before || d.total_out() != out_before;
                if !progressed && out.len() < out.capacity() {
                    return (used, Some(Stop::Truncated));
                }
            }
            Err(e) => return (used, Some(Stop::Corrupt(zlib_message(&e)))),
        }
    }
}

fn initial_capacity(input: usize, limit: usize) -> usize {
    input.saturating_mul(4).clamp(256, 1 << 20).min(limit)
}

/// A zlib stream (`InflaterInputStream` over `new Inflater()`): region chunks of version 2.
pub(crate) fn inflate_zlib(input: &[u8], limit: usize) -> Inflated {
    let mut data = Vec::with_capacity(initial_capacity(input.len(), limit));
    let mut d = Decompress::new(true);
    let (_, stop) = inflate(&mut d, input, &mut data, limit);
    Inflated { data, stop }
}

/// A gzip stream, members and all (`GZIPInputStream`): `level.dat`, player files, region chunks of version 1.
pub(crate) fn inflate_gzip(input: &[u8], limit: usize) -> Inflated {
    let mut data = Vec::with_capacity(initial_capacity(input.len(), limit));
    let mut pos = match read_header(input) {
        Ok(n) => n,
        Err(stop) => return Inflated { data, stop: Some(stop) },
    };
    let mut d = Decompress::new(false);
    loop {
        let member_start = data.len();
        let (used, stop) = inflate(&mut d, &input[pos..], &mut data, limit);
        if stop.is_some() {
            return Inflated { data, stop };
        }
        pos += used;
        // readTrailer: the CRC and size of this member, read only when the reader wants more than it held.
        let Some(trailer) = input.get(pos..pos + 8) else {
            return Inflated { data, stop: Some(Stop::Truncated) };
        };
        let mut crc = Crc::new();
        crc.update(&data[member_start..]);
        let want_crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
        let want_size = u32::from_le_bytes([trailer[4], trailer[5], trailer[6], trailer[7]]);
        if want_crc != crc.sum() || want_size != d.total_out() as u32 {
            return Inflated { data, stop: Some(Stop::Corrupt("Corrupt GZIP trailer".into())) };
        }
        pos += 8;
        // Another member may follow; anything that is not one ends the stream quietly, as in Java.
        match read_header(&input[pos..]) {
            Ok(n) => pos += n,
            Err(_) => return Inflated { data, stop: None },
        }
        d.reset(false);
    }
}

/// `GZIPInputStream.readHeader`: the header's length, or why it is bad.
pub(crate) fn read_header(input: &[u8]) -> Result<usize, Stop> {
    const FHCRC: u8 = 2;
    const FEXTRA: u8 = 4;
    const FNAME: u8 = 8;
    const FCOMMENT: u8 = 16;
    let byte = |i: usize| input.get(i).copied().ok_or(Stop::Truncated);
    if byte(0)? != 0x1f || byte(1)? != 0x8b {
        return Err(Stop::Corrupt("Not in GZIP format".into()));
    }
    if byte(2)? != 8 {
        return Err(Stop::Corrupt("Unsupported compression method".into()));
    }
    let flg = byte(3)?;
    let mut n = 10;
    if input.len() < n {
        return Err(Stop::Truncated);
    }
    if flg & FEXTRA != 0 {
        let m = byte(n)? as usize | (byte(n + 1)? as usize) << 8;
        n += 2 + m;
        if input.len() < n {
            return Err(Stop::Truncated);
        }
    }
    if flg & FNAME != 0 {
        while byte(n)? != 0 {
            n += 1;
        }
        n += 1;
    }
    if flg & FCOMMENT != 0 {
        while byte(n)? != 0 {
            n += 1;
        }
        n += 1;
    }
    if flg & FHCRC != 0 {
        let mut crc = Crc::new();
        crc.update(&input[..n]);
        let v = byte(n)? as u32 | (byte(n + 1)? as u32) << 8;
        if v != crc.sum() & 0xffff {
            return Err(Stop::Corrupt("Corrupt GZIP header".into()));
        }
        n += 2;
    }
    Ok(n)
}

/// Gzips `data` with Java's header: no name, modification time 0, extra flags 0, OS 255.
pub(crate) fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::GzBuilder::new()
        .operating_system(255)
        .write(Vec::with_capacity(data.len() / 2 + 64), Compression::default());
    // Writing to a Vec cannot fail.
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

/// Zlib at the default level, as `DeflaterOutputStream` over `new Deflater()` writes a region chunk.
pub(crate) fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::with_capacity(data.len() / 2 + 64), Compression::default());
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gzip_round_trip_and_java_header() {
        let data: Vec<u8> = (0..10000u32).map(|i| (i * 7 % 251) as u8).collect();
        let z = gzip(&data);
        assert_eq!(&z[..10], &[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255]);
        let out = inflate_gzip(&z, 1 << 20);
        assert!(out.stop.is_none());
        assert_eq!(out.data, data);
    }

    #[test]
    fn damage_past_the_data_is_kept_as_a_reason() {
        let data = vec![42u8; 5000];
        let mut z = gzip(&data);
        let n = z.len();
        z[n - 5] ^= 0xff; // the trailer's CRC
        let out = inflate_gzip(&z, 1 << 20);
        assert_eq!(out.data, data);
        assert!(matches!(out.stop, Some(Stop::Corrupt(ref m)) if m == "Corrupt GZIP trailer"));

        let z = zlib(&data);
        let out = inflate_zlib(&z[..z.len() - 6], 1 << 20);
        assert!(matches!(out.stop, Some(Stop::Truncated)));
        assert!(out.data.len() <= data.len());
    }

    #[test]
    fn members_concatenate() {
        let mut z = gzip(b"hello ");
        z.extend(gzip(b"world"));
        z.extend(b"junk");
        let out = inflate_gzip(&z, 1 << 20);
        assert!(out.stop.is_none());
        assert_eq!(out.data, b"hello world");
    }

    #[test]
    fn limit_stops_a_bomb() {
        let z = zlib(&vec![0u8; 10 << 20]);
        let out = inflate_zlib(&z, 1 << 20);
        assert_eq!(out.data.len(), 1 << 20);
        assert!(matches!(out.stop, Some(Stop::Limit(_))));
    }
}
