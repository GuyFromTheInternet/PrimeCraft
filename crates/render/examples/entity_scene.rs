//! Draws entities, block entities and the hand offscreen into a PNG, in the flat world the Java harness starts in, as
//! the game's frame draws them, in the world's light with the sun's shadows; and times frames full of mobs.
//!
//! ```sh
//! cargo run -p pc-render --example entity_scene -- target/compare/mobs.png --scene mobs
//! cargo run -p pc-render --release --example entity_scene -- target/compare/herd.png --mobs 400 --frames 300
//! ```
//!
//! Scenes (`--scene`): `mobs` (two rows of mobs), `big` (a ghast and a giant), `items` (stacks on the ground),
//! `objects` (a minecart, a boat, lit TNT, falling sand, an arrow), `blocks` (a sign and a spawner, the level's block
//! entities), `hand` (an item held in first person; `--hold <item id>`, the bare arm with `--hold 0`), `map` (a map
//! held, of the land round the player). `--mobs <n>` adds a grid of pigs and zombies in front of the camera. The camera
//! stands at `--pos x,y,z` (the eyes, 0.5,65.62,-2), looking `--yaw` and `--pitch` (0, 10) as the Java harness's
//! `camera set` has them; `--time` (6000); `--size WxH` (854x480); `--frames <n>` times that many frames.
//! `--no-shadows` leaves the sun's shadow map out, and `--neutral` lights the frame with the grey stand-in in place of
//! the world's light.
//!
//! The same scenes for the Java harness are in `tools/java-ref/entity_scenes/` (`all.txt`, and `blocks-hand.txt` with
//! the HUD on for the hand).
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` everything wears the Java game's textures; keep such
//! pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_core::mth;
use pc_render::block_entity::BlockEntityRenderDispatcher;
use pc_render::colormap;
use pc_render::culling::{Culler, Frustum, FrustumCuller};
use pc_render::entity::{EntityOptions, EntityRenderDispatcher, Frame};
use pc_render::font::Font;
use pc_render::game_renderer::{CameraOptions, CameraView, FrameWorld, GameRenderer};
use pc_render::gpu::frame_profiler::{self, FrameProfiler};
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, ShadowCasters, TerrainCamera, TerrainOptions};
use pc_render::light::{SunShadow, WorldLight, item_lighting};
use pc_render::map_drawer::MapPicture;
use pc_render::particle::NoParticles;
use pc_render::ptexture::AnimationContext;
use pc_render::sky::{NeutralLight, SkyLevelState, SkyOptions, WorldLightColor};
use pc_render::tesselator::Tesselator;
use pc_render::textures::Textures;
use pc_world::block_entity::{MobSpawnerBlockEntity, SignBlockEntity};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, flat};
use pc_world::entity::animal::{Chicken, Cow, Pig, Sheep, Squid, Wolf};
use pc_world::entity::item::{Boat, FallingBlock, ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::monster::{Creeper, Ghast, Giant, PigZombie, Skeleton, Slime, Spider, Zombie};
use pc_world::entity::projectile::Arrow;
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase};
use pc_world::ids::{block as block_ids, item as item_ids};
use pc_world::item::ItemStack;
use pc_world::item::map::MapItem;
use pc_world::level::{Level, LevelInfo};
use std::path::Path;
use std::time::Instant;

type Error = Box<dyn std::error::Error>;

/// A player that stands where the camera is, holding what it is given.
struct ScenePlayer {
    player: PlayerBase,
}

pc_world::entity_deref!(ScenePlayer, player, PlayerBase);

impl Entity for ScenePlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();
}

impl Mob for ScenePlayer {
    pc_world::mob_common!();
}

impl Player for ScenePlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, _level: &mut Level) {}
}

/// Places an entity as the harness's `spawn <type> <x y z> <yaw> 0` does: still, turned to `yaw`, body and all.
fn place(mut e: Box<dyn Entity>, x: f64, y: f64, z: f64, yaw: f32) -> Box<dyn Entity> {
    let b = e.base_mut();
    b.move_to(x, y, z, yaw, 0.0);
    b.y_rot_o = yaw;
    b.x_rot_o = 0.0;
    if let Some(m) = e.as_mob_mut() {
        let mb = m.mob_mut();
        mb.y_body_rot = yaw;
        mb.y_body_rot_o = yaw;
    }
    e
}

/// A mob by its save id.
fn mob(level: &Level, id: &str) -> Box<dyn Entity> {
    match id {
        "Pig" => Box::new(Pig::new(level)),
        "Sheep" => Box::new(Sheep::new(level)),
        "Cow" => Box::new(Cow::new(level)),
        "Chicken" => Box::new(Chicken::new(level)),
        "Wolf" => Box::new(Wolf::new(level)),
        "Squid" => Box::new(Squid::new(level)),
        "Zombie" => Box::new(Zombie::new(level)),
        "Skeleton" => Box::new(Skeleton::new(level)),
        "Creeper" => Box::new(Creeper::new(level)),
        "Spider" => Box::new(Spider::new(level)),
        "Slime" => Box::new(Slime::new(level)),
        "PigZombie" => Box::new(PigZombie::new(level)),
        "Ghast" => Box::new(Ghast::new(level)),
        "Giant" => Box::new(Giant::new(level)),
        other => panic!("no mob {other}"),
    }
}

/// The scene's entities, put in the level.
fn spawn_scene(level: &mut Level, scene: &str) {
    let add = |level: &mut Level, e: Box<dyn Entity>| {
        level.add_entity(e);
    };
    match scene {
        "mobs" => {
            for (i, id) in ["Pig", "Sheep", "Cow", "Chicken", "Wolf", "Squid"].iter().enumerate() {
                let e = place(mob(level, id), -4.5 + i as f64 * 2.0, 64.0, 5.5, 180.0);
                add(level, e);
            }
            for (i, id) in ["Zombie", "Skeleton", "Creeper", "Spider", "Slime", "PigZombie"].iter().enumerate() {
                let e = place(mob(level, id), -4.5 + i as f64 * 2.0, 64.0, 9.5, 180.0);
                add(level, e);
            }
        }
        "big" => {
            let e = place(mob(level, "Ghast"), -4.5, 66.0, 14.5, 200.0);
            add(level, e);
            let e = place(mob(level, "Giant"), 5.5, 64.0, 20.5, 160.0);
            add(level, e);
        }
        "items" => {
            let stacks = [
                (block_ids::ROCK, 1),
                (block_ids::ROCK, 5),
                (block_ids::ROCK, 20),
                (block_ids::ROCK, 64),
                (item_ids::EMERALD, 1),
                (item_ids::EMERALD, 64),
                (block_ids::TORCH, 1),
                (item_ids::APPLE, 3),
            ];
            for (i, (id, count)) in stacks.into_iter().enumerate() {
                let x = -3.5 + i as f64;
                let mut e = ItemEntity::new(level, x, 64.0, 3.5, ItemStack::new(id, count, 0));
                e.xd = 0.0;
                e.yd = 0.0;
                e.zd = 0.0;
                let e = place(Box::new(e), x, 64.0, 3.5, 0.0);
                add(level, e);
            }
        }
        "objects" => {
            let e = Box::new(Minecart::new(level, -3.5, 64.0, 5.5, 0));
            add(level, place(e, -3.5, 64.0, 5.5, 0.0));
            let e = Box::new(Boat::new(level, -1.0, 64.0, 5.5));
            add(level, place(e, -1.0, 64.0, 5.5, 30.0));
            let e = Box::new(PrimedTnt::new(level, 1.5, 64.0, 5.5));
            add(level, place(e, 1.5, 64.0, 5.5, 0.0));
            let e = Box::new(FallingBlock::new(level, 3.5, 64.0, 5.5, block_ids::SAND));
            add(level, place(e, 3.5, 64.0, 5.5, 0.0));
            let e = Box::new(Arrow::new_at(level, 0.5, 65.0, 3.5));
            add(level, place(e, 0.5, 65.0, 3.5, 45.0));
        }
        _ => {}
    }
}

/// A grid of `n` pigs and zombies in front of the camera, two blocks apart.
fn spawn_herd(level: &mut Level, n: usize) {
    let columns = (n as f64).sqrt().ceil() as usize;
    for i in 0..n {
        let x = -(columns as f64) + (i % columns) as f64 * 2.0 + 0.5;
        let z = 6.5 + (i / columns) as f64 * 2.0;
        let e = place(mob(level, if i % 2 == 0 { "Pig" } else { "Zombie" }), x, 64.0, z, 180.0);
        level.add_entity(e);
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number =
        |name: &str, default: f32| -> Result<f32, Error> { Ok(flag(name).map_or(Ok(default), |s| s.parse())?) };
    let out_path =
        args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/entities.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let scene_name = flag("--scene").unwrap_or("mobs".into());
    let herd: usize = flag("--mobs").map_or(Ok(0), |s| s.parse())?;
    let frames: u32 = flag("--frames").map_or(Ok(0), |s| s.parse())?;
    let pos: Vec<f64> =
        flag("--pos").unwrap_or("0.5,65.62,-2".into()).split(',').map(str::parse).collect::<Result<_, _>>()?;
    let [x, y, z] = pos[..] else { return Err("--pos takes x,y,z".into()) };
    let (yaw, pitch) = (number("--yaw", 0.0)?, number("--pitch", 10.0)?);
    let shadows = !args.iter().any(|a| a == "--no-shadows");
    let neutral = args.iter().any(|a| a == "--neutral");

    // The world: the harness's flat world, round the camera.
    let flat = Dimension::flat(flat::DEFAULT_LAYERS, 0).map_err(|e| format!("{e:?}"))?;
    let source = pc_worldgen::level_source_for(&flat, 0);
    // PrimeCraft's flat world is one plains biome, whose grass colour the terrain takes.
    let mut level = Level::new(LevelInfo::new(0, "entities"), flat.kind.clone());
    let radius = 8;
    let positions: Vec<pc_core::pos::ChunkPos> =
        (-radius..=radius).flat_map(|x| (-radius..=radius).map(move |z| pc_core::pos::ChunkPos { x, z })).collect();
    for (p, made) in positions.iter().zip(source.generate_parallel(&positions)) {
        let mut chunk = LevelChunk::from_blocks(p.x, p.z, &made[..]);
        chunk.recalc_heightmap_only();
        level.insert_chunk(Box::new(chunk));
    }
    if scene_name == "blocks" {
        level.set_tile_and_data_raw(-2, 64, 4, block_ids::SIGN, 8);
        level.set_tile_and_data_raw(2, 64, 4, block_ids::MOB_SPAWNER, 0);
        let mut sign = SignBlockEntity::new();
        sign.messages = ["Hello", "from the", "port", ""].map(String::from);
        level.set_tile_entity(-2, 64, 4, Box::new(sign));
        // Turned as the harness's spawner stands when the picture is taken.
        let mut spawner = MobSpawnerBlockEntity::new();
        spawner.entity_id = "Pig".into();
        spawner.spin = 40.0;
        spawner.o_spin = 40.0;
        level.set_tile_entity(2, 64, 4, Box::new(spawner));
        level.recalc_heightmap(-1, 0);
        level.recalc_heightmap(0, 0);
    }
    level.update_lights();
    spawn_scene(&mut level, &scene_name);
    spawn_herd(&mut level, herd);

    // The camera's player, not in the level, so not drawn: in b1.7.3 a player's place is at its eyes.
    let mut player = ScenePlayer { player: PlayerBase::new(&level, "scene") };
    let held = match scene_name.as_str() {
        "hand" => flag("--hold").map_or(Ok(item_ids::SWORD_IRON), |s| s.parse())?,
        "map" => item_ids::MAP,
        _ => 0,
    };
    // A map's data is made as the server makes it for a new map, and drawn as a held map draws the land round it.
    let mut held_stack = ItemStack::new(held, 1, 0);
    let map_id = (held == item_ids::MAP).then(|| MapItem::get_saved_data(&mut held_stack, &mut level));
    if held > 0 {
        player.player.inventory.set_item(0, Some(held_stack.clone()));
    }
    // `move_to` puts a player's place its height above the feet it is given.
    let feet = y - player.player.height_offset as f64;
    let player: Box<dyn Entity> = place(Box::new(player), x, feet, z, yaw);
    let mut player = player;
    player.base_mut().x_rot = pitch;
    player.base_mut().x_rot_o = pitch;
    if let Some(id) = &map_id {
        // Sixteen ticks of the map held (`MapItem.inventoryTick`): the land round the player, and its marker.
        MapItem::with_saved_data(&mut level, id, |data, level| {
            for _ in 0..16 {
                if let Some(p) = player.as_player() {
                    data.update_viewers(p, &held_stack, level);
                }
                MapItem::draw_surroundings(level, player.as_ref(), data);
            }
        });
    }
    let map = MapPicture::of_item(&mut level, &held_stack);

    // The renderer.
    let gpu = Gpu::headless()?;
    let assets = Assets::locate()?;
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene = SceneTarget::new(&gpu, &assets)?;
    let mut textures = Textures::new(&rs, assets.clone());
    let mut game = GameRenderer::new(&mut rs, &assets)?;
    if !neutral {
        game.world_light = Some(WorldLight::new());
    }
    let mut sun_shadow = SunShadow::new(&rs, &assets)?;
    let options = TerrainOptions { chunk_fade: 0.0, ..TerrainOptions::default() };
    let mut renderer = LevelRenderer::new(&mut textures, options);
    let mut entities = EntityRenderDispatcher::new(&mut textures);
    let mut block_entities = BlockEntityRenderDispatcher::new();
    textures.reload_atlases()?;
    textures.add_game_animations();
    textures.reset_animations(0, &AnimationContext::default());
    colormap::load(&mut textures);
    let mut font = Font::load(&assets, false);
    font.upload(&mut textures);
    let mut t = Tesselator::new();

    let sky_options = SkyOptions::default();
    let mut sky_level = SkyLevelState::new(Dimension::get_new(0, 0).ok_or("no overworld")?, 0);
    sky_level.time = flag("--time").map_or(Ok(6000), |s| s.parse())?;
    sky_level.fixed_day_time = sky_level.time;
    let terrain_camera = TerrainCamera::still(x, y, z);
    let cam = CameraView::of_entity(player.as_ref(), &level, true);
    game.atmosphere.settle(&sky_level, &cam.sky_camera(), &sky_options);
    game.atmosphere.apply_forced();

    renderer.set_level(&rs, &textures, Some(&level), Some(terrain_camera.pos));
    while renderer.count_dirty_chunks(false) > 0 {
        rs.begin_frame();
        renderer.prepare_frame(&rs, &textures, &level, &terrain_camera);
        renderer.update_dirty_chunks(&level, &terrain_camera);
        rs.end_frame();
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    game.item_in_hand.get_or_insert_with(|| pc_render::item_in_hand_renderer::ItemInHandRenderer::new(&mut textures));
    if let Some(hand) = game.item_in_hand.as_mut() {
        hand.settle(player.as_ref());
    }

    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
    let camera_options = CameraOptions::default();
    let entity_options = EntityOptions { mesh: options.mesh_settings(), ..EntityOptions::default() };
    let a = 1.0f32;
    let mut draw = |rs: &mut RenderSystem, game: &mut GameRenderer| -> Result<(), Error> {
        let size = (width, height);
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        renderer.prepare_frame(rs, &textures, &level, &terrain_camera);
        let casters = ShadowCasters {
            t: &mut t,
            level: &level,
            font: &font,
            light: &NeutralLight,
            entities: &mut entities,
            block_entities: &mut block_entities,
            camera: player.as_ref(),
            options: entity_options,
        };
        let world = FrameWorld {
            level: &level,
            level_renderer: &mut renderer,
            textures: &mut textures,
            sun_shadow: shadows.then_some(&mut sun_shadow),
            casters: Some(casters),
        };
        game.begin_frame(rs, &mut scene, &sky_level, &cam, &NeutralLight, Some(world), a, size);
        game.begin_eye(
            rs,
            &mut scene,
            &mut textures,
            &sky_level,
            Some(&level),
            &cam,
            &camera_options,
            &sky_options,
            &NeutralLight,
            a,
            Some(0),
            size,
        );
        renderer.render_solid(rs, &mut scene, &mut textures, &level, &terrain_camera, 0)?;
        rs.begin_section(frame_profiler::ENTITIES);
        let mut culler = FrustumCuller::new(Frustum::of(rs));
        culler.prepare(x, y, z);
        rs.set_smooth_light(true);
        item_lighting::turn_on(rs);
        {
            let light: &dyn WorldLightColor = match &game.world_light {
                Some(world_light) => world_light,
                None => &NeutralLight,
            };
            let mut frame = Frame {
                rs: &mut *rs,
                textures: &mut textures,
                t: &mut t,
                level: &level,
                font: &font,
                light,
                cover: None,
            };
            renderer.render_entities(
                &mut frame,
                &mut entities,
                &mut block_entities,
                player.as_ref(),
                entity_options,
                &culler as &dyn Culler,
                a,
            );
        }
        item_lighting::turn_off(rs);
        rs.set_smooth_light(false);
        rs.end_section(frame_profiler::ENTITIES);
        renderer.render_translucent(rs, &mut textures, &level, &terrain_camera, 0, &mut NoParticles)?;
        game.render_clouds(rs, &mut textures, &sky_level, &cam, &sky_options, a, true);
        if held > 0 || scene_name == "hand" {
            let mut frame = Frame {
                rs: &mut *rs,
                textures: &mut textures,
                t: &mut t,
                level: &level,
                font: &font,
                light: &NeutralLight,
                cover: None,
            };
            let map = map.as_ref().map(MapPicture::view);
            let map = map.as_ref();
            game.render_hand(&mut frame, &mut entities, player.as_ref(), map, &cam, &camera_options, false, a, 0);
        }
        game.finish_frame(rs, &mut scene, &sky_options, true);
        rs.end_frame();
        Ok(())
    };

    // As in the game, entities show from the third frame after the view is built (`noEntityRenderFrames`).
    for _ in 0..2 {
        draw(&mut rs, &mut game)?;
    }
    if frames > 0 {
        rs.profiler.set_enabled(true, true);
        let first = rs.profiler.current_frame();
        let mut cpu = Vec::new();
        let all = Instant::now();
        for _ in 0..frames {
            let t = Instant::now();
            draw(&mut rs, &mut game)?;
            cpu.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        report(&rs.profiler, first, frames, &mut cpu, all.elapsed().as_secs_f64() * 1000.0 / frames as f64);
        rs.profiler.set_enabled(false, false);
    }

    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    draw(&mut rs, &mut game)?;
    let image = out.read(&gpu);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(format!("wgpu validation: {error}").into());
    }
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    let _ = mth::floor_f64(x);
    println!("wrote {out_path} ({width}x{height}): {} entities in the level", level.entities.order.len());
    if frames > 0 && shadows {
        println!("sun shadow, smoothed over the frames: {}", sun_shadow.gather_stats());
    }
    Ok(())
}

fn report(profiler: &FrameProfiler, first: u64, frames: u32, cpu: &mut [f64], wall: f64) {
    cpu.sort_by(f64::total_cmp);
    let at = |q: f64| cpu.get(((cpu.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!(
        "{frames} frames: {wall:.3} ms each through the GPU; recording and submitting a frame {:.3} ms median, {:.3} \
         ms 95th percentile",
        at(0.5),
        at(0.95)
    );
    let kept = frames.min(120);
    let first = first + (frames - kept) as u64;
    let (mut cpu_ns, mut gpu_ns, mut counted, mut calls, mut vertices) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for frame in first..first + kept as u64 {
        cpu_ns += profiler.cpu_nanos(frame, frame_profiler::ENTITIES);
        calls += profiler.counter(frame, frame_profiler::DRAW_CALLS);
        vertices += profiler.counter(frame, frame_profiler::DRAW_VERTICES);
        if profiler.has_gpu_record(frame) {
            gpu_ns += profiler.gpu_nanos(frame, frame_profiler::ENTITIES);
            counted += 1;
        }
    }
    let gpu_ms = if counted > 0 { gpu_ns as f64 / counted as f64 / 1.0e6 } else { f64::NAN };
    println!("entities: CPU {:.3} ms, GPU {gpu_ms:.3} ms a frame", cpu_ns as f64 / kept as f64 / 1.0e6);
    println!("{} draw calls and {} vertices a frame", calls / kept as u64, vertices / kept as u64);
}
