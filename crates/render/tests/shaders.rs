//! Every WGSL program the game builds ([`pc_render::gpu::PROGRAMS`]), in every variant, parsed and validated with
//! naga, the shader compiler inside wgpu 31: a broken shader fails here, without a GPU.

use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;
use std::path::Path;

fn assets() -> Assets {
    Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

/// Parses and validates one program; the error names the file and line the problem is really in.
fn validate(assets: &Assets, file: &str, flags: &[&str]) -> Result<naga::Module, String> {
    let source = ShaderSource::load(assets, file, flags).map_err(|e| e.to_string())?;
    let name = format!("{file} {flags:?}");
    let place = |span: Option<naga::Span>| {
        span.and_then(|s| {
            let line = source.text[..s.to_range()?.start].lines().count().max(1) as u32;
            let (file, at) = source.locate(line)?;
            Some(format!(" at {file}:{at}"))
        })
        .unwrap_or_default()
    };
    let module = naga::front::wgsl::parse_str(&source.text).map_err(|e| {
        let at = place(e.labels().next().map(|(span, _)| span));
        format!("{name} does not parse{at}:\n{}", e.emit_to_string(&source.text))
    })?;
    // GL_DEPTH's programs clip by clip distances, which wgpu allows where the device has them (pc_render::gpu::GL_DEPTH).
    let capabilities = naga::valid::Capabilities::default() | naga::valid::Capabilities::CLIP_DISTANCES;
    let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities);
    validator.validate(&module).map_err(|e| {
        let at = place(e.spans().next().map(|(span, _)| *span));
        format!("{name} is not valid{at}:\n{}", e.emit_to_string(&source.text))
    })?;
    Ok(module)
}

