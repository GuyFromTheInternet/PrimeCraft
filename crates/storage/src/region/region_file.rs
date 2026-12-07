//! One McRegion file, `r.X.Z.mcr`, holding 32 × 32 chunks (Java: `net.minecraft.world.level.storage.RegionFile`).
//!
//! The layout, as b1.7.3 writes it:
//! - sector 0: 1024 big-endian ints, one per chunk `x + z * 32`: the chunk's first sector `<< 8`, or'd with its
//!   number of sectors; 0 for no chunk;
//! - sector 1: 1024 ints, the second each chunk was last written;
//! - then 4096-byte sectors. A chunk is an int length (the data's bytes plus one), a version byte (2 for zlib, 1 for
//!   gzip, which b1.7.3 reads but never writes), and the compressed NBT.
//!
//! Sector allocation is b1.7.3's, statement by statement: rewrite in place if the sector count is unchanged, else free
//! the old sectors and take the first run of free sectors long enough, else grow the file. Its quirks are kept, since
//! they decide where every later chunk goes:
//! - a chunk needs `(size + 5) / 4096 + 1` sectors, one too many when `size + 5` is a multiple of 4096;
//! - a chunk of 256 sectors or more (1 MB) is silently not saved;
//! - opening a file whose length is not a multiple of 4096 zeroes that many bytes at the start of the header instead
//!   of padding the end.
//!
//! Where Java catches an `IOException` and goes on (it prints the trace and returns null, or returns having written
//! part of a chunk), this returns [`RegionError::Io`]; callers that want b1.7.3's behaviour log it and go on. Where
//! Java throws something else (an index out of range from a corrupt offset), this returns the other errors.

use pc_nbt::{CompoundTag, NbtError};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SECTOR_BYTES: i32 = 4096;
const SECTOR_INTS: usize = 1024;
static EMPTY_SECTOR: [u8; 4096] = [0; 4096];

/// Errors from a region file.
#[derive(Debug, thiserror::Error)]
pub enum RegionError {
    /// Reading or writing the file failed. b1.7.3 prints these and carries on.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// A corrupt offset points outside the file's sector list, or the file has fewer than two sectors (Java:
    /// `IndexOutOfBoundsException`, with this message).
    #[error("Index {index} out of bounds for length {len}")]
    SectorIndex { index: i64, len: usize },
    /// A chunk's stored length cannot be the size of an array (Java: `NegativeArraySizeException`, or for
    /// `Integer.MIN_VALUE` an `OutOfMemoryError`).
    #[error("chunk length {0} cannot be read")]
    BadLength(i32),
    /// The file is longer than an int can count (Java: `IllegalArgumentException` from a negative list capacity).
    #[error("region file of {0} bytes is too long")]
    TooLong(u64),
    /// Chunk coordinates outside 0..32 (Java: `getChunkOutput` returns null, and its caller fails).
    #[error("chunk {x},{z} is outside the region")]
    OutOfBounds { x: i32, z: i32 },
}

/// A chunk's bytes as stored: the version byte and the compressed data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawChunk {
    /// 1 for gzip, 2 for zlib.
    pub version: u8,
    /// The compressed NBT, `length - 1` bytes, zero-filled where the file ended early (Java's `read` leaves the rest
    /// of its array zero).
    pub data: Vec<u8>,
}

impl RawChunk {
    /// The chunk's NBT, decompressed as the version says (`readChunk`'s stream, read by `NbtIo.read`).
    pub fn read_nbt(&self) -> Result<(String, CompoundTag), NbtError> {
        if self.version == 1 { pc_nbt::read_compressed(&self.data) } else { pc_nbt::read_zlib(&self.data) }
    }

    /// The uncompressed NBT bytes, as far as they inflate, and the error that stopped them early, if any.
    pub fn inflate(&self) -> (Vec<u8>, Option<NbtError>) {
        if self.version == 1 { pc_nbt::io::inflate_gzip(&self.data) } else { pc_nbt::io::inflate_zlib(&self.data) }
    }
}

