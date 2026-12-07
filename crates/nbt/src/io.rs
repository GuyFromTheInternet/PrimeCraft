//! Reading and writing named tags (Java: `NbtIo`, and the `load`/`write` of each tag class), plain, gzipped and
//! zlibbed.
//!
//! Every byte written is the byte b1.7.3 writes: big-endian numbers, modified UTF-8 names, compounds in Java's
//! `HashMap` order, empty lists as lists of type 1. Reading accepts what b1.7.3 accepts (a negative list length is an
//! empty list, a repeated name replaces the earlier tag) and fails where it fails, with an error, never a panic.
//!
//! Reading never trusts a length to size an allocation: a length is checked against the bytes left before anything
//! is reserved. Nesting deeper than [`MAX_DEPTH`] is an error rather than a stack overflow.

use crate::compound::CompoundTag;
use crate::compress::{self, Stop};
use crate::error::{NbtError, Result};
use crate::java_map::Key;
use crate::mutf8;
use crate::tag::{ListTag, Tag, id};
use std::borrow::Cow;
use std::io::{Read, Write};

/// The deepest nesting of lists and compounds the reader accepts.
pub const MAX_DEPTH: usize = 512;

/// The most bytes a compressed file is inflated to by default: far above any b1.7.3 file (a chunk is about 90 KB),
/// low enough that a hostile file cannot exhaust memory.
pub const DEFAULT_INFLATE_LIMIT: usize = 128 << 20;

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    /// Why the data ends where it does, if it was cut short while inflating.
    stop: Option<&'a Stop>,
}

impl<'a> Reader<'a> {
    fn eof(&self) -> NbtError {
        self.stop.map_or(NbtError::Eof, Stop::to_error)
    }

