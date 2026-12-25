// Objects' ground pieces (objects/build.rs's ground_mesh): drawn as the surface beneath each copy, which the copy carries (passes/objects.rs's Copy::under), read from the copies shown as
// a table of words. On the ground that's its baked images (passes/ground_bake.rs), read at the
// piece's own place as the ground reads them, so the piece carries on the ground's look; on a
// floor, the floor's colour. A ground piece keeps its shape and is lit by its own faces, easing to
// the surface's slope over its foot so there's no seam where it meets it. It lies along the
// surface's slope at the copy's foot.

// Baked ground, as ground.wgsl has it.
const BAKED_LEVELS: u32 = 5u;
const BAKED_BLOCK_FT: f32 = 16.0;
const BAKED_BLOCKS: f32 = 8.0;
const BAKED_REACH_FT: f32 = 55.75;

struct Baked {
    has: array<vec4<u32>, 5>,
    on: vec4<f32>,
}

@group(1) @binding(0) var baked_ground: texture_2d_array<f32>;
@group(1) @binding(1) var baked_wrapped: sampler;
@group(1) @binding(2) var<uniform> baked: Baked;
// The copies shown, COPY_WORDS words each, as passes/objects.rs's Copy lays them out.
@group(1) @binding(3) var<storage, read> copy_words: array<f32>;
// The floors' pictures, a layer each.
@group(1) @binding(4) var floors: texture_2d_array<f32>;

const COPY_WORDS: u32 = 36u;
// Where a copy's surface beneath starts among its words: its colour, linear, and what it is, then
// how it rises east and south.
const UNDER_AT: u32 = 26u;
const SLOPE_AT: u32 = 30u;
// Where its floor's picture is: its layer, -1 for none, the feet it spans, and where it starts.
const FLOOR_AT: u32 = 32u;
// What's beneath, as passes/objects.rs's Under says.
const UNDER_OWN: f32 = 0.0;
const UNDER_GROUND: f32 = 1.0;
// How far over the surface a ground piece's faces take to ease from the surface's slope to their
// own, feet.
const EASE_FT: f32 = 0.5;

struct GroundOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(5) placed: vec3<f32>,
    @location(6) way: vec3<f32>,
    @location(7) @interpolate(flat) fades: vec2<f32>,
    @location(8) @interpolate(flat) own: u32,
    // The surface's colour and what it is, and its slope east and south.
    @location(9) @interpolate(flat) under: vec4<f32>,
    @location(10) @interpolate(flat) slope: vec2<f32>,
    // How far over the surface the corner is.
    @location(11) rise: f32,
    @location(12) @interpolate(flat) floor: vec4<f32>,
}

@vertex
fn vs_ground(in: ObjectIn, @builtin(instance_index) copy: u32) -> GroundOut {
    let base = copy * COPY_WORDS;
    let under = vec4<f32>(
        copy_words[base + UNDER_AT],
        copy_words[base + UNDER_AT + 1u],
        copy_words[base + UNDER_AT + 2u],
        copy_words[base + UNDER_AT + 3u],
    );
    let slope = vec2<f32>(copy_words[base + SLOPE_AT], copy_words[base + SLOPE_AT + 1u]);
    let floor = vec4<f32>(
        copy_words[base + FLOOR_AT],
        copy_words[base + FLOOR_AT + 1u],
        copy_words[base + FLOOR_AT + 2u],
        copy_words[base + FLOOR_AT + 3u],
    );
    let local = leaned(in.at * in.scale, in.turn);
    // Lying along the surface: each corner as high over it as it's over the copy's foot.
    let off = local.xz;
    let surface = dot(slope, off);
    let at = in.foot + vec3<f32>(local.x, local.y + surface, local.z);
    var out: GroundOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = in.color * in.tint;
    var normal = leaned(in.normal, in.turn);
    // Leaned with the surface, its up taken along the slope.
    let up = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    normal = normalize(normal + vec3<f32>(up.x, 0.0, up.z) * normal.y);
    out.normal = normal;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, at, in.foot, 1.0);
    out.placed = light.light;
    out.way = light.way;
    out.fades = fades(in.foot, in.reach);
    out.own = in.own;
    out.under = under;
    out.slope = slope;
    out.rise = local.y;
    out.floor = floor;
    return out;
}

