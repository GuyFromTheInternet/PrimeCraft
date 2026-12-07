//! The bind group layout of the core shaders, and the frame's inputs bound in it.
//!
//! Every program on `core.wgsl` uses three groups, set at these numbers for every draw:
//!
//! | group | binding | what | WGSL name | Java |
//! |---|---|---|---|---|
//! | 0 | 0 | the frame's uniforms ([`super::FrameUniforms`]) | `frame` | `Frame` block at binding 0 |
//! | 0 | 1 | the light volume's world light, 3D RGBA8 | `worldLightVolume` | `uWorldLight` (LightVolume) |
//! | 0 | 2 | the moving lights, 3D R8 | `dynamicLight` | `uDynamic` |
//! | 0 | 3 | the falling blocks, 3D RGBA8 | `falling` | `uFalling` |
//! | 0 | 4 | the volume's sampler: linear, repeating in x and z, clamped in y | `volumeSampler` | |
//! | 0 | 5 | the sun's shadow map of moments, 2D two floats | `shadowMoments` | `uShadowMoments` (SunShadow) |
//! | 0 | 6 | its sampler: linear, clamped | `shadowSampler` | |
//! | 0 | 7, 8 | the scene with only the sky drawn, colour and glow | `skyBehind`, `skyGlowBehind` | SceneTarget.copySky |
//! | 0 | 9, 10 | the scene before what fades in, colour and glow | `behind`, `glowBehind` | SceneTarget.copyBehind |
//! | 0 | 11 | a linear sampler, repeating, for what the shadow pass cuts out (WP16) | `cutoutSampler` | SunShadow's sampler |
//! | 1 | 0 | the draw's uniforms ([`super::DrawUniforms`]), at a dynamic offset | `draw` | RenderSystem's uniforms |
//! | 2 | 0 | the texture | `texture` | texture unit 0 |
//! | 2 | 1 | its emission map, one channel (full emission if it has none) | `emission` | `EMISSION_UNIT` |
//! | 2 | 2 | the texture's sampler | `textureSampler` | the texture's filters |
//!
//! Group 0 changes when its inputs do ([`FrameInputs`]): WP16 binds the light volume and the shadow map, the
//! [`super::SceneTarget`] its copies. Until then each holds a neutral texture of one texel, never read while
//! `frame.volume.w` and `frame.shadowInfo.y` are 0, no draw fades and the world's edge is out of sight, which is how
//! [`super::FrameUniforms::new`] leaves them. Group 2 is a [`Material`]: the [`crate::textures::Textures`] make one for
//! each texture, its emission map with it.
//!
//! A pass may not draw into a texture bound in group 0 (wgpu forbids a texture being both read and drawn into in a
//! pass). The shadow pass draws a depth texture of its own, which is never bound here; the map of moments bound at 5
//! is made from it by compute passes (WP16, `pc_render::light::sun_shadow`).

use std::sync::atomic::{AtomicU64, Ordering};

const VERTEX_FRAGMENT: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX.union(wgpu::ShaderStages::FRAGMENT);

/// The three bind group layouts, and the pipeline layout of the core programs.
#[derive(Clone, Debug)]
pub struct BindLayouts {
    pub frame: wgpu::BindGroupLayout,
    pub draw: wgpu::BindGroupLayout,
    pub material: wgpu::BindGroupLayout,
    pub pipeline: wgpu::PipelineLayout,
}

fn texture_entry(binding: u32, dimension: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl BindLayouts {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::TextureViewDimension::{D2, D3};
        let frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<super::FrameUniforms>() as u64),
                    },
                    count: None,
                },
                texture_entry(1, D3),
                texture_entry(2, D3),
                texture_entry(3, D3),
                sampler_entry(4),
                texture_entry(5, D2),
                sampler_entry(6),
                texture_entry(7, D2),
                texture_entry(8, D2),
                texture_entry(9, D2),
                texture_entry(10, D2),
                // WP16: the shadow pass reads cut-outs smoothly, whatever the texture's own filter.
                sampler_entry(11),
            ],
        });
        let draw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("draw"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<super::DrawUniforms>() as u64),
                },
                count: None,
            }],
        });
        let material = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[texture_entry(0, D2), texture_entry(1, D2), sampler_entry(2)],
        });
        let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("core"),
            bind_group_layouts: &[Some(&frame), Some(&draw), Some(&material)],
            immediate_size: 0,
        });
        Self { frame, draw, material, pipeline }
    }
}

/// A texture of one texel, for an input nothing has filled yet.
pub fn neutral_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    dimension: wgpu::TextureDimension,
    format: wgpu::TextureFormat,
    texel: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        texel,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(texel.len() as u32), rows_per_image: Some(1) },
        wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Group 0: the frame's uniform buffer and the world's inputs, with the bind group made again when one changes.
pub struct FrameInputs {
    pub buffer: wgpu::Buffer,
    world_light: wgpu::TextureView,
    dynamic_light: wgpu::TextureView,
    falling: wgpu::TextureView,
    volume_sampler: wgpu::Sampler,
    shadow_moments: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    sky_behind: wgpu::TextureView,
    sky_glow_behind: wgpu::TextureView,
    behind: wgpu::TextureView,
    glow_behind: wgpu::TextureView,
    cutout_sampler: wgpu::Sampler,
    neutral_volume: wgpu::TextureView,
    neutral_picture: wgpu::TextureView,
    neutral_shadow: wgpu::TextureView,
    bind_group: Option<wgpu::BindGroup>,
}

