//! What can go wrong reading or writing NBT. Each case names the Java exception b1.7.3 throws for the same input.

/// An error reading, writing or accessing NBT.
#[derive(Debug, thiserror::Error)]
pub enum NbtError {
    /// The data ended inside a tag (Java: `EOFException`).
    #[error("unexpected end of NBT data")]
    Eof,
    /// A string's bytes are not modified UTF-8 (Java: `UTFDataFormatException`, with the same message).
    #[error("{0}")]
    Utf(String),
    /// A string too long for modified UTF-8's 65535 bytes (Java: `UTFDataFormatException`).
    #[error("encoded string ({head}...{tail}) too long: {len} bytes")]
    StringTooLong { head: String, tail: String, len: u64 },
    /// A tag type byte with no tag class (Java: a `NullPointerException` from `Tag.newTag` returning null).
    #[error("unknown tag type {0}")]
    UnknownTagType(u8),
    /// A byte array of negative length (Java: `NegativeArraySizeException`).
    #[error("negative byte array length {0}")]
    NegativeLength(i32),
    /// The root tag is not a compound (Java: `IOException`, this message).
    #[error("Root tag must be a named compound tag")]
    RootNotCompound,
    /// Tags nested deeper than [`crate::MAX_DEPTH`]. Java has no limit and fails with `StackOverflowError` somewhere
    /// past a few thousand levels; Rust stops earlier, at the depth later Minecraft versions use.
    #[error("NBT nested deeper than {0} levels")]
    TooDeep(usize),
    /// Decompressed data longer than the reader's limit, needed to finish the tag. Java has no limit.
    #[error("decompressed NBT is longer than the limit of {0} bytes")]
    TooLarge(usize),
    /// Bad gzip or zlib data (Java: `ZipException` and friends, with the same messages where Java has one).
    #[error("{0}")]
    Compression(String),
    /// A typed getter found another type (Java: `ClassCastException`).
    #[error("expected {expected}, found {found}")]
    WrongType { expected: &'static str, found: &'static str },
    /// A list index out of range (Java: `IndexOutOfBoundsException`).
    #[error("index {index} out of bounds for length {len}")]
    Index { index: usize, len: usize },
    /// A value Java could not have written: a byte array or list longer than `i32::MAX`.
    #[error("{0}")]
    Unwritable(&'static str),
    /// Reading or writing the underlying file or stream failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T, E = NbtError> = std::result::Result<T, E>;
