// Objects' pieces that lie on the surface beneath each copy (objects/build.rs's ground_mesh). A
// ground piece is drawn as that surface, which the copy carries (passes/objects.rs's Copy::under),
// read from the copies shown as a table of words: on the ground its baked images
// (passes/ground_bake.rs), read at the piece's own place as the ground reads them; on a slab, its
// picture or colour; in a cave, its theme's floor colour. It keeps its shape and is lit by its own
// faces, easing to the surface's slope over its foot so there's no seam where it meets it. A mark
// lies on the surface, its colour full in its middle and fading out into the surface toward its
// outline, broken by noise. In a cave, both are lit and textured as its floor is (caves.wgsl). A blended piece keeps
// its colour but fades out near its foot, drawn see-through over the surface and any marks on
// it, so it rises out of whatever's there, its tiled images fading with it. All lie along the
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
// The ground's textures, as caves.wgsl reads them for a cave's floor (passes/ground_paint.rs):
// each look's layer, repeats a foot and whether it has one.
@group(3) @binding(0) var paint_textures: texture_2d_array<f32>;
@group(3) @binding(1) var paint_looks: texture_2d<f32>;
@group(3) @binding(2) var paint_repeat: sampler;

// A cave floor's light, as caves.wgsl has it: the light on cave rock, linear, and on what faces
// down and up; walked rock's lightening; the dark it fades into, sRGB, over what feet; and how
// its floor's texture is laid.
const CAVE_LIGHT = vec3<f32>(0.0976, 0.1095, 0.1683);
const CAVE_SHADE = vec2<f32>(0.5, 1.2);
const CAVE_WORN: f32 = 1.2;
const CAVE_FOG = vec3<f32>(0.0471, 0.0510, 0.0706);
const CAVE_FOG_FT = vec2<f32>(20.0, 160.0);
const CAVE_CLOSER: f32 = 1.6;
const CAVE_FINER: f32 = 5.3;
const CAVE_FINE_FT = vec2<f32>(10.0, 45.0);
const CAVE_FINE_SHARE: f32 = 0.5;
const CAVE_CONTRAST: f32 = 0.65;

const COPY_WORDS: u32 = 37u;
// Where a copy's surface beneath starts among its words: its colour, linear, and what it is, then
// how it rises east and south.
const UNDER_AT: u32 = 26u;
const SLOPE_AT: u32 = 30u;
// Where its floor's picture is: its layer, -1 for none, the feet it spans, and where it starts.
const FLOOR_AT: u32 = 32u;
// How far the surface's bumps rise over its plane round the foot, which marks lie over.
const ROUGH_AT: u32 = 36u;
// What's beneath, as passes/objects.rs's Under says.
const UNDER_OWN: f32 = 0.0;
const UNDER_GROUND: f32 = 1.0;
const UNDER_CAVE: f32 = 3.0;
// What a mark's corners carry in edge_on (objects/build.rs's MARK).
const MARK: f32 = 2.0;
// How far over the surface a ground piece's faces take to ease from the surface's slope to their
// own, feet.
const EASE_FT: f32 = 0.5;
// How far a mark lies over the surface, feet.
const MARK_LIFT_FT: f32 = 0.02;

struct GroundOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    // Its colour, and how much it shines by itself.
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    // A mark's strength at the corner, and whether it's a mark.
    @location(3) strength: f32,
    @location(4) @interpolate(flat) mark: f32,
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
    // How high over its foot a blended piece fades into the surface.
    @location(13) @interpolate(flat) blend: f32,
    // A blended piece's corner's way in from its face's edges, and whether its face is edged.
    @location(14) edge: vec4<f32>,
    @location(15) @interpolate(flat) edge_on: f32,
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
    let mark = in.edge_on;
    var local = leaned(in.at * in.scale, in.turn);
    if mark >= MARK {
        local.y = MARK_LIFT_FT * (1.0 + in.edge_dist.y) + copy_words[base + ROUGH_AT];
    }
    // Lying along the surface: each corner as high over it as it's over the copy's foot.
    let off = local.xz;
    let surface = dot(slope, off);
    let at = in.foot + vec3<f32>(local.x, local.y + surface, local.z);
    var out: GroundOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = vec4<f32>(in.color.rgb * in.tint, in.color.w);
    var normal = leaned(in.normal, in.turn);
    // Leaned with the surface, its up taken along the slope.
    let up = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    normal = normalize(normal + vec3<f32>(up.x, 0.0, up.z) * normal.y);
    out.normal = normal;
    out.strength = in.edge_dist.x;
    out.mark = mark;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, at, in.foot, 1.0);
    out.placed = light.light;
    out.way = light.way;
    out.fades = fades(in.foot, in.reach);
    out.own = in.own;
    out.under = under;
    out.slope = slope;
    out.rise = local.y;
    out.floor = floor;
    out.blend = in.uv.x;
    out.edge = in.edge_dist;
    out.edge_on = select(in.edge_on, 0.0, mark >= MARK);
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

