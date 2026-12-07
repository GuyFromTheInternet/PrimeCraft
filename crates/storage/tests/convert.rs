//! Converting an Alpha world to McRegion, against `tools/java-ref/StorageRef.java convert` on the same world
//! (`tests/data/worlds/alpha`, output in `tests/data/convert_ref.txt`): the progress steps, `level.dat`, the files
//! left, and every chunk's uncompressed NBT in its region file.

mod common;

use common::*;
use pc_storage::{LevelStorageSource, McRegionLevelStorageSource};
use pc_world::progress::ProgressListener;
use std::path::Path;

#[derive(Default)]
struct Recording(Vec<i32>);

impl ProgressListener for Recording {
    fn progress_start_no_abort(&mut self, _title: &str) {}

    fn progress_stage(&mut self, _status: &str) {}

    fn progress_stage_percentage(&mut self, percent: i32) {
        self.0.push(percent);
    }
}

/// Every file under `dir`, relative, sorted; an empty folder as `name/`.
fn list_tree(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name()).collect();
    names.sort();
    if names.is_empty() && dir != base {
        out.push(format!("{}/", dir.strip_prefix(base).unwrap().to_str().unwrap().replace('\\', "/")));
    }
    for name in names {
        let path = dir.join(name);
        if path.is_dir() {
            list_tree(base, &path, out);
        } else {
            out.push(path.strip_prefix(base).unwrap().to_str().unwrap().replace('\\', "/"));
        }
    }
}

#[test]
fn converts_an_alpha_world_as_java() {
    let base = world_copy("alpha", "convert");
    let source = McRegionLevelStorageSource::new(&base);
    let mut out = vec![format!("requires {}", java_bool(source.requires_conversion("alpha")))];
    let summary = source.get_level_list();
    assert_eq!(summary.len(), 1);
    assert!(summary[0].requires_conversion);
    assert_eq!(summary[0].name, "WP10 Alpha");

    let mut progress = Recording::default();
    assert!(source.convert_level("alpha", &mut progress));
    out.push(format!("progress {}", progress.0.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(" ")));
    let d = source.get_data_tag_for("alpha").unwrap();
    out.push(format!("level {} {} {} {}", d.get_storage_version(), d.get_seed(), d.get_time(), d.get_level_name()));
    let world = base.join("alpha");
    let mut files = Vec::new();
    list_tree(&world, &world, &mut files);
    out.extend(files.into_iter().filter(|f| f != "session.lock").map(|f| format!("file {f}")));
    for (label, dir) in [("overworld", world.join("region")), ("nether", world.join("DIM-1/region"))] {
        for (name, x, z, bytes) in region_chunks(&dir) {
            out.push(format!("chunk {label} {name} {x} {z} {} {}", bytes.len(), crc(&bytes)));
        }
    }
    let java: Vec<&str> = include_str!("data/convert_ref.txt").lines().collect();
    assert_eq!(out, java);

    assert!(!source.requires_conversion("alpha"));
    assert!(!source.get_level_list()[0].requires_conversion);
}

#[test]
fn only_alpha_worlds_convert() {
    let base = world_copy("mcregion", "convert-mcregion");
    let source = McRegionLevelStorageSource::new(&base);
    assert!(!source.requires_conversion("mcregion"));
    assert!(!source.requires_conversion("missing"));
    assert_eq!(source.get_name(), "Scaevolus' McRegion");
}
