//! `world.entity.SynchedEntityData`: the numbered values an entity shares with the clients that see it (its flags, a
//! sheep's wool, a creeper's fuse), with the server's dirty tracking (`isDirty`, `packDirty`).
//!
//! Each value has an id (0-31), a type, and a dirty flag. Setting a value that differs from the old one marks it and
//! the whole set dirty. A new value starts dirty, as Java's `DataItem` did.
//!
//! Java kept the values in a `HashMap<Integer, DataItem>`, and `packAll` and `packDirty` walk it. Its order is
//! the bucket (`id & 15` while there are at most 12 values, the id itself after that), then the order of definition
//! within a bucket. The values here are kept in that order, so a packet lists them as Java's did. The wire format
//! (`pack`, `unpack`) is b1.7.3's: WP12 decides whether its protocol uses it.

use crate::item::ItemStack;
use pc_core::pos::BlockPos;
use thiserror::Error;

/// One value. The type numbers are `typeToConstant`'s.
#[derive(Clone, Debug)]
pub enum DataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    ItemStack(ItemStack),
    Pos(BlockPos),
}

impl DataValue {
    /// The type number on the wire: 0 byte, 1 short, 2 int, 3 float, 4 string, 5 item, 6 position.
    pub fn type_id(&self) -> i32 {
        match self {
            DataValue::Byte(_) => 0,
            DataValue::Short(_) => 1,
            DataValue::Int(_) => 2,
            DataValue::Float(_) => 3,
            DataValue::String(_) => 4,
            DataValue::ItemStack(_) => 5,
            DataValue::Pos(_) => 6,
        }
    }

    /// `value.equals(old)`. Floats compare by bits, as `Float.equals` did. Java's item stacks had no `equals` of
    /// their own, so two stacks are never equal (no b1.7.3 entity syncs one).
    fn java_equals(&self, other: &DataValue) -> bool {
        match (self, other) {
            (DataValue::Byte(a), DataValue::Byte(b)) => a == b,
            (DataValue::Short(a), DataValue::Short(b)) => a == b,
            (DataValue::Int(a), DataValue::Int(b)) => a == b,
            (DataValue::Float(a), DataValue::Float(b)) => a.to_bits() == b.to_bits(),
            (DataValue::String(a), DataValue::String(b)) => a == b,
            (DataValue::Pos(a), DataValue::Pos(b)) => a == b,
            _ => false,
        }
    }
}

/// `SynchedEntityData.DataItem`.
#[derive(Clone, Debug)]
pub struct DataItem {
    type_id: i32,
    id: i32,
    pub value: DataValue,
    dirty: bool,
}

impl DataItem {
    /// A value as `unpack` makes it: its type is the value's.
    pub fn new(id: i32, value: DataValue) -> Self {
        DataItem { type_id: value.type_id(), id, value, dirty: true }
    }

    pub fn get_id(&self) -> i32 {
        self.id
    }

    pub fn get_type(&self) -> i32 {
        self.type_id
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

/// Reading a packed list failed.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum UnpackError {
    #[error("the data ended early")]
    Truncated,
    #[error("Received string length longer than maximum allowed ({0} > {1})")]
    StringTooLong(i32, i32),
    #[error("Received string length is less than zero! Weird string!")]
    NegativeStringLength,
    #[error("unknown data type {0}")]
    UnknownType(i32),
}

/// See the module docs.
#[derive(Clone, Debug, Default)]
pub struct SynchedEntityData {
    /// In Java's `HashMap` order.
    items: Vec<DataItem>,
    /// Each id's place in `items`, or -1.
    index: [i8; 32],
    /// Each value's place in the order of definition, which breaks ties within a bucket.
    defined: Vec<u8>,
    is_dirty: bool,
}

impl SynchedEntityData {
    pub fn new() -> Self {
        SynchedEntityData {
            items: Vec::with_capacity(4),
            index: [-1; 32],
            defined: Vec::with_capacity(4),
            is_dirty: false,
        }
    }