    #[inline]
    fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    #[inline]
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.remaining() < n {
            return Err(self.eof());
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    #[inline]
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let s = self.take(N)?;
        let mut a = [0; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    #[inline]
    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    #[inline]
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    /// `readUTF`.
    fn utf(&mut self) -> Result<String> {
        let len = u16::from_be_bytes(self.array()?) as usize;
        mutf8::decode(self.take(len)?)
    }

    /// A name: shared for the names b1.7.3 writes most, owned otherwise.
    fn name(&mut self) -> Result<Key> {
        let len = u16::from_be_bytes(self.array()?) as usize;
        let bytes = self.take(len)?;
        if let Some(known) = crate::names::known(bytes) {
            return Ok(Cow::Borrowed(known));
        }
        Ok(Cow::Owned(mutf8::decode(bytes)?))
    }

    /// A tag's payload (`Tag.load`).
    fn payload(&mut self, type_id: u8, depth: usize) -> Result<Tag> {
        Ok(match type_id {
            id::END => Tag::End,
            id::BYTE => Tag::Byte(self.u8()? as i8),
            id::SHORT => Tag::Short(i16::from_be_bytes(self.array()?)),
            id::INT => Tag::Int(self.i32()?),
            id::LONG => Tag::Long(i64::from_be_bytes(self.array()?)),
            id::FLOAT => Tag::Float(f32::from_be_bytes(self.array()?)),
            id::DOUBLE => Tag::Double(f64::from_be_bytes(self.array()?)),
            id::BYTE_ARRAY => Tag::ByteArray(self.byte_array()?),
            id::STRING => Tag::String(self.utf()?),
            id::LIST => Tag::List(self.list(depth + 1)?),
            id::COMPOUND => Tag::Compound(self.compound(depth + 1)?),
            t => return Err(NbtError::UnknownTagType(t)),
        })
    }

    fn byte_array(&mut self) -> Result<Vec<u8>> {
        let len = self.i32()?;
        if len < 0 {
            return Err(NbtError::NegativeLength(len));
        }
        Ok(self.take(len as usize)?.to_vec())
    }

    /// `n` fixed-size numbers, checked against the bytes left before any allocation.
    fn numbers<T, const N: usize>(&mut self, n: usize, f: fn([u8; N]) -> T) -> Result<Vec<T>> {
        let bytes = self.take(n.checked_mul(N).ok_or(NbtError::Eof)?)?;
        Ok(bytes.chunks_exact(N).map(|c| f(c.try_into().unwrap_or([0; N]))).collect())
    }

    /// `n` variable-size elements of at least `min` bytes each, read one by one as Java reads them, so that the first
    /// bad one gives its own error. Each takes at least a byte, so a false `n` runs out of data, not memory.
    fn elements<T>(&mut self, n: usize, min: usize, mut f: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let mut v = Vec::with_capacity(n.min(self.remaining() / min));
        for _ in 0..n {
            v.push(f(self)?);
        }
        Ok(v)
    }

    /// `ListTag.load`.
    fn list(&mut self, depth: usize) -> Result<ListTag> {
        if depth > MAX_DEPTH {
            return Err(NbtError::TooDeep(MAX_DEPTH));
        }
        let elem = self.u8()?;
        let size = self.i32()?;
        // b1.7.3's loop runs zero times for a negative size: an empty list.
        if size <= 0 {
            return Ok(ListTag::Empty(elem));
        }
        let n = size as usize;
        Ok(match elem {
            id::END => ListTag::End(n),
            id::BYTE => ListTag::Byte(self.numbers(n, |b: [u8; 1]| b[0] as i8)?),
            id::SHORT => ListTag::Short(self.numbers(n, i16::from_be_bytes)?),
            id::INT => ListTag::Int(self.numbers(n, i32::from_be_bytes)?),
            id::LONG => ListTag::Long(self.numbers(n, i64::from_be_bytes)?),
            id::FLOAT => ListTag::Float(self.numbers(n, f32::from_be_bytes)?),
            id::DOUBLE => ListTag::Double(self.numbers(n, f64::from_be_bytes)?),
            id::BYTE_ARRAY => ListTag::ByteArray(self.elements(n, 4, Self::byte_array)?),
            id::STRING => ListTag::String(self.elements(n, 2, Self::utf)?),
            id::LIST => ListTag::List(self.elements(n, 5, |r| r.list(depth + 1))?),
            id::COMPOUND => ListTag::Compound(self.elements(n, 1, |r| r.compound(depth + 1))?),
            t => return Err(NbtError::UnknownTagType(t)),
        })
    }

    /// `CompoundTag.load`: named tags up to an End.
    fn compound(&mut self, depth: usize) -> Result<CompoundTag> {
        if depth > MAX_DEPTH {
            return Err(NbtError::TooDeep(MAX_DEPTH));
        }
        let mut c = CompoundTag::new();
        loop {
            let t = self.u8()?;
            if t == id::END {
                return Ok(c);
            }
            // Java reads the name before it finds that an unknown type has no class.
            let name = self.name()?;
            let tag = self.payload(t, depth)?;
            c.put(name, tag);
        }
    }

    /// `Tag.readNamedTag`.
    fn named(&mut self) -> Result<(String, Tag)> {
        let t = self.u8()?;
        if t == id::END {
            return Ok((String::new(), Tag::End));
        }
        let name = self.utf()?;
        let tag = self.payload(t, 0)?;
        Ok((name, tag))
    }
}

fn read_inflated(inflated: &compress::Inflated) -> Result<(String, CompoundTag)> {
    let mut r = Reader { buf: &inflated.data, pos: 0, stop: inflated.stop.as_ref() };
    root(r.named()?)
}

fn root((name, tag): (String, Tag)) -> Result<(String, CompoundTag)> {
    match tag {
        Tag::Compound(c) => Ok((name, c)),
        _ => Err(NbtError::RootNotCompound),
    }
}

/// `Tag.readNamedTag`: one named tag of any type from the start of `bytes`. A zero byte gives `Tag::End` with an
/// empty name. Bytes after the tag are ignored, as Java leaves them unread.
pub fn read_named_tag(bytes: &[u8]) -> Result<(String, Tag)> {
    Reader { buf: bytes, pos: 0, stop: None }.named()
}

/// `NbtIo.read`: the root compound and its name from uncompressed bytes.
pub fn read(bytes: &[u8]) -> Result<(String, CompoundTag)> {
    root(read_named_tag(bytes)?)
}

/// `NbtIo.readCompressed`: a gzipped file (`level.dat`, a player file, a map).
pub fn read_compressed(bytes: &[u8]) -> Result<(String, CompoundTag)> {
    read_compressed_with_limit(bytes, DEFAULT_INFLATE_LIMIT)
}

/// As [`read_compressed`], with a limit on the inflated size.
pub fn read_compressed_with_limit(bytes: &[u8], limit: usize) -> Result<(String, CompoundTag)> {
    read_inflated(&compress::inflate_gzip(bytes, limit))
}

/// As [`read_compressed`], from a stream.
pub fn read_compressed_from(mut r: impl Read) -> Result<(String, CompoundTag)> {
    let mut bytes = Vec::new();
    r.read_to_end(&mut bytes)?;
    read_compressed(&bytes)
}

/// A zlib stream, as region files hold chunks (version 2).
pub fn read_zlib(bytes: &[u8]) -> Result<(String, CompoundTag)> {
    read_zlib_with_limit(bytes, DEFAULT_INFLATE_LIMIT)
}

/// As [`read_zlib`], with a limit on the inflated size.
pub fn read_zlib_with_limit(bytes: &[u8], limit: usize) -> Result<(String, CompoundTag)> {
    read_inflated(&compress::inflate_zlib(bytes, limit))
}

/// Inflates a zlib stream as far as it goes: the bytes, and the error that stopped it early, if any. For callers that
/// want the uncompressed NBT itself, such as tests comparing it with Java's.
pub fn inflate_zlib(bytes: &[u8]) -> (Vec<u8>, Option<NbtError>) {
    let i = compress::inflate_zlib(bytes, DEFAULT_INFLATE_LIMIT);
    (i.data, i.stop.as_ref().map(Stop::to_error))
}

/// Checks the gzip header at the start of `bytes`, as `new GZIPInputStream(in)` does before anything is read: its
/// error if the header is bad or cut short. b1.7.3's `RegionFile.readChunk` returns null for a version-1 chunk whose
/// header fails here, where other damage only shows when the chunk is read.
pub fn check_gzip_header(bytes: &[u8]) -> Result<()> {
    compress::read_header(bytes).map(|_| ()).map_err(|s| s.to_error())
}

/// As [`inflate_zlib`], for gzip.
pub fn inflate_gzip(bytes: &[u8]) -> (Vec<u8>, Option<NbtError>) {
    let i = compress::inflate_gzip(bytes, DEFAULT_INFLATE_LIMIT);
    (i.data, i.stop.as_ref().map(Stop::to_error))
}

// --- writing ---

fn write_payload(tag: &Tag, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    match tag {
        Tag::End => {}
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Float(v) => out.extend_from_slice(&float_bits(*v).to_be_bytes()),
        Tag::Double(v) => out.extend_from_slice(&double_bits(*v).to_be_bytes()),
        Tag::ByteArray(v) => write_byte_array(v, out)?,
        Tag::String(v) => mutf8::encode(v, out)?,
        Tag::List(v) => write_list(v, out, depth + 1)?,
        Tag::Compound(v) => write_compound(v, out, depth + 1)?,
    }
    Ok(())
}

/// `DataOutput.writeFloat`'s bits: `Float.floatToIntBits`, which turns every NaN into the one canonical NaN. Reading
/// keeps a NaN's payload (`intBitsToFloat`), so a file holding another NaN is not written back the same, in Java either.
fn float_bits(v: f32) -> u32 {
    if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() }
}

/// `DataOutput.writeDouble`'s bits: `Double.doubleToLongBits`, with the canonical NaN.
fn double_bits(v: f64) -> u64 {
    if v.is_nan() { 0x7ff8_0000_0000_0000 } else { v.to_bits() }
}

fn write_len(n: usize, out: &mut Vec<u8>) -> Result<()> {
    let n = i32::try_from(n).map_err(|_| NbtError::Unwritable("more than 2^31 - 1 elements"))?;
    out.extend_from_slice(&n.to_be_bytes());
    Ok(())
}

fn write_byte_array(v: &[u8], out: &mut Vec<u8>) -> Result<()> {
    write_len(v.len(), out)?;
    out.extend_from_slice(v);
    Ok(())
}

/// `ListTag.write`: the first element's type (1 when empty), the size, the payloads.
fn write_list(list: &ListTag, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(NbtError::TooDeep(MAX_DEPTH));
    }
    out.push(list.written_type());
    write_len(list.len(), out)?;
    match list {
        ListTag::Empty(_) | ListTag::End(_) => {}
        ListTag::Byte(v) => out.extend(v.iter().map(|&b| b as u8)),
        ListTag::Short(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_be_bytes())),
        ListTag::Int(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_be_bytes())),
        ListTag::Long(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_be_bytes())),
        ListTag::Float(v) => v.iter().for_each(|&x| out.extend_from_slice(&float_bits(x).to_be_bytes())),
        ListTag::Double(v) => v.iter().for_each(|&x| out.extend_from_slice(&double_bits(x).to_be_bytes())),
        ListTag::ByteArray(v) => v.iter().try_for_each(|x| write_byte_array(x, out))?,
        ListTag::String(v) => v.iter().try_for_each(|x| mutf8::encode(x, out))?,
        ListTag::List(v) => v.iter().try_for_each(|x| write_list(x, out, depth + 1))?,
        ListTag::Compound(v) => v.iter().try_for_each(|x| write_compound(x, out, depth + 1))?,
    }
    Ok(())
}

