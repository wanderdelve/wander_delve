// What every pass shares: the frame's uniforms (frame.rs), the sky's color and the fog.

struct Frame {
    view_projection: mat4x4<f32>,
    sky_from_clip: mat4x4<f32>,
    camera: vec4<f32>,
    fog: vec4<f32>,
    bands: array<vec4<f32>, 5>,
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    sky_above: vec4<f32>,
    sky_below: vec4<f32>,
    moon_dir: vec4<f32>,
    moon: vec4<f32>,
    glow: vec4<f32>,
    glow_amount: vec4<f32>,
    sky_misc: vec4<f32>,
    star_turn: mat4x4<f32>,
    clouds: vec4<f32>,
    drift: vec4<f32>,
    murk: vec4<f32>,
    look: vec4<f32>,
    cave_light: vec4<f32>,
    cave_air: vec4<f32>,
    cave_fog: vec4<f32>,
    fog_tint: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

// The placed lights (lighting/gpu.rs): where the area grid and the ground window are; and the
// camera, which they fade out from, with how much of a light the day leaves showing.
struct Lights {
    grid: vec4<f32>,
    window: vec4<f32>,
    focus: vec4<f32>,
}

@group(0) @binding(1) var<uniform> lights: Lights;
// Each area's palette entry in each of 8 channels, four a layer.
@group(0) @binding(2) var light_grid: texture_2d_array<u32>;
// The ground's light round the camera, a texel a ground corner, four channels a layer.
@group(0) @binding(3) var ground_light: texture_2d_array<f32>;
@group(0) @binding(4) var light_sampler: sampler;
// The light on slab faces, each lit face's spots a block of texels, four channels a layer
// (lighting/atlas.rs); and the table from a face's key to its block, x in the low half and y in
// the high.
@group(0) @binding(5) var face_light: texture_2d_array<f32>;
@group(0) @binding(6) var<storage, read> face_table: array<vec2<u32>>;
// The light in the air over the ground window's corners (lighting/air.rs): at each of AIR_FT
// over the ground, a layer of channels 0 to 3, one of 4 to 7, and one of the way it comes from.
@group(0) @binding(7) var air_light: texture_2d_array<f32>;
const AIR_FT = array<f32, 3>(1.0, 8.0, 24.0);
// The palette as it is now, an entry for each light setting, each entry's w 1 for lights the day
// outshines on the surface.
@group(0) @binding(8) var<storage, read> palette: array<vec4<f32>>;

// A stored 1 means this much light, so lights can overlap; and lights fade out between these
// distances from the camera.
const STORED_SCALE: f32 = 2.0;
const LIGHT_FADE_FROM_FT: f32 = 500.0;
const LIGHT_FADE_TO_FT: f32 = 800.0;
// How far past its own place a face's key is looked for (lighting/atlas.rs's PROBES).
const FACE_PROBES: u32 = 32u;

// How far a shifting light (lighting/sources.rs's Shift) swells and sinks, and how fast its
// patches roll, ft/s.
const SHIFT_DEPTH: f32 = 0.3;
const SHIFT_FT: f32 = 2.5;

// Palette entry k's light at `at`, by the day's dimming `dim`: its w 1 for one the day dims, and 2
// more for one that shifts, rolling brighter and dimmer patches over what it lights.
fn light_entry(k: u32, dim: f32, at: vec3<f32>) -> vec3<f32> {
    let p = palette[k];
    let shifts = step(1.5, p.w);
    let dims = p.w - 2.0 * shifts;
    let t = frame.drift.z * SHIFT_FT;
    let rolls = sin(dot(at.xz, vec2<f32>(0.083, 0.047)) + t * 0.071)
        + sin(dot(at.xz, vec2<f32>(-0.038, 0.091)) - t * 0.053)
        + sin(at.y * 0.11 + dot(at.xz, vec2<f32>(0.02, -0.03)) + t * 0.041);
    return p.rgb * mix(1.0, dim, dims) * (1.0 + shifts * SHIFT_DEPTH * rolls / 3.0);
}

// The light at `at` from its eight channels' amounts, by its area's channels and the palette,
// with the day's dimming `dim` (1 for none). Linear.
fn placed_light(a: vec4<f32>, b: vec4<f32>, at: vec3<f32>, dim: f32) -> vec3<f32> {
    if lights.grid.w < 0.5 {
        return least_light(dim);
    }
    let area = vec2<i32>(floor((at.xz - lights.grid.xy) / lights.grid.z));
    let side = i32(lights.grid.w);
    if any(area < vec2<i32>(0)) || any(area >= vec2<i32>(side)) {
        return vec3<f32>(0.0);
    }
    let ka = textureLoad(light_grid, area, 0, 0);
    let kb = textureLoad(light_grid, area, 1, 0);
    let sum = a.x * light_entry(ka.x, dim, at) + a.y * light_entry(ka.y, dim, at)
        + a.z * light_entry(ka.z, dim, at) + a.w * light_entry(ka.w, dim, at)
        + b.x * light_entry(kb.x, dim, at) + b.y * light_entry(kb.y, dim, at)
        + b.z * light_entry(kb.z, dim, at) + b.w * light_entry(kb.w, dim, at);
    let near = 1.0 - smoothstep(LIGHT_FADE_FROM_FT, LIGHT_FADE_TO_FT, distance(at, lights.focus.xyz));
    return near * STORED_SCALE * sum;
}

// With no placed lights (lighting/gpu.rs's LEAST_LIGHT, in the grid's z), a cool light everywhere,
// as much as night's fallen, or all of it in a cave, `dim` 1. `dim` is the day's dimming of lights,
// a quarter by day (lighting/palette.rs's dim).
fn least_light(dim: f32) -> vec3<f32> {
    let night = clamp((dim - 0.25) / 0.75, 0.0, 1.0);
    return STORED_SCALE * lights.grid.z * night * vec3<f32>(0.85, 0.9, 1.0);
}

// Where `xz` is on the ground window, 0 to 1 across it.
fn window_uv(xz: vec2<f32>) -> vec2<f32> {
    return ((xz - lights.window.xy) / lights.window.z + 0.5) / lights.window.w;
}

// The placed lights' light on the ground at `at`, on the surface. Linear.
fn ground_placed_light(at: vec3<f32>) -> vec3<f32> {
    if lights.grid.w < 0.5 {
        return least_light(lights.focus.w);
    }
    let uv = window_uv(at.xz);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return vec3<f32>(0.0);
    }
    let a = textureSampleLevel(ground_light, light_sampler, uv, 0, 0.0);
    let b = textureSampleLevel(ground_light, light_sampler, uv, 1, 0.0);
    return placed_light(a, b, at, lights.focus.w);
}

