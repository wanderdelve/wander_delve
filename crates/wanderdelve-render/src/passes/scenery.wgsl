// The scenery round a dungeon: a round grid about its middle, its rings wider apart the farther
// out, its height worked out here for each scenery. Flat under the dungeon's structures and a
// little below their foot, rising past them.

// How many rings and how many parts round each, and how far out the last is, ft.
const RINGS: u32 = 96u;
const ROUND: u32 = 256u;
const FAR_FT: f32 = 24000.0;
// The trees drawn at most, and the sides round each.
const TREES: u32 = 12000u;
const TREE_SIDES: u32 = 7u;
// The faces each side of a tree has: a pine's two, a round tree's two a band of its crown.
const TREE_FACES: u32 = 8u;
// The scenery's colour where the fog's thickest, as a share of the sky's, and how far past it the
// rest of the way to the sky is mostly faded, as the skyline's.
const DARK = vec3<f32>(0.5, 0.55, 0.5);
const FADE_FT = 15000.0;

// The sceneries, as `Scenery` numbers them.
const PLAIN: u32 = 0u;
const MOUNTAINS: u32 = 1u;
const PINE_MOUNTAINS: u32 = 2u;
const DEEP_FOREST: u32 = 3u;
const TINY_ISLAND: u32 = 4u;
const SPACE_ROCK: u32 = 5u;
// How far under the foot of the structures the island's sea lies.
const SEA_BELOW_FT: f32 = 3.0;
const SEA = vec3<f32>(0.1804, 0.3765, 0.5490);

struct Scenery {
    // x, z of its middle; how far the structures reach from it; the foot of the lowest.
    place: vec4<f32>,
    // x which scenery, as `Scenery` numbers them.
    kind: vec4<u32>,
}

@group(1) @binding(0) var<uniform> scenery: Scenery;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    // 1 for the island's sea, drawn as a second layer of the grid.
    @location(1) @interpolate(flat) sea: u32,
}

// How far out ring `i` is: the first ones under the structures, then wider and wider apart.
fn ring_ft(i: u32) -> f32 {
    let inner = max(scenery.place.z, 16.0);
    let u = f32(i) / f32(RINGS);
    return select(inner * 2.0 * pow(FAR_FT / (inner * 2.0), (u - 0.125) / 0.875), inner * 2.0 * u / 0.125, u < 0.125);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Smooth noise, -1 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 2.0 - 1.0;
}

// Rolling: noise at a few scales, -1 to 1.
fn rolling(p: vec2<f32>) -> f32 {
    var total = 0.0;
    var weight = 0.5;
    var q = p;
    for (var k = 0; k < 4; k++) {
        total += noise(q) * weight;
        q = q * 2.03 + vec2<f32>(17.0, 31.0);
        weight *= 0.5;
    }
    return total;
}

// Ridged: sharp crests and wide valleys, 0 to 1.
fn ridged(p: vec2<f32>) -> f32 {
    var total = 0.0;
    var weight = 0.55;
    var q = p;
    for (var k = 0; k < 5; k++) {
        let r = 1.0 - abs(noise(q));
        total += r * r * weight;
        q = q * 2.1 + vec2<f32>(41.0, 7.0);
        weight *= 0.5;
    }
    return total;
}

// How far it's risen at `out` ft from the middle, from flat round the structures to all of it.
fn risen(out: f32, start: f32, over: f32) -> f32 {
    return smoothstep(start, start + over, out);
}