/// `CompoundTag.write`: each tag named, in Java's order, then an End.
fn write_compound(c: &CompoundTag, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(NbtError::TooDeep(MAX_DEPTH));
    }
    for (name, tag) in c.iter() {
        write_named(name, tag, out, depth)?;
    }
    out.push(id::END);
    Ok(())
}

/// `Tag.writeNamedTag`. An End is its type byte alone, no name: in a compound it ends the compound early when read,
/// exactly as b1.7.3's writer and reader treat it.
fn write_named(name: &str, tag: &Tag, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    let t = tag.id();
    out.push(t);
    if t != id::END {
        mutf8::encode(name, out)?;
        write_payload(tag, out, depth)?;
    }
    Ok(())
}

/// `Tag.writeNamedTag` at the root, for a tag of any type.
pub fn write_named_tag(name: &str, tag: &Tag, out: &mut Vec<u8>) -> Result<()> {
    write_named(name, tag, out, 0)
}

/// `NbtIo.write`, appending to `out`.
pub fn write_to(name: &str, tag: &CompoundTag, out: &mut Vec<u8>) -> Result<()> {
    out.push(id::COMPOUND);
    mutf8::encode(name, out)?;
    write_compound(tag, out, 0)
}

/// `NbtIo.write`: the uncompressed bytes of a named compound.
pub fn write(name: &str, tag: &CompoundTag) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(256);
    write_to(name, tag, &mut out)?;
    Ok(out)
}

/// `NbtIo.writeCompressed`: gzipped.
pub fn write_compressed(name: &str, tag: &CompoundTag) -> Result<Vec<u8>> {
    Ok(compress::gzip(&write(name, tag)?))
}

/// As [`write_compressed`], to a stream.
pub fn write_compressed_to(name: &str, tag: &CompoundTag, mut w: impl Write) -> Result<()> {
    w.write_all(&write_compressed(name, tag)?)?;
    Ok(())
}

/// Zlibbed, as a region file holds a chunk.
pub fn write_zlib(name: &str, tag: &CompoundTag) -> Result<Vec<u8>> {
    Ok(compress::zlib(&write(name, tag)?))
}

/// Gzips bytes as [`write_compressed`] does.
pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    compress::gzip(bytes)
}

/// Zlibs bytes as [`write_zlib`] does.
pub fn zlib(bytes: &[u8]) -> Vec<u8> {
    compress::zlib(bytes)
}