// The placed lights' light at `at` on slab face `key`, at `spot` on its grid of spots, `day` of
// the day reaching it: the day dims them only as much as it gets in. Linear.
fn face_placed_light(key: u32, spot: vec2<f32>, at: vec3<f32>, day: f32) -> vec3<f32> {
    let dim = mix(1.0, lights.focus.w, clamp(day, 0.0, 1.0));
    if lights.grid.w < 0.5 {
        return least_light(dim);
    }
    if key == 0u {
        return vec3<f32>(0.0);
    }
    let size = arrayLength(&face_table);
    for (var k = 0u; k < FACE_PROBES; k++) {
        let entry = face_table[(key + k) & (size - 1u)];
        if entry.x == 0u {
            return vec3<f32>(0.0);
        }
        if entry.x == key {
            let block = vec2<f32>(f32(entry.y & 0xFFFFu), f32(entry.y >> 16u));
            let uv = (block + 0.5 + spot) / vec2<f32>(textureDimensions(face_light));
            let a = textureSampleLevel(face_light, light_sampler, uv, 0, 0.0);
            let b = textureSampleLevel(face_light, light_sampler, uv, 1, 0.0);
            return placed_light(a, b, at, dim);
        }
    }
    return vec3<f32>(0.0);
}

// The placed lights' light in the air: what reaches a point, and the way it comes from, longer
// the more light comes that way.
struct AirLight {
    light: vec3<f32>,
    way: vec3<f32>,
}