// Its height at (x, z), `out` ft from the middle.
fn height(x: f32, z: f32, out: f32) -> f32 {
    let foot = scenery.place.w - 0.5;
    let inner = max(scenery.place.z, 16.0);
    let p = vec2<f32>(x, z);
    switch scenery.kind.x {
        case MOUNTAINS: {
            let rise = risen(out, inner + 600.0, 4500.0);
            return foot + rise * (ridged(p / 2600.0) * 2400.0 + rolling(p / 700.0) * 140.0);
        }
        case PINE_MOUNTAINS: {
            let rise = risen(out, inner + 500.0, 4000.0);
            return foot + rise * (ridged(p / 2300.0) * 1900.0 + rolling(p / 600.0) * 120.0);
        }
        case DEEP_FOREST: {
            let rise = risen(out, inner + 120.0, 700.0);
            return foot + rise * (rolling(p / 900.0) * 220.0 + 110.0);
        }
        case TINY_ISLAND: {
            // Its grass round the structures, a beach down into the sea, then the deep.
            let shore = inner + 60.0 + rolling(p / 90.0) * 25.0;
            let beach = smoothstep(shore, shore + 90.0, out) * 9.0;
            let deep = smoothstep(shore + 90.0, shore + 500.0, out) * 60.0;
            return foot - beach - deep;
        }
        default: { return foot; }
    }
}

// How wide the space rock's top is, round the structures.
fn rock_ft() -> f32 {
    return max(scenery.place.z, 16.0) + 35.0;
}

// The space rock's grid: its first rings across its flat top, and the rest down its jagged underside
// to a point far under it.
fn rock_at(ring: u32, angle: f32) -> vec3<f32> {
    let top = rock_ft();
    let foot = scenery.place.w - 0.5;
    let u = f32(ring) / f32(RINGS);
    let round = vec2<f32>(cos(angle), sin(angle));
    let middle = scenery.place.xy;
    if u <= 0.3 {
        let out = top * u / 0.3;
        return vec3<f32>(middle.x + round.x * out, foot, middle.y + round.y * out);
    }
    let t = (u - 0.3) / 0.7;
    let rough = noise(round * 3.0 + vec2<f32>(t * 4.0, 0.0)) * 0.3 + noise(round * 9.0 + t * 11.0) * 0.12;
    let out = top * (1.0 - pow(t, 0.75)) * (1.0 + rough);
    let down = top * 1.7 * pow(t, 0.8) * (0.85 + 0.3 * noise(round * 5.0 + 2.0)) + 3.0 * smoothstep(0.0, 0.05, t);
    return vec3<f32>(middle.x + round.x * out, foot - down, middle.y + round.y * out);
}

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) layer: u32) -> Out {
    let corners = array<vec2<u32>, 6>(
        vec2<u32>(0u, 0u), vec2<u32>(1u, 0u), vec2<u32>(0u, 1u),
        vec2<u32>(0u, 1u), vec2<u32>(1u, 0u), vec2<u32>(1u, 1u),
    );
    let quad = v / 6u;
    let c = corners[v % 6u];
    let ring = quad / ROUND + c.x;
    let part = (quad % ROUND + c.y) % ROUND;
    let angle = f32(part) / f32(ROUND) * 6.2831853;
    let out_ft = ring_ft(ring);
    let x = scenery.place.x + cos(angle) * out_ft;
    let z = scenery.place.y + sin(angle) * out_ft;
    var at = vec3<f32>(x, height(x, z, out_ft), z);
    if layer == 1u {
        at.y = scenery.place.w - SEA_BELOW_FT;
    } else if scenery.kind.x == SPACE_ROCK {
        at = rock_at(ring, angle);
    }
    var o: Out;
    o.clip = frame.view_projection * vec4<f32>(at, 1.0);
    o.at = at;
    o.sea = layer;
    return o;
}

const GRASS = vec3<f32>(0.42, 0.47, 0.30);
const DARK_GRASS = vec3<f32>(0.30, 0.38, 0.22);
const ROCK = vec3<f32>(0.47, 0.45, 0.42);
const SNOW = vec3<f32>(0.90, 0.92, 0.95);
const SAND = vec3<f32>(0.80, 0.74, 0.56);
const EARTH = vec3<f32>(0.55, 0.46, 0.35);
const DARK_ROCK = vec3<f32>(0.46, 0.43, 0.42);