#[test]
fn every_program_validates() {
    let assets = assets();
    let failures: Vec<String> =
        pc_render::gpu::PROGRAMS.iter().filter_map(|(file, flags)| validate(&assets, file, flags).err()).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The entry points the pipelines use are there, in the programs that need them.
#[test]
fn entry_points() {
    let assets = assets();
    let names = |file: &str, flags: &[&str]| -> Vec<String> {
        validate(&assets, file, flags).unwrap().entry_points.iter().map(|e| e.name.clone()).collect()
    };
    let core = names("core.wgsl", &[]);
    for entry in ["vs_main", "vs_lines", "fs_main", "fs_single"] {
        assert!(core.iter().any(|n| n == entry), "core.wgsl has no {entry}: {core:?}");
    }
    let terrain = names("core.wgsl", &["TERRAIN"]);
    assert!(terrain.iter().any(|n| n == "vs_main") && !terrain.iter().any(|n| n == "vs_lines"));
    assert_eq!(names("core.wgsl", &["GL_DEPTH"]), core);
    assert_eq!(names("core.wgsl", &["TERRAIN", "GL_DEPTH"]), terrain);
}

/// The programs that draw into the scene have the override that turns it upside down (core.wgsl's toWgpuClip), which
/// the pipelines set by name.
#[test]
fn scene_programs_have_gl_window() {
    let assets = assets();
    let programs: &[(&str, &[&str])] = &[
        ("core.wgsl", &[]),
        ("core.wgsl", &["TERRAIN", "GL_DEPTH"]),
        ("sky/dome.wgsl", &[]),
        ("sky/sun.wgsl", &[]),
        ("sky/milky_way.wgsl", &[]),
        ("sky/deep_sky.wgsl", &[]),
        ("sky/stars.wgsl", &[]),
        ("weather/snow.wgsl", &["GL_DEPTH"]),
    ];
    for (file, flags) in programs {
        let module = validate(&assets, file, flags).unwrap();
        assert!(
            module.overrides.iter().any(|(_, o)| o.name.as_deref() == Some("glWindow")),
            "{file} {flags:?} has no glWindow override"
        );
    }
}

/// The frame block in WGSL is laid out as `FrameUniforms` is in Rust, field for field: the offsets of Java's
/// FrameUniforms, in floats.
#[test]
fn frame_block_layout() {
    let module = validate(&assets(), "core.wgsl", &[]).unwrap();
    let mut layouter = naga::proc::Layouter::default();
    layouter.update(module.to_ctx()).unwrap();
    let check = |name: &str, expected: &[(&str, u32)], size: u32| {
        let (handle, ty) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some(name)).unwrap();
        let naga::TypeInner::Struct { members, span } = &ty.inner else { panic!("{name} is not a struct") };
        assert_eq!(*span, size, "size of {name}");
        assert_eq!(layouter[handle].size, size);
        for (field, offset) in expected {
            let member = members.iter().find(|m| m.name.as_deref() == Some(field)).unwrap();
            assert_eq!(member.offset, *offset, "{name}.{field}");
        }
    };
    use pc_render::gpu::frame_uniforms::FrameUniforms as F;
    check(
        "Frame",
        &[
            ("viewInverse", F::VIEW_INVERSE as u32 * 4),
            ("camera", F::CAMERA as u32 * 4),
            ("viewport", F::VIEWPORT as u32 * 4),
            ("zenith", F::ZENITH as u32 * 4),
            ("horizon", F::HORIZON as u32 * 4),
            ("glow", F::GLOW as u32 * 4),
            ("halo", F::HALO as u32 * 4),
            ("sunDir", F::SUN_DIR as u32 * 4),
            ("fogTint", F::FOG_TINT as u32 * 4),
            ("mist", F::MIST as u32 * 4),
            ("snow", F::SNOW as u32 * 4),
            ("cave", F::CAVE as u32 * 4),
            ("haze", F::HAZE as u32 * 4),
            ("scatter", F::SCATTER as u32 * 4),
            ("skyAmbient", F::SKY_AMBIENT as u32 * 4),
            ("sunLight", F::SUN_LIGHT as u32 * 4),
            ("lightDir", F::LIGHT_DIR as u32 * 4),
            ("ambientFloor", F::AMBIENT_FLOOR as u32 * 4),
            ("tint", F::TINT as u32 * 4),
            ("volume", F::VOLUME as u32 * 4),
            ("shadow", F::SHADOW as u32 * 4),
            ("shadowInfo", F::SHADOW_INFO as u32 * 4),
            ("pollution", F::POLLUTION as u32 * 4),
            ("pollutionGlow", F::POLLUTION_GLOW as u32 * 4),
            ("worldEdge", F::WORLD_EDGE as u32 * 4),
        ],
        std::mem::size_of::<F>() as u32,
    );
    use pc_render::gpu::state::DrawUniforms as D;
    check(
        "Draw",
        &[
            ("modelView", std::mem::offset_of!(D, model_view) as u32),
            ("projection", std::mem::offset_of!(D, projection) as u32),
            ("textureMatrix", std::mem::offset_of!(D, texture_matrix) as u32),
            ("normalMatrix", std::mem::offset_of!(D, normal_matrix) as u32),
            ("fog", std::mem::offset_of!(D, fog) as u32),
            ("fogColor", std::mem::offset_of!(D, fog_color) as u32),
            ("itemLight0", std::mem::offset_of!(D, item_light0) as u32),
            ("itemLight1", std::mem::offset_of!(D, item_light1) as u32),
            ("lightPoint", std::mem::offset_of!(D, light_point) as u32),
            ("line", std::mem::offset_of!(D, line) as u32),
            ("color", std::mem::offset_of!(D, color) as u32),
            ("normal", std::mem::offset_of!(D, normal) as u32),
            ("light", std::mem::offset_of!(D, light) as u32),
            ("flags", std::mem::offset_of!(D, flags) as u32),
            ("alphaThreshold", std::mem::offset_of!(D, alpha_threshold) as u32),
            ("fade", std::mem::offset_of!(D, fade) as u32),
            ("attributes", std::mem::offset_of!(D, attributes) as u32),
        ],
        std::mem::size_of::<D>() as u32,
    );
}

