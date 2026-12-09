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
}

@group(0) @binding(0) var<uniform> frame: Frame;

// The sky's color looking along `dir`, a unit vector, in sRGB (sky.rs's Sky::color).
fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    var color = frame.bands[0].rgb;
    color = mix(color, frame.bands[1].rgb, smoothstep(0.0, 0.06, up));
    color = mix(color, frame.bands[2].rgb, smoothstep(0.06, 0.25, up));
    color = mix(color, frame.bands[3].rgb, smoothstep(0.25, 0.6, up));
    color = mix(color, frame.bands[4].rgb, smoothstep(0.6, 1.0, up));
    return color;
}

// `color`, of something at `place` in the world, faded into the sky behind it by the fog.
fn fogged(color: vec3<f32>, place: vec3<f32>) -> vec3<f32> {
    let along = place - frame.camera.xyz;
    let ft = length(along);
    let fog = clamp((ft - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    return mix(color, sky_color(along / max(ft, 0.0001)), fog);
}

// How a matte surface of `albedo` (linear) facing `normal` looks in the sun and sky's light, as
// three.js's Lambert material lights it: the sun by how squarely it faces it, the sky from below to
// above by which way it faces, over pi. Linear.
fn lit(albedo: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let sun = frame.sun.rgb * max(dot(normal, frame.sun_dir.xyz), 0.0);
    let sky = mix(frame.sky_below.rgb, frame.sky_above.rgb, 0.5 * normal.y + 0.5);
    return albedo * (sun + sky) / 3.14159265;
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
