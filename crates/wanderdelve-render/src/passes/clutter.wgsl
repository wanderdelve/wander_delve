// Ground clutter (clutter/, passes/clutter.rs): each shape drawn once for each piece, scaled,
// turned and stood where it grows, in its colour, lit as the ground is, with the placed lights'
// light on the ground where it grows, and fogged. From FADE_FROM
// of the radius out each piece goes at its own distance, fading in over FADE_IN_FT nearer than
// that; those left get fainter and a little smaller further off, fainter drawn as fewer of a
// piece's pixels by a fixed noise over the screen. Each tile's pieces fade in the same way over
// APPEAR_S where the tile's first drawn. Fronds wear the leaflets picture, cut out
// where it's clear.

const RADIUS_FT: f32 = 240.0;
const FADE_FROM: f32 = 0.55;
const FADE_IN_FT: f32 = 20.0;
// How much smaller a piece is at the radius, and how much fainter.
const SHRINK: f32 = 0.3;
const FAINTER: f32 = 0.5;
const APPEAR_S: f32 = 0.6;

@group(1) @binding(0) var frond: texture_2d<f32>;
@group(1) @binding(1) var frond_sampler: sampler;

struct ClutterIn {
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Where on the frond picture, or below 0 for shapes that don't wear it.
    @location(2) uv: vec2<f32>,
    // Each piece's: where it stands, its size, its turn, its colour and its own number.
    @location(3) foot: vec3<f32>,
    @location(4) scale: f32,
    @location(5) turn: vec4<f32>,
    @location(6) color: vec3<f32>,
    @location(7) own: f32,
    // When its tile was first drawn, seconds on the frame's clock.
    @location(8) born: f32,
}

struct ClutterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) shown: f32,
    // The placed lights' light on the ground where it grows.
    @location(5) placed: vec3<f32>,
}

// `p` turned by quaternion `q`.
fn turned(q: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, p);
    return p + q.w * t + cross(q.xyz, t);
}

@vertex
fn vs(in: ClutterIn) -> ClutterOut {
    let d = distance(in.foot.xz, frame.camera.xz);
    let start = RADIUS_FT * FADE_FROM;
    let out_by = clamp((d - start) / (RADIUS_FT - start), 0.0, 1.0);
    let goes = mix(start, RADIUS_FT, in.own);
    let fade_in = clamp((goes - d) / FADE_IN_FT, 0.0, 1.0);
    let size = in.scale * select(0.0, 1.0, fade_in > 0.0) * (1.0 - SHRINK * out_by);
    let at = in.foot + turned(in.turn, in.at * size);
    var out: ClutterOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = in.color;
    out.normal = turned(in.turn, in.normal);
    out.uv = in.uv;
    let appeared = clamp((frame.drift.z - in.born) / APPEAR_S, 0.0, 1.0);
    out.shown = appeared * fade_in * (1.0 - FAINTER * out_by);
    out.placed = ground_placed_light(in.foot);
    return out;
}

@fragment
fn fs(in: ClutterOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if in.shown < 1.0 && fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715)))) > in.shown {
        discard;
    }
    var color = in.color;
    // Sampled everywhere, so its mip level's worked out the same across a piece.
    let leaf = textureSample(frond, frond_sampler, vec2<f32>(in.uv.x, 1.0 - in.uv.y));
    if in.uv.x >= 0.0 {
        if leaf.a < 0.5 {
            discard;
        }
        color *= leaf.rgb;
    }
    // Seen from behind, a face is lit from its back.
    var normal = normalize(in.normal);
    if !front {
        normal = -normal;
    }
    let shaded = to_srgb(lit(color, normal) + color * in.placed);
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}