    /// `define(id, value)`. Java threw for an id over 31 or defined twice: those are bugs, and panic here.
    pub fn define(&mut self, id: i32, value: DataValue) {
        assert!(id <= 31, "Data value id is too big with {id}! (Max is 31)");
        assert!(self.index[id as usize] < 0, "Duplicate id value for {id}!");
        let order = self.items.len() as u8;
        self.items.push(DataItem::new(id, value));
        self.defined.push(order);
        // Java's table has 16 buckets until a 13th value makes it resize to 32, where each id has its own. Its
        // iteration order is by bucket, then by definition within a bucket. All but the new value are in that order
        // already, unless the table just resized: an insertion sort puts them right without allocating.
        let buckets = if self.items.len() > 12 { 31 } else { 15 };
        let key = |items: &[DataItem], defined: &[u8], i: usize| (items[i].id & buckets, defined[i]);
        for i in 1..self.items.len() {
            let mut j = i;
            while j > 0 && key(&self.items, &self.defined, j - 1) > key(&self.items, &self.defined, j) {
                self.items.swap(j - 1, j);
                self.defined.swap(j - 1, j);
                j -= 1;
            }
        }
        self.index = [-1; 32];
        for (i, item) in self.items.iter().enumerate() {
            self.index[item.id as usize] = i as i8;
        }
    }

    pub fn define_byte(&mut self, id: i32, value: i8) {
        self.define(id, DataValue::Byte(value));
    }

    pub fn define_int(&mut self, id: i32, value: i32) {
        self.define(id, DataValue::Int(value));
    }

    pub fn define_string(&mut self, id: i32, value: &str) {
        self.define(id, DataValue::String(value.to_string()));
    }

    fn item(&self, id: i32) -> &DataItem {
        let i = self.index[id as usize];
        assert!(i >= 0, "no synched data with id {id}");
        &self.items[i as usize]
    }

    fn item_mut(&mut self, id: i32) -> &mut DataItem {
        let i = self.index[id as usize];
        assert!(i >= 0, "no synched data with id {id}");
        &mut self.items[i as usize]
    }

    /// Whether a value has this id.
    pub fn has(&self, id: i32) -> bool {
        (0..32).contains(&id) && self.index[id as usize] >= 0
    }

    pub fn get(&self, id: i32) -> &DataValue {
        &self.item(id).value
    }

    /// `getByte`. Java's cast threw for another type; that is a bug, and panics.
    pub fn get_byte(&self, id: i32) -> i8 {
        match self.get(id) {
            DataValue::Byte(v) => *v,
            other => panic!("synched data {id} is {other:?}, not a byte"),
        }
    }

    /// `getInteger`.
    pub fn get_integer(&self, id: i32) -> i32 {
        match self.get(id) {
            DataValue::Int(v) => *v,
            other => panic!("synched data {id} is {other:?}, not an int"),
        }
    }

    /// `getString`.
    pub fn get_string(&self, id: i32) -> &str {
        match self.get(id) {
            DataValue::String(v) => v,
            other => panic!("synched data {id} is {other:?}, not a string"),
        }
    }

    /// `set(id, value)`: a value that differs from the old one replaces it and marks it, and the set, dirty.
    pub fn set(&mut self, id: i32, value: DataValue) {
        let item = self.item_mut(id);
        if !value.java_equals(&item.value) {
            item.value = value;
            item.dirty = true;
            self.is_dirty = true;
        }
    }

    pub fn set_byte(&mut self, id: i32, value: i8) {
        self.set(id, DataValue::Byte(value));
    }

    pub fn set_int(&mut self, id: i32, value: i32) {
        self.set(id, DataValue::Int(value));
    }

    pub fn set_string(&mut self, id: i32, value: &str) {
        if let DataValue::String(old) = &self.item(id).value {
            if old == value {
                return;
            }
        }
        self.set(id, DataValue::String(value.to_string()));
    }

    /// `isDirty()` (the server's version).
    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// The values, in Java's order.
    pub fn items(&self) -> &[DataItem] {
        &self.items
    }

    /// `packAll`: every value, in Java's order.
    pub fn pack_all(&self) -> Vec<DataItem> {
        self.items.clone()
    }

