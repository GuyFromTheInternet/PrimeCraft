// What every shader may read about the frame being drawn. The layout must match FrameUniforms.java.
layout(std140, binding = 0) uniform Frame {
    mat4 uViewInverse;   // eye space to world directions relative to the camera
    vec4 uCamera;        // camera position in the world; w: time in ticks
    vec4 uViewport;      // width, height, 1 / width, 1 / height of the world's view
    vec4 uZenith;        // sky colour overhead; w: daylight 0 to 1
    vec4 uHorizon;       // sky colour at the horizon; w: strength of the haze around the moon
    vec4 uGlow;          // sunset glow colour; w: its strength
    vec4 uHalo;          // colour of the broad brightening around the sun; w: its strength
    vec4 uSunDir;        // direction to the sun, a unit vector; w: the sun's height
    vec4 uFogTint;       // fog colour multiplier for the biome
    vec4 uMist;          // mist colour; w: how much the fog takes it
    vec4 uSnow;          // falling snow's colour; w: how much the fog takes it
    vec4 uCave;          // the fog's colour where the sky cannot reach; w: how much it takes it
    vec4 uHaze;          // x: aerial haze per block, y: ground mist density, z: ground mist height, w: sun scattering
    vec4 uScatter;       // colour of the haze lit by the sun
    vec4 uSkyAmbient;    // light from the whole sky; w: how far the sky light is dimmed, in light levels
    vec4 uSunLight;      // direct light from the sun or the moon; w: torch flicker
    vec4 uLightDir;      // direction to the sun or the moon, whichever lights the world; w: 1 in the Nether
    vec4 uAmbientFloor;  // the least light anywhere; w: the Brightness option
    vec4 uTint;          // colour of everything when the camera is in water or lava
    vec4 uVolume;        // the camera's place in the light volume (x and z wrap at 256); w: 1 where the volume holds the world
    mat4 uShadow;        // world (relative to the camera) to the sun's shadow map: x, y on the map and depth, 0 to 1
    vec4 uShadowInfo;    // x: how deep the shadow map's box is, in blocks; y: 1 if the light casts shadows; z, w: toward it, y and z
    vec4 uPollution;     // light pollution (LightPollution.java): x how much brighter than the darkest sky it is overhead, y the
                         // faintest star's magnitude there, z how much brighter still at the horizon, w how much of that is domes
    vec4 uPollutionGlow; // its glow's colour, times how much of it shows (none by day); w: 0 none to 1 a city centre
};

// Switches in uFlags; RenderSystem.java has the same numbers.
#define FLAG_TEXTURE 1
#define FLAG_ALPHA_TEST 2
#define FLAG_FOG 4
#define FLAG_ITEM_LIGHT 8
#define FLAG_WORLD_LIGHT 16
#define FLAG_SMOOTH_LIGHT 32
#define FLAG_TERRAIN 64