// Air level `k`'s channels and way at `uv` in the window.
fn air_level(uv: vec2<f32>, k: i32) -> array<vec4<f32>, 3> {
    let a = textureSampleLevel(air_light, light_sampler, uv, k * 3, 0.0);
    let b = textureSampleLevel(air_light, light_sampler, uv, k * 3 + 1, 0.0);
    let w = textureSampleLevel(air_light, light_sampler, uv, k * 3 + 2, 0.0);
    return array<vec4<f32>, 3>(a, b, vec4<f32>((w.rgb * 2.0 - 1.0) * w.a, 0.0));
}

// The placed lights' light at `at`, on something standing at `foot` with `day` of the day
// reaching it: from the levels over the ground either side of its height over its foot. Linear.
fn air_placed_light(at: vec3<f32>, foot: vec3<f32>, day: f32) -> AirLight {
    var out: AirLight;
    let dim = mix(1.0, lights.focus.w, clamp(day, 0.0, 1.0));
    if lights.grid.w < 0.5 {
        out.light = least_light(dim);
        return out;
    }
    let uv = window_uv(foot.xz);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return out;
    }
    let up = at.y - foot.y;
    var k = 0;
    if up > AIR_FT[1] {
        k = 1;
    }
    let t = clamp((up - AIR_FT[k]) / (AIR_FT[k + 1] - AIR_FT[k]), 0.0, 1.0);
    let low = air_level(uv, k);
    let high = air_level(uv, k + 1);
    out.light = placed_light(mix(low[0], high[0], t), mix(low[1], high[1], t), at, dim);
    out.way = mix(low[2].xyz, high[2].xyz, t);
    return out;
}

// The light on a thing at `at` standing at `foot`: in a cave (cave_way.w over 0), the light
// through the cave's air its instance carries, never dimmed by the day; else the air's light, as
// much as `day` of the day reaches it.
fn thing_light(cave_a: vec4<f32>, cave_b: vec4<f32>, cave_way: vec4<f32>, at: vec3<f32>, foot: vec3<f32>, day: f32) -> AirLight {
    if cave_way.w > 0.0 {
        var out: AirLight;
        out.light = placed_light(cave_a, cave_b, at, 1.0);
        out.way = cave_way.xyz;
        return out;
    }
    return air_placed_light(at, foot, day);
}

// How much of the air's light a face turned to `normal` takes: less turned from the lights, so a
// lit thing keeps its shape.
fn air_facing(way: vec3<f32>, normal: vec3<f32>) -> f32 {
    if dot(way, way) < 1e-6 {
        return 1.0;
    }
    return 0.3 + 0.7 * max(0.0, dot(normal, normalize(way)));
}

// The sky's color looking along `dir`, a unit vector, in sRGB (sky.rs's Sky::color), or the murk
// that hides it under water or ground.
fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    if frame.murk.w > 0.0 {
        return frame.murk.rgb;
    }
    let up = max(dir.y, 0.0);
    var color = frame.bands[0].rgb;
    color = mix(color, frame.bands[1].rgb, smoothstep(0.0, 0.06, up));
    color = mix(color, frame.bands[2].rgb, smoothstep(0.06, 0.25, up));
    color = mix(color, frame.bands[3].rgb, smoothstep(0.25, 0.6, up));
    color = mix(color, frame.bands[4].rgb, smoothstep(0.6, 1.0, up));
    let to_sun = max(dot(dir, frame.sun_dir.xyz), 0.0);
    let g = frame.glow_amount;
    let glow = g.x * pow(to_sun, 24.0) + g.y * pow(to_sun, 300.0)
        + g.z * pow(to_sun, 3.0) * (1.0 - smoothstep(0.0, 0.4, up));
    return mix(color, frame.glow.rgb, min(glow, 1.0));
}