// Whether image `level` has the block p is in.
fn has_baked(level: u32, p: vec2<f32>) -> bool {
    let block = vec2<i32>(floor(p / (BAKED_BLOCK_FT * f32(1u << level))));
    let n = u32((block.x & 7) + (block.y & 7) * 8);
    return (baked.has[level][n / 32u] & (1u << (n % 32u))) != 0u;
}

fn baked_level(level: u32, p: vec2<f32>) -> vec3<f32> {
    let uv = fract(p / (BAKED_BLOCK_FT * BAKED_BLOCKS * f32(1u << level)));
    return textureSampleLevel(baked_ground, baked_wrapped, uv, level, 0.0).rgb;
}

// The baked ground's colour at p, linear, as ground.wgsl's baked_color picks the image; or
// `far` where none has it yet.
fn baked_color(far: vec3<f32>, p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let long = max(dot(dx, dx), dot(dy, dy));
    let wide = min(dot(dx, dx), dot(dy, dy));
    let pixel = sqrt(sqrt(max(long * wide, long * long / 256.0)));
    let off = abs(p - frame.camera.xz);
    let reach = log2(max(max(off.x, off.y), 1.0) / BAKED_REACH_FT) + 1.0;
    let most = f32(BAKED_LEVELS - 1u);
    let level = clamp(max(log2(max(pixel, 1e-4) * 8.0), reach), 0.0, most);
    var low = u32(level);
    while low < BAKED_LEVELS && !has_baked(low, p) {
        low++;
    }
    if low >= BAKED_LEVELS {
        return far;
    }
    let color = baked_level(low, p);
    let t = level - f32(low);
    if t <= 0.0 || !has_baked(min(low + 1u, BAKED_LEVELS - 1u), p) {
        return color;
    }
    return mix(color, baked_level(min(low + 1u, BAKED_LEVELS - 1u), p), t);
}

// The surface's own colour, linear, where a ground piece is: the baked ground, or a floor's
// picture laid as its top lays it, or else the colour its copy carries.
fn surface_color(in: GroundOut) -> vec3<f32> {
    let dx = dpdx(in.at.xz);
    let dy = dpdy(in.at.xz);
    let feet = max(in.floor.y, 0.01);
    let uv = (in.at.xz - in.floor.zw) / feet;
    let layer = i32(max(in.floor.x, 0.0));
    let pictured = textureSampleGrad(floors, baked_wrapped, uv, layer, dx / feet, dy / feet).rgb;
    let from_baked = baked_color(in.under.rgb, in.at.xz, dx, dy);
    if in.under.w == UNDER_OWN {
        return in.color;
    }
    if in.under.w == UNDER_GROUND {
        return select(in.under.rgb, from_baked, baked.on.x > 0.5);
    }
    return select(in.under.rgb, pictured, in.floor.x >= 0.0);
}

// The surface's up where the piece is, leaned along its slope.
fn surface_up(in: GroundOut) -> vec3<f32> {
    return normalize(vec3<f32>(-in.slope.x, 1.0, -in.slope.y));
}

fn shaded(albedo: vec3<f32>, normal: vec3<f32>, in: GroundOut) -> vec3<f32> {
    let color = to_srgb(lit(albedo, normal) + albedo * in.placed * air_facing(in.way, normal));
    return fogged(color, in.at);
}

// A ground piece, the surface's colour lit by its own faces, which ease into the surface's up
// toward its foot.
fn drawn_ground(in: GroundOut) -> vec4<f32> {
    let normal = normalize(mix(surface_up(in), normalize(in.normal), smoothstep(0.0, EASE_FT, in.rise)));
    return vec4<f32>(shaded(surface_color(in), normal, in), 1.0);
}

@fragment
fn fs_ground(in: GroundOut) -> @location(0) vec4<f32> {
    return drawn_ground(in);
}

@fragment
fn fs_ground_fading(in: GroundOut) -> Faded {
    let left = samples_of(in.fades.x, in.clip.xy, in.own);
    return Faded(drawn_ground(in), left & ~samples_of(in.fades.y, in.clip.xy, in.own));
}
