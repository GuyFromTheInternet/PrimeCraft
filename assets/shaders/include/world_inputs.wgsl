// The frame's inputs from the world beside its uniforms, in bind group 0 with them (pc_render::gpu::bindings has the
// layout): the light volume round the camera, the sun's shadow map, and the copies of the scene that the far edge of
// the world and what fades in are mixed with. Until the packages that make them land (WP16 the light and the shadows,
// WP14 and WP15 the copies) they hold neutral values: nothing in them is read while frame.volume.w and
// frame.shadowInfo.y are 0, and no draw fades.

// The light volume round the camera (LightVolume.java), a cell a block. The world's light: its sky and block light (0
// to 1 for levels 0 to 15) times whether the cell is open, then whether it is open, then, out of 255, 1 if its block
// hides the corners round it and 2 if it walls off a corner's place (see Place in core.wgsl). The moving lights (a
// torch in a hand, a burning zombie): their level times 16, out of 255, in open cells only. Both are read blended over
// the cells round a point and divided by the share of open cells in the blend, so that only open cells count, as smooth
// lighting counts only the open blocks round a corner: a wall neither darkens what is beside it nor lets light through.
// The falling blocks where they are this frame, as blocks there (LightVolume.moveFallingBlocks): how much less sky light
// and block light each cell has with them (0 to 1 for levels 0 to 15, of the cell as a whole), and how much of it they
// fill. Java: uWorldLight (worldLightVolume here, as worldLight is lighting.wgsl's function), uDynamic and uFalling,
// read linearly, repeating in x and z and clamped in y.
@group(0) @binding(1) var worldLightVolume: texture_3d<f32>;
@group(0) @binding(2) var dynamicLight: texture_3d<f32>;
@group(0) @binding(3) var falling: texture_3d<f32>;
@group(0) @binding(4) var volumeSampler: sampler;
// The sun's shadow map (SunShadow.java), blurred over a block: the mean of how far the light gets, in blocks from the
// middle of the map's box, and the mean of its square. Java: uShadowMoments, read linearly, clamped.
@group(0) @binding(5) var shadowMoments: texture_2d<f32>;
@group(0) @binding(6) var shadowSampler: sampler;
// The picture as it was with only the sky drawn (SceneTarget.copySky), its colour and its glow: what the far edge of the
// world fades into, pixel for pixel, so that it thins away into the sky, sun, moon and stars and all. Java: uSkyBehind
// and uSkyGlowBehind, read texel for texel.
@group(0) @binding(7) var skyBehind: texture_2d<f32>;
@group(0) @binding(8) var skyGlowBehind: texture_2d<f32>;
// The picture as it was before anything fading in was drawn (SceneTarget.copyBehind), its colour and its glow: what a
// section of the world that is fading in, and what stands in it, fades in over. Java: uBehind and uGlowBehind.
@group(0) @binding(9) var behind: texture_2d<f32>;
@group(0) @binding(10) var glowBehind: texture_2d<f32>;