// `color`, sRGB, drawn toward its brightness in moonlit blue-grey by night, as eyes lose color in
// the dark; colors bright enough keep their hue, so a fire and what it lights stay warm.
fn graded(color: vec3<f32>) -> vec3<f32> {
    let luma = dot(color, vec3<f32>(0.3, 0.59, 0.11));
    let moonlit = vec3<f32>(0.7843, 0.8784, 1.0);
    return ghostly(mix(color, luma * moonlit, frame.sky_misc.z * (1.0 - smoothstep(0.4, 0.8, luma))));
}

// `color`, sRGB, gone grey and pale with a cold cast as far as a ghost sees it so.
fn ghostly(color: vec3<f32>) -> vec3<f32> {
    let luma = dot(color, vec3<f32>(0.3, 0.59, 0.11));
    let pale = mix(vec3<f32>(luma), vec3<f32>(0.78, 0.84, 0.9), 0.3) * vec3<f32>(0.92, 0.97, 1.05);
    return mix(color, pale, frame.look.x);
}

// `color`, of something at `place` in the world, faded into the sky behind it by the fog.
fn fogged(color: vec3<f32>, place: vec3<f32>) -> vec3<f32> {
    return fogged_glowing(color, place, 0.0);
}

// fogged, for something shining `glow` of itself, 0 to 1, which keeps that much of its colour
// by night as eyes see a light's.
fn fogged_glowing(color: vec3<f32>, place: vec3<f32>, glow: f32) -> vec3<f32> {
    let along = place - frame.camera.xyz;
    let ft = length(along);
    let fog = clamp((ft - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    let seen = mix(graded(color), ghostly(color), glow);
    return mix(seen, fog_color(along / max(ft, 0.0001)), fog);
}

// What far things fade into looking along `dir`: the sky behind, tinted as the place's atmosphere
// says, its colour as dark as the sky is at night.
fn fog_color(dir: vec3<f32>) -> vec3<f32> {
    let sky = sky_color(dir);
    let tint = frame.fog_tint;
    if tint.w <= 0.0 || frame.murk.w > 0.0 {
        return sky;
    }
    let luma = vec3<f32>(0.3, 0.59, 0.11);
    let dimmed = tint.rgb * min(dot(sky, luma) / max(dot(tint.rgb, luma), 0.001), 1.0);
    return mix(sky, dimmed, tint.w);
}

// How a matte surface of `albedo` (linear) facing `normal` looks in the sun and sky's light, as
// three.js's Lambert material lights it: the sun by how squarely it faces it, the sky from below to
// above by which way it faces, over pi. Linear.
fn lit(albedo: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return lit_inside(albedo, normal, 1.0, 1.0);
}

// lit, inside a structure: the sun and moon as much as `day` of the day reaches it, and the sky
// never under the share `indoor` of it its space keeps, as the old client's lighting/shader.js
// has it.
fn lit_inside(albedo: vec3<f32>, normal: vec3<f32>, day: f32, indoor: f32) -> vec3<f32> {
    let sun = frame.sun.rgb * max(dot(normal, frame.sun_dir.xyz), 0.0)
        + frame.moon.rgb * max(dot(normal, frame.moon_dir.xyz), 0.0);
    let sky = mix(frame.sky_below.rgb, frame.sky_above.rgb, 0.5 * normal.y + 0.5);
    return albedo * (sun * day + sky * mix(indoor, 1.0, day)) / 3.14159265;
}

// Linear light as sRGB, as the screen shows it.
fn to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let low = linear * 12.92;
    let high = 1.055 * pow(max(linear, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3<f32>(0.0031308));
}

// An sRGB colour as linear light.
fn to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let low = srgb / 12.92;
    let high = pow((srgb + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, srgb <= vec3<f32>(0.04045));
}
