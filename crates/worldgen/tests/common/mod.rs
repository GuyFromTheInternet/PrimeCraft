//! What the population tests share: a reader of the Java reference programs' gzipped big-endian files.

// Each test crate that includes this uses a part of it.
#![allow(dead_code)]

use flate2::read::GzDecoder;
use std::io::Read;

/// A big-endian reader over a gzipped file, as Java's `DataInputStream`.
pub struct Input {
    bytes: Vec<u8>,
    at: usize,
}

impl Input {
    pub fn open(path: &str) -> Input {
        let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut bytes = Vec::new();
        GzDecoder::new(file).read_to_end(&mut bytes).expect("gzip");
        Input { bytes, at: 0 }
    }

    pub fn take(&mut self, n: usize) -> &[u8] {
        let s = &self.bytes[self.at..self.at + n];
        self.at += n;
        s
    }

    pub fn byte(&mut self) -> u8 {
        self.take(1)[0]
    }

    pub fn bool(&mut self) -> bool {
        self.byte() != 0
    }

    pub fn int(&mut self) -> i32 {
        i32::from_be_bytes(self.take(4).try_into().unwrap())
    }

    pub fn long(&mut self) -> i64 {
        i64::from_be_bytes(self.take(8).try_into().unwrap())
    }

    pub fn utf(&mut self) -> String {
        let n = u16::from_be_bytes(self.take(2).try_into().unwrap()) as usize;
        String::from_utf8(self.take(n).to_vec()).unwrap()
    }
}