// Its colour, sRGB, at `at`, its face turned `up` from level, 1 flat.
fn color(at: vec3<f32>, up: f32) -> vec3<f32> {
    let above = at.y - scenery.place.w;
    switch scenery.kind.x {
        case MOUNTAINS, PINE_MOUNTAINS: {
            let green = select(GRASS, DARK_GRASS, scenery.kind.x == PINE_MOUNTAINS);
            let steep = 1.0 - smoothstep(0.72, 0.86, up);
            let high = smoothstep(500.0, 1100.0, above);
            var c = mix(green, ROCK, max(steep, high));
            let snow = smoothstep(1300.0, 1600.0, above) * smoothstep(0.55, 0.75, up);
            return mix(c, SNOW, snow);
        }
        case DEEP_FOREST: { return DARK_GRASS; }
        case TINY_ISLAND: {
            return mix(GRASS, SAND, smoothstep(-0.8, -2.0, above));
        }
        case SPACE_ROCK: {
            let under = smoothstep(-1.0, -4.0, above);
            let deep = smoothstep(0.0, -rock_ft() * 1.5, above);
            return mix(GRASS, mix(EARTH, DARK_ROCK, deep), under);
        }
        default: { return GRASS; }
    }
}

// `color`, sRGB, at `at`, fogged as the ground is near and faded on into the sky past the fog, as
// the skyline is, so far peaks still show.
fn distant(color: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let toward = at - frame.camera.xyz;
    let near = fogged(color, at);
    let past = max(length(toward.xz) - frame.fog.y, 0.0);
    if past <= 0.0 || frame.fog.z == 0.0 {
        return near;
    }
    let sky = sky_color(normalize(toward));
    let haze = 1.0 - exp(-past / FADE_FT);
    return mix(near, sky, haze * (1.0 - frame.fog.z));
}

// A face's way out toward the camera, worked out from how its place changes across the screen.
fn face(at: vec3<f32>) -> vec3<f32> {
    var normal = normalize(cross(dpdx(at), dpdy(at)));
    if dot(normal, frame.camera.xyz - at) < 0.0 {
        normal = -normal;
    }
    return normal;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    // Faceted, each face lit by which way it looks.
    if in.sea == 1u {
        let shaded = to_srgb(lit(to_linear(SEA), vec3<f32>(0.0, 1.0, 0.0)));
        return vec4<f32>(distant(shaded, in.at), 1.0);
    }
    let normal = face(in.at);
    let shaded = to_srgb(lit(to_linear(color(in.at, normal.y)), normal));
    return vec4<f32>(distant(shaded, in.at), 1.0);
}

// Trees: pines up the lower slopes of the pine mountains, round trees thick over the forest's
// hills. Each instance is one, put by a hash where it can stand, or nowhere.
struct TreeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) shade: f32,
}