impl FrameInputs {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: std::mem::size_of::<super::FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let volume = neutral_texture(
            device,
            queue,
            "no light volume",
            wgpu::TextureDimension::D3,
            wgpu::TextureFormat::Rgba8Unorm,
            &[0; 4],
        );
        let picture = neutral_texture(
            device,
            queue,
            "no picture",
            wgpu::TextureDimension::D2,
            wgpu::TextureFormat::Rgba8Unorm,
            &[0, 0, 0, 255],
        );
        let shadow = neutral_texture(
            device,
            queue,
            "no shadow map",
            wgpu::TextureDimension::D2,
            wgpu::TextureFormat::Rgba16Float,
            &[0; 8],
        );
        let linear = |label, u, v, w| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: u,
                address_mode_v: v,
                address_mode_w: w,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        use wgpu::AddressMode::{ClampToEdge, Repeat};
        Self {
            buffer,
            world_light: volume.clone(),
            dynamic_light: volume.clone(),
            falling: volume.clone(),
            volume_sampler: linear("light volume", Repeat, ClampToEdge, Repeat),
            shadow_moments: shadow.clone(),
            shadow_sampler: linear("shadow map", ClampToEdge, ClampToEdge, ClampToEdge),
            sky_behind: picture.clone(),
            sky_glow_behind: picture.clone(),
            behind: picture.clone(),
            glow_behind: picture.clone(),
            cutout_sampler: linear("shadow cut-outs", Repeat, Repeat, Repeat),
            neutral_volume: volume,
            neutral_picture: picture,
            neutral_shadow: shadow,
            bind_group: None,
        }
    }

    /// The light volume's three textures (WP16), or `None` for the neutral ones.
    pub fn set_light_volume(&mut self, views: Option<[wgpu::TextureView; 3]>) {
        let [w, d, f] = views.unwrap_or_else(|| std::array::from_fn(|_| self.neutral_volume.clone()));
        self.world_light = w;
        self.dynamic_light = d;
        self.falling = f;
        self.bind_group = None;
    }

    /// The sun's shadow map of moments (WP16), or `None` for the neutral one.
    pub fn set_shadow_moments(&mut self, view: Option<wgpu::TextureView>) {
        self.shadow_moments = view.unwrap_or_else(|| self.neutral_shadow.clone());
        self.bind_group = None;
    }

    /// The scene's copies, colour and glow, with only the sky drawn and before what fades in; `None` for neutral ones.
    pub fn set_scene_copies(&mut self, sky: Option<[wgpu::TextureView; 2]>, behind: Option<[wgpu::TextureView; 2]>) {
        let neutral = || std::array::from_fn(|_| self.neutral_picture.clone());
        let [sky, sky_glow] = sky.unwrap_or_else(neutral);
        let [behind, glow_behind] = behind.unwrap_or_else(neutral);
        self.sky_behind = sky;
        self.sky_glow_behind = sky_glow;
        self.behind = behind;
        self.glow_behind = glow_behind;
        self.bind_group = None;
    }

    /// The bind group, made again if an input changed since it was last made.
    pub fn bind_group(&mut self, device: &wgpu::Device, layouts: &BindLayouts) -> &wgpu::BindGroup {
        self.bind_group.get_or_insert_with(|| {
            fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
                wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame"),
                layout: &layouts.frame,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.buffer.as_entire_binding() },
                    view(1, &self.world_light),
                    view(2, &self.dynamic_light),
                    view(3, &self.falling),
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.volume_sampler) },
                    view(5, &self.shadow_moments),
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.shadow_sampler) },
                    view(7, &self.sky_behind),
                    view(8, &self.sky_glow_behind),
                    view(9, &self.behind),
                    view(10, &self.glow_behind),
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::Sampler(&self.cutout_sampler),
                    },
                ],
            })
        })
    }
}

static NEXT_MATERIAL: AtomicU64 = AtomicU64::new(1);

/// Group 2: a texture, its emission map and its sampler, as one bind group. Cheap to clone; two materials are the same
/// if they came from one [`Material::new`].
#[derive(Clone, Debug)]
pub struct Material {
    id: u64,
    pub bind_group: wgpu::BindGroup,
    /// How many mip levels the texture has: the shader reads one with more than one smoothly (see core.wgsl's
    /// texelPoint).
    pub levels: u32,
}

impl PartialEq for Material {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Material {
    /// A material of `layout` ([`BindLayouts::material`]).
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        label: &str,
        texture: &wgpu::TextureView,
        emission: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        levels: u32,
    ) -> Self {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(texture) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(emission) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Self { id: NEXT_MATERIAL.fetch_add(1, Ordering::Relaxed), bind_group, levels }
    }

    /// A number no other material has.
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// The samplers textures are read with: texel for texel or smoothly, repeating or clamped at the edges, as the Java's
/// `Textures` set GL_NEAREST or GL_LINEAR and GL_REPEAT or GL_CLAMP for each (`%blur%` and `%clamp%` in its names).
/// A texture with mipmaps is read smoothly between texels and levels and along a slant as far as `anisotropy` (1 to
/// 16) goes; core.wgsl keeps it sharp up close.
pub fn texture_sampler(device: &wgpu::Device, blur: bool, clamp: bool, anisotropy: Option<u16>) -> wgpu::Sampler {
    let address = if clamp { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
    let filter = if blur || anisotropy.is_some() { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("texture"),
        address_mode_u: address,
        address_mode_v: address,
        address_mode_w: address,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: if anisotropy.is_some() {
            wgpu::MipmapFilterMode::Linear
        } else {
            wgpu::MipmapFilterMode::Nearest
        },
        // Anisotropic filtering wants every filter linear, which a texture with mipmaps has.
        anisotropy_clamp: anisotropy.unwrap_or(1).clamp(1, 16),
        ..Default::default()
    })
}
