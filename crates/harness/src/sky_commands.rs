//! The night sky: finding the deep sky's objects (and any place among the stars) and turning the camera to them (Java:
//! `SkyCommands`).

use crate::args::parse_java_double;
use crate::command_registry::CommandRegistry;
use crate::entity_commands::look_angles;
use crate::harness_command::done;
use crate::harness_exception::HarnessException;
use crate::{fmt_fixed, out};
use pc_render::sky::DeepSkyCatalogue;
use pc_render::sky::star_field::{YEAR_DAYS, find_deep_sky, sky_direction};
use std::sync::OnceLock;

/// The deep sky's names, read once when first asked (as Java's `StarField.findDeepSky` read them).
fn catalogue() -> Option<&'static DeepSkyCatalogue> {
    static CATALOGUE: OnceLock<Option<DeepSkyCatalogue>> = OnceLock::new();
    CATALOGUE
        .get_or_init(|| pc_assets::Assets::locate().ok().and_then(|a| DeepSkyCatalogue::read(&a, false).ok()))
        .as_ref()
}

pub fn register(r: &mut crate::command_registry::CommandRegistry) {
    register_sky(r);
}

fn register_sky(r: &mut CommandRegistry) {
    r.add(
        "sky",
        "<name | ra dec> [best] [fov <degrees>]",
        "Turn the camera to a deep sky object by any of its names (M31, NGC 224, C14, 'Andromeda Galaxy'; spaces as _ or \
         quoted) or to a right ascension (hours) and declination (degrees), from where the camera is, and say where it \
         stands in the sky. 'best' first sets the frozen time to when it stands highest at night (the sun 25 degrees or \
         more below the horizon), on the first moonless night of the year from today on that it is as high as it gets \
         on one. 'fov' narrows the view to look closely.",
        |h, a, out| {
            h.require_level()?;
            let first = a.next("name or right ascension")?;
            let (ra, dec, label) = match parse_java_double(&first) {
                Some(hours) => {
                    let dec = a.next_double("declination")?;
                    (hours * 15.0, dec, format!("RA {}h Dec {}", fmt_fixed(hours, 3), fmt_fixed(dec, 2)))
                }
                None => {
                    let found = catalogue().and_then(|c| find_deep_sky(c, &first.replace('_', " ")));
                    let Some(f) = found else {
                        return Err(HarnessException(format!("No deep sky object called '{first}'")));
                    };
                    let label = format!(
                        "{}, {}, magnitude {}, {} degrees long{}",
                        f.label,
                        f.kind,
                        fmt_fixed(f.magnitude, 1),
                        fmt_fixed(f.major, 2),
                        if f.drawn { "" } else { " (drawn in a bigger object's picture)" }
                    );
                    (f.right_ascension, f.declination, label)
                }
            };
            let mut best = false;
            let mut fov = -1.0f32;
            while a.has_next() {
                let word = a.next("option")?.to_lowercase();
                match word.as_str() {
                    "best" => best = true,
                    "fov" => fov = a.next_float("degrees")?,
                    _ => return Err(a.bad("'best' or 'fov <degrees>'", &word)),
                }
            }
            let dimension = h.with_server_level(|l| l.dimension.clone())?;
            let year = YEAR_DAYS as i64 * 24000;
            let turn_at = |t: i64| dimension.get_time_of_day(t, 0.0) * 360.0;
            let drift_at = |t: i64| (t % year) as f32 / year as f32 * 360.0;
            let dark_moonless = |t: i64| ((turn_at(t) as f64).to_radians().cos() <= -0.42) && t / 24000 % 8 == 4;
            if best {
                // The first night without a moon (the new moon, every eighth night), from today on, in which it stands
                // within a degree of as high as it gets on such nights.
                let mut day = h.get_day_time() / 24000 * 24000;
                let mut top = -2.0f64;
                let mut t = day;
                while t < day + year {
                    if dark_moonless(t) {
                        top = top.max(sky_direction(ra, dec, turn_at(t), drift_at(t))[1]);
                    }
                    t += 100;
                }
                let mut t = day;
                let limit = (top.asin() - 1f64.to_radians()).sin();
                while t < day + year {
                    if dark_moonless(t) && sky_direction(ra, dec, turn_at(t), drift_at(t))[1] >= limit {
                        day = t / 24000 * 24000;
                        break;
                    }
                    t += 100;
                }
                let (mut best_time, mut highest) = (-1i64, -2.0f64);
                let mut t = day + 12000;
                while t < day + 24000 {
                    if (turn_at(t) as f64).to_radians().cos() <= -0.42 {
                        let d = sky_direction(ra, dec, turn_at(t), drift_at(t));
                        if d[1] > highest {
                            highest = d[1];
                            best_time = t;
                        }
                    }
                    t += 20;
                }
                if best_time >= 0 {
                    if !h.time_frozen {
                        return Err(HarnessException::new("'best' needs the time frozen ('time freeze on')"));
                    }
                    h.frozen_day_time = best_time;
                    h.apply_day_time();
                }
            }
            let now = h.get_day_time();
            let (turn, drift) = (turn_at(now), drift_at(now));
            let d = sky_direction(ra, dec, turn, drift);
            let [x, y, z, _, _] = h.view_pose()?;
            let [yaw, pitch] = look_angles(x, y, z, x + d[0], y + d[1], z + d[2]);
            h.place_camera(x, y, z, yaw, pitch)?;
            if fov > 0.0 {
                h.client.drawing_mut().game_renderer.fov_override = fov;
            }
            let elevation = d[1].clamp(-1.0, 1.0).asin().to_degrees();
            // Which way north is on the screen, for setting a photo of the same place beside the shot: the way to a
            // point a little north, against the screen's right (forward x up) and up (right x forward).
            let n = sky_direction(ra, (dec + 0.01).min(89.999), turn, drift);
            let right = [-d[2], 0.0, d[0]];
            let rl = (right[0] * right[0] + right[2] * right[2]).sqrt();
            let up = [
                right[1] * d[2] - right[2] * d[1],
                right[2] * d[0] - right[0] * d[2],
                right[0] * d[1] - right[1] * d[0],
            ];
            let nx = (n[0] - d[0]) * right[0] + (n[2] - d[2]) * right[2];
            let ny = (n[0] - d[0]) * up[0] + (n[1] - d[1]) * up[1] + (n[2] - d[2]) * up[2];
            let north = if rl < 1.0e-6 { 0.0 } else { (nx / rl).atan2(ny / rl).to_degrees() };
            out.line(label);
            out!(
                out,
                "time of day {} (day {}): {} degrees {} the horizon, looking yaw {} pitch {}{}; north {} degrees clockwise \
                 from up",
                now % 24000,
                now / 24000,
                fmt_fixed(elevation.abs(), 1),
                if elevation >= 0.0 { "above" } else { "below" },
                fmt_fixed(yaw as f64, 1),
                fmt_fixed(pitch as f64, 1),
                if fov > 0.0 { format!(", field of view {}", fmt_fixed(fov as f64, 1)) } else { String::new() },
                fmt_fixed(north, 1)
            );
            done()
        },
    );
}
