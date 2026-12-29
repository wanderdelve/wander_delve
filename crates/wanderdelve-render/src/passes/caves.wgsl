// Caves' rock (ground/caves.rs), as the old client's create/caveMaterial.js draws it. Caves are lit
// evenly from everywhere, a little darker than the night sky lights the surface, so what faces up
// is a little lighter than what faces down. Each theme gives the stone its own grain, made from
// noise over continent feet: a height that shades the colour and tilts the way the rock seems to
// face. Over it goes one of the ground's textures for its walls and roof and another for its floors
// (passes/ground_paint.rs), shading the theme's colour, laid from above and from both sides and
// blended by which way the rock faces, so it's never stretched. Jagged rock is drawn flat across each face, so it breaks into facets; smooth rock has a wet
// sheen at glancing angles. Rock a character can walk on is worn: lighter, its grain half gone.
// Near a mouth's lip the rock takes on the ground's colour and the day's light. Caves fade into
// the dark with distance instead of into the sky. Inside a mouth, what lies along the ground is
// drawn as the ground.

// What cave rock's colours are lit by, the light on what faces down and up, and the dark it fades
// into over what feet, are the cave's atmosphere's, in the frame (frame.cave_light, cave_air and
// cave_fog).
// The grain walkable rock keeps; the cosines either side of 50 degrees, 1.5 apart.
const WORN_GRAIN: f32 = 0.5;
const WORN_EDGE = vec2<f32>(0.6225, 0.6626);
// Where a theme's variation isn't there: worn rock's light, and its texture's contrast.
const WORN_LIGHT: f32 = 1.2;
// The day's light on rock at a mouth's lip, and on what faces down and up.
const DAY_LIGHT: f32 = 0.85;
const DAY_SHADE = vec2<f32>(0.55, 1.0);

// A texture's repeats are this much closer than on the ground, as rock's seen from nearer. Up close
// it's laid again, finer, fading out over these feet.
const CLOSER: f32 = 1.6;
const FINER: f32 = 5.3;
const FINE_FT = vec2<f32>(10.0, 45.0);
const FINE_SHARE: f32 = 0.5;
// How strongly a texture's light and dark show, as a power, where a theme says nothing.
const CONTRAST: f32 = 0.65;
// How level rock is, its normal's y, where its floor's texture starts and is all there is.
const FLOOR_FROM = vec2<f32>(0.5, 0.8);
// How squarely a face has to face a side for its texture to be laid from there, none and all of it.
const FACING = vec2<f32>(0.25, 0.55);

@group(1) @binding(0) var paint_textures: texture_2d_array<f32>;
// Each look's texture: its layer, repeats a foot and whether it has one; then its tint.
@group(1) @binding(1) var paint_looks: texture_2d<f32>;
@group(1) @binding(2) var paint_repeat: sampler;
// Each theme's rock variation, a row each (ground/caves.rs's VariationRow), and the mask veins
// are drawn from (ground/cave_veins.rs): how far from a coarse vein in red and a fine one in green.
@group(2) @binding(0) var variations: texture_2d<f32>;
@group(2) @binding(1) var vein_mask: texture_2d<f32>;
@group(2) @binding(2) var vein_repeat: sampler;
// The decals' pictures (ground/cave_decals.rs), a layer each.
@group(2) @binding(3) var decal_pictures: texture_2d_array<f32>;
// How many coarse cells the mask has on a side, and how far from an edge, a share of a cell, its
// most is.
const VEIN_CELLS: f32 = 6.0;
const VEIN_REACH: f32 = 0.5;

// How much of rock whose normal's y is `y` is a floor and a ceiling, the rest being wall: the
// floor's texture and look start where FLOOR_FROM says, and the ceiling's as far the other way.
fn faced(y: f32) -> vec2<f32> {
    return vec2<f32>(smoothstep(FLOOR_FROM.x, FLOOR_FROM.y, y), smoothstep(FLOOR_FROM.x, FLOOR_FROM.y, -y));
}

// A theme's rock variation: strata, streaks and patches, each a colour (sRGB 0 to 1) and how much
// of it there is; strata's spacing, patches' size, its contrast and its sheen; and its wear.
struct Vary {
    strata: vec4<f32>,
    streaks: vec4<f32>,
    patches: vec4<f32>,
    sizes: vec4<f32>,
    wear: f32,
    // Veins' colour and strength; their size, width, fine veins' strength and glow's share; and
    // the glow's colour, linear.
    veins: vec4<f32>,
    vein_sizes: vec4<f32>,
    glow: vec3<f32>,
}

