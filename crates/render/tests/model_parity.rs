//! Parity with the Java PrimeCraft's models: every model, posed from the same inputs, draws the same parts, each built
//! with the same vertices byte for byte, and moved by the same model-view matrix. The matrices are compared to a
//! millionth: the port multiplies with glam, whose rotations round a last bit here and there where OpenGL's formula did
//! not.
//!
//! The reference is written by the JVM from the Java game's compiled classes, with no OpenGL context
//! (tools/java-ref/agent/GlStubAgent.java):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar;target/glstub/agent.jar"
//! "$JDK/java" -javaagent:target/glstub/agent.jar -cp "$CP" tools/java-ref/EntityRenderRef.java models \
//!   crates/render/tests/data/models.txt.gz
//! ```
//!
//! (tools/java-ref/EntityRenderRef.java says how to build the agent.) The Java drew each part under its own matrix,
//! and so does the port ([`ModelBuffer`] keeps the steps that make it); a traced buffer keeps each part's matrix and
//! quads to compare.

use glam::Mat4;
use pc_render::gpu::matrix::MatrixStack;
use pc_render::gpu::vertex_layout::Vertex;
use pc_render::model::{self, Model, ModelBuffer, Pose};
use std::collections::HashMap;
use std::io::Read;

fn reference() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/models.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).expect("reference data"))
        .read_to_string(&mut text)
        .expect("gzip text");
    text
}

fn float(hex: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(hex, 16).expect("float bits"))
}

fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect()
}

enum Made {
    Mob(Box<dyn Model>),
    Sign(model::SignModel),
}

fn make(name: &str) -> Made {
    let mob: Box<dyn Model> = match name {
        "humanoid" => Box::new(model::HumanoidModel::new(0.0, 0.0)),
        "humanoid_armour_1" => Box::new(model::HumanoidModel::new(1.0, 0.0)),
        "humanoid_armour_05" => Box::new(model::HumanoidModel::new(0.5, 0.0)),
        "zombie" => Box::new(model::zombie::new()),
        "skeleton" => Box::new(model::skeleton::new()),
        "pig" => Box::new(model::pig::new(0.0)),
        "pig_saddle" => Box::new(model::pig::new(0.5)),
        "cow" => Box::new(model::CowModel::new()),
        "sheep" => Box::new(model::sheep::new()),
        "sheep_fur" => Box::new(model::sheep_fur::new()),
        "chicken" => Box::new(model::ChickenModel::new()),
        "creeper" => Box::new(model::CreeperModel::new(0.0)),
        "creeper_armour" => Box::new(model::CreeperModel::new(2.0)),
        "ghast" => Box::new(model::GhastModel::new()),
        "slime_inner" => Box::new(model::SlimeModel::new(16)),
        "slime_outer" => Box::new(model::SlimeModel::new(0)),
        "spider" => Box::new(model::SpiderModel::new()),
        "squid" => Box::new(model::SquidModel::new()),
        "wolf" => Box::new(model::WolfModel::new()),
        "boat" => Box::new(model::BoatModel::new()),
        "minecart" => Box::new(model::MinecartModel::new()),
        "sign" => return Made::Sign(model::SignModel::new()),
        other => panic!("no model {other}"),
    };
    Made::Mob(mob)
}

struct Case {
    model: String,
    pose: usize,
    draws: Vec<(usize, [f32; 16])>,
    line: String,
}

#[test]
fn models_are_posed_and_built_as_the_java_did() {
    let text = reference();
    let mut meshes: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "case" => cases.push(Case {
                model: f[1].to_string(),
                pose: f[2].parse().unwrap(),
                draws: Vec::new(),
                line: line.to_string(),
            }),
            "mesh" => {
                let id: usize = f[1].parse().unwrap();
                assert_eq!(f[3], "7", "quads");
                assert_eq!(f[4], "10", "uv and normal");
                meshes.insert(id, unhex(f[5]));
            }
            "draw" => {
                let id: usize = f[1].parse().unwrap();
                let m: Vec<f32> = f[2].split(',').map(float).collect();
                cases.last_mut().unwrap().draws.push((id, m.try_into().unwrap()));
            }
            "end" => {}
            other => panic!("unknown line {other}"),
        }
    }
    assert!(cases.len() > 100, "{} cases", cases.len());

    let mut models: HashMap<String, Made> = HashMap::new();
    let mut checked = 0;
    for case in &cases {
        let f: Vec<&str> = case.line.split(' ').collect();
        let pose = Pose {
            time: float(f[3]),
            r: float(f[4]),
            bob: float(f[5]),
            y_rot: float(f[6]),
            x_rot: float(f[7]),
            scale: float(f[8]),
        };
        let attack = float(f[9]);
        let flag = |i: usize| f[i] == "true";
        let made = models.entry(case.model.clone()).or_insert_with(|| make(&case.model));
        let mut out = ModelBuffer::traced();
        match made {
            Made::Mob(m) => {
                m.base_mut().attack_time = attack;
                m.base_mut().riding = flag(10);
                if let Some(h) = m.as_humanoid_mut() {
                    h.sneaking = flag(11);
                    h.holding_left_hand = flag(12);
                    h.holding_right_hand = flag(13);
                }
                m.render(&mut out, &pose);
            }
            Made::Sign(s) => s.render(&mut out),
        }
        let trace = out.trace();
        assert_eq!(trace.len(), case.draws.len(), "{} pose {}: parts drawn", case.model, case.pose);
        for (i, (part, (mesh, matrix))) in trace.iter().zip(&case.draws).enumerate() {
            let ours = part.matrix.to_cols_array();
            for k in 0..16 {
                assert!(
                    (ours[k] - matrix[k]).abs() <= 1e-6 * matrix[k].abs().max(1.0),
                    "{} pose {} part {i}: matrix element {k} is {} in the port and {} in Java\n{:?}\n{:?}",
                    case.model,
                    case.pose,
                    ours[k],
                    matrix[k],
                    ours,
                    matrix
                );
            }
            let bytes: &[u8] = bytemuck::cast_slice::<Vertex, u8>(&part.vertices);
            assert_eq!(bytes, meshes[mesh].as_slice(), "{} pose {} part {i}: vertices", case.model, case.pose);
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked} parts checked");
}

/// The parts are drawn as the Java drew them: each part's own quads, under the matrix its steps make. Taken from no
/// transform, the steps put every quad under the matrix the trace (checked against the Java above) has for its part,
/// and every push is popped.
#[test]
fn parts_are_drawn_under_their_own_matrices() {
    let mut m = model::SpiderModel::new();
    let pose = Pose { time: 12.5, r: 0.7, bob: 3.0, y_rot: 30.0, x_rot: -20.0, scale: 0.0625 };
    let mut traced = ModelBuffer::traced();
    m.render(&mut traced, &pose);
    let mut stack = MatrixStack::new("model-view", 64);
    let mut drawn: Vec<(Mat4, Vertex)> = Vec::new();
    let mut draws = 0;
    traced.replay(&mut stack, |matrix, quads| {
        draws += 1;
        drawn.extend(quads.iter().map(|v| (*matrix, *v)));
    });
    assert_eq!(stack.depth(), 0, "every push popped");
    let parts: Vec<(Mat4, Vertex)> =
        traced.trace().iter().flat_map(|p| p.vertices.iter().map(move |v| (p.matrix, *v))).collect();
    assert_eq!(drawn, parts);
    assert!(draws > 1 && draws <= traced.trace().len(), "{draws} draws for {} parts", traced.trace().len());
}
