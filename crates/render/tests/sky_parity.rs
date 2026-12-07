//! Parity with the Java PrimeCraft's sky: the atmosphere ticked and prepared through scripted weather, times, places,
//! light and options (its colours, fog, uniforms, shooting stars and thunder); the light pollution; the stars' turn
//! through the day and year; and the star and deep sky catalogues worked out from `assets/sky`.
//!
//! The reference is printed by the JVM from the Java game's compiled classes:
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!     tools/java-ref/SkyRef.java | gzip -9 > crates/render/tests/data/sky_ref.txt.gz
//! ```
//!
//! It is a script: lines that set the inputs or call a method, each followed by lines of what the Java gave. Floats
//! are their bits in hex (`f` and 8 digits), doubles likewise (`d` and 16), so everything is compared bit for bit.

use pc_assets::Assets;
use pc_render::gpu::frame_uniforms::FrameUniforms;
use pc_render::sky::deep_sky_catalogue::DeepSkyCatalogue;
use pc_render::sky::star_catalogue::StarCatalogue;
use pc_render::sky::star_field::{
    deep_sky_instances, find_deep_sky, galactic_from_world, rotation_x, sky_direction, star_turn, turn_table,
};
use pc_render::sky::{Atmosphere, LightPollution, ShootingStar, SkyCamera, SkyLevelState, SkyOptions, WorldLightColor};
use pc_world::dimension::Dimension;
use std::collections::VecDeque;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

fn reference() -> &'static [Vec<String>] {
    static LINES: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    LINES.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sky_ref.txt.gz");
        let mut text = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(path).expect("reference data"))
            .read_to_string(&mut text)
            .expect("gzip text");
        text.lines().map(|l| l.split(' ').map(str::to_owned).collect()).collect()
    })
}

