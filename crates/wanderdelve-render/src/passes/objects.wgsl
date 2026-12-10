// Placed objects (objects/, passes/objects.rs): each kind's mesh drawn once for each copy, turned
// about up, scaled and stood where it's placed, its colours times its tint, each flat face painted
// as a board or block would be, a dark line round its edge and a lighter band inside it, lit as
// the ground is and fogged. A copy shrinks away over the end of its reach from the camera, so it
// doesn't pop, and a lo-fi rendition grows in over the FADE_FT before its start. Barked tubes and
// leaf cards wear their picture, times their colours, its see-through parts cut away. The placed
// lights' light in the air (frame.wgsl's air_placed_light) is taken at each corner; in a cave,
// the light through its air, never dimmed by the day.

const FADE_FT: f32 = 40.0;
// How far in from a face's edge its paint reaches, at most.
const EDGE_FT: f32 = 0.22;
// What's see-through on a picture: below this opacity.
const CUTOFF: f32 = 0.5;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct ObjectIn {
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(8) edge_dist: vec4<f32>,
    @location(9) edge_on: f32,
    @location(10) uv: vec2<f32>,
    // Each copy's: where its foot stands, its turn about up, its tint, its scale, and how far
    // from the camera it's drawn: from where (if more than 0), and where it shrinks away.
    @location(3) foot: vec3<f32>,
    @location(4) yaw: f32,
    @location(5) tint: vec3<f32>,
    @location(6) scale: f32,
    @location(7) reach: vec3<f32>,
    // For one in a cave, the light through its air by channel, and the way it comes from with
    // how far over the foot that's taken, 0 for one out of caves.
    @location(11) cave_a: vec4<f32>,
    @location(12) cave_b: vec4<f32>,
    @location(13) cave_way: vec4<f32>,
}

struct ObjectOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) edge_dist: vec4<f32>,
    @location(4) edge_on: f32,
    @location(5) uv: vec2<f32>,
    // The placed lights' light at the corner, and the way it comes from.
    @location(6) placed: vec3<f32>,
    @location(7) way: vec3<f32>,
}

// `p` turned by `yaw` about up, as three.js turns it.
fn turned(p: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

@vertex
fn vs(in: ObjectIn) -> ObjectOut {
    let gone = distance(in.foot.xz, frame.camera.xz);
    var shrink = 1.0 - smoothstep(in.reach.y, in.reach.z, gone);
    if in.reach.x > 0.0 {
        shrink *= smoothstep(in.reach.x - FADE_FT, in.reach.x, gone);
    }
    let at = in.foot + turned(in.at * in.scale * shrink, in.yaw);
    var out: ObjectOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = in.color * in.tint;
    out.normal = turned(in.normal, in.yaw);
    out.edge_dist = in.edge_dist;
    out.edge_on = in.edge_on;
    out.uv = in.uv;
    if in.cave_way.w > 0.0 {
        // In a cave the day never dims the lights.
        out.placed = placed_light(in.cave_a, in.cave_b, at, 1.0);
        out.way = in.cave_way.xyz;
    } else {
        let air = air_placed_light(at, in.foot);
        out.placed = air.light;
        out.way = air.way;
    }
    return out;
}

// What the placed lights add to `color` on a face turned to `normal`.
fn placed_on(in: ObjectOut, color: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return color * in.placed * air_facing(in.way, normal);
}

@fragment
fn fs(in: ObjectOut) -> @location(0) vec4<f32> {
    var color = in.color;
    if in.edge_on > 0.0 {
        let e = in.edge_dist;
        let d = min(min(e.x, e.y), min(e.z, e.w));
        let rim = min(EDGE_FT, 0.3 * min(e.x + e.y, e.z + e.w));
        let line = 1.0 - smoothstep(0.0, rim * 0.35, d);
        let band = smoothstep(rim * 0.25, rim * 0.5, d) * (1.0 - smoothstep(rim * 0.6, rim, d));
        var k = mix(1.0, 0.5, line) * (1.0 + 0.14 * band);
        // Sides lighter up toward their head, as if lit from above.
        if in.edge_on > 0.75 {
            k *= mix(0.8, 1.06, clamp(e.z / max(e.z + e.w, 0.001), 0.0, 1.0));
        }
        color *= k;
    }
    let normal = normalize(in.normal);
    let shaded = to_srgb(lit(color, normal) + placed_on(in, color, normal));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

@fragment
fn fs_pictured(in: ObjectOut) -> @location(0) vec4<f32> {
    let seen = textureSample(picture, picture_sampler, in.uv);
    if seen.a < CUTOFF {
        discard;
    }
    let normal = normalize(in.normal);
    let shaded = to_srgb(lit(seen.rgb * in.color, normal) + placed_on(in, seen.rgb * in.color, normal));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}

// An overlay's image, tiled over a piece: its uvs count copies of it, v up as the old client has
// them, and each copy is a little lighter or darker by its jitter, carried in `edge_on`. Where the
// image is clear, a faint white or black film lightens or darkens what's under it.
@fragment
fn fs_overlay(in: ObjectOut) -> @location(0) vec4<f32> {
    var seen = textureSample(picture, picture_sampler, vec2<f32>(in.uv.x, -in.uv.y));
    let shade = in.edge_on * (fract(sin(dot(floor(in.uv), vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5);
    var rgb = seen.rgb * (1.0 + shade);
    let film = abs(shade) * (1.0 - seen.a);
    let alpha = seen.a + film;
    if alpha <= 0.0 {
        discard;
    }
    rgb = (rgb * seen.a + step(0.0, shade) * film) / alpha;
    let normal = normalize(in.normal);
    let shaded = to_srgb(lit(rgb * in.color, normal) + placed_on(in, rgb * in.color, normal));
    return vec4<f32>(fogged(shaded, in.at), alpha);
}