// The variation of rows `ids`, a theme's on its walls, floors and ceilings, blended by how much of
// the rock is floor and ceiling in `f`.
fn vary_faced(ids: vec3<f32>, theme: f32, f: vec2<f32>) -> Vary {
    let wall = vary_of(ids.x, theme);
    if all(ids == vec3<f32>(ids.x)) {
        return wall;
    }
    var v = wall;
    if f.x > 0.0 {
        v = vary_mix(v, vary_of(ids.y, theme), f.x);
    }
    if f.y > 0.0 {
        v = vary_mix(v, vary_of(ids.z, theme), f.y);
    }
    return v;
}

// Variation a, `t` of the way to b, each part blended.
fn vary_mix(a: Vary, b: Vary, t: f32) -> Vary {
    return Vary(
        mix(a.strata, b.strata, t),
        mix(a.streaks, b.streaks, t),
        mix(a.patches, b.patches, t),
        mix(a.sizes, b.sizes, t),
        mix(a.wear, b.wear, t),
        mix(a.veins, b.veins, t),
        mix(a.vein_sizes, b.vein_sizes, t),
        mix(a.glow, b.glow, t),
    );
}

// Row `id`'s variation, or none, as smooth grain has a sheen and the rest don't, for -1.
fn vary_of(id: f32, theme: f32) -> Vary {
    if id < -0.5 {
        let sheen = select(0.0, 1.0, abs(theme - 1.0) < 0.5);
        let none = vec4<f32>(0.0);
        return Vary(none, none, none, vec4<f32>(6.0, 8.0, CONTRAST, sheen), WORN_LIGHT, none, none, vec3<f32>(0.0));
    }
    let row = u32(id + 0.5);
    return Vary(
        vary_at(0u, row),
        vary_at(1u, row),
        vary_at(2u, row),
        vary_at(3u, row),
        vary_at(4u, row).x,
        vary_at(5u, row),
        vary_at(6u, row),
        vary_at(7u, row).rgb,
    );
}