fn assets() -> Assets {
    Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

/// A number from the reference: a float's or double's bits, or a decimal integer; as a double, which holds any of
/// them exactly.
fn num(token: &str) -> f64 {
    if let Some(hex) = token.strip_prefix('f') {
        f32::from_bits(u32::from_str_radix(hex, 16).expect("float bits")) as f64
    } else if let Some(hex) = token.strip_prefix('d') {
        f64::from_bits(u64::from_str_radix(hex, 16).expect("double bits"))
    } else {
        token.parse::<i64>().expect("integer") as f64
    }
}

fn float(token: &str) -> f32 {
    let hex = token.strip_prefix('f').expect("a float");
    f32::from_bits(u32::from_str_radix(hex, 16).expect("float bits"))
}

fn nums(tokens: &[String]) -> Vec<f64> {
    tokens.iter().map(|t| num(t)).collect()
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fnv_floats(values: &[f32]) -> u64 {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_bits().to_le_bytes()).collect();
    fnv(&bytes)
}

fn hex_float(v: f32) -> String {
    format!("f{:08x}", v.to_bits())
}

/// Counts the cases and the mismatches, keeping the first few to show.
#[derive(Default)]
struct Check {
    cases: usize,
    failures: Vec<String>,
    failed: usize,
}

impl Check {
    fn same(&mut self, line: usize, what: &str, ours: &[f64], java: &[f64]) {
        self.cases += 1;
        let equal = ours.len() == java.len() && ours.iter().zip(java).all(|(a, b)| a.to_bits() == b.to_bits());
        if !equal {
            self.failed += 1;
            if self.failures.len() < 12 {
                let at: Vec<usize> = (0..ours.len().max(java.len()))
                    .filter(|&i| ours.get(i).map(|v| v.to_bits()) != java.get(i).map(|v| v.to_bits()))
                    .take(6)
                    .collect();
                let shown: Vec<String> =
                    at.iter().map(|&i| format!("[{i}] ours {:?} java {:?}", ours.get(i), java.get(i))).collect();
                self.failures.push(format!("line {}: {what}: {}", line + 1, shown.join(", ")));
            }
        }
    }

    fn finish(self, name: &str) {
        assert!(self.cases > 0, "{name}: no cases in the reference");
        assert!(
            self.failed == 0,
            "{name}: {} of {} cases differ:\n{}",
            self.failed,
            self.cases,
            self.failures.join("\n")
        );
        eprintln!("{name}: {} cases match", self.cases);
    }
}

/// SkyRef.FakeLight.
struct FakeLight;

impl WorldLightColor for FakeLight {
    fn color_at(&self, sky: f32, block: f32) -> [f32; 3] {
        [0.1 + sky * 0.05, 0.05 + block * 0.06, 0.2 + sky * 0.01 + block * 0.02]
    }
}

fn star_values(s: &ShootingStar) -> Vec<f64> {
    vec![
        s.x as f64,
        s.y as f64,
        s.z as f64,
        s.dx as f64,
        s.dy as f64,
        s.dz as f64,
        s.brightness as f64,
        s.life as f64,
        s.age as f64,
    ]
}

fn frame_values(a: &Atmosphere) -> Vec<f64> {
    let mut v: Vec<f32> = vec![
        a.sun_x,
        a.sun_y,
        a.sun_z,
        a.sun_height,
        a.daylight,
        a.twilight,
        a.night,
        a.moon_phase as f32,
        a.moon_light,
        a.rain,
        a.thunder,
        a.bolt_flash,
        a.cloud_flash,
    ];
    v.extend(a.zenith);
    v.extend(a.horizon);
    v.extend(a.glow);
    v.push(a.glow_strength);
    v.extend(a.halo);
    v.push(a.halo_strength);
    v.extend(a.sun_color);
    v.extend(a.cloud_top);
    v.extend(a.cloud_bottom);
    v.push(a.cloud_alpha);
    v.extend(a.storm_top);
    v.extend(a.storm_bottom);
    v.push(a.storm_alpha);
    v.extend(a.sky_light);
    v.extend([a.sky_darken, a.stars, a.rainbow, a.aurora, a.mist, a.wind_x, a.wind_z, a.wind_strength]);
    let mut out: Vec<f64> = v.into_iter().map(|x| x as f64).collect();
    out.extend([a.cloud_offset_x, a.cloud_offset_z, a.time as f64, a.star_drift as f64]);
    out
}

fn pollution_values(p: &LightPollution) -> Vec<f64> {
    [p.excess, p.limit, p.horizon, p.domes, p.glow[0], p.glow[1], p.glow[2], p.strength].map(|x| x as f64).to_vec()
}

fn rgb(c: [f32; 3]) -> Vec<f64> {
    c.map(|x| x as f64).to_vec()
}

#[test]
fn atmosphere_matches_the_java() {
    let mut check = Check::default();
    let mut atm = Atmosphere::new();
    let mut level: Option<SkyLevelState> = None;
    let mut identity = 0;
    let mut camera = SkyCamera::default();
    let mut options = SkyOptions::default();
    let mut sounds: VecDeque<pc_render::sky::SkySound> = VecDeque::new();
    let mut stars_left: VecDeque<ShootingStar> = VecDeque::new();

    for (n, line) in reference().iter().enumerate() {
        let args = &line[1..];
        let clock = |level: &mut SkyLevelState, args: &[String]| {
            level.time = args[0].parse().expect("time");
            level.skipped_ticks = args[1].parse().expect("skipped ticks");
        };
        match line[0].as_str() {
            "world" => {
                let seed: i64 = args[1].parse().expect("seed");
                let dimension = Dimension::get_new(args[0].parse().expect("dimension"), seed).expect("dimension");
                identity += 1;
                let mut state = SkyLevelState::new(dimension, seed);
                state.identity = identity;
                level = Some(state);
            }
            "state" => {
                let l = level.as_mut().expect("a world");
                l.fixed_day_time = args[0].parse().expect("fixed day time");
                l.day_time_speed = args[1].parse().expect("day time speed");
                l.lightning_flash = args[2].parse().expect("lightning flash");
                l.o_rain_level = float(&args[3]);
                l.rain_level = float(&args[4]);
                l.o_thunder_level = float(&args[5]);
                l.thunder_level = float(&args[6]);
                l.light_color = args[7].parse().expect("light");
                camera = SkyCamera::at(num(&args[8]), num(&args[9]), num(&args[10]), float(&args[11]));
                options.light_pollution = args[12].parse().expect("light pollution");
            }
            "tick" => {
                let l = level.as_mut().expect("a world");
                clock(l, args);
                assert!(sounds.is_empty(), "line {}: sounds the Java did not play: {sounds:?}", n + 1);
                atm.tick(l, &camera, &options);
                sounds.extend(atm.take_sounds());
            }
            "sound" => {
                let ours = sounds.pop_front();
                let java = nums(&args[1..]);
                let ours_values = ours.map(|s| {
                    assert_eq!(s.name, args[0], "line {}", n + 1);
                    vec![s.x, s.y, s.z, s.volume as f64, s.pitch as f64]
                });
                check.same(n, "sound", &ours_values.unwrap_or_default(), &java);
            }
            "ticked" => check.same(n, "ticked", &atm.tick_state(), &nums(args)),
            "stars" => {
                stars_left = atm.get_shooting_stars().iter().cloned().collect();
                check.same(n, "stars", &[stars_left.len() as f64], &[num(&args[0])]);
            }
            "star" => {
                let ours = stars_left.pop_front().map(|s| star_values(&s)).unwrap_or_default();
                check.same(n, "star", &ours, &nums(args));
            }
            "settle" => {
                let l = level.as_mut().expect("a world");
                clock(l, args);
                atm.settle(l, &camera, &options);
            }
            "prepare" => {
                let l = level.as_mut().expect("a world");
                clock(l, &args[1..]);
                atm.prepare(float(&args[0]), l, &camera);
            }
            "frame" => check.same(n, "frame", &frame_values(&atm), &nums(args)),
            "polluted" => check.same(n, "polluted", &pollution_values(&atm.pollution), &nums(args)),
            "sky" => {
                let d: Vec<f32> = args[..3].iter().map(|t| float(t)).collect();
                check.same(n, "sky", &rgb(atm.sky_color(d[0], d[1], d[2])), &nums(&args[3..]));
            }
            "fog" => {
                let d: Vec<f32> = args[..3].iter().map(|t| float(t)).collect();
                check.same(n, "fog", &rgb(atm.fog_color(d[0], d[1], d[2], &FakeLight)), &nums(&args[3..]));
            }
            "closing" => check.same(n, "closing", &[atm.get_fog_closing() as f64], &nums(args)),
            "water" => check.same(n, "water", &rgb(atm.liquid_color(false, &FakeLight)), &nums(args)),
            "lava" => check.same(n, "lava", &rgb(atm.liquid_color(true, &FakeLight)), &nums(args)),
            "nether" => check.same(n, "nether", &rgb(atm.nether_fog_color()), &nums(args)),
            "uniforms" => {
                let mut frame = FrameUniforms::new();
                atm.write_frame(&mut frame, &FakeLight);
                let mut ours = Vec::new();
                for offset in (FrameUniforms::ZENITH..FrameUniforms::SKY_AMBIENT).step_by(4) {
                    ours.extend(frame.get(offset).map(|x| x as f64));
                }
                for offset in [FrameUniforms::POLLUTION, FrameUniforms::POLLUTION_GLOW] {
                    ours.extend(frame.get(offset).map(|x| x as f64));
                }
                check.same(n, "uniforms", &ours, &nums(args));
            }
            "force" => {
                atm.forced_mist = float(&args[0]);
                atm.forced_aurora = float(&args[1]);
                atm.forced_wetness = float(&args[2]);
                atm.apply_forced();
            }
            "meteor" => {
                let star = atm.add_shooting_star(args[0].parse().expect("seed"), float(&args[1])).clone();
                stars_left = VecDeque::from([star]);
            }
            "clear_forced" => atm.clear_forced(),
            _ => {}
        }
    }
    check.finish("atmosphere");
}

#[test]
fn light_pollution_matches_the_java() {
    let mut check = Check::default();
    let mut p = LightPollution::new();
    for (n, line) in reference().iter().enumerate() {
        let args = &line[1..];
        match line[0].as_str() {
            "ptick" => {
                p.tick(args[0].parse().expect("target"));
                let (bortle, o_bortle) = p.bortle();
                check.same(n, "ptick", &[bortle as f64, o_bortle as f64], &nums(&args[1..]));
            }
            "psettle" => p.settle(args[0].parse().expect("target")),
            "pprepare" => p.prepare(float(&args[0]), float(&args[1]), float(&args[2])),
            "pstate" => {
                let mut ours = pollution_values(&p);
                ours.push(p.zenith_glow() as f64);
                check.same(n, "pstate", &ours, &nums(args));
            }
            "pglow" => {
                let d: Vec<f32> = args[..3].iter().map(|t| float(t)).collect();
                let ours = [p.profile(d[0], d[1], d[2]) as f64, p.glow_along(d[0], d[1], d[2]) as f64];
                check.same(n, "pglow", &ours, &nums(&args[3..]));
            }
            "pmid" => {
                p.prepare(float(&args[0]), 1.0, 0.0);
                check.same(n, "pmid", &pollution_values(&p), &nums(&args[1..]));
            }
            _ => {}
        }
    }
    check.finish("light pollution");
}

#[test]
fn star_field_matches_the_java() {
    let mut check = Check::default();
    let names = DeepSkyCatalogue::read(&assets(), false).expect("deep sky catalogue");
    for (n, line) in reference().iter().enumerate() {
        let args = &line[1..];
        match line[0].as_str() {
            "turn" => {
                let ours: Vec<f64> = turn_table().iter().map(|&x| x as f64).collect();
                check.same(n, "turn", &ours, &nums(args));
            }
            "star_turn" => check.same(n, "star_turn", &[star_turn(float(&args[0])) as f64], &nums(&args[1..])),
            "rotation" => {
                let ours = rotation_x(float(&args[0])).map(|x| x as f64);
                check.same(n, "rotation", &ours, &nums(&args[1..]));
            }
            "galactic" => {
                let m: Vec<f32> = args.iter().map(|t| float(t)).collect();
                let galaxy: [f32; 9] = m[0..9].try_into().expect("9");
                let star_day: [f32; 9] = m[9..18].try_into().expect("9");
                let year: [f32; 9] = m[18..27].try_into().expect("9");
                let ours = galactic_from_world(&galaxy, &star_day, &year).map(|x| x as f64);
                check.same(n, "galactic", &ours, &nums(&args[27..]));
            }
            "sky_direction" => {
                let ours = sky_direction(num(&args[0]), num(&args[1]), float(&args[2]), float(&args[3]));
                check.same(n, "sky_direction", &ours, &nums(&args[4..]));
            }
            "find" => {
                let name = args[0].replace('_', " ");
                let found = find_deep_sky(&names, &name);
                check.cases += 1;
                let ours: Vec<String> = match found {
                    None => vec!["none".to_owned()],
                    Some(f) => vec![
                        f.label.replace(' ', "_"),
                        f.kind.replace(' ', "_"),
                        format!("d{:016x}", f.right_ascension.to_bits()),
                        format!("d{:016x}", f.declination.to_bits()),
                        format!("d{:016x}", f.major.to_bits()),
                        format!("d{:016x}", f.magnitude.to_bits()),
                        if f.drawn { "1" } else { "0" }.to_owned(),
                    ],
                };
                if ours.as_slice() != &args[1..] {
                    check.failed += 1;
                    check.failures.push(format!("line {}: find {name}: ours {ours:?} java {:?}", n + 1, &args[1..]));
                }
            }
            _ => {}
        }
    }
    check.finish("star field");
}

/// SkyRef.thing: a deep sky object as one line.
fn thing_line(t: &pc_render::sky::deep_sky_catalogue::Thing) -> String {
    let floats = [t.right_ascension, t.declination, t.major, t.minor, t.angle, t.magnitude].map(hex_float).join("|");
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        t.id,
        t.label,
        t.aliases.join(","),
        t.kind,
        floats,
        t.sheet,
        t.index,
        hex_float(t.tile),
        hex_float(t.gain)
    )
    .replace(' ', "_")
}