@vertex
fn vs_trees(@builtin(vertex_index) v: u32, @builtin(instance_index) t: u32) -> TreeOut {
    var o: TreeOut;
    o.clip = vec4<f32>(0.0, 0.0, -2.0, 1.0);
    o.at = vec3<f32>(0.0);
    o.shade = 0.0;
    let pines = scenery.kind.x == PINE_MOUNTAINS;
    if !pines && scenery.kind.x != DEEP_FOREST {
        return o;
    }
    let inner = max(scenery.place.z, 16.0);
    // Where: round the middle, thicker near, out to where they'd be specks.
    let seed = vec2<f32>(f32(t) * 0.618, f32(t) * 1.414);
    let reach = select(3000.0, 6000.0, pines);
    let start = inner + select(140.0, 160.0, pines);
    let out_ft = start + (reach - start) * pow(hash(seed), 1.6);
    let angle = hash(seed + vec2<f32>(5.3, 1.7)) * 6.2831853;
    let x = scenery.place.x + cos(angle) * out_ft;
    let z = scenery.place.y + sin(angle) * out_ft;
    let ground = height(x, z, out_ft);
    let above = ground - scenery.place.w;
    // Pines keep below the rock and off the steep.
    let slope = abs(height(x + 20.0, z, out_ft) - ground) + abs(height(x, z + 20.0, out_ft) - ground);
    if pines && (above > 700.0 + 200.0 * hash(seed + 3.0) || slope > 22.0) {
        return o;
    }
    let size = 0.7 + 0.6 * hash(seed + vec2<f32>(9.1, 2.2));
    let tall = select(34.0, 50.0, pines) * size;
    let wide = select(12.0, 10.0, pines) * size;
    // Each side's faces: a pine's cone from a ring to its tip, closed under; a round tree's
    // crown from its foot up through three rings to its top.
    let side = v / (TREE_FACES * 3u);
    let face = (v / 3u) % TREE_FACES;
    let k = v % 3u;
    let turn = hash(seed + 7.0) * 6.2831853;
    let a0 = turn + f32(side) / f32(TREE_SIDES) * 6.2831853;
    let a1 = turn + f32(side + 1u) / f32(TREE_SIDES) * 6.2831853;
    var corners: array<vec3<f32>, 3>;
    if pines {
        if face >= 2u {
            return o;
        }
        let r0 = vec3<f32>(cos(a0) * wide, 0.15 * tall, sin(a0) * wide);
        let r1 = vec3<f32>(cos(a1) * wide, 0.15 * tall, sin(a1) * wide);
        let tip = vec3<f32>(0.0, tall, 0.0);
        let under = vec3<f32>(0.0, 0.15 * tall, 0.0);
        if face == 0u {
            corners = array<vec3<f32>, 3>(r0, r1, tip);
        } else {
            corners = array<vec3<f32>, 3>(r1, r0, under);
        }
    } else {
        // Rings up the crown: their heights and how wide, as shares of the tree's.
        let ys = array<f32, 5>(0.22, 0.35, 0.6, 0.85, 1.0);
        let rs = array<f32, 5>(0.0, 0.75, 1.0, 0.7, 0.0);
        let lo = face / 2u;
        let hi = lo + 1u;
        let l0 = vec3<f32>(cos(a0) * wide * rs[lo], ys[lo] * tall, sin(a0) * wide * rs[lo]);
        let l1 = vec3<f32>(cos(a1) * wide * rs[lo], ys[lo] * tall, sin(a1) * wide * rs[lo]);
        let h0 = vec3<f32>(cos(a0) * wide * rs[hi], ys[hi] * tall, sin(a0) * wide * rs[hi]);
        let h1 = vec3<f32>(cos(a1) * wide * rs[hi], ys[hi] * tall, sin(a1) * wide * rs[hi]);
        if face % 2u == 0u {
            corners = array<vec3<f32>, 3>(l0, l1, h0);
        } else {
            corners = array<vec3<f32>, 3>(l1, h1, h0);
        }
    }
    let local = corners[k];
    let at = vec3<f32>(x, ground - 2.0, z) + local;
    o.clip = frame.view_projection * vec4<f32>(at, 1.0);
    o.at = at;
    o.shade = 0.85 + 0.3 * hash(seed + 11.0);
    return o;
}

const PINE = vec3<f32>(0.13, 0.24, 0.15);
const LEAVES = vec3<f32>(0.20, 0.32, 0.14);

@fragment
fn fs_trees(in: TreeOut) -> @location(0) vec4<f32> {
    var normal = normalize(cross(dpdx(in.at), dpdy(in.at)));
    if dot(normal, frame.camera.xyz - in.at) < 0.0 {
        normal = -normal;
    }
    let green = select(LEAVES, PINE, scenery.kind.x == PINE_MOUNTAINS) * in.shade;
    let shaded = to_srgb(lit(to_linear(green), normal));
    return vec4<f32>(distant(shaded, in.at), 1.0);
}
