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
    @location(7) edge: vec4<f32>,
    @location(8) edge_on: f32,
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
    @location(7) edge: vec4<f32>,
    @location(8) @interpolate(flat) edge_on: f32,
}

// How far in from a face's edge its paint reaches, at most, as on objects (objects.wgsl).
const EDGE_FT: f32 = 0.22;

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
    out.edge = in.edge;
    out.edge_on = in.edge_on;
    return out;
}

// A face's edges as objects paint theirs: a dark line round it and a lighter band inside it, and
// its sides lighter up toward their head, as if lit from above.
fn edged(in: SlabOut) -> f32 {
    if in.edge_on <= 0.0 {
        return 1.0;
    }
    let e = in.edge;
    let d = min(min(e.x, e.y), min(e.z, e.w));
    let rim = min(EDGE_FT, 0.3 * min(e.x + e.y, e.z + e.w));
    let line = 1.0 - smoothstep(0.0, rim * 0.35, d);
    let band = smoothstep(rim * 0.25, rim * 0.5, d) * (1.0 - smoothstep(rim * 0.6, rim, d));
    var k = mix(1.0, 0.5, line) * (1.0 + 0.14 * band);
    if in.edge_on > 0.75 {
        k *= mix(0.8, 1.06, clamp(e.z / max(e.z + e.w, 0.001), 0.0, 1.0));
    }
    return k;
}

@fragment
fn fs(in: SlabOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(pictures, repeat, in.uv, in.layer).rgb * edged(in);
    let placed = face_placed_light(in.light, in.spot, in.at, in.day.x);
    let shaded = to_srgb(lit_inside(albedo, normalize(in.normal), in.day.x, in.day.y) + albedo * placed);
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

// Marks (structures/marks.rs): each its look's picture over what it's on, see-through where the
// look is, lit as slabs are. A look's top row is its picture's first. A glowing mark, its edge_on
// under 0, shines its glow's colour (edge.rgb, linear) by itself for its share (edge.a) of it,
// brightest where its picture is, and takes that much less light.
@fragment
fn fs_marks(in: SlabOut) -> @location(0) vec4<f32> {
    let picture = textureSample(pictures, repeat, vec2<f32>(in.uv.x, 1.0 - in.uv.y), in.layer);
    if picture.a < 0.04 {
        discard;
    }
    let placed = face_placed_light(in.light, in.spot, in.at, in.day.x);
    var linear = lit_inside(picture.rgb, normalize(in.normal), in.day.x, in.day.y) + picture.rgb * placed;
    if in.edge_on < 0.0 {
        let share = in.edge.a;
        let bright = dot(picture.rgb, vec3<f32>(0.299, 0.587, 0.114));
        linear = linear * (1.0 - share) + in.edge.rgb * share * (0.2 + 1.6 * bright);
    }
    return vec4<f32>(fogged(to_srgb(linear), in.at), picture.a);
}

// Translucent panes (structures/marks.rs): each its glass's picture with the light outside coming
// through it, the same from either side, and the light it shines by itself, which is its normal.
@fragment
fn fs_panes(in: SlabOut) -> @location(0) vec4<f32> {
    let glass = textureSample(pictures, repeat, vec2<f32>(in.uv.x, 1.0 - in.uv.y), in.layer).rgb;
    let outside = (frame.sky_above.rgb + frame.sun.rgb * 0.5 + frame.moon.rgb * 0.5) / 3.14159265;
    let placed = face_placed_light(in.light, in.spot, in.at, in.day.x);
    let shaded = to_srgb(glass * (outside + in.normal + placed * 0.5));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

// A ghost structure that clashes with what's placed: see-through red, as the old editor drew it.
@fragment
fn fs_clash(in: SlabOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.878, 0.255, 0.227, 0.55);
}