// How much of a vein there is at p, 0 to 1, laid from the planes w weighs as textures are, dx and
// dy the pixel's steps; and in y how near it is, for the glow round it. The mask's cells are
// even, so they're wandered by noise, and each vein swells, thins and pinches out along its way,
// as real ones do.
fn veins_at(v: Vary, p: vec3<f32>, w: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> vec2<f32> {
    let s = 1.0 / (v.vein_sizes.x * VEIN_CELLS);
    let k = 1.5 / v.vein_sizes.x;
    let wander = vec3<f32>(cave_noise(p * k), cave_noise(p * k + 17.0), cave_noise(p * k + 31.0)) - 0.5;
    let q = (p + wander * v.vein_sizes.x * 0.45) * s;
    var d = vec2<f32>(0.0);
    if w.y > 0.01 {
        d += textureSampleGrad(vein_mask, vein_repeat, q.xz, dx.xz * s, dy.xz * s).rg * w.y;
    }
    if w.x > 0.01 {
        d += textureSampleGrad(vein_mask, vein_repeat, q.zy, dx.zy * s, dy.zy * s).rg * w.x;
    }
    if w.z > 0.01 {
        d += textureSampleGrad(vein_mask, vein_repeat, q.xy, dx.xy * s, dy.xy * s).rg * w.z;
    }
    let swell = cave_noise(p * k * 2.0);
    let width = v.vein_sizes.y / VEIN_REACH * (0.35 + 1.3 * swell);
    let soft = 0.04;
    let coarse = (1.0 - smoothstep(width, width + soft, d.x)) * smoothstep(0.12, 0.3, swell);
    let thin = v.vein_sizes.y / VEIN_REACH * 0.5;
    let fine_there = smoothstep(0.45, 0.6, cave_noise(p * k * 3.0 + 7.0));
    let fine = (1.0 - smoothstep(thin, thin + soft, d.y)) * v.vein_sizes.z * fine_there;
    let near = 1.0 - smoothstep(width, width * 5.0 + 0.05, d.x);
    return vec2<f32>(max(coarse, fine), near);
}

// Rock of colour `own` as variation `v` marks it: its colour with veins drawn in; what its glowing
// veins shine, their colour times how much, and how much; and how they warm the rock round them.
struct Marked {
    rock: vec3<f32>,
    shine: vec4<f32>,
    halo: vec3<f32>,
}

fn marked(own: vec3<f32>, v: Vary, p: vec3<f32>, n: vec3<f32>, w: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> Marked {
    var rock = varied(own, v, p, n);
    var vein = vec2<f32>(0.0);
    if v.veins.w > 0.0 {
        vein = veins_at(v, p, w, dx, dy);
        rock = mix(rock, v.veins.rgb, v.veins.w * vein.x);
    }
    let share = v.vein_sizes.w;
    let shine = share * vein.x;
    return Marked(rock, vec4<f32>(v.glow * shine, shine), v.glow * share * 0.2 * vein.y * (1.0 - vein.x));
}

fn vary_at(x: u32, row: u32) -> vec4<f32> {
    return textureLoad(variations, vec2<u32>(x, row), 0);
}

// Rock's own colour, sRGB 0 to 1, varied by its theme at p, n its normal: strata in level bands
// that wander and thin; streaks running down its walls; patches in blotches.
fn varied(own: vec3<f32>, v: Vary, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var c = own;
    if v.strata.w > 0.0 {
        let wander = 3.0 * cave_noise(p * 0.04);
        let band = cave_noise(vec3<f32>(p.x * 0.015, (p.y + wander) / v.sizes.x, p.z * 0.015));
        c = mix(c, v.strata.rgb, v.strata.w * smoothstep(0.45, 0.6, band));
    }
    if v.streaks.w > 0.0 {
        let wall = 1.0 - smoothstep(0.35, 0.75, abs(n.y));
        let streak = cave_noise(vec3<f32>(p.x * 0.4, p.y * 0.04, p.z * 0.4));
        let runs = smoothstep(0.5, 0.7, streak) * smoothstep(0.2, 0.5, cave_noise(p * 0.08));
        c = mix(c, v.streaks.rgb, v.streaks.w * wall * runs);
    }
    if v.patches.w > 0.0 {
        let blot = 0.7 * cave_noise(p / v.sizes.y) + 0.3 * cave_noise(p * 3.1 / v.sizes.y);
        let edge = 0.5 + (0.5 - v.patches.w) * 0.5;
        c = mix(c, v.patches.rgb, smoothstep(edge - 0.05, edge + 0.05, blot));
    }
    return c;
}

struct CaveIn {
    @location(0) at: vec3<f32>,
    @location(1) theme: f32,
    @location(2) normal: vec3<f32>,
    @location(3) day: f32,
    @location(4) color: vec3<f32>,
    @location(5) ground: f32,
    @location(6) ground_color: vec3<f32>,
    // The placed lights' amounts by channel (lighting/caves.rs).
    @location(7) light_a: vec4<f32>,
    @location(8) light_b: vec4<f32>,
    // The looks whose textures its theme's walls, floors and ceilings have, or -1.
    @location(9) looks: vec3<f32>,
    // Its theme's rock variations' rows on its walls, floors and ceilings, or -1.
    @location(10) vary: vec3<f32>,
    // The region's looks and variations it blends into, each a look and a row packed together
    // (other_looks, other_vary), and how far it's blended into them.
    @location(11) other: vec3<f32>,
    @location(12) mix: f32,
}

// How a look and a variation's row are packed into one number (ground/caves.rs's OTHER_STEP).
const OTHER_STEP: f32 = 512.0;

fn other_looks(other: vec3<f32>) -> vec3<f32> {
    return floor(other / OTHER_STEP + 0.001) - 1.0;
}

fn other_vary(other: vec3<f32>) -> vec3<f32> {
    return other - (other_looks(other) + 1.0) * OTHER_STEP - 1.0;
}

struct CaveOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) theme: f32,
    @location(2) normal: vec3<f32>,
    @location(3) day: f32,
    @location(4) color: vec3<f32>,
    @location(5) ground: f32,
    @location(6) ground_color: vec3<f32>,
    // The placed lights' light on it, linear, never dimmed by the day.
    @location(7) lamp: vec3<f32>,
    // Where it is from the camera. Which way a face points is worked out from this: far out on a
    // continent, places are too coarse to tell two pixels apart up close.
    @location(8) from_camera: vec3<f32>,
    @location(9) @interpolate(flat) looks: vec3<f32>,
    @location(10) @interpolate(flat) vary: vec3<f32>,
    @location(11) @interpolate(flat) other: vec3<f32>,
    @location(12) mix: f32,
}