/// The sky's block of uniforms in WGSL is laid out as `SkyUniforms` is in Rust, and every sky program has the entry
/// points its pipeline uses.
#[test]
fn sky_block_layout() {
    use pc_render::sky::sky_pass::SkyUniforms as S;
    let assets = assets();
    for file in ["sky/dome.wgsl", "sky/sun.wgsl", "sky/milky_way.wgsl", "sky/deep_sky.wgsl", "sky/stars.wgsl"] {
        let module = validate(&assets, file, &[]).unwrap();
        for entry in ["vs_main", "fs_main"] {
            assert!(module.entry_points.iter().any(|e| e.name == entry), "{file} has no {entry}");
        }
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).unwrap();
        let (handle, ty) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Sky")).unwrap();
        let naga::TypeInner::Struct { members, span } = &ty.inner else { panic!("Sky is not a struct") };
        assert_eq!(*span as usize, std::mem::size_of::<S>(), "size of Sky in {file}");
        assert_eq!(layouter[handle].size as usize, std::mem::size_of::<S>());
        let expected = [
            ("matrix", std::mem::offset_of!(S, matrix)),
            ("inverse", std::mem::offset_of!(S, inverse)),
            ("year", std::mem::offset_of!(S, year)),
            ("stars", std::mem::offset_of!(S, stars)),
            ("day", std::mem::offset_of!(S, day)),
            ("galactic", std::mem::offset_of!(S, galactic)),
            ("sky", std::mem::offset_of!(S, sky)),
            ("face", std::mem::offset_of!(S, face)),
            ("glow", std::mem::offset_of!(S, glow)),
            ("glowNear", std::mem::offset_of!(S, glow_near)),
            ("moon", std::mem::offset_of!(S, moon)),
            ("place", std::mem::offset_of!(S, place)),
            ("params", std::mem::offset_of!(S, params)),
        ];
        for (field, offset) in expected {
            let member = members.iter().find(|m| m.name.as_deref() == Some(field)).unwrap();
            assert_eq!(member.offset as usize, offset, "Sky.{field} in {file}");
        }
    }
}

/// The snow's block of uniforms in snow.wgsl against `SnowUniforms`, field for field (WP18).
#[test]
fn snow_block_layout() {
    use pc_render::weather::snow_fall::SnowUniforms as S;
    let assets = assets();
    let file = "weather/snow.wgsl";
    let module = validate(&assets, file, &[]).unwrap();
    for entry in ["vs_main", "fs_main"] {
        assert!(module.entry_points.iter().any(|e| e.name == entry), "{file} has no {entry}");
    }
    let mut layouter = naga::proc::Layouter::default();
    layouter.update(module.to_ctx()).unwrap();
    let (handle, ty) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Snow")).unwrap();
    let naga::TypeInner::Struct { members, span } = &ty.inner else { panic!("Snow is not a struct") };
    assert_eq!(*span as usize, std::mem::size_of::<S>(), "size of Snow");
    assert_eq!(layouter[handle].size as usize, std::mem::size_of::<S>());
    let expected = [
        ("modelView", std::mem::offset_of!(S, model_view)),
        ("projection", std::mem::offset_of!(S, projection)),
        ("fog", std::mem::offset_of!(S, fog)),
        ("fogColor", std::mem::offset_of!(S, fog_color)),
        ("box_", std::mem::offset_of!(S, box_)),
        ("boxCamera", std::mem::offset_of!(S, box_camera)),
        ("carried", std::mem::offset_of!(S, carried)),
        ("fallen", std::mem::offset_of!(S, fallen)),
        ("turned", std::mem::offset_of!(S, turned)),
        ("eddies", std::mem::offset_of!(S, eddies)),
        ("column", std::mem::offset_of!(S, column)),
        ("cameraAt", std::mem::offset_of!(S, camera_at)),
        ("lightHere", std::mem::offset_of!(S, light_here)),
    ];
    for (field, offset) in expected {
        let member = members.iter().find(|m| m.name.as_deref() == Some(field)).unwrap();
        assert_eq!(member.offset as usize, offset, "Snow.{field}");
    }
}
