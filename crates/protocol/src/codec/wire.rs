//! The wire's primitives: bytes, varints, strings, floats, and the grids b1.7.3 packed positions, angles and motion on.
//!
//! - **Integers** are LEB128 varints; signed ones are zigzagged first, so small magnitudes of either sign are short.
//! - **Floats** are their IEEE bits, little-endian.
//! - **Strings** are a varint length in bytes, then UTF-8. Their limits count UTF-16 units, as Java's did.
//! - **Grid values.** A position on b1.7.3's grid of 32nds of a block, a motion on its grid of 8000ths, or an angle
//!   on its 256ths of a turn costs what b1.7.3 paid or less; any other value goes whole, after a marker. A value
//!   always arrives with the bits it left with. See [`WireWrite::put_grid`] and [`WireWrite::put_angle`].

use super::DecodeError;
use crate::packet::NetItem;
use pc_core::EntityId;

/// 32nds of a block: b1.7.3's grid for entity positions (`Mth.floor(x * 32.0)`, read back as `x / 32.0`).
pub const POSITION_SCALE: f64 = 32.0;
/// 8000ths of a block a tick: b1.7.3's grid for entity motion (`(int)(xd * 8000.0)`, read back as `xa / 8000.0`).
pub const MOTION_SCALE: f64 = 8000.0;
/// 128ths of a block a tick: b1.7.3's grid for a dropped item's motion (`AddItemEntityPacket`).
pub const ITEM_MOTION_SCALE: f64 = 128.0;

/// The marker before a grid value sent whole. Grid values are even varints, so 1 never is one.
const WHOLE_F64: u8 = 1;
/// The marker before an angle sent whole; -128 (180 degrees) is sent whole too.
const WHOLE_ANGLE: u8 = 0x80;
/// Grid values further from 0 than this go whole, so that the integer is exact in an `f64`.
const GRID_LIMIT: f64 = (1u64 << 52) as f64;

pub fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