@vertex
fn vs(in: CaveIn) -> CaveOut {
    return cave_out(in);
}

fn cave_out(in: CaveIn) -> CaveOut {
    var out: CaveOut;
    out.clip = frame.view_projection * vec4<f32>(in.at, 1.0);
    out.at = in.at;
    out.from_camera = in.at - frame.camera.xyz;
    out.theme = in.theme;
    out.normal = in.normal;
    out.day = in.day;
    out.color = in.color;
    out.ground = in.ground;
    out.ground_color = in.ground_color;
    out.looks = in.looks;
    out.vary = in.vary;
    out.other = in.other;
    out.mix = in.mix;
    out.lamp = placed_light(in.light_a, in.light_b, in.at, 1.0);
    return out;
}

fn cave_hash(q: vec3<f32>) -> f32 {
    var p = fract(q * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

fn cave_noise(x: vec3<f32>) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(
            mix(cave_hash(i), cave_hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
            mix(cave_hash(i + vec3<f32>(0.0, 1.0, 0.0)), cave_hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x),
            f.y,
        ),
        mix(
            mix(cave_hash(i + vec3<f32>(0.0, 0.0, 1.0)), cave_hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
            mix(cave_hash(i + vec3<f32>(0.0, 1.0, 1.0)), cave_hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x),
            f.y,
        ),
        f.z,
    );
}

fn cave_fbm(q: vec3<f32>) -> f32 {
    var p = q;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i++) {
        sum += amp * cave_noise(p);
        p *= 2.03;
        amp *= 0.5;
    }
    return sum / 0.9375;
}

// How far the blend between a mouth's rock and the ground round it strays at p: about -0.7 to 0.7.
fn lip_noise(p: vec3<f32>) -> f32 {
    return (0.65 * cave_noise(p * 0.45) + 0.35 * cave_noise(p * 1.3) - 0.5) * 1.4;
}

// The stone's height at p, about 0 to 1, and how strongly it tilts the surface.
fn cave_stone(p: vec3<f32>, theme: f32) -> vec2<f32> {
    if theme < 0.5 {
        // Jagged: rough grain over the facets.
        return vec2<f32>(cave_fbm(p * 1.1), 0.5);
    }
    if theme < 1.5 {
        // Smooth: broad swells, barely any grain.
        return vec2<f32>(0.75 * cave_fbm(p * 0.12) + 0.25 * cave_noise(p * 0.6), 0.5);
    }
    if theme < 2.5 {
        // Carved: slanting chisel strokes over fine grain.
        let strokes = cave_noise(vec3<f32>(p.x * 0.7 + p.y * 2.2, p.y * 0.25, p.z * 0.7 + p.y * 2.2));
        return vec2<f32>(0.55 * strokes + 0.45 * cave_fbm(p * 1.6), 0.45);
    }
    // Mined: level gouges from picks.
    let gouges = cave_noise(vec3<f32>(p.x * 0.45, p.y * 2.4, p.z * 0.45));
    return vec2<f32>(0.6 * gouges + 0.4 * cave_fbm(p * 0.9), 1.0);
}

// The normal n tilted by the stone's height h at p, by how the height changes across the surface.
fn cave_bump(n: vec3<f32>, p: vec3<f32>, theme: f32, h: f32, strength: f32) -> vec3<f32> {
    let e = 0.05;
    let grad = vec3<f32>(
        cave_stone(p + vec3<f32>(e, 0.0, 0.0), theme).x - h,
        cave_stone(p + vec3<f32>(0.0, e, 0.0), theme).x - h,
        cave_stone(p + vec3<f32>(0.0, 0.0, e), theme).x - h,
    ) / e;
    return normalize(n - (grad - dot(grad, n) * n) * strength);
}

fn brightness(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Layer `layer`'s brightness, and its height in y, at p laid from the planes w weighs; dx and dy the
// pixel's steps. All of it is in repeats.
fn laid_stone(layer: i32, p: vec3<f32>, w: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> vec2<f32> {
    var sum = vec4<f32>(0.0);
    if w.y > 0.01 {
        sum += textureSampleGrad(paint_textures, paint_repeat, p.xz, layer, dx.xz, dy.xz) * w.y;
    }
    if w.x > 0.01 {
        sum += textureSampleGrad(paint_textures, paint_repeat, p.zy, layer, dx.zy, dy.zy) * w.x;
    }
    if w.z > 0.01 {
        sum += textureSampleGrad(paint_textures, paint_repeat, p.xy, layer, dx.xy, dy.xy) * w.z;
    }
    return vec2<f32>(brightness(sum.rgb), sum.a);
}

// How look `id`'s texture shades rock at p, 1 its average, and its height there in y; ft from the
// camera. Plain where its texture isn't there.
fn stone_shade(id: f32, p: vec3<f32>, w: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, ft: f32, contrast: f32) -> vec2<f32> {
    if id < -0.5 {
        return vec2<f32>(1.0, 0.5);
    }
    let place = textureLoad(paint_looks, vec2<u32>(u32(id + 0.5), 0u), 0);
    if place.z < 0.5 {
        return vec2<f32>(1.0, 0.5);
    }
    let layer = i32(place.x + 0.5);
    let s = place.y * CLOSER;
    // Its smallest level is its average.
    let average = max(brightness(textureSampleLevel(paint_textures, paint_repeat, vec2<f32>(0.5), layer, 16.0).rgb), 0.01);
    let broad = laid_stone(layer, p * s, w, dx * s, dy * s);
    let near = (1.0 - smoothstep(FINE_FT.x, FINE_FT.y, ft)) * FINE_SHARE;
    var shade = broad.x / average;
    if near > 0.0 {
        let fine = laid_stone(layer, p * s * FINER, w, dx * s * FINER, dy * s * FINER);
        shade *= mix(1.0, fine.x / average, near);
    }
    return vec2<f32>(pow(shade, contrast), broad.y);
}

@fragment
fn fs(in: CaveOut) -> @location(0) vec4<f32> {
    return rock_shaded(in, vec4<f32>(0.0, 0.0, 0.0, -1.0), vec4<f32>(0.0));
}

// The rock's colour at in, sRGB, and its alpha: 1, or where a decal's picture `over` is laid on it
// (w 0 or more), its picture's colour in place of the rock's, shaded as the rock is, its alpha the
// picture's, and shining by itself `glow.w` of the way to glow's colour, linear.
fn rock_shaded(in: CaveOut, over: vec4<f32>, glow: vec4<f32>) -> vec4<f32> {
    let decal = over.w >= 0.0;
    let alpha = select(1.0, over.w, decal);
    let facet_raw = normalize(cross(dpdx(in.from_camera), dpdy(in.from_camera)));
    let smooth_n = normalize(in.normal);
    let facet = select(facet_raw, -facet_raw, dot(facet_raw, smooth_n) < 0.0);
    let ft = length(in.from_camera);
    let dx = dpdx(in.from_camera);
    let dy = dpdy(in.from_camera);
    // A wall's normals are rounded upward at its foot, where laying its texture from above would
    // stretch it, so nothing's laid from a side its own face is edge on to.
    let facing = smoothstep(vec3<f32>(FACING.x), vec3<f32>(FACING.y), abs(facet));
    var w = pow(abs(smooth_n), vec3<f32>(4.0)) * facing + pow(abs(facet), vec3<f32>(8.0)) * 0.01;
    w /= w.x + w.y + w.z;
    // How much of it is floor and ceiling, its looks blending into theirs.
    let f = faced(min(smooth_n.y, facet.y + 0.15));
    // Into a region, its variation and textures blend over its edge: each drawn whole, then
    // blended, as sizes blended would bunch their bands up into stripes.
    let blended = in.mix > 0.001;
    let own_v = vary_faced(in.vary, in.theme, f);
    var other_v = own_v;
    var v = own_v;
    if blended {
        other_v = vary_faced(other_vary(in.other), in.theme, f);
        v = vary_mix(own_v, other_v, in.mix);
    }
    let on_rock = stone_shade(in.looks.x, in.at, w, dx, dy, ft, v.sizes.z);
    let on_floor = stone_shade(in.looks.y, in.at, w, dx, dy, ft, v.sizes.z);
    var on_ceiling = on_rock;
    if f.y > 0.0 && in.looks.z != in.looks.x {
        on_ceiling = stone_shade(in.looks.z, in.at, w, dx, dy, ft, v.sizes.z);
    }
    if in.ground > 0.5 {
        // Along the ground in a mouth: drawn as the ground, lit by the day.
        let ground = select(in.color, pow(over.rgb, vec3<f32>(2.2)), decal);
        let shaded = to_srgb(mix(lit(ground * on_floor.x, smooth_n), glow.rgb * 1.6, glow.w));
        return vec4<f32>(fogged(shaded, in.at), alpha);
    }
    let stone = cave_stone(in.at, in.theme);
    let jagged = in.theme < 0.5;
    let base = select(smooth_n, facet, jagged);
    let worn = smoothstep(WORN_EDGE.x, WORN_EDGE.y, facet.y);
    // By a mouth's lip, the rock takes on the ground's colour, and its grain fades.
    let to_ground = clamp(in.day * (0.5 - lip_noise(in.at)), 0.0, 1.0);
    // Where floor meets wall, the higher of the two's textures shows first.
    let level = f.x;
    let floored = smoothstep(0.25, 0.75, level + (on_floor.y - on_rock.y) * level * (1.0 - level) * 2.0);
    var textured = mix(mix(on_rock.x, on_ceiling.x, f.y), on_floor.x, floored);
    let looks_b = other_looks(in.other);
    if blended && any(looks_b != in.looks) {
        let b_rock = stone_shade(looks_b.x, in.at, w, dx, dy, ft, v.sizes.z);
        let b_floor = stone_shade(looks_b.y, in.at, w, dx, dy, ft, v.sizes.z);
        var b_ceiling = b_rock;
        if f.y > 0.0 && looks_b.z != looks_b.x {
            b_ceiling = stone_shade(looks_b.z, in.at, w, dx, dy, ft, v.sizes.z);
        }
        let b_floored = smoothstep(0.25, 0.75, level + (b_floor.y - b_rock.y) * level * (1.0 - level) * 2.0);
        textured = mix(textured, mix(mix(b_rock.x, b_ceiling.x, f.y), b_floor.x, b_floored), in.mix);
    }
    let texture = mix(textured, 1.0, to_ground);
    var mark = marked(in.color, own_v, in.at, smooth_n, w, dx, dy);
    if blended {
        let theirs = marked(in.color, other_v, in.at, smooth_n, w, dx, dy);
        mark = Marked(
            mix(mark.rock, theirs.rock, in.mix),
            mix(mark.shine, theirs.shine, in.mix),
            mix(mark.halo, theirs.halo, in.mix),
        );
    }
    var rock = mark.rock;
    if decal {
        rock = over.rgb;
        mark.shine = vec4<f32>(0.0);
        mark.halo = vec3<f32>(0.0);
    }
    let own = mix(rock * mix(1.0, v.wear, worn), in.ground_color, to_ground);
    let grain_share = (1.0 - to_ground) * mix(1.0, WORN_GRAIN, worn);
    let n = cave_bump(base, in.at, in.theme, stone.x, stone.y * grain_share);
    let grain = (1.0 + 0.4 * (stone.x - 0.5) * grain_share) * texture;
    var color = frame.cave_light.rgb * own * grain * mix(frame.cave_air.x, frame.cave_air.y, n.y * 0.5 + 0.5);
    let sun = frame.sky_misc.x;
    let day_lit = pow(own, vec3<f32>(2.2)) * DAY_LIGHT * grain * mix(DAY_SHADE.x, DAY_SHADE.y, n.y * 0.5 + 0.5);
    color = mix(color, day_lit, in.day * sun);
    // The lip's lit by the day already, so the lights fade there.
    color += in.lamp * pow(own, vec3<f32>(2.2)) * grain * (1.0 - in.day * sun);
    if v.sizes.w > 0.0 {
        let to_eye = normalize(frame.camera.xyz - in.at);
        let glance = pow(1.0 - max(dot(n, to_eye), 0.0), 4.0);
        color += vec3<f32>(0.16, 0.18, 0.22) * glance * v.sizes.w;
    }
    // Glowing veins shine by themselves, and warm the rock just round them.
    color = color * (1.0 - mark.shine.w) + mark.shine.rgb * 1.6;
    color += mark.halo;
    color = mix(color, glow.rgb * 1.6, glow.w);
    let shown = mix(to_srgb(color), frame.cave_fog.rgb, smoothstep(frame.cave_air.z, frame.cave_air.w, ft));
    return vec4<f32>(shown, alpha);
}

struct DecalOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) theme: f32,
    @location(2) normal: vec3<f32>,
    @location(3) day: f32,
    @location(4) color: vec3<f32>,
    @location(5) ground: f32,
    @location(6) ground_color: vec3<f32>,
    @location(7) lamp: vec3<f32>,
    @location(8) from_camera: vec3<f32>,
    @location(9) @interpolate(flat) looks: vec3<f32>,
    @location(10) @interpolate(flat) vary: vec3<f32>,
    @location(11) @interpolate(flat) other: vec3<f32>,
    @location(12) mix: f32,
    // Where it is on its picture, its picture's layer and its glow's share; and its glow's colour.
    @location(13) picture: vec4<f32>,
    @location(14) @interpolate(flat) glow: vec4<f32>,
}

@vertex
fn vs_decal(in: CaveIn, @location(13) picture: vec4<f32>, @location(14) glow: vec4<f32>) -> DecalOut {
    let c = cave_out(in);
    return DecalOut(
        c.clip, c.at, c.theme, c.normal, c.day, c.color, c.ground, c.ground_color, c.lamp,
        c.from_camera, c.looks, c.vary, c.other, c.mix, picture, glow,
    );
}

// A decal: its picture laid on the rock, shaded as the rock is, its bright parts shining by
// themselves as its glow says.
@fragment
fn fs_decal(in: DecalOut) -> @location(0) vec4<f32> {
    var over = textureSample(decal_pictures, vein_repeat, in.picture.xy, i32(in.picture.z + 0.5));
    // It fades out by its box's edges, so nothing's cut off along a line.
    let uv = in.picture.xy;
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    over.a *= smoothstep(0.0, 0.12, edge);
    if over.a < 0.02 {
        discard;
    }
    let c = CaveOut(
        in.clip, in.at, in.theme, in.normal, in.day, in.color, in.ground, in.ground_color, in.lamp,
        in.from_camera, in.looks, in.vary, in.other, in.mix,
    );
    // The picture's sRGB, as the rock's colour is; what's bright in it is what shines.
    let srgb = to_srgb(over.rgb);
    let shines = in.picture.w * smoothstep(0.35, 0.8, brightness(srgb));
    return rock_shaded(c, vec4<f32>(srgb, over.a), vec4<f32>(in.glow.rgb, shines));
}

// Seen from in the rock round it, a cave's only its shape: the edges of its rock's faces, drawn
// over a faint fill that's thicker where its walls turn side on, both through one another.
const OUTLINE = vec3<f32>(0.72, 0.72, 0.72);
const OUTLINE_SHARE: f32 = 0.6;
const FILL = vec2<f32>(0.03, 0.22);

struct OutlineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // 1 at one corner of its triangle and 0 at the others, for each.
    @location(2) corner: vec3<f32>,
}

@vertex
fn vs_outline(in: CaveIn, @builtin(vertex_index) v: u32) -> OutlineOut {
    var out: OutlineOut;
    out.clip = frame.view_projection * vec4<f32>(in.at, 1.0);
    out.at = in.at;
    out.normal = in.normal;
    out.corner = vec3<f32>(vec3<u32>(v % 3u) == vec3<u32>(0u, 1u, 2u));
    return out;
}

@fragment
fn fs_outline(in: OutlineOut) -> @location(0) vec4<f32> {
    let width = fwidth(in.corner);
    let off = in.corner / max(width, vec3<f32>(1e-5));
    let line = 1.0 - clamp(min(off.x, min(off.y, off.z)) - 0.25, 0.0, 1.0);
    // Far off, where the faces are too small to tell apart, the lines fade into the fill.
    let small = clamp(max(width.x, max(width.y, width.z)) * 4.0 - 0.5, 0.0, 1.0);
    let toward = normalize(frame.camera.xyz - in.at);
    let edge_on = 1.0 - abs(dot(normalize(in.normal), toward));
    let fill = mix(FILL.x, FILL.y, edge_on * edge_on);
    return vec4<f32>(OUTLINE, max(fill, line * OUTLINE_SHARE * (1.0 - small)));
}
