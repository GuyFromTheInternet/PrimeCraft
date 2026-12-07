//! Input that lies about its sizes: the readers must fail as Java does without allocating what the lie asks for, and
//! deep nesting must stop before the stack does. An allocator wrapper records the largest single allocation.

use flate2::Compression;
use flate2::write::GzEncoder;
use pc_nbt::NbtError;
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tracking;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed straight to the system allocator; only a size is recorded.
unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's contract is the system allocator's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as above.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LARGEST.fetch_max(new_size, Ordering::Relaxed);
        // SAFETY: as above.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Tracking = Tracking;

/// The largest allocation made while `f` ran.
fn largest_during<T>(f: impl FnOnce() -> T) -> (T, usize) {
    LARGEST.store(0, Ordering::Relaxed);
    let r = f();
    (r, LARGEST.load(Ordering::Relaxed))
}

/// A root compound holding one tag named "a" of `type_id`, then `payload`.
fn one_tag(type_id: u8, payload: &[u8]) -> Vec<u8> {
    let mut b = vec![10, 0, 0, type_id, 0, 1, b'a'];
    b.extend_from_slice(payload);
    b
}

// One test, so nothing else allocates while it measures.
#[test]
fn lying_sizes_and_deep_nesting() {
    const SMALL: usize = 64 << 10;
    let max = [0x7f, 0xff, 0xff, 0xff];

    // A byte array, and lists of every element type, each claiming 2^31 - 1 entries over a few bytes.
    let mut cases = vec![one_tag(7, &[max.as_slice(), &[1, 2, 3]].concat())];
    for element in 1..=11u8 {
        cases.push(one_tag(9, &[&[element][..], &max, &[0; 9]].concat()));
    }
    // A string claiming 65535 bytes over two.
    cases.push(one_tag(8, &[0xff, 0xff, b'x', b'y']));
    for (i, input) in cases.iter().enumerate() {
        let (r, largest) = largest_during(|| pc_nbt::read(input));
        assert!(largest < SMALL, "case {i}: allocated {largest} bytes");
        assert!(matches!(r, Err(NbtError::Eof | NbtError::UnknownTagType(_))), "case {i}: {r:?}");
    }

    // A list of 2^31 - 1 End tags is valid; only its count is kept (Java runs out of memory here).
    let ends = one_tag(9, &[&[0][..], &max, &[0]].concat());
    let (r, largest) = largest_during(|| pc_nbt::read(&ends));
    assert!(largest < SMALL, "ends: allocated {largest} bytes");
    let (_, root) = r.unwrap();
    assert_eq!(root.get_list("a").len(), i32::MAX as usize);

    // 100000 nested lists, and 100000 nested compounds: an error at the depth limit, not a stack overflow.
    let mut lists = one_tag(9, &[]);
    for _ in 0..100_000 {
        lists.extend_from_slice(&[9, 0, 0, 0, 1]);
    }
    assert!(matches!(pc_nbt::read(&lists), Err(NbtError::TooDeep(_))));
    let mut compounds = one_tag(10, &[]);
    for _ in 0..100_000 {
        compounds.extend_from_slice(&[10, 0, 1, b'c']);
    }
    assert!(matches!(pc_nbt::read(&compounds), Err(NbtError::TooDeep(_))));

    // A gzip bomb: 64 MiB of zeros as a byte array. With a 1 MiB limit the reader stops at the limit.
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&one_tag(7, &(64u32 << 20).to_be_bytes())).unwrap();
    let zeros = vec![0u8; 1 << 16];
    for _ in 0..1024 {
        enc.write_all(&zeros).unwrap();
    }
    enc.write_all(&[0]).unwrap();
    let bomb = enc.finish().unwrap();
    assert!(bomb.len() < 1 << 20);
    let (r, largest) = largest_during(|| pc_nbt::io::read_compressed_with_limit(&bomb, 1 << 20));
    assert!(matches!(r, Err(NbtError::TooLarge(_))), "{r:?}");
    assert!(largest <= 2 << 20, "bomb: allocated {largest} bytes");
}