pub fn unzigzag(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

/// The angle b1.7.3's client made of a byte: `b * 360 / 256.0F`.
pub fn angle_of_byte(b: i8) -> f32 {
    (b as i32 * 360) as f32 / 256.0
}

/// Writing the primitives onto a buffer.
pub trait WireWrite {
    fn put_u8(&mut self, v: u8);
    fn put_bool(&mut self, v: bool);
    fn put_var_u64(&mut self, v: u64);
    fn put_var_i32(&mut self, v: i32);
    fn put_var_i64(&mut self, v: i64);
    fn put_len(&mut self, len: usize);
    fn put_f32(&mut self, v: f32);
    fn put_f64(&mut self, v: f64);
    fn put_str(&mut self, s: &str);
    fn put_bytes(&mut self, bytes: &[u8]);
    /// A value on a grid of `1 / scale`: the integer `q` with `q / scale == v` exactly, if there is one in range, as an
    /// even varint (`zigzag(q) << 1`); otherwise [`WHOLE_F64`] and the value's eight bytes.
    fn put_grid(&mut self, v: f64, scale: f64);
    /// An angle in degrees: b1.7.3's byte if the byte gives back exactly this angle ([`angle_of_byte`]); otherwise
    /// [`WHOLE_ANGLE`] and the value's four bytes.
    fn put_angle(&mut self, v: f32);
    fn put_entity(&mut self, id: EntityId);
    /// An optional entity: 0 for none, otherwise its zigzagged id plus one.
    fn put_opt_entity(&mut self, id: Option<EntityId>);
    /// A stack: its id, count and aux value.
    fn put_item(&mut self, item: NetItem);
    /// An optional stack: 0 for none (b1.7.3's id -1), otherwise the zigzagged id plus one, the count and aux value.
    fn put_opt_item(&mut self, item: Option<NetItem>);
}

impl WireWrite for Vec<u8> {
    #[inline]
    fn put_u8(&mut self, v: u8) {
        self.push(v);
    }

    #[inline]
    fn put_bool(&mut self, v: bool) {
        self.push(u8::from(v));
    }

    #[inline]
    fn put_var_u64(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.push(v as u8);
    }

    #[inline]
    fn put_var_i32(&mut self, v: i32) {
        self.put_var_u64(zigzag(v as i64));
    }

    #[inline]
    fn put_var_i64(&mut self, v: i64) {
        self.put_var_u64(zigzag(v));
    }

    #[inline]
    fn put_len(&mut self, len: usize) {
        self.put_var_u64(len as u64);
    }

    #[inline]
    fn put_f32(&mut self, v: f32) {
        self.extend_from_slice(&v.to_bits().to_le_bytes());
    }

    #[inline]
    fn put_f64(&mut self, v: f64) {
        self.extend_from_slice(&v.to_bits().to_le_bytes());
    }

    fn put_str(&mut self, s: &str) {
        self.put_len(s.len());
        self.extend_from_slice(s.as_bytes());
    }

    fn put_bytes(&mut self, bytes: &[u8]) {
        self.put_len(bytes.len());
        self.extend_from_slice(bytes);
    }

    #[inline]
    fn put_grid(&mut self, v: f64, scale: f64) {
        let q = (v * scale).round();
        if q.abs() <= GRID_LIMIT && ((q as i64) as f64 / scale).to_bits() == v.to_bits() {
            self.put_var_u64(zigzag(q as i64) << 1);
        } else {
            self.push(WHOLE_F64);
            self.put_f64(v);
        }
    }

    #[inline]
    fn put_angle(&mut self, v: f32) {
        let b = (v * 256.0 / 360.0).round();
        if (-127.0..=127.0).contains(&b) && angle_of_byte(b as i8).to_bits() == v.to_bits() {
            self.push(b as i8 as u8);
        } else {
            self.push(WHOLE_ANGLE);
            self.put_f32(v);
        }
    }

    #[inline]
    fn put_entity(&mut self, id: EntityId) {
        self.put_var_i32(id.0);
    }

    fn put_opt_entity(&mut self, id: Option<EntityId>) {
        match id {
            None => self.put_var_u64(0),
            Some(id) => self.put_var_u64(zigzag(id.0 as i64) + 1),
        }
    }

    fn put_item(&mut self, item: NetItem) {
        self.put_var_i32(item.id);
        self.put_var_i32(item.count);
        self.put_var_i32(item.aux);
    }

    fn put_opt_item(&mut self, item: Option<NetItem>) {
        match item {
            None => self.put_var_u64(0),
            Some(item) => {
                self.put_var_u64(zigzag(item.id as i64) + 1);
                self.put_var_i32(item.count);
                self.put_var_i32(item.aux);
            }
        }
    }
}

/// Reading the primitives back, with every length and range checked.
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    /// Bytes not read yet.
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// The bytes not read yet, left unread.
    pub fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    /// The packet must end here.
    pub fn finish(&self) -> Result<(), DecodeError> {
        match self.remaining() {
            0 => Ok(()),
            n => Err(DecodeError::TrailingBytes(n)),
        }
    }

    #[inline]
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let bytes = self.data.get(self.pos..self.pos.checked_add(n).ok_or(DecodeError::Truncated)?);
        let bytes = bytes.ok_or(DecodeError::Truncated)?;
        self.pos += n;
        Ok(bytes)
    }

    #[inline]
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(DecodeError::Invalid("a bool other than 0 or 1")),
        }
    }

    #[inline]
    pub fn var_u64(&mut self) -> Result<u64, DecodeError> {
        let mut v = 0u64;
        for i in 0..10 {
            let b = self.u8()?;
            if i == 9 && b > 1 {
                return Err(DecodeError::Invalid("a varint over 64 bits"));
            }
            v |= ((b & 0x7F) as u64) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(DecodeError::Invalid("a varint over 10 bytes"))
    }

    #[inline]
    pub fn var_i64(&mut self) -> Result<i64, DecodeError> {
        Ok(unzigzag(self.var_u64()?))
    }

    #[inline]
    pub fn var_i32(&mut self) -> Result<i32, DecodeError> {
        i32::try_from(self.var_i64()?).map_err(|_| DecodeError::Invalid("an int out of range"))
    }

    /// A small int that must fit an `i16` (container click ids).
    pub fn var_i16(&mut self) -> Result<i16, DecodeError> {
        i16::try_from(self.var_i64()?).map_err(|_| DecodeError::Invalid("a short out of range"))
    }

    /// A length, at most `max`.
    pub fn count(&mut self, max: usize) -> Result<usize, DecodeError> {
        let len = self.var_u64()?;
        if len > max as u64 {
            return Err(DecodeError::TooLong { len, max });
        }
        Ok(len as usize)
    }

    #[inline]
    pub fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_bits(u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes"))))
    }

    #[inline]
    pub fn f64(&mut self) -> Result<f64, DecodeError> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take(8)?.try_into().expect("8 bytes"))))
    }

    /// A string of at most `max_units` UTF-16 units (Java's `readString(dis, maxLength)`).
    pub fn str(&mut self, max_units: usize) -> Result<String, DecodeError> {
        // A UTF-16 unit takes at most three bytes of UTF-8.
        let len = self.count(max_units.saturating_mul(3))?;
        let s = std::str::from_utf8(self.take(len)?).map_err(|_| DecodeError::Invalid("a string that is not UTF-8"))?;
        let units = s.encode_utf16().count();
        if units > max_units {
            return Err(DecodeError::TooLong { len: units as u64, max: max_units });
        }
        Ok(s.to_owned())
    }

    /// A byte string of at most `max` bytes.
    pub fn bytes(&mut self, max: usize) -> Result<&'a [u8], DecodeError> {
        let len = self.count(max)?;
        self.take(len)
    }

    #[inline]
    pub fn grid(&mut self, scale: f64) -> Result<f64, DecodeError> {
        let v = self.var_u64()?;
        if v & 1 == 0 {
            Ok(unzigzag(v >> 1) as f64 / scale)
        } else if v == WHOLE_F64 as u64 {
            self.f64()
        } else {
            Err(DecodeError::Invalid("a grid value's marker"))
        }
    }

    #[inline]
    pub fn angle(&mut self) -> Result<f32, DecodeError> {
        match self.u8()? {
            WHOLE_ANGLE => self.f32(),
            b => Ok(angle_of_byte(b as i8)),
        }
    }

    #[inline]
    pub fn entity(&mut self) -> Result<EntityId, DecodeError> {
        Ok(EntityId(self.var_i32()?))
    }

    pub fn opt_entity(&mut self) -> Result<Option<EntityId>, DecodeError> {
        match self.var_u64()? {
            0 => Ok(None),
            v => Ok(Some(EntityId(
                i32::try_from(unzigzag(v - 1)).map_err(|_| DecodeError::Invalid("an entity id out of range"))?,
            ))),
        }
    }

    pub fn item(&mut self) -> Result<NetItem, DecodeError> {
        Ok(NetItem { id: self.var_i32()?, count: self.var_i32()?, aux: self.var_i32()? })
    }

    pub fn opt_item(&mut self) -> Result<Option<NetItem>, DecodeError> {
        match self.var_u64()? {
            0 => Ok(None),
            v => {
                let id = i32::try_from(unzigzag(v - 1)).map_err(|_| DecodeError::Invalid("an item id out of range"))?;
                Ok(Some(NetItem { id, count: self.var_i32()?, aux: self.var_i32()? }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip_grid(v: f64, scale: f64) -> (f64, usize) {
        let mut out = Vec::new();
        out.put_grid(v, scale);
        let mut r = Reader::new(&out);
        let back = r.grid(scale).unwrap();
        r.finish().unwrap();
        (back, out.len())
    }

    #[test]
    fn grid_values_cross_exactly_and_small() {
        for v in [0.0, 1.5, -0.03125, 1000.25, 64.0, -29_999_999.968_75] {
            let (back, len) = round_trip_grid(v, POSITION_SCALE);
            assert_eq!(back.to_bits(), v.to_bits());
            assert!(len <= 5, "{v} took {len} bytes");
        }
        // Off the grid, or not representable on it: sent whole, still exact.
        for v in [0.1, -0.0, f64::NAN, f64::INFINITY, f64::MIN_POSITIVE, 1e300, 123.456_789] {
            let (back, len) = round_trip_grid(v, POSITION_SCALE);
            assert_eq!(back.to_bits(), v.to_bits(), "{v}");
            assert_eq!(len, 9);
        }
        // A motion b1.7.3's sender made: (int)(xd * 8000.0) / 8000.0.
        let v = (0.123_456_7f64 * 8000.0) as i32 as f64 / 8000.0;
        assert_eq!(round_trip_grid(v, MOTION_SCALE), (v, 2));
    }

    #[test]
    fn angles_on_b173s_bytes_take_one_byte() {
        for b in -127..=127i8 {
            let v = angle_of_byte(b);
            let mut out = Vec::new();
            out.put_angle(v);
            assert_eq!(out.len(), 1);
            assert_eq!(Reader::new(&out).angle().unwrap().to_bits(), v.to_bits());
        }
        for v in [-180.0f32, 12.3, 720.0, f32::NAN, -0.0] {
            let mut out = Vec::new();
            out.put_angle(v);
            assert_eq!(out.len(), 5, "{v}");
            assert_eq!(Reader::new(&out).angle().unwrap().to_bits(), v.to_bits());
        }
    }

    #[test]
    fn varints_and_zigzag() {
        for v in [0i64, 1, -1, 63, -64, 64, i32::MAX as i64, i32::MIN as i64, i64::MAX, i64::MIN] {
            let mut out = Vec::new();
            out.put_var_i64(v);
            assert_eq!(Reader::new(&out).var_i64().unwrap(), v);
        }
        assert!(Reader::new(&[0xFF; 11]).var_u64().is_err());
        assert!(Reader::new(&[0x80]).var_u64().is_err());
    }

    #[test]
    fn strings_count_utf16_units() {
        let mut out = Vec::new();
        out.put_str("\u{1F600}abc");
        assert_eq!(Reader::new(&out).str(5).unwrap(), "\u{1F600}abc");
        assert!(matches!(Reader::new(&out).str(4), Err(DecodeError::TooLong { .. })));
        let mut out = Vec::new();
        out.put_str("");
        assert_eq!(Reader::new(&out).str(0).unwrap(), "");
    }

    #[test]
    fn optional_items_and_entities() {
        for item in [None, Some(NetItem::new(-1, 0, 0)), Some(NetItem::new(i32::MIN, i32::MAX, -5))] {
            let mut out = Vec::new();
            out.put_opt_item(item);
            assert_eq!(Reader::new(&out).opt_item().unwrap(), item);
        }
        for id in [None, Some(EntityId(-1)), Some(EntityId(i32::MIN)), Some(EntityId(i32::MAX))] {
            let mut out = Vec::new();
            out.put_opt_entity(id);
            assert_eq!(Reader::new(&out).opt_entity().unwrap(), id);
        }
    }
}