/// `RegionFile`.
#[derive(Debug)]
pub struct RegionFile {
    path: PathBuf,
    file: File,
    offsets: Box<[i32; SECTOR_INTS]>,
    chunk_times: Box<[i32; SECTOR_INTS]>,
    sector_free: Vec<bool>,
    added_bytes: i32,
    /// The file's modification time in milliseconds when opened, or 0 if it did not exist. Kept, unused, as in Java.
    last_modified: i64,
}

/// `seek(sector * 4096)` with Java's int arithmetic: a product past `i32::MAX` wraps negative, and a negative seek
/// fails.
fn sector_pos(sector: i32) -> io::Result<u64> {
    let pos = sector.wrapping_mul(SECTOR_BYTES);
    if pos < 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Negative seek offset"));
    }
    Ok(pos as u64)
}

fn read_int(file: &mut File) -> io::Result<i32> {
    let mut b = [0; 4];
    file.read_exact(&mut b)?;
    Ok(i32::from_be_bytes(b))
}

/// The time b1.7.3 stamps a written chunk with: `(int)(System.currentTimeMillis() / 1000L)`.
pub fn now_seconds() -> i32 {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    (millis / 1000) as i32
}

impl RegionFile {
    /// `new RegionFile(file)`: opens or creates the file, writing an empty header if it has none.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, RegionError> {
        let path = path.into();
        let last_modified = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)?;
        let mut added_bytes = 0;
        let mut len = file.metadata()?.len();
        if len < SECTOR_BYTES as u64 {
            // From the start of the file: an existing short file is overwritten.
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&[0; 2 * SECTOR_BYTES as usize])?;
            added_bytes += 2 * SECTOR_BYTES;
            len = file.metadata()?.len();
        } else if len & 4095 != 0 {
            // b1.7.3 meant to pad the last sector, but writes at the file pointer, still 0: it zeroes the start of the
            // offset table instead, and the file stays unaligned. Kept.
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&vec![0; (len & 4095) as usize])?;
        }
        let sectors = len as i32 / SECTOR_BYTES;
        if sectors < 0 {
            return Err(RegionError::TooLong(len));
        }
        let mut sector_free = vec![true; sectors as usize];
        for i in 0..2 {
            *sector_free.get_mut(i).ok_or(RegionError::SectorIndex { index: i as i64, len: sectors as usize })? = false;
        }
        file.seek(SeekFrom::Start(0))?;
        let mut header = vec![0u8; 2 * SECTOR_BYTES as usize];
        file.read_exact(&mut header)?;
        let mut offsets = Box::new([0i32; SECTOR_INTS]);
        let mut chunk_times = Box::new([0i32; SECTOR_INTS]);
        for i in 0..SECTOR_INTS {
            let offset = i32::from_be_bytes([header[i * 4], header[i * 4 + 1], header[i * 4 + 2], header[i * 4 + 3]]);
            offsets[i] = offset;
            let (start, count) = (offset >> 8, offset & 0xFF);
            if offset != 0 && start + count <= sector_free.len() as i32 {
                for j in 0..count {
                    let index = start + j;
                    if index < 0 {
                        return Err(RegionError::SectorIndex { index: index as i64, len: sector_free.len() });
                    }
                    sector_free[index as usize] = false;
                }
            }
        }
        for i in 0..SECTOR_INTS {
            let at = 4096 + i * 4;
            chunk_times[i] = i32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        }
        Ok(Self { path, file, offsets, chunk_times, sector_free, added_bytes, last_modified })
    }

    /// The file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `takeAddedBytes()`: the bytes the file grew by since the last call (the level counts them into `SizeOnDisk`).
    pub fn take_added_bytes(&mut self) -> i32 {
        std::mem::take(&mut self.added_bytes)
    }

    /// The modification time in milliseconds the file had when opened, 0 if it was new.
    pub fn last_modified(&self) -> i64 {
        self.last_modified
    }

    fn is_out_of_bounds(x: i32, z: i32) -> bool {
        !(0..32).contains(&x) || !(0..32).contains(&z)
    }

    /// `getOffset(x, z)`: the chunk's sector `<< 8 |` its sector count, 0 if absent. Out of the region it is 0.
    pub fn offset(&self, x: i32, z: i32) -> i32 {
        usize::try_from(x.wrapping_add(z.wrapping_mul(32))).ok().and_then(|i| self.offsets.get(i)).copied().unwrap_or(0)
    }

    /// The second the chunk was last written, 0 if never.
    pub fn chunk_time(&self, x: i32, z: i32) -> i32 {
        usize::try_from(x.wrapping_add(z.wrapping_mul(32)))
            .ok()
            .and_then(|i| self.chunk_times.get(i))
            .copied()
            .unwrap_or(0)
    }

    /// `hasChunk(x, z)`. Java indexes `x + z * 32` without checking the range, and throws past the table; here that
    /// is `false`.
    pub fn has_chunk(&self, x: i32, z: i32) -> bool {
        self.offset(x, z) != 0
    }

    /// The number of sectors the file has, used or free.
    pub fn sector_count(&self) -> usize {
        self.sector_free.len()
    }

    /// `sectorFree`: for each sector of the file, whether it is free.
    pub fn sector_free(&self) -> &[bool] {
        &self.sector_free
    }

    /// `readChunk(x, z)`: the chunk's stored bytes, or `None` where Java returns null (no chunk, out of bounds, a bad
    /// sector or length, an unknown version, a bad gzip header, or an `IOException`).
    pub fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<RawChunk>, RegionError> {
        if Self::is_out_of_bounds(x, z) {
            return Ok(None);
        }
        let offset = self.offset(x, z);
        if offset == 0 {
            return Ok(None);
        }
        let sector_num = offset >> 8;
        let sectors = offset & 0xFF;
        if sector_num + sectors > self.sector_free.len() as i32 {
            return Ok(None);
        }
        match self.read_sectors(sector_num, sectors) {
            Ok(r) => r,
            Err(_) => Ok(None),
        }
    }

    /// The part of `readChunk` inside its `try`: an `io::Error` here is Java's caught `IOException`.
    #[allow(clippy::type_complexity)]
    fn read_sectors(&mut self, sector_num: i32, sectors: i32) -> io::Result<Result<Option<RawChunk>, RegionError>> {
        self.file.seek(SeekFrom::Start(sector_pos(sector_num)?))?;
        let length = read_int(&mut self.file)?;
        if length > 4096 * sectors {
            return Ok(Ok(None));
        }
        let mut version = [0u8];
        self.file.read_exact(&mut version)?;
        let version = version[0];
        if version != 1 && version != 2 {
            return Ok(Ok(None));
        }
        // `new byte[length - 1]`: throws for a length of 0 or less.
        if length <= 0 {
            return Ok(Err(RegionError::BadLength(length)));
        }
        let mut data = vec![0u8; (length - 1) as usize];
        // `RandomAccessFile.read(byte[])`: as much as the file has, the rest left zero.
        let mut filled = 0;
        while filled < data.len() {
            match self.file.read(&mut data[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        // `new GZIPInputStream(...)` reads the gzip header there and then; its `IOException` is caught as null.
        if version == 1 && pc_nbt::io::check_gzip_header(&data).is_err() {
            return Ok(Ok(None));
        }
        Ok(Ok(Some(RawChunk { version, data })))
    }

    /// `getChunkOutput(x, z)` and its close: zlibs the compound and writes it, stamped with the current second.
    pub fn write_chunk_nbt(&mut self, x: i32, z: i32, name: &str, tag: &CompoundTag) -> Result<(), RegionError> {
        let data = pc_nbt::write_zlib(name, tag).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        self.write_chunk(x, z, &data)
    }

    /// `writeChunk(x, z, data, size)` with already compressed `data`, stamped with the current second.
    pub fn write_chunk(&mut self, x: i32, z: i32, data: &[u8]) -> Result<(), RegionError> {
        self.write_chunk_at(x, z, data, now_seconds())
    }

    /// `writeChunk`, with the timestamp given: tests and exact runs pass their own.
    pub fn write_chunk_at(&mut self, x: i32, z: i32, data: &[u8], time: i32) -> Result<(), RegionError> {
        if Self::is_out_of_bounds(x, z) {
            return Err(RegionError::OutOfBounds { x, z });
        }
        let size = i32::try_from(data.len()).unwrap_or(i32::MAX);
        let offset = self.offset(x, z);
        let mut sector_num = offset >> 8;
        let sector_count = offset & 0xFF;
        let sectors_needed = (size.saturating_add(5)) / SECTOR_BYTES + 1;
        if sectors_needed >= 256 {
            return Ok(());
        }
        if sector_num != 0 && sector_count == sectors_needed {
            self.write(sector_num, data)?;
        } else {
            for i in 0..sector_count {
                self.set_free(sector_num + i, true)?;
            }
            let mut index = self.sector_free.iter().position(|&f| f).map_or(-1, |i| i as i32);
            let mut slot = 0;
            if index != -1 {
                for i in index as usize..self.sector_free.len() {
                    if slot != 0 {
                        if self.sector_free[i] {
                            slot += 1;
                        } else {
                            slot = 0;
                        }
                    } else if self.sector_free[i] {
                        index = i as i32;
                        slot = 1;
                    }
                    if slot >= sectors_needed {
                        break;
                    }
                }
            }
            if slot >= sectors_needed {
                sector_num = index;
                self.set_offset(x, z, (sector_num << 8) | sectors_needed)?;
                for i in 0..sectors_needed {
                    self.set_free(sector_num + i, false)?;
                }
                self.write(sector_num, data)?;
            } else {
                let end = self.file.metadata()?.len();
                self.file.seek(SeekFrom::Start(end))?;
                sector_num = self.sector_free.len() as i32;
                for _ in 0..sectors_needed {
                    self.file.write_all(&EMPTY_SECTOR)?;
                    self.sector_free.push(false);
                }
                self.added_bytes = self.added_bytes.wrapping_add(SECTOR_BYTES * sectors_needed);
                self.write(sector_num, data)?;
                self.set_offset(x, z, (sector_num << 8) | sectors_needed)?;
            }
        }
        self.set_chunk_time(x, z, time)?;
        Ok(())
    }

    /// `sectorFree.set(i, free)`, failing as Java's list does outside its range.
    fn set_free(&mut self, i: i32, free: bool) -> Result<(), RegionError> {
        let len = self.sector_free.len();
        match usize::try_from(i).ok().and_then(|i| self.sector_free.get_mut(i)) {
            Some(f) => {
                *f = free;
                Ok(())
            }
            None => Err(RegionError::SectorIndex { index: i as i64, len }),
        }
    }

    /// `write(sectorNum, data, size)`: the length, version 2, the data.
    fn write(&mut self, sector_num: i32, data: &[u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(sector_pos(sector_num)?))?;
        let mut head = [0u8; 5];
        head[..4].copy_from_slice(&(data.len() as i32 + 1).to_be_bytes());
        head[4] = 2;
        self.file.write_all(&head)?;
        self.file.write_all(data)
    }

    fn set_offset(&mut self, x: i32, z: i32, offset: i32) -> io::Result<()> {
        let i = (x + z * 32) as usize;
        self.offsets[i] = offset;
        self.file.seek(SeekFrom::Start(i as u64 * 4))?;
        self.file.write_all(&offset.to_be_bytes())
    }

    fn set_chunk_time(&mut self, x: i32, z: i32, time: i32) -> io::Result<()> {
        let i = (x + z * 32) as usize;
        self.chunk_times[i] = time;
        self.file.seek(SeekFrom::Start(4096 + i as u64 * 4))?;
        self.file.write_all(&time.to_be_bytes())
    }

    /// `close()`: closes the file. Dropping it does the same.
    pub fn close(self) {}
}
