// Placed objects (objects/, passes/objects.rs): each kind's mesh drawn once for each copy, turned
// about up, scaled and stood where it's placed, its colours times its tint, each flat face painted
// as a board or block would be, a dark line round its edge and a lighter band inside it, lit as
// the ground is and fogged. A copy fades away over the end of its reach from the camera, so it
// doesn't pop, and a lo-fi rendition fades in over the FADE_FT before its start: those are drawn
// by entry points of their own (`fs_fading` and the like), which leave out some of each pixel's
// samples (fades.wgsl), so the rest, nearly all of them, cost nothing more. Barked tubes and
// leaf cards wear their picture, times their colours, its see-through parts cut away. The placed
// lights' light in the air (frame.wgsl's air_placed_light) is taken at each corner; in a cave,
// the light through its air, never dimmed by the day. A corner whose colour is picked from ranges
// (`ranges`) gets it from its copy's own number and its palette colour, so a copy's pieces of one
// colour agree and the copy's the same every time it's drawn.

// How far in from a face's edge its paint reaches, at most.
const EDGE_FT: f32 = 0.22;
// What's see-through on a picture: below this opacity.
const CUTOFF: f32 = 0.5;

@group(1) @binding(0) var picture: texture_2d<f32>;
// The copies shown, as ground_pieces.wgsl reads them, for the slope beneath each.
@group(3) @binding(3) var<storage, read> lying_words: array<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

// A range of colours: hue in degrees, wrapping, saturation and lightness 0 to 1.
struct Range {
    hue: vec2<f32>,
    sat: vec2<f32>,
    light: vec2<f32>,
}

@group(2) @binding(0) var<storage, read> ranges: array<Range>;

struct ObjectIn {
    @location(0) at: vec3<f32>,
    // Its colour, and how much it shines by itself, 0 to 1.
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    @location(8) edge_dist: vec4<f32>,
    @location(9) edge_on: f32,
    @location(10) uv: vec2<f32>,
    // Its palette colour, and where its ranges start in `ranges` and how many, 0 for none.
    @location(14) swatch: vec3<u32>,
    // Each copy's: where its foot stands, its turn (its yaw about up, tilt and spin), its tint, its scale, and how far
    // from the camera it's drawn: from where (if more than 0), and where it fades away.
    @location(3) foot: vec3<f32>,
    @location(4) turn: vec3<f32>,
    @location(5) tint: vec3<f32>,
    @location(6) scale: f32,
    @location(7) reach: vec3<f32>,
    // For one in a cave, the light through its air by channel, and the way it comes from with
    // how far over the foot that's taken, 0 for one out of caves.
    @location(11) cave_a: vec4<f32>,
    @location(12) cave_b: vec4<f32>,
    @location(13) cave_way: vec4<f32>,
    // Its own number.
    @location(15) own: u32,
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
    // How much is left of its copy, and how much is held back, and the copy's own number.
    @location(8) @interpolate(flat) fades: vec2<f32>,
    @location(9) @interpolate(flat) own: u32,
    // How much it shines by itself.
    @location(10) glow: f32,
}

// A well-mixed hash of a number (PCG's).
fn mixed(n: u32) -> u32 {
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn share(n: u32) -> f32 {
    return f32(n >> 8u) / 16777216.0;
}

// An sRGB colour from hue in turns, saturation and lightness, as CSS's hsl() makes it.
fn from_hsl(h: f32, s: f32, l: f32) -> vec3<f32> {
    let k = fract(vec3<f32>(0.0, 8.0, 4.0) / 12.0 + h) * 12.0;
    let a = s * min(l, 1.0 - l);
    return l - a * clamp(min(k - 3.0, 9.0 - k), vec3<f32>(-1.0), vec3<f32>(1.0));
}

// The linear colour copy `own` picks for palette colour `swatch.x` from its ranges: one of them,
// then a hue, saturation and lightness inside it.
fn picked(swatch: vec3<u32>, own: u32) -> vec3<f32> {
    let roll = mixed(own ^ mixed(swatch.x + 1u));
    let range = ranges[swatch.y + roll % swatch.z];
    var hue = range.hue;
    if hue.y < hue.x {
        hue.y += 360.0;
    }
    let h = mix(hue.x, hue.y, share(mixed(roll + 1u))) / 360.0;
    let s = mix(range.sat.x, range.sat.y, share(mixed(roll + 2u)));
    let l = mix(range.light.x, range.light.y, share(mixed(roll + 3u)));
    return to_linear(from_hsl(h, s, l));
}

@vertex
fn vs(in: ObjectIn, @builtin(instance_index) copy: u32) -> ObjectOut {
    return standing(in, copy);
}

// Copy `copy`'s corner `in`, standing where it's placed.
fn standing(in: ObjectIn, copy: u32) -> ObjectOut {
    // Standing along the surface beneath, as its ground pieces lie, each corner as high over it
    // as it's over the copy's foot, so what rests on the surface or on a ground piece follows a
    // slope and stays upright. Level for a copy of a kind with no ground pieces.
    let base = copy * COPY_WORDS + SLOPE_AT;
    let slope = vec2<f32>(lying_words[base], lying_words[base + 1u]);
    let local = leaned(in.at * in.scale, in.turn);
    let at = in.foot + local + vec3<f32>(0.0, dot(slope, local.xz), 0.0);
    var out: ObjectOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    var color = in.color.rgb;
    if in.swatch.z > 0u {
        color *= picked(in.swatch, in.own);
    }
    out.color = color * in.tint;
    out.glow = in.color.w;
    out.normal = leaned(in.normal, in.turn);
    out.edge_dist = in.edge_dist;
    out.edge_on = in.edge_on;
    out.uv = in.uv;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, at, in.foot, 1.0);
    out.placed = light.light;
    out.way = light.way;
    out.fades = fades(in.foot, in.reach);
    out.own = in.own;
    return out;
}

