//! The bytes `worldhash` feeds its digests match the Java harness's: `ObjectOutputStream.writeObject(random)` and
//! `NbtIo.write(tag)`, from tools/java-ref/HarnessRef.java (its header says how to make the data again).

use pc_core::JavaRandom;
use pc_harness::tick_bench_commands::{nbt_bytes, random_bytes, strip_labels};
use pc_nbt::{CompoundTag, ListTag};

const REF: &str = include_str!("data/harness_ref.txt");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn random_serializes_as_java() {
    let mut n = 0;
    for line in REF.lines().filter(|l| l.starts_with("random ")) {
        let parts: Vec<&str> = line.split(' ').collect();
        let (seed, gaussians): (i64, usize) = (parts[1].parse().unwrap(), parts[2].parse().unwrap());
        let mut r = JavaRandom::new(seed);
        r.next_int();
        for _ in 0..gaussians {
            r.next_gaussian();
        }
        assert_eq!(hex(&random_bytes(&r)), parts[3], "seed {seed}, {gaussians} gaussians");
        n += 1;
    }
    assert_eq!(n, 20);
}

#[test]
fn nbt_writes_as_java() {
    let mut chest = CompoundTag::new();
    chest.put_string("id", "Chest");
    chest.put_int("x", 4);
    chest.put_int("y", 64);
    chest.put_int("z", -6);
    let mut item = CompoundTag::new();
    item.put_byte("Slot", 3);
    item.put_short("id", 280);
    item.put_byte("Count", 2);
    item.put_short("Damage", 0);
    let mut items = ListTag::new();
    items.push(item);
    chest.put_list("Items", items);

    let mut mob = CompoundTag::new();
    mob.put_list("Pos", vec![0.5f64, 64.0, -3.25]);
    mob.put_short("Health", 10);
    mob.put_float("FallDistance", 0.0);
    mob.put_short("Fire", -1);
    mob.put_short("Air", 300);
    mob.put_byte("OnGround", 1);
    mob.put_boolean("Saddle", false);

    for (name, tag) in [("chest", &chest), ("mob", &mob)] {
        let want = REF.lines().find_map(|l| l.strip_prefix(&format!("nbt {name} "))).unwrap();
        assert_eq!(hex(&nbt_bytes(tag)), want, "{name}");
    }
}

#[test]
fn chunk_stats_lose_their_labels_as_java_did() {
    assert_eq!(strip_labels("ServerChunkCache: 441 Drop: 0"), "441 0");
    assert_eq!(strip_labels("12"), "12");
}