#[test]
fn catalogues_match_the_java() {
    let mut check = Check::default();
    let stars = StarCatalogue::read(&assets()).expect("star catalogue");
    let deep = &stars.deep_sky;
    let hash = |h: u64| format!("{h:x}");
    let mut text = |n: usize, what: &str, ours: Vec<String>, java: &[String]| {
        check.cases += 1;
        if ours.as_slice() != java {
            check.failed += 1;
            check.failures.push(format!("line {}: {what}: ours {ours:?} java {java:?}", n + 1));
        }
    };
    let mut points = Vec::new();
    for (n, line) in reference().iter().enumerate() {
        let args = &line[1..];
        match line[0].as_str() {
            "catalogue" => {
                let directions: Vec<f32> = stars.directions.iter().flatten().copied().collect();
                let colors: Vec<u8> = stars.colors.iter().flatten().copied().collect();
                let looks: Vec<u8> = stars.looks.iter().flatten().copied().collect();
                let ours = vec![
                    stars.count().to_string(),
                    hash(fnv_floats(&directions)),
                    hash(fnv(&colors)),
                    hash(fnv(&looks)),
                    hash(fnv(&stars.milky_way)),
                ];
                text(n, "catalogue", ours, args);
            }
            "point" => points.push((n, args.to_vec())),
            "galaxy" => {
                let ours: Vec<String> = [stars.centre, stars.side, stars.pole]
                    .iter()
                    .flatten()
                    .map(|v| format!("d{:016x}", v.to_bits()))
                    .collect();
                text(n, "galaxy", ours, args);
            }
            "deep" => {
                let all: String = deep.things.iter().map(|t| thing_line(t) + "\n").collect();
                let ours = vec![
                    deep.things.len().to_string(),
                    deep.small_count.to_string(),
                    deep.large_count.to_string(),
                    hash(fnv(all.as_bytes())),
                    hash(fnv(&deep.small)),
                    hash(fnv(&deep.large)),
                ];
                text(n, "deep", ours, args);
            }
            "thing" => {
                let i: usize = args[0].parse().expect("index");
                text(n, "thing", vec![thing_line(&deep.things[i])], &args[1..]);
            }
            "list" => {
                let kind: i32 = args[0].parse().expect("kind");
                let listed = deep.list(kind);
                let ids: String = listed.iter().map(|t| t.id.clone() + "\n").collect();
                text(n, "list", vec![listed.len().to_string(), hash(fnv(ids.as_bytes()))], &args[1..]);
            }
            "deep_instances" => {
                let (data, small) = deep_sky_instances(deep);
                let ours = vec![(data.len() / 16).to_string(), small.to_string(), hash(fnv_floats(&data))];
                text(n, "deep_instances", ours, args);
            }
            "instance" => {
                let (data, _) = deep_sky_instances(deep);
                let i: usize = args[0].parse().expect("index");
                let ours: Vec<String> = data[i * 16..i * 16 + 16].iter().map(|&v| hex_float(v)).collect();
                text(n, "instance", ours, &args[1..]);
            }
            _ => {}
        }
    }
    for (n, args) in points {
        let i: usize = args[0].parse().expect("index");
        let d = stars.directions[i];
        let mut ours: Vec<f64> = d.iter().map(|&x| x as f64).collect();
        ours.extend(stars.colors[i].iter().map(|&b| b as f64));
        ours.extend(stars.looks[i].iter().map(|&b| b as f64));
        check.same(n, "point", &ours, &nums(&args[1..]));
    }
    check.finish("catalogues");
}