    /// `packDirty` (the server's version): the dirty values in Java's order, each now clean, or `None` if the set was
    /// clean or none was dirty. The set is clean after.
    pub fn pack_dirty(&mut self) -> Option<Vec<DataItem>> {
        let mut result: Option<Vec<DataItem>> = None;
        if self.is_dirty {
            for item in &mut self.items {
                if item.dirty {
                    item.dirty = false;
                    result.get_or_insert_with(Vec::new).push(item.clone());
                }
            }
        }
        self.is_dirty = false;
        result
    }

    /// `assignValues` (the client's version): takes the values a packet brought, for the ids defined here.
    pub fn assign_values(&mut self, items: &[DataItem]) {
        for item in items {
            if self.has(item.id) {
                self.item_mut(item.id).value = item.value.clone();
            }
        }
    }

    /// `pack(items, output)`: b1.7.3's wire form, ending with 127.
    pub fn pack(items: Option<&[DataItem]>, out: &mut Vec<u8>) {
        for item in items.into_iter().flatten() {
            write_data_item(out, item);
        }
        out.push(127);
    }

    /// `packAll(output)` in b1.7.3's wire form.
    pub fn pack_all_into(&self, out: &mut Vec<u8>) {
        Self::pack(Some(&self.items), out);
    }

    /// `unpack(input)`: the values of a packed list and how many bytes it took, or `None` for an empty list (Java's
    /// null).
    pub fn unpack(input: &[u8]) -> Result<(Option<Vec<DataItem>>, usize), UnpackError> {
        let mut r = Reader { data: input, pos: 0 };
        let mut items: Option<Vec<DataItem>> = None;
        loop {
            let header = r.byte()?;
            if header == 127 {
                break;
            }
            let item_type = (header as i32 & 224) >> 5;
            let item_id = header as i32 & 31;
            let value = match item_type {
                0 => DataValue::Byte(r.byte()?),
                1 => DataValue::Short(r.short()?),
                2 => DataValue::Int(r.int()?),
                3 => DataValue::Float(f32::from_bits(r.int()? as u32)),
                4 => DataValue::String(r.string(64)?),
                5 => {
                    let id = r.short()? as i32;
                    let count = r.byte()? as i32;
                    let aux = r.short()? as i32;
                    DataValue::ItemStack(ItemStack::new(id, count, aux))
                }
                6 => DataValue::Pos(BlockPos::new(r.int()?, r.int()?, r.int()?)),
                other => return Err(UnpackError::UnknownType(other)),
            };
            items.get_or_insert_with(Vec::new).push(DataItem { type_id: item_type, id: item_id, value, dirty: true });
        }
        Ok((items, r.pos))
    }
}

/// `writeDataItem`.
fn write_data_item(out: &mut Vec<u8>, item: &DataItem) {
    let header = ((item.type_id << 5 | item.id & 31) & 0xFF) as u8;
    out.push(header);
    match &item.value {
        DataValue::Byte(v) => out.push(*v as u8),
        DataValue::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        DataValue::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        DataValue::Float(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        DataValue::String(s) => {
            // Packet.writeString: the length in UTF-16 units, then each unit.
            let units: Vec<u16> = s.encode_utf16().collect();
            out.extend_from_slice(&(units.len() as i16).to_be_bytes());
            for u in units {
                out.extend_from_slice(&u.to_be_bytes());
            }
        }
        DataValue::ItemStack(stack) => {
            out.extend_from_slice(&(stack.id as i16).to_be_bytes());
            out.push(stack.count as u8);
            out.extend_from_slice(&(stack.get_aux_value() as i16).to_be_bytes());
        }
        DataValue::Pos(p) => {
            out.extend_from_slice(&p.x.to_be_bytes());
            out.extend_from_slice(&p.y.to_be_bytes());
            out.extend_from_slice(&p.z.to_be_bytes());
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], UnpackError> {
        let bytes = self.data.get(self.pos..self.pos + N).ok_or(UnpackError::Truncated)?;
        self.pos += N;
        Ok(bytes.try_into().expect("N bytes"))
    }

    fn byte(&mut self) -> Result<i8, UnpackError> {
        Ok(self.take::<1>()?[0] as i8)
    }

    fn short(&mut self) -> Result<i16, UnpackError> {
        Ok(i16::from_be_bytes(self.take()?))
    }

    fn int(&mut self) -> Result<i32, UnpackError> {
        Ok(i32::from_be_bytes(self.take()?))
    }

    /// `Packet.readString(input, maxLength)`.
    fn string(&mut self, max_length: i32) -> Result<String, UnpackError> {
        let length = self.short()? as i32;
        if length > max_length {
            return Err(UnpackError::StringTooLong(length, max_length));
        }
        if length < 0 {
            return Err(UnpackError::NegativeStringLength);
        }
        let mut units = Vec::with_capacity(length as usize);
        for _ in 0..length {
            units.push(self.short()? as u16);
        }
        Ok(String::from_utf16_lossy(&units))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(data: &SynchedEntityData) -> Vec<i32> {
        data.items().iter().map(|i| i.get_id()).collect()
    }

    #[test]
    fn values_come_in_java_hash_map_order() {
        let mut data = SynchedEntityData::new();
        data.define_byte(0, 0);
        data.define_byte(16, 0);
        data.define_int(17, 0);
        data.define_int(1, 300);
        data.define_string(18, "");
        // Buckets 0, 1 and 2, in the order of definition within each.
        assert_eq!(ids(&data), [0, 16, 17, 1, 18]);
    }

    #[test]
    fn a_thirteenth_value_resizes_the_table() {
        let mut data = SynchedEntityData::new();
        for id in [16, 0, 17, 1, 18, 2, 19, 3, 20, 4, 21, 5] {
            data.define_byte(id, 0);
        }
        assert_eq!(ids(&data), [16, 0, 17, 1, 18, 2, 19, 3, 20, 4, 21, 5]);
        data.define_byte(6, 0);
        assert_eq!(ids(&data), [0, 1, 2, 3, 4, 5, 6, 16, 17, 18, 19, 20, 21]);
    }

    #[test]
    fn only_changes_make_values_dirty() {
        let mut data = SynchedEntityData::new();
        data.define_byte(0, 0);
        data.define_int(16, 5);
        assert!(!data.is_dirty(), "defining does not dirty the set");
        // New values start dirty, so the first packDirty after a change sends them too.
        data.set_byte(0, 0);
        assert!(!data.is_dirty());
        data.set_int(16, 6);
        assert!(data.is_dirty());
        let dirty = data.pack_dirty().unwrap();
        assert_eq!(dirty.iter().map(|i| i.get_id()).collect::<Vec<_>>(), [0, 16]);
        assert!(data.pack_dirty().is_none());
        data.set_int(16, 7);
        assert_eq!(data.pack_dirty().unwrap().len(), 1);
    }

    #[test]
    fn the_wire_form_round_trips() {
        let mut data = SynchedEntityData::new();
        data.define_byte(0, -3);
        data.define_int(16, 0x1234_5678);
        data.define_string(17, "Notch");
        data.define(18, DataValue::Float(-0.5));
        let mut out = Vec::new();
        data.pack_all_into(&mut out);
        assert_eq!(&out[..2], [0x00, 0xFD]);
        assert_eq!(*out.last().unwrap(), 127);
        let (items, used) = SynchedEntityData::unpack(&out).unwrap();
        assert_eq!(used, out.len());
        let mut copy = SynchedEntityData::new();
        copy.define_byte(0, 0);
        copy.define_int(16, 0);
        copy.define_string(17, "");
        copy.define(18, DataValue::Float(0.0));
        copy.assign_values(&items.unwrap());
        assert_eq!(copy.get_byte(0), -3);
        assert_eq!(copy.get_integer(16), 0x1234_5678);
        assert_eq!(copy.get_string(17), "Notch");
        assert!(matches!(copy.get(18), DataValue::Float(f) if *f == -0.5));
        assert!(matches!(SynchedEntityData::unpack(&[127]), Ok((None, 1))));
    }
}