// `color` on a face turned to `normal`, lit by the sun and sky and the placed lights, as sRGB,
// and shining by its glow, which takes that much less light, as flowing.wgsl has it.
fn lit_object(in: ObjectOut, color: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return to_srgb(glowing(color, normal, in.glow, in.placed, in.way));
}

// `color`, linear, on a face turned to `normal`, lit by the sun and sky and the placed lights'
// `placed` from `way`, and shining by `glow` of itself whatever the light.
fn glowing(color: vec3<f32>, normal: vec3<f32>, glow: f32, placed: vec3<f32>, way: vec3<f32>) -> vec3<f32> {
    let matte = color * (1.0 - glow);
    return lit(matte, normal) + matte * placed * air_facing(way, normal) + color * glow;
}

// How a face's paint shades it at a point `e` in from its edges, left, right, foot and head, the
// face edged as `on` says: 1 a side, 0.5 a top or bottom, 0 not.
fn edge_paint(e: vec4<f32>, on: f32) -> f32 {
    if on <= 0.0 {
        return 1.0;
    }
    let d = min(min(e.x, e.y), min(e.z, e.w));
    let rim = min(EDGE_FT, 0.3 * min(e.x + e.y, e.z + e.w));
    let line = 1.0 - smoothstep(0.0, rim * 0.35, d);
    let band = smoothstep(rim * 0.25, rim * 0.5, d) * (1.0 - smoothstep(rim * 0.6, rim, d));
    var k = mix(1.0, 0.5, line) * (1.0 + 0.14 * band);
    // Sides lighter up toward their head, as if lit from above.
    if on > 0.75 {
        k *= mix(0.8, 1.06, clamp(e.z / max(e.z + e.w, 0.001), 0.0, 1.0));
    }
    return k;
}

fn drawn(in: ObjectOut) -> vec4<f32> {
    let color = in.color * edge_paint(in.edge_dist, in.edge_on);
    let normal = normalize(in.normal);
    let shaded = lit_object(in, color, normal);
    return vec4<f32>(fogged_glowing(shaded, in.at, in.glow), 1.0);
}

fn drawn_pictured(in: ObjectOut) -> vec4<f32> {
    let seen = textureSample(picture, picture_sampler, in.uv);
    if seen.a < CUTOFF {
        discard;
    }
    let normal = normalize(in.normal);
    let shaded = lit_object(in, seen.rgb * in.color, normal);
    return vec4<f32>(fogged_glowing(shaded, in.at, in.glow), 1.0);
}

// An overlay's image, tiled over a piece: its uvs count copies of it, v up as the old client has
// them, and each copy is a little lighter or darker by its jitter, carried in `edge_on`. Where the
// image is clear, a faint white or black film lightens or darkens what's under it.
fn drawn_overlay(in: ObjectOut) -> vec4<f32> {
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
    let shaded = lit_object(in, rgb * in.color, normal);
    return vec4<f32>(fogged_glowing(shaded, in.at, in.glow), alpha);
}

@fragment
fn fs(in: ObjectOut) -> @location(0) vec4<f32> {
    return drawn(in);
}

@fragment
fn fs_pictured(in: ObjectOut) -> @location(0) vec4<f32> {
    return drawn_pictured(in);
}

@fragment
fn fs_overlay(in: ObjectOut) -> @location(0) vec4<f32> {
    return drawn_overlay(in);
}

struct Faded {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) samples: u32,
}

// The samples a fading copy has: as many as are left of it, less those held back, which are just
// the ones its other rendition has.
fn faded(in: ObjectOut, color: vec4<f32>) -> Faded {
    let left = samples_of(in.fades.x, in.clip.xy, in.own);
    return Faded(color, left & ~samples_of(in.fades.y, in.clip.xy, in.own));
}

@fragment
fn fs_fading(in: ObjectOut) -> Faded {
    return faded(in, drawn(in));
}

@fragment
fn fs_pictured_fading(in: ObjectOut) -> Faded {
    return faded(in, drawn_pictured(in));
}

@fragment
fn fs_overlay_fading(in: ObjectOut) -> Faded {
    return faded(in, drawn_overlay(in));
}
