// Slabs (slabs/mesh.rs): each face wearing its surface's picture, lit as the ground is by the sun,
// the sky and the moon, and by the placed lights near, and fogged.

@group(1) @binding(0) var pictures: texture_2d_array<f32>;
@group(1) @binding(1) var repeat: sampler;

struct SlabIn {
    @location(0) at: vec3<f32>,
    @location(1) layer: u32,
    @location(2) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) light: u32,
    @location(5) spot: vec2<f32>,
    @location(6) day: vec2<f32>,
}

struct SlabOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) light: u32,
    @location(5) spot: vec2<f32>,
    @location(6) day: vec2<f32>,
}

@vertex
fn vs(in: SlabIn) -> SlabOut {
    var out: SlabOut;
    out.clip = frame.view_projection * vec4<f32>(in.at, 1.0);
    out.at = in.at;
    out.layer = in.layer;
    out.normal = in.normal;
    out.uv = in.uv;
    out.light = in.light;
    out.spot = in.spot;
    out.day = in.day;
    return out;
}

@fragment
fn fs(in: SlabOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(pictures, repeat, in.uv, in.layer).rgb;
    let placed = face_placed_light(in.light, in.spot, in.at);
    let shaded = to_srgb(lit_inside(albedo, normalize(in.normal), in.day.x, in.day.y) + albedo * placed);
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

// Marks (structures/marks.rs): each its look's picture over what it's on, see-through where the
// look is, lit as slabs are. A look's top row is its picture's first.
@fragment
fn fs_marks(in: SlabOut) -> @location(0) vec4<f32> {
    let picture = textureSample(pictures, repeat, vec2<f32>(in.uv.x, 1.0 - in.uv.y), in.layer);
    if picture.a < 0.04 {
        discard;
    }
    let placed = face_placed_light(in.light, in.spot, in.at);
    let shaded = to_srgb(lit_inside(picture.rgb, normalize(in.normal), in.day.x, in.day.y) + picture.rgb * placed);
    return vec4<f32>(fogged(shaded, in.at), picture.a);
}

// Translucent panes (structures/marks.rs): each its glass's picture with the light outside coming
// through it, the same from either side, and the light it shines by itself, which is its normal.
@fragment
fn fs_panes(in: SlabOut) -> @location(0) vec4<f32> {
    let glass = textureSample(pictures, repeat, vec2<f32>(in.uv.x, 1.0 - in.uv.y), in.layer).rgb;
    let outside = (frame.sky_above.rgb + frame.sun.rgb * 0.5 + frame.moon.rgb * 0.5) / 3.14159265;
    let placed = face_placed_light(in.light, in.spot, in.at);
    let shaded = to_srgb(glass * (outside + in.normal + placed * 0.5));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

// A ghost structure that clashes with what's placed: see-through red, as the old editor drew it.
@fragment
fn fs_clash(in: SlabOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.878, 0.255, 0.227, 0.55);
}