// Value noise over feet, 0 to 1.
fn ground_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = fract(sin(dot(i, vec2<f32>(127.1, 311.7))) * 43758.5453);
    let b = fract(sin(dot(i + vec2<f32>(1.0, 0.0), vec2<f32>(127.1, 311.7))) * 43758.5453);
    let c = fract(sin(dot(i + vec2<f32>(0.0, 1.0), vec2<f32>(127.1, 311.7))) * 43758.5453);
    let d = fract(sin(dot(i + vec2<f32>(1.0, 1.0), vec2<f32>(127.1, 311.7))) * 43758.5453);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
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
        return in.color.rgb;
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

// `albedo` lit, and shining by the piece's glow, then fogged.
fn shaded(albedo: vec3<f32>, normal: vec3<f32>, in: GroundOut) -> vec3<f32> {
    let color = to_srgb(glowing(albedo, normal, in.color.w, in.placed, in.way));
    return fogged_glowing(color, in.at, in.color.w);
}

// How look `id`'s texture shades a cave's floor at p, laid from above as caves.wgsl's stone_shade
// lays it, 1 its average; ft from the camera. Plain where its texture isn't there.
fn cave_floor_shade(id: f32, p: vec2<f32>, ft: f32) -> f32 {
    if id < -0.5 {
        return 1.0;
    }
    let place = textureLoad(paint_looks, vec2<u32>(u32(id + 0.5), 0u), 0);
    if place.z < 0.5 {
        return 1.0;
    }
    let layer = i32(place.x + 0.5);
    let s = place.y * CAVE_CLOSER;
    let average = max(brightness_of(textureSampleLevel(paint_textures, paint_repeat, vec2<f32>(0.5), layer, 16.0).rgb), 0.01);
    let q = p * s;
    let broad = brightness_of(textureSampleGrad(paint_textures, paint_repeat, q, layer, dpdx(q), dpdy(q)).rgb);
    var shade = broad / average;
    let near = (1.0 - smoothstep(CAVE_FINE_FT.x, CAVE_FINE_FT.y, ft)) * CAVE_FINE_SHARE;
    if near > 0.0 {
        let f = q * CAVE_FINER;
        let fine = brightness_of(textureSampleGrad(paint_textures, paint_repeat, f, layer, dpdx(f), dpdy(f)).rgb);
        shade *= mix(1.0, fine / average, near);
    }
    return pow(shade, CAVE_CONTRAST);
}

