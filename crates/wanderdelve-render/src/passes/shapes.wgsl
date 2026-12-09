// Ability effects' shapes (shapes.rs): each a mesh with a repeating texture scrolling across it,
// mostly adding light, and covering a little of what's behind so it shows against a bright sky.

@group(1) @binding(0) var textures: texture_2d_array<f32>;
@group(1) @binding(1) var textures_sampler: sampler;

// How many times a flat texture repeats a foot.
const FLAT_REPEATS_A_FOOT: f32 = 0.12;

struct ShapeIn {
    @location(0) place: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) color: vec4<f32>,
    @location(8) hot: vec4<f32>,
    @location(9) repeat_scroll: vec4<f32>,
    @location(10) play: vec4<f32>,
    @location(11) misc: vec4<f32>,
}

struct ShapeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) view: vec3<f32>,
    @location(3) flat_uv: vec2<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    @location(5) @interpolate(flat) hot: vec4<f32>,
    @location(6) @interpolate(flat) repeat_scroll: vec4<f32>,
    @location(7) @interpolate(flat) play: vec4<f32>,
    @location(8) @interpolate(flat) misc: vec4<f32>,
}

@vertex
fn vs(v: ShapeIn) -> ShapeOut {
    var out: ShapeOut;
    let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let world = model * vec4<f32>(v.place, 1.0);
    out.clip = frame.view_projection * world;
    out.uv = v.uv;
    out.normal = (model * vec4<f32>(v.normal, 0.0)).xyz;
    out.view = frame.camera.xyz - world.xyz;
    out.flat_uv = v.place.xz * FLAT_REPEATS_A_FOOT;
    out.color = v.color;
    out.hot = v.hot;
    out.repeat_scroll = v.repeat_scroll;
    out.play = v.play;
    out.misc = v.misc;
    return out;
}

@fragment
fn fs(in: ShapeOut) -> @location(0) vec4<f32> {
    let layer = i32(in.misc.y);
    let time = in.play.x;
    let scroll = in.repeat_scroll.zw;
    var base = in.uv;
    if in.misc.x > 0.0 {
        base = in.flat_uv;
    }
    let at = base * in.repeat_scroll.xy + scroll * time;
    // A second, slower look at the same texture, so it doesn't read as one image sliding by.
    let second = textureSample(textures, textures_sampler, at * 0.61 + 0.37 - scroll * time * 0.4, layer).r;
    var shape = min(1.0, textureSample(textures, textures_sampler, at, layer).r * (0.6 + 0.8 * second));
    if in.misc.z > 0.0 {
        shape = 1.0;
    }
    var alpha = shape * in.color.a;
    let edge = in.play.y;
    if edge > 0.0 {
        alpha *= smoothstep(0.0, edge, in.uv.y) * smoothstep(0.0, edge, 1.0 - in.uv.y);
    }
    let rim = in.play.z;
    if rim > 0.0 {
        let facing = abs(dot(normalize(in.normal), normalize(in.view)));
        alpha *= pow(1.0 - facing, rim) * 1.6;
    }
    if in.play.w > 0.0 {
        alpha *= in.uv.x;
    }
    // Thinned by the fog.
    let ft = length(in.view);
    alpha *= 1.0 - clamp((ft - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    if alpha < 0.002 {
        discard;
    }
    let color = mix(in.color.rgb, in.hot.rgb, smoothstep(0.5, 1.0, shape));
    return vec4<f32>(color * alpha, alpha * in.hot.a);
}
