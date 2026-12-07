// The colours of the 3D Anaglyph option (Java: shaders/include/anaglyph.glsl): each eye's picture is seen through a red
// or a cyan filter, so colours are mixed the way the game's textures are mixed for it.
fn anaglyph(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.r * 0.3 + c.g * 0.59 + c.b * 0.11, c.r * 0.3 + c.g * 0.7, c.r * 0.3 + c.b * 0.7);
}