fn brightness_of(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// `own`, sRGB, on a cave's floor turned to `normal`, worn and textured as the floor is and lit as
// caves.wgsl lights it: by the caves' even light and the placed lights, fading into the dark.
fn cave_shaded(own_srgb: vec3<f32>, normal: vec3<f32>, in: GroundOut) -> vec3<f32> {
    let ft = distance(in.at, frame.camera.xyz);
    let texture = cave_floor_shade(in.floor.y, in.at.xz, ft);
    let own = own_srgb * CAVE_WORN;
    let matte = 1.0 - in.color.w;
    var color = CAVE_LIGHT * own * texture * mix(CAVE_SHADE.x, CAVE_SHADE.y, normal.y * 0.5 + 0.5);
    color += in.placed * pow(own, vec3<f32>(2.2)) * texture;
    // What glows shines by itself, and takes that much less light.
    color = color * matte + to_linear(own_srgb) * in.color.w;
    return mix(to_srgb(color), CAVE_FOG, smoothstep(CAVE_FOG_FT.x, CAVE_FOG_FT.y, ft));
}

// A ground piece, the surface's colour lit by its own faces, which ease into the surface's up
// toward its foot.
fn drawn_ground(in: GroundOut) -> vec4<f32> {
    let normal = normalize(mix(surface_up(in), normalize(in.normal), smoothstep(0.0, EASE_FT, in.rise)));
    if in.under.w == UNDER_CAVE {
        return vec4<f32>(cave_shaded(in.under.rgb, normal, in), 1.0);
    }
    return vec4<f32>(shaded(surface_color(in), normal, in), 1.0);
}

// A mark, its own colour lit as the surface is, as see-through as it's weak, broken up by noise
// toward its outline.
fn drawn_mark(in: GroundOut) -> vec4<f32> {
    let grain = ground_noise(in.at.xz * 1.7) * 0.6 + ground_noise(in.at.xz * 5.3) * 0.4;
    let strength = smoothstep(0.15, 0.85, in.strength + (grain - 0.5) * 0.7);
    if in.under.w == UNDER_CAVE {
        return vec4<f32>(cave_shaded(to_srgb(in.color.rgb), surface_up(in), in), strength);
    }
    return vec4<f32>(shaded(in.color.rgb, surface_up(in), in), strength);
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

@fragment
fn fs_mark(in: GroundOut) -> @location(0) vec4<f32> {
    return drawn_mark(in);
}

@fragment
fn fs_mark_fading(in: GroundOut) -> Faded {
    let left = samples_of(in.fades.x, in.clip.xy, in.own);
    return Faded(drawn_mark(in), left & ~samples_of(in.fades.y, in.clip.xy, in.own));
}

// How much of a piece fading into the surface over `height` feet shows `rise` feet over it, at
// `p`: none at its foot, all past its height, through a ragged line.
fn blend_shown(rise: f32, height: f32, p: vec2<f32>) -> f32 {
    let grain = ground_noise(p * 2.3) * 0.6 + ground_noise(p * 6.1) * 0.4;
    return smoothstep(0.0, 1.0, rise / max(height, 0.01) + (grain - 0.5) * 0.8);
}

// A piece fading into the surface near its foot: its own colour, its faces edged, lit by its own
// faces, which ease into the surface's up toward its foot, and as see-through as it's near.
fn drawn_blend(in: GroundOut) -> vec4<f32> {
    let up = smoothstep(0.0, max(in.blend, 0.01), in.rise);
    let normal = normalize(mix(surface_up(in), normalize(in.normal), up));
    let color = in.color.rgb * edge_paint(in.edge, in.edge_on);
    return vec4<f32>(shaded(color, normal, in), blend_shown(in.rise, in.blend, in.at.xz));
}

@fragment
fn fs_blend(in: GroundOut) -> @location(0) vec4<f32> {
    return drawn_blend(in);
}

@fragment
fn fs_blend_fading(in: GroundOut) -> Faded {
    let left = samples_of(in.fades.x, in.clip.xy, in.own);
    return Faded(drawn_blend(in), left & ~samples_of(in.fades.y, in.clip.xy, in.own));
}

// An image tiled over a piece fading into the surface, standing as objects.wgsl's overlays do,
// carrying how far over its foot each corner is and how high its piece fades, in edge_dist.
@vertex
fn vs_blended_overlay(in: ObjectIn, @builtin(instance_index) copy: u32) -> ObjectOut {
    var out = standing(in, copy);
    out.edge_dist = vec4<f32>(leaned(in.at * in.scale, in.turn).y, in.edge_dist.x, 0.0, 0.0);
    return out;
}

// The image, fading with its piece.
fn drawn_blended_overlay(in: ObjectOut) -> vec4<f32> {
    let seen = drawn_overlay(in);
    return vec4<f32>(seen.rgb, seen.a * blend_shown(in.edge_dist.x, in.edge_dist.y, in.at.xz));
}

@fragment
fn fs_blended_overlay(in: ObjectOut) -> @location(0) vec4<f32> {
    return drawn_blended_overlay(in);
}

@fragment
fn fs_blended_overlay_fading(in: ObjectOut) -> Faded {
    return faded(in, drawn_blended_overlay(in));
}
