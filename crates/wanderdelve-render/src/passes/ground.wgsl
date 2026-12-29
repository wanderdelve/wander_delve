// The ground: CDLOD nodes, each drawn from one grid of 8 × 8 quads, a node at level L spanning
// 2^L cells a quad. Each corner is raised to its height from its tile's layer of the heights
// array. Over the last part of its level's range, a corner slides onto the next level's grid, so
// where a node meets a coarser one their edges agree. Flat-shaded. Near, ground is smooth-shaded
// and shows its paint every 2 ft and a grain, as the old client's ground material draws it
// (render/groundMaterial.js): each look's texture times its tint, laid from the side too on steep
// faces, blended by the textures' heights; or a look's colour where its texture isn't there.
// Further off, each cell shows its colour.

@group(1) @binding(0) var heights: texture_2d_array<f32>;
@group(1) @binding(1) var colors: texture_2d_array<f32>;
// Each chunk's looks (x255, 255 none), then its patchy looks' shares 8 texels east.
@group(1) @binding(2) var paint_chunks: texture_2d_array<f32>;
// The weights of the looks over the base, every 2 ft.
@group(1) @binding(3) var paint_weights: texture_2d_array<f32>;
// A tiling noise: speckle in red, soft blotches in green, patches in blue.
@group(1) @binding(4) var noise: texture_2d<f32>;
// Each look's colour, sRGB.
@group(1) @binding(5) var looks: texture_2d<f32>;
@group(1) @binding(6) var clamped: sampler;
@group(1) @binding(7) var repeat: sampler;

struct Ground {
    // How far paint's drawn in detail, how far cliffs are drawn broken, and how far short of that
    // their breaks start easing away, in feet; then the dirt look's id, for packed earth.
    near: vec4<f32>,
    // The patch noise's value each share, in 63rds, of it is over.
    cuts: array<vec4<f32>, 16>,
    // Where structures leave the ground out: the mask's north-west corner and how far across it
    // is, 0 for none; then the shading left out, for finding what each costs (ground.rs's SHADING).
    holes: vec4<f32>,
}
@group(1) @binding(8) var<uniform> ground: Ground;
// Each cell broken cliff faces draw: its middle's height, and how far its corners are from its
// middle; less than nothing for the rest.
@group(1) @binding(9) var cliff_cells: texture_2d_array<f32>;
// Where structures stand, the ground's left out: over 0.5 there.
@group(1) @binding(10) var holes_mask: texture_2d<f32>;
// Paint's textures, a layer each, colour in RGB and height in alpha (passes/ground_paint.rs).
@group(2) @binding(0) var paint_textures: texture_2d_array<f32>;
// Each look's texture: its layer, repeats a foot and whether it has one; then its tint.
@group(2) @binding(1) var paint_looks: texture_2d<f32>;
// The mask looks' veins are drawn from (ground/cave_veins.rs), as cave themes' are: how far from a
// coarse vein in red and a fine one in green.
@group(2) @binding(7) var vein_mask: texture_2d<f32>;
const VEIN_CELLS: f32 = 6.0;
const VEIN_REACH: f32 = 0.5;
// How much brighter than its colour glowing ground shines.
const GLOW_GAIN: f32 = 1.6;

// Where each tile kept has its bins of roads and worn ground (ground/ways.rs): an entry a layer, its
// bins' place and whether it has any; then the bins, each its first line and how many.
@group(3) @binding(0) var<storage, read> way_bins: array<vec2<u32>>;
struct WayLine {
    // Where it runs from and to, in feet from the tile's corner.
    ends: vec4<f32>,
    // A road's: 0, half its width at each end, and its kind: 0 a footpath, 1 a trail, 2 a road. A
    // worn area's edge's: 1 and its surface's place, its fray, and which area it's of.
    about: vec4<f32>,
}
@group(3) @binding(1) var<storage, read> way_lines: array<WayLine>;
const BIN_FT: f32 = 32.0;
// How far past a way's edge its lines are binned (WAY_EDGE_FT in road_cells.rs): nothing of it shows
// further out.
const WAY_EDGE_FT = 3.0;
const BINS: u32 = 16u;

const CHUNK_FT: f32 = 64.0;
const CHUNKS: f32 = 8.0;
const CHUNK_SPOTS: f32 = 32.0;
const SPOTS_SIDE: f32 = 256.0;
// How far the grain's three layers stretch, in feet.
const GRAIN_FT = vec3<f32>(9.0, 48.0, 210.0);
// The patch noise's tile, so its patches are about 90 ft across.
const PATCH_NOISE_FT: f32 = 720.0;
// How much a look's height counts against its weight in a blend, and how soft the blend is. A look
// with no texture is a half high.
const HEIGHT_REACH: f32 = 0.6;
const HEIGHT_SOFT: f32 = 0.2;
// How much of the ground's grain shows over paint.
const PAINT_GRAIN: f32 = 0.35;
// Where faces start to turn to their sides for the grain, and where they all have, as cosines of
// 45° and 62° off flat.
const STEEP_FROM: f32 = 0.7071;
const STEEP_FULL: f32 = 0.4695;

const GRID: u32 = 8u;
const CELL_FT: f32 = 8.0;

struct In {
    @builtin(vertex_index) corner: u32,
    // The tile's corner in the world, and the node's in the tile, in feet.
    @location(0) origin: vec2<f32>,
    @location(1) local: vec2<f32>,
    // Where this level's morph starts and ends, in feet from the camera.
    @location(2) morph: vec2<f32>,
    @location(3) level: u32,
    @location(4) layer: u32,
}

struct Out {
    // Worked out to the same bits by the ground and the broken cliff faces, so no pixel falls between
    // them where they meet.
    @invariant @builtin(position) clip: vec4<f32>,
    // A pixel on a triangle's edge is shaded at its middle, which can be well past the edge: in the
    // next cell, or far off where the triangle's nearly edge-on. So these are taken at a spot it
    // covers (centroid), all but the one slopes are worked out from, which has to be evenly spaced.
    //
    // From the camera, so the faces' slopes are worked out finely far from the continent's middle.
    @location(0) from_camera: vec3<f32>,
    // Feet across the tile from its corner.
    @location(1) @interpolate(perspective, centroid) local: vec2<f32>,
    @location(2) @interpolate(flat) layer: u32,
    // The ground's smooth normal, as near ground's shaded.
    @location(3) @interpolate(perspective, centroid) normal: vec3<f32>,
    // Whether it's a broken cliff face, which no cell's left out of.
    @location(4) @interpolate(flat) cliff: u32,
    // From the camera too, at the spot covered.
    @location(5) @interpolate(perspective, centroid) covered: vec3<f32>,
}

// How much cell c of the tile whose corner is at `corner` is drawn broken: fully, easing to
// nothing as its farthest corner nears where the ground's corners start sliding, so they don't
// before it's left to the ground. 1 for a cell out of the tile or with no cliff, which don't count.
fn broken(c: vec2<i32>, layer: u32, corner: vec2<f32>) -> f32 {
    if any(c < vec2<i32>(0)) || any(c > vec2<i32>(63)) {
        return 1.0;
    }
    let reach = textureLoad(cliff_cells, c, layer, 0).rg;
    if reach.y < 0.0 {
        return 1.0;
    }
    return 1.0 - smoothstep(ground.near.y - ground.near.z, ground.near.y, farthest(c, reach, corner));
}

// How far the farthest corner of cell c, of this reach, is from the camera.
fn farthest(c: vec2<i32>, reach: vec2<f32>, corner: vec2<f32>) -> f32 {
    let middle = vec3<f32>(corner.x + (f32(c.x) + 0.5) * CELL_FT, reach.x, corner.y + (f32(c.y) + 0.5) * CELL_FT);
    return distance(middle, frame.camera.xyz) + reach.y;
}

// Whether cell c is drawn by broken faces: a cliff's, in the tile, near enough.
fn drawn_broken(c: vec2<i32>, layer: u32, corner: vec2<f32>) -> bool {
    if any(c < vec2<i32>(0)) || any(c > vec2<i32>(63)) {
        return false;
    }
    let reach = textureLoad(cliff_cells, c, layer, 0).g;
    // A cell a cave mouth reaches is always drawn by its pieces.
    if reach < -1.5 {
        return true;
    }
    return reach >= 0.0 && broken(c, layer, corner) > 0.0;
}

// Whether the ground leaves cell c out, for broken faces to draw. It does a little nearer than they
// start, so however each rounds how far off it is, one of them draws it: they're the same there.
const BOTH_FT: f32 = 0.5;
fn left_out(c: vec2<i32>, layer: u32, corner: vec2<f32>) -> bool {
    if any(c < vec2<i32>(0)) || any(c > vec2<i32>(63)) {
        return false;
    }
    let reach = textureLoad(cliff_cells, c, layer, 0).rg;
    // A cell a cave mouth reaches is always drawn by its pieces.
    if reach.y < -1.5 {
        return true;
    }
    return reach.y >= 0.0 && farthest(c, reach, corner) < ground.near.y - BOTH_FT;
}

// Whether the ground has the other side of cell own's edge toward cell c, so a hair of it's kept
// along there. Past the tile's edge it does, but where a cave mouth opens across it.
fn grounds_edge(own: vec2<i32>, c: vec2<i32>, layer: u32, corner: vec2<f32>) -> bool {
    if any(c < vec2<i32>(0)) || any(c > vec2<i32>(63)) {
        return textureLoad(cliff_cells, own, layer, 0).g > -2.5;
    }
    return !left_out(c, layer, corner);
}

struct CliffIn {
    @location(0) origin: vec2<f32>,
    @location(1) height: f32,
    @location(2) push: vec3<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) smooth_normal: vec3<f32>,
    @location(5) local: vec2<f32>,
    @location(6) cell: u32,
    // Its tile's layer, as the instance it's drawn as.
    @builtin(instance_index) layer: u32,
}

// The height at a corner of the tile, -1 to 65 each way: the heights have a border of the
// neighbours' corners.
fn height(corner: vec2<f32>, layer: u32) -> f32 {
    return textureLoad(heights, vec2<i32>(corner) + 1, layer, 0).r;
}

// The ground's smooth normal at a corner, from the slopes either side of it.
fn corner_normal(corner: vec2<f32>, layer: u32) -> vec3<f32> {
    let dx = height(corner + vec2<f32>(1.0, 0.0), layer) - height(corner - vec2<f32>(1.0, 0.0), layer);
    let dz = height(corner + vec2<f32>(0.0, 1.0), layer) - height(corner - vec2<f32>(0.0, 1.0), layer);
    return normalize(vec3<f32>(-dx, 2.0 * CELL_FT, -dz));
}

@vertex
fn vs_cliff(in: CliffIn) -> Out {
    var out: Out;
    let corner = in.origin;
    let own = vec2<i32>(i32((in.cell >> 4u) & 63u), i32((in.cell >> 10u) & 63u));
    let mine = broken(own, in.layer, corner);
    // A cell left to the ground: all its corners at one point.
    if mine <= 0.0 {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    // Pushed only as far as every cell it's a corner of is drawn broken, so where one isn't, it's
    // where the ground has it.
    var x = vec2<i32>(0, 0);
    if (in.cell & 1u) != 0u {
        x.x = -1;
    }
    if (in.cell & 2u) != 0u {
        x.y = 1;
    }
    var z = vec2<i32>(0, 0);
    if (in.cell & 4u) != 0u {
        z.x = -1;
    }
    if (in.cell & 8u) != 0u {
        z.y = 1;
    }
    var amount = mine;
    for (var i = x.x; i <= x.y; i++) {
        for (var j = z.x; j <= z.y; j++) {
            amount = min(amount, broken(own + vec2<i32>(i, j), in.layer, corner));
        }
    }
    // Added as the ground adds them, so shared corners match it to the bit.
    var at = vec3<f32>(in.origin.x + in.local.x, in.height, in.origin.y + in.local.y) + in.push * amount;
    var local = in.local;
    // On one edge of its cell, not a corner, where the other side isn't broken faces: slid along
    // the edge to its nearer end, so the edge is the one straight piece the other side draws and
    // no pinholes show along it.
    let on_x = (in.cell & 3u) != 0u;
    let on_z = (in.cell & 12u) != 0u;
    if on_x != on_z {
        let across = own + vec2<i32>(x.x + x.y, z.x + z.y);
        if !drawn_broken(across, in.layer, corner) {
            let fine = in.local / CELL_FT;
            let end = select(vec2<f32>(round(fine.x), fine.y), vec2<f32>(fine.x, round(fine.y)), on_x);
            local = end * CELL_FT;
            at = vec3<f32>(in.origin.x + local.x, height(end, in.layer), in.origin.y + local.y);
        }
    }
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.from_camera = at - frame.camera.xyz;
    out.local = local;
    out.covered = out.from_camera;
    out.layer = in.layer;
    out.normal = normalize(mix(in.smooth_normal, in.normal, amount));
    out.cliff = 1u;
    return out;
}

@vertex
fn vs(in: In) -> Out {
    let grid = vec2<f32>(f32(in.corner % (GRID + 1u)), f32(in.corner / (GRID + 1u)));
    let step = f32(1u << in.level);
    let start = in.local / CELL_FT + grid * step;
    // How far it's slid, by how far it is: measured where it starts, so corners shared by two
    // nodes slide alike.
    let here = vec3<f32>(in.origin.x + start.x * CELL_FT, height(start, in.layer), in.origin.y + start.y * CELL_FT);
    let k = clamp((distance(here, frame.camera.xyz) - in.morph.x) / (in.morph.y - in.morph.x), 0.0, 1.0);
    // Odd corners slide back onto their even neighbours, which are on the next level's grid.
    let odd = grid - 2.0 * floor(grid * 0.5);
    let back = start - odd * step;
    let corner = start - odd * step * k;
    // The height between where it starts and where it ends, as the coarser grid has it there.
    let h00 = height(back, in.layer);
    let h10 = height(vec2<f32>(start.x, back.y), in.layer);
    let h01 = height(vec2<f32>(back.x, start.y), in.layer);
    let h11 = height(start, in.layer);
    let t = 1.0 - odd * k;
    let h = mix(mix(h00, h10, t.x), mix(h01, h11, t.x), t.y);
    let n00 = corner_normal(back, in.layer);
    let n10 = corner_normal(vec2<f32>(start.x, back.y), in.layer);
    let n01 = corner_normal(vec2<f32>(back.x, start.y), in.layer);
    let n11 = corner_normal(start, in.layer);
    let local = corner * CELL_FT;
    let place = vec3<f32>(in.origin.x + local.x, h, in.origin.y + local.y);
    var out: Out;
    out.clip = frame.view_projection * vec4<f32>(place, 1.0);
    out.from_camera = place - frame.camera.xyz;
    out.local = local;
    out.covered = out.from_camera;
    out.layer = in.layer;
    out.normal = mix(mix(n00, n10, t.x), mix(n01, n11, t.x), t.y);
    out.cliff = 0u;
    return out;
}

// The noise at p's planes weighed by w, at scale s and offset o, its slopes by dx and dy, the
// pixel's steps in the world.
struct Laid {
    w: vec3<f32>,
    dx: vec3<f32>,
    dy: vec3<f32>,
}

fn laid(p: vec3<f32>, at: Laid, s: f32, o: f32) -> vec4<f32> {
    let top = textureSampleGrad(noise, repeat, p.xz * s + o, at.dx.xz * s, at.dy.xz * s);
    let east = textureSampleGrad(noise, repeat, p.zy * s + o, at.dx.zy * s, at.dy.zy * s);
    let south = textureSampleGrad(noise, repeat, p.xy * s + o, at.dx.xy * s, at.dy.xy * s);
    return top * at.w.y + east * at.w.x + south * at.w.z;
}

// The flat noise at p.xz, scale s and offset o.
fn flat_noise(p: vec2<f32>, at: Laid, s: f32, o: f32) -> vec4<f32> {
    return textureSampleGrad(noise, repeat, p * s + o, at.dx.xz * s, at.dy.xz * s);
}

// Which planes to lay the noise from, by how steep a face of normal n is.
fn sideways(n: vec3<f32>) -> vec3<f32> {
    let steep = smoothstep(STEEP_FROM, STEEP_FULL, n.y);
    var w = pow(abs(n), vec3<f32>(4.0));
    w /= w.x + w.y + w.z;
    return mix(vec3<f32>(0.0, 1.0, 0.0), w, steep);
}

fn look(id: f32) -> vec3<f32> {
    return to_linear(textureLoad(looks, vec2<u32>(u32(id + 0.5), 0u), 0).rgb);
}

// Look id's colour, linear, tinted, and its texture's height in w, at p laid from the planes `at`
// weighs; its colour and a half where its texture isn't there.
fn look_at(id: f32, p: vec3<f32>, at: Laid) -> vec4<f32> {
    let i = u32(id + 0.5);
    let place = textureLoad(paint_looks, vec2<u32>(i, 0u), 0);
    if place.z < 0.5 {
        return vec4<f32>(look(id), 0.5);
    }
    let layer = i32(place.x + 0.5);
    let s = place.y;
    var sum = textureSampleGrad(paint_textures, repeat, p.xz * s, layer, at.dx.xz * s, at.dy.xz * s) * at.w.y;
    if at.w.x > 0.01 {
        sum += textureSampleGrad(paint_textures, repeat, p.zy * s, layer, at.dx.zy * s, at.dy.zy * s) * at.w.x;
    }
    if at.w.z > 0.01 {
        sum += textureSampleGrad(paint_textures, repeat, p.xy * s, layer, at.dx.xy * s, at.dy.xy * s) * at.w.z;
    }
    let tint = textureLoad(paint_looks, vec2<u32>(i, 1u), 0).rgb;
    return vec4<f32>(sum.rgb * tint, sum.a);
}

// How much of look i's veins there is at p, 0 to 1, laid from the planes `at` weighs; and in y how
// near it is, for the glow round it. As cave themes' veins (passes/caves.wgsl), wandered by noise,
// swelling, thinning and pinching out along their way.
fn ground_veins(i: u32, p: vec3<f32>, at: Laid) -> vec2<f32> {
    let sizes = textureLoad(paint_looks, vec2<u32>(i, 3u), 0);
    let s = 1.0 / (sizes.x * VEIN_CELLS);
    // The noise's soft blotches, never its speckle, so they wander smoothly: 8 of them across it
    // (ground/noise.rs), so one to each 1 / k feet as caves' noise has.
    let k = 1.5 / sizes.x / 8.0;
    let wander = vec3<f32>(laid(p, at, k, 0.13).g, laid(p, at, k, 0.29).g, laid(p, at, k, 0.47).g) - 0.5;
    let q = (p + wander * sizes.x * 0.45) * s;
    var d = textureSampleGrad(vein_mask, repeat, q.xz, at.dx.xz * s, at.dy.xz * s).rg * at.w.y;
    if at.w.x > 0.01 {
        d += textureSampleGrad(vein_mask, repeat, q.zy, at.dx.zy * s, at.dy.zy * s).rg * at.w.x;
    }
    if at.w.z > 0.01 {
        d += textureSampleGrad(vein_mask, repeat, q.xy, at.dx.xy * s, at.dy.xy * s).rg * at.w.z;
    }
    let swell = smoothstep(0.2, 0.8, laid(p, at, k * 2.0, 0.61).g);
    let width = sizes.y / VEIN_REACH * (0.35 + 1.3 * swell);
    let soft = 0.04;
    let coarse = (1.0 - smoothstep(width, width + soft, d.x)) * smoothstep(0.12, 0.3, swell);
    let thin = sizes.y / VEIN_REACH * 0.5;
    let fine_there = smoothstep(0.45, 0.6, laid(p, at, k * 3.0, 0.83).b);
    let fine = (1.0 - smoothstep(thin, thin + soft, d.y)) * sizes.z * fine_there;
    let near = 1.0 - smoothstep(width, width * 5.0 + 0.05, d.x);
    return vec2<f32>(max(coarse, fine), near);
}

// Look id's colour c with its veins drawn in, if it has any; and how much of it shines by itself,
// 0 to 1: its glowing veins, and faintly the ground just round them, warmed toward their glow.
fn veined(id: f32, p: vec3<f32>, at: Laid, c: ptr<function, vec4<f32>>) -> f32 {
    let i = u32(id + 0.5);
    let vein = textureLoad(paint_looks, vec2<u32>(i, 2u), 0);
    if vein.w <= 0.0 {
        return 0.0;
    }
    let v = ground_veins(i, p, at);
    var color = mix((*c).rgb, vein.rgb, vein.w * v.x);
    let share = textureLoad(paint_looks, vec2<u32>(i, 3u), 0).w;
    var shines = 0.0;
    if share > 0.0 {
        let glow = textureLoad(paint_looks, vec2<u32>(i, 4u), 0).rgb;
        let round = 0.15 * v.y * (1.0 - v.x);
        color = mix(color, glow, share * v.x);
        // Just round them, the ground's own colour, warmed.
        color = mix(color, color * glow * 2.0, round);
        shines = share * (v.x + round);
    }
    *c = vec4<f32>(color, (*c).a);
    return shines;
}

fn cut(share: f32) -> f32 {
    let n = u32(share * 63.0 + 0.5);
    return ground.cuts[n / 4u][n % 4u];
}

// How much of a look over another shows, weighed t, by their heights.
fn height_blend(under: f32, over: f32, t: f32) -> f32 {
    let a = over * HEIGHT_REACH + t;
    let b = under * HEIGHT_REACH + 1.0 - t;
    let most = max(a, b) - HEIGHT_SOFT;
    let wa = max(a - most, 0.0);
    let wb = max(b - most, 0.0);
    return wa / (wa + wb);
}

// Whether a patchy look shows at p, share (0 to 1) of the ground being its patches.
fn patchy(p: vec2<f32>, at: Laid, share: f32) -> f32 {
    if share <= 0.0 {
        return 1.0;
    }
    let n = flat_noise(p, at, 1.0 / PATCH_NOISE_FT, 0.53).b + (flat_noise(p, at, 0.07, 0.19).r - 0.5) * 0.04;
    let c = cut(share);
    return smoothstep(c - 0.015, c + 0.015, n);
}

// The painted ground's colour at p, local across its tile, linear, and in w how much of it shines
// by itself, 0 to 1; or none, where the tile has no paint, as w < 0.
fn painted(p: vec3<f32>, local: vec2<f32>, layer: u32, at: Laid) -> vec4<f32> {
    let chunks = clamp(local / CHUNK_FT, vec2<f32>(0.0), vec2<f32>(CHUNKS - 0.0001));
    let chunk = vec2<u32>(chunks);
    let ids = textureLoad(paint_chunks, chunk, layer, 0) * 255.0;
    if ids.x > 254.0 {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let shares = textureLoad(paint_chunks, chunk + vec2<u32>(8u, 0u), layer, 0).rgb;
    // Its spot's weights, kept inside its chunk's spots so the next chunk's don't blend in.
    let within = chunks - vec2<f32>(chunk);
    let spots = clamp(within * CHUNK_SPOTS, vec2<f32>(0.5), vec2<f32>(CHUNK_SPOTS - 0.5)) + vec2<f32>(chunk) * CHUNK_SPOTS;
    let weights = textureSampleLevel(paint_weights, clamped, spots / SPOTS_SIDE, layer, 0.0).rgb;
    var under = look_at(ids.x, p, at);
    var shines = veined(ids.x, p, at, &under);
    for (var l = 1u; l < 4u; l++) {
        if ids[l] > 254.0 {
            break;
        }
        var t = weights[l - 1u] * patchy(p.xz, at, shares[l - 1u]);
        if t <= 0.0 {
            continue;
        }
        // Edges between looks wander a few feet, so they aren't smooth curves.
        if t < 1.0 {
            let wander = flat_noise(p.xz, at, 0.025, 0.11 * f32(l)).g - 0.5;
            t = clamp(t + wander * 4.0 * t * (1.0 - t), 0.0, 1.0);
        }
        var over = look_at(ids[l], p, at);
        let over_shines = veined(ids[l], p, at, &over);
        let shown = height_blend(under.a, over.a, t);
        under = mix(under, over, shown);
        shines = mix(shines, over_shines, shown);
    }
    return vec4<f32>(under.rgb, shines);
}

// Packed earth at p, over broad damp and dry patches, paler by pale (0 to 1).
fn packed_earth(p: vec2<f32>, at: Laid, pale: f32) -> vec3<f32> {
    // How light the dirt look's texture is against its average, or where no package has it, a fine mottle.
    let id = ground.near.w;
    var dirt = 0.8 + 0.2 * flat_noise(p, at, 1.0 / 12.0, 0.0).g + 0.2 * flat_noise(p, at, 1.0 / 6.0, 0.37).r;
    if textureLoad(paint_looks, vec2<u32>(u32(id + 0.5), 0u), 0).z > 0.5 {
        let flat_laid = Laid(vec3<f32>(0.0, 1.0, 0.0), at.dx, at.dy);
        let light = vec3<f32>(0.3, 0.59, 0.11);
        let here = dot(look_at(id, vec3<f32>(p.x, 0.0, p.y), flat_laid).rgb, light);
        dirt = clamp(here / max(dot(look(id), light), 0.01), 0.2, 2.5);
    }
    let patches = flat_noise(p, at, 0.035, 0.41).g;
    let mottle = flat_noise(p, at, 0.16, 0.23).g;
    var earth = mix(vec3<f32>(0.25, 0.16, 0.085), vec3<f32>(0.36, 0.24, 0.135), smoothstep(0.3, 0.7, patches));
    earth = mix(earth, vec3<f32>(0.46, 0.34, 0.22), 0.45 * pale);
    return earth * dirt * (0.85 + 0.3 * mottle);
}

// Hoof and foot prints at p: about 0 between them, 1 or so on one.
fn prints(p: vec2<f32>, at: Laid) -> f32 {
    let turned = textureSampleGrad(noise, repeat, p.yx * 0.9 + 0.58, at.dx.zx * 0.9, at.dy.zx * 0.9).r;
    return smoothstep(0.66, 0.72, flat_noise(p, at, 0.55, 0.13).r) + smoothstep(0.68, 0.74, turned);
}

// Two hashes of a cobble's cell c, 0 to 1.
fn cobble_hash(c: vec2<f32>) -> vec2<f32> {
    let i = bitcast<vec2<u32>>(vec2<i32>(c));
    var h = (i.x * 0x27d4eb2du) ^ (i.y * 0x165667b1u);
    h = (h ^ (h >> 15u)) * 0x85ebca6bu;
    h = h ^ (h >> 13u);
    return vec2<f32>(f32(h & 0xffffu), f32(h >> 16u)) / 65535.0;
}

// Cobbles at p over earth, kept (0 to 1, how far in from the edge it is) thinning the stones out;
// pixel is how many feet a pixel spans.
fn cobbles(p: vec2<f32>, at: Laid, earth: vec3<f32>, kept: f32, pixel: f32) -> vec3<f32> {
    let q = p / 1.1;
    let i = floor(q);
    let f = q - i;
    var d1 = 8.0;
    var d2 = 8.0;
    var id = i;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let d = length(g + 0.15 + 0.7 * cobble_hash(i + g) - f);
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = i + g;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    let h = cobble_hash(id + 17.0);
    // 0 on the line between two stones.
    let gap = d2 - d1;
    let step_q = pixel / 1.1;
    var stone = mix(vec3<f32>(0.40, 0.38, 0.35), vec3<f32>(0.58, 0.55, 0.50), h.x);
    stone *= mix(vec3<f32>(1.0), vec3<f32>(1.05, 1.0, 0.92), h.y);
    stone *= 0.85 + 0.3 * flat_noise(p, at, 0.6, 0.19).r;
    // Rounded, darker toward the joints.
    stone *= 0.62 + 0.38 * sqrt(smoothstep(0.0, 0.45, gap));
    let joint = 1.0 - smoothstep(0.08, 0.16 + step_q, gap);
    let grout = earth * 0.8;
    let here = step(h.y, kept * 1.4 - 0.2);
    let under = mix(grout, earth, (1.0 - here) * (1.0 - joint));
    let close = mix(under, stone, (1.0 - joint) * here);
    // Far off, the stones blur to their average before they'd shimmer.
    return mix(close, mix(vec3<f32>(0.46, 0.44, 0.40), grout, 0.3), smoothstep(0.15, 0.6, step_q));
}

// A worn area's surface (0 earth, 1 trodden, 2 cobbles) over color at p, inward feet inside its
// outline (negative outside), its edge wandering in and out by up to fray.
fn worn_over(color: vec3<f32>, p: vec2<f32>, at: Laid, inward: f32, surface: f32, fray: f32, pixel: f32) -> vec3<f32> {
    let n = 0.8 * flat_noise(p, at, 0.06, 0.17).g + 0.2 * flat_noise(p, at, 0.3, 0.61).g;
    let edge = inward + clamp((n - 0.5) * 4.0, -1.0, 1.0) * fray;
    let trodden = surface > 0.5 && surface < 1.5;
    let soft = min(pixel + 0.2 + select(0.0, 1.5, trodden), WAY_EDGE_FT);
    let on = smoothstep(-soft, soft, edge);
    if on <= 0.0 {
        return color;
    }
    var earth = packed_earth(p, at, 0.25);
    earth *= 1.0 - 0.28 * min(1.0, prints(p, at) * 0.8);
    if trodden {
        // The grass trampled flatter and paler, worn through in patches and bare spots.
        let grey = vec3<f32>(dot(color, vec3<f32>(0.3, 0.59, 0.11))) * vec3<f32>(1.08, 1.0, 0.8);
        let trampled = mix(color, grey, 0.3) * 0.95;
        let thin = smoothstep(0.35, 0.65, flat_noise(p, at, 0.05, 0.29).g);
        let bare = smoothstep(0.62, 0.7, flat_noise(p, at, 0.13, 0.83).g);
        return mix(color, mix(trampled, earth, clamp(mix(0.2, 0.6, thin) + bare, 0.0, 0.9)), on);
    }
    if surface < 0.5 {
        // A darker lip, so the border reads.
        earth *= 1.0 - 0.15 * (1.0 - smoothstep(0.0, 0.7, edge));
        return mix(color, earth, on);
    }
    return mix(color, cobbles(p, at, earth, clamp(edge / max(fray, 0.5), 0.0, 1.0), pixel), on);
}

// A road over color at p, inward feet inside its edge, half its width there, and its kind: 0 a
// footpath, 0.5 a trail, 1 a road.
fn road_over(color: vec3<f32>, p: vec2<f32>, at: Laid, inward: f32, half_ft: f32, kind: f32, pixel: f32) -> vec3<f32> {
    // A footpath's edge frays, wandering in and out by up to a foot.
    let fray = (1.0 - kind) * (flat_noise(p, at, 0.4, 0.31).g - 0.5) * 2.0;
    let soft = min(pixel + 0.05 + 0.4 * (1.0 - kind), WAY_EDGE_FT - (1.0 - kind));
    let on = smoothstep(-soft, soft, inward + fray);
    if on <= 0.0 {
        return color;
    }
    let road = step(0.75, kind);
    var earth = packed_earth(p, at, road);
    // Wheel ruts, wandering a little, a third of the way in from each edge.
    let wander = (flat_noise(p, at, 0.02, 0.77).g - 0.5) * 1.6;
    var rut = 1.0 - smoothstep(0.2, 1.0, abs(inward - half_ft * 0.35 + wander));
    rut *= smoothstep(0.25, 0.5, kind) * (0.5 + 0.5 * road);
    earth *= 1.0 - 0.1 * rut;
    // Hoof and foot prints, thickest down the middle and in the ruts.
    let trodden = 0.5 + 0.5 * smoothstep(0.2, 0.8, inward / half_ft) + rut;
    earth *= 1.0 - 0.32 * min(1.0, prints(p, at) * trodden);
    // A darker lip along the edge, so the border reads.
    earth *= 1.0 - 0.18 * (1.0 - smoothstep(0.0, 0.7, inward));
    // All of a road shows; most of a trail, thinner in places; a footpath only in worn patches a
    // few feet long, here and there.
    let thin = flat_noise(p, at, 0.015, 0.53).g;
    var shows = 1.0;
    if kind < 0.25 {
        shows = 0.6 * smoothstep(0.55, 0.65, thin);
    } else if kind < 0.75 {
        shows = mix(0.35, 0.65, smoothstep(0.3, 0.7, thin));
    }
    return mix(color, earth, on * shows);
}

// The tile's roads, and its worn ground over them, over color at p, local feet across the tile.
fn ways_over(under: vec3<f32>, p: vec2<f32>, local: vec2<f32>, layer: u32, at: Laid) -> vec3<f32> {
    let tile = way_bins[layer];
    if tile.y == 0u {
        return under;
    }
    let bin = vec2<u32>(clamp(local / BIN_FT, vec2<f32>(0.0), vec2<f32>(f32(BINS) - 0.5)));
    let held = way_bins[tile.x + bin.y * BINS + bin.x];
    let pixel = max(length(at.dx.xz), length(at.dy.xz));
    var color = under;
    var n = held.x;
    let end = held.x + held.y;
    // The road it's furthest inside.
    var inward = -1e9;
    var half_ft = 1.0;
    var kind = 0.0;
    for (; n < end; n++) {
        let line = way_lines[n];
        if line.about.x > 0.5 {
            break;
        }
        let ab = line.ends.zw - line.ends.xy;
        let t = clamp(dot(local - line.ends.xy, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
        let wide = mix(line.about.y, line.about.z, t);
        let d = wide - length(local - line.ends.xy - ab * t);
        if d > inward {
            inward = d;
            half_ft = wide;
            kind = line.about.w * 0.5;
        }
    }
    if inward > -1e8 {
        color = road_over(color, p, at, inward, max(half_ft, 0.1), kind, pixel);
    }
    // Each worn area's edges in turn: the nearest, and inside where an odd number cross to the east.
    while n < end {
        let about = way_lines[n].about;
        var nearest = 1e9;
        var inside = false;
        for (; n < end; n++) {
            let line = way_lines[n];
            if line.about.z != about.z {
                break;
            }
            let a = line.ends.xy;
            let ab = line.ends.zw - a;
            let t = clamp(dot(local - a, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
            nearest = min(nearest, length(local - a - ab * t));
            if (a.y > local.y) != (line.ends.w > local.y) && local.x < a.x + (local.y - a.y) * ab.x / ab.y {
                inside = !inside;
            }
        }
        color = worn_over(color, p, at, select(-nearest, nearest, inside), about.x - 1.0, about.y, pixel);
    }
    return color;
}

// Whether the shading part `bit` is left out (ground.rs's SHADING).
fn left_out_shading(bit: u32) -> bool {
    return (u32(ground.holes.w + 0.5) & bit) != 0u;
}

// Whether the ground at p is cut away: under a structure, or where broken cliff faces draw it.
fn cut_away(in: Out, p: vec3<f32>) -> bool {
    if left_out_shading(16u) {
        return false;
    }
    if ground.holes.z > 0.0 {
        let uv = (p.xz - ground.holes.xy) / ground.holes.z;
        if all(uv >= vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0)) {
            let size = vec2<f32>(textureDimensions(holes_mask));
            if textureLoad(holes_mask, vec2<i32>(floor(uv * size)), 0).r > 0.5 {
                return true;
            }
        }
    }
    // Cells broken cliff faces draw are theirs, but for a hair along an edge whose other side is
    // the ground's, so rounding where a pixel falls never leaves the edge uncovered.
    let origin = p.xz - in.local;
    let c = vec2<i32>(cell_at(in.local));
    if in.cliff != 0u || !left_out(c, in.layer, origin) {
        return false;
    }
    let within = in.local / CELL_FT - vec2<f32>(c);
    let hair = 0.05;
    if within.x < hair && grounds_edge(c, c - vec2<i32>(1, 0), in.layer, origin) {
        return false;
    }
    if within.x > 1.0 - hair && grounds_edge(c, c + vec2<i32>(1, 0), in.layer, origin) {
        return false;
    }
    if within.y < hair && grounds_edge(c, c - vec2<i32>(0, 1), in.layer, origin) {
        return false;
    }
    if within.y > 1.0 - hair && grounds_edge(c, c + vec2<i32>(0, 1), in.layer, origin) {
        return false;
    }
    return true;
}

// The cell of the tile at local.
fn cell_at(local: vec2<f32>) -> vec2<u32> {
    return vec2<u32>(clamp(floor(local / CELL_FT), vec2<f32>(0.0), vec2<f32>(63.0)));
}

// How much the ground at in shows its detail, 1 near to 0 far, its slopes by dx and dy; and its
// normal: far, each face's own, so each triangle shades as the flat face it is; near, smooth, as the
// old client shades ground drawn in full.
fn facing(in: Out, dx: vec3<f32>, dy: vec3<f32>) -> vec4<f32> {
    var flat = normalize(cross(dy, dx));
    flat = select(flat, -flat, flat.y < 0.0);
    let near = select(1.0 - smoothstep(ground.near.x * 0.85, ground.near.x, length(in.covered)), 0.0, left_out_shading(1u));
    return vec4<f32>(normalize(mix(flat, normalize(in.normal), near)), near);
}

// The ground's colour in detail at p, linear: its paint, or far, its cell's colour, where it has
// none; its grain; and its roads and worn ground; and in w how much of it shines by itself.
fn detailed(far: vec3<f32>, p: vec3<f32>, local: vec2<f32>, layer: u32, at: Laid) -> vec4<f32> {
    var paint = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    if !left_out_shading(2u) {
        paint = painted(p, local, layer, at);
    }
    var grain = vec3<f32>(0.5);
    if !left_out_shading(4u) {
        grain = vec3<f32>(laid(p, at, 1.0 / GRAIN_FT.x, 0.0).r, laid(p, at, 1.0 / GRAIN_FT.y, 0.31).g, laid(p, at, 1.0 / GRAIN_FT.z, 0.67).g);
    }
    var detail = far;
    var shines = 0.0;
    if paint.w >= 0.0 {
        detail = paint.rgb;
        shines = paint.w;
        grain = mix(vec3<f32>(0.5), grain, PAINT_GRAIN);
    }
    // What shines keeps its colour, ungrained.
    detail *= mix(0.6 + 0.3 * grain.x + 0.35 * grain.y + 0.25 * grain.z, 1.0, shines);
    if !left_out_shading(8u) {
        detail = ways_over(detail, p.xz, local, layer, at);
    }
    return vec4<f32>(detail, shines);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = in.covered + frame.camera.xyz;
    let dx = dpdx(in.from_camera);
    let dy = dpdy(in.from_camera);
    if cut_away(in, p) {
        discard;
    }
    let face = facing(in, dx, dy);
    let normal = face.xyz;
    let near = face.w;
    let at = Laid(sideways(normal), dx, dy);
    let far = to_linear(textureLoad(colors, cell_at(in.local), in.layer, 0).rgb);
    // Its cell's colour from afar, warmed by what of it shines, and in alpha how much.
    let afar = vec4<f32>(far, textureLoad(colors, cell_at(in.local), in.layer, 0).a);
    var albedo = afar.rgb;
    var shines = afar.w;
    if near > 0.0 {
        let detail = detailed(far, p, in.local, in.layer, at);
        albedo = mix(afar.rgb, detail.rgb, near);
        shines = mix(afar.w, detail.w, near);
    }
    var placed = vec3<f32>(0.0);
    if !left_out_shading(32u) {
        placed = ground_placed_light(p);
    }
    let color = to_srgb(glowing(lit(albedo, normal) + albedo * placed, albedo, shines));
    return vec4<f32>(fogged(color, p), 1.0);
}

// Baked ground (passes/ground_bake.rs): the ground's colour in detail, drawn from above into images
// round the camera, each twice as wide as the last and half as fine, and wrapping round, so moving on
// only draws the blocks come into it.

const BAKED_LEVELS: u32 = 5u;
// The finest image's blocks' size, and how many of them an image has across.
const BAKED_BLOCK_FT: f32 = 16.0;
const BAKED_BLOCKS: f32 = 8.0;
// How far from the camera the finest image always reaches.
const BAKED_REACH_FT: f32 = 55.75;

struct Baked {
    // Which blocks each image has, a bit each by its place in it, 32 a number.
    has: array<vec4<u32>, 5>,
    // Whether the colour's baked, and the placed light.
    on: vec4<f32>,
}
@group(2) @binding(3) var baked_ground: texture_2d_array<f32>;
@group(2) @binding(4) var baked_light: texture_2d<f32>;
@group(2) @binding(5) var baked_wrapped: sampler;
@group(2) @binding(6) var<uniform> baked: Baked;

struct BlockIn {
    @builtin(vertex_index) corner: u32,
    // Where it goes in the image, 0 to 1, and how far across it is there.
    @location(0) place: vec3<f32>,
    // Its tile's corner in the world, its own in the tile, and its size, in feet.
    @location(1) origin: vec2<f32>,
    @location(2) local: vec2<f32>,
    @location(3) size: f32,
    @location(4) layer: u32,
}

struct BlockOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) origin: vec2<f32>,
    @location(2) @interpolate(flat) layer: u32,
}

@vertex
fn vs_block(in: BlockIn) -> BlockOut {
    let across = vec2<f32>(f32(in.corner & 1u), f32(in.corner >> 1u));
    let uv = in.place.xy + across * in.place.z;
    var out: BlockOut;
    out.clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.local = in.local + across * in.size;
    out.origin = in.origin;
    out.layer = in.layer;
    return out;
}

@fragment
fn fs_block(in: BlockOut) -> @location(0) vec4<f32> {
    let fine = in.local / CELL_FT;
    let corner = clamp(floor(fine), vec2<f32>(0.0), vec2<f32>(63.0));
    let t = fine - corner;
    let east = corner + vec2<f32>(1.0, 0.0);
    let south = corner + vec2<f32>(0.0, 1.0);
    let both = corner + vec2<f32>(1.0, 1.0);
    let h = mix(mix(height(corner, in.layer), height(east, in.layer), t.x), mix(height(south, in.layer), height(both, in.layer), t.x), t.y);
    let normal = normalize(mix(
        mix(corner_normal(corner, in.layer), corner_normal(east, in.layer), t.x),
        mix(corner_normal(south, in.layer), corner_normal(both, in.layer), t.x),
        t.y,
    ));
    let flat_at = in.origin + in.local;
    let p = vec3<f32>(flat_at.x, h, flat_at.y);
    // Its slopes a texel each way, as the block's laid out: worked out, since p's far from the
    // world's middle and its height bends at each cell.
    let texel = length(vec2<f32>(dpdx(in.local.x), dpdy(in.local.x)));
    let dx = vec3<f32>(texel, -normal.x / normal.y * texel, 0.0);
    let dy = vec3<f32>(0.0, -normal.z / normal.y * texel, texel);
    let far = to_linear(textureLoad(colors, cell_at(in.local), in.layer, 0).rgb);
    // How much shines by itself goes in alpha, which the baked ground (fs_baked) reads back.
    return detailed(far, p, in.local, in.layer, Laid(sideways(normal), dx, dy));
}

struct Flat {
    @builtin(position) clip: vec4<f32>,
}

// One triangle over the whole image.
@vertex
fn vs_light(@builtin(vertex_index) corner: u32) -> Flat {
    let uv = vec2<f32>(f32((corner << 1u) & 2u), f32(corner & 2u));
    return Flat(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0));
}

// The placed lights' light on the ground at each of its window's corners, at the camera's height.
@fragment
fn fs_light(in: Flat) -> @location(0) vec4<f32> {
    let xz = lights.window.xy + floor(in.clip.xy) * lights.window.z;
    return vec4<f32>(ground_placed_light(vec3<f32>(xz.x, lights.focus.y, xz.y)), 1.0);
}

// Whether image `level` has the block p is in.
fn has_baked(level: u32, p: vec2<f32>) -> bool {
    let block = vec2<i32>(floor(p / (BAKED_BLOCK_FT * f32(1u << level))));
    let n = u32((block.x & 7) + (block.y & 7) * 8);
    return (baked.has[level][n / 32u] & (1u << (n % 32u))) != 0u;
}

fn baked_level(level: u32, p: vec2<f32>) -> vec4<f32> {
    let uv = fract(p / (BAKED_BLOCK_FT * BAKED_BLOCKS * f32(1u << level)));
    return textureSampleLevel(baked_ground, baked_wrapped, uv, level, 0.0);
}

// The baked colour at p, linear, a pixel spanning dx and dy there, and in w how much of it shines
// by itself; or far where there's none yet.
fn baked_color(far: vec3<f32>, p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    // The finest image whose texels are no finer than a pixel and which reaches there, blending into
    // the next. Seen edge on, a pixel's far longer than it's wide: between the two.
    let long = max(dot(dx, dx), dot(dy, dy));
    let wide = min(dot(dx, dx), dot(dy, dy));
    let pixel = sqrt(sqrt(max(long * wide, long * long / 256.0)));
    let off = abs(p - frame.camera.xz);
    let reach = log2(max(max(off.x, off.y), 1.0) / BAKED_REACH_FT) + 1.0;
    let most = f32(BAKED_LEVELS - 1u);
    let level = clamp(max(log2(max(pixel, 1e-4) * 8.0), reach), 0.0, most);
    // Till a finer one's drawn, a coarser one.
    var low = u32(level);
    while low < BAKED_LEVELS && !has_baked(low, p) {
        low++;
    }
    if low >= BAKED_LEVELS {
        return vec4<f32>(far, 0.0);
    }
    let color = baked_level(low, p);
    let t = level - f32(low);
    if t <= 0.0 || !has_baked(min(low + 1u, BAKED_LEVELS - 1u), p) {
        return color;
    }
    return mix(color, baked_level(min(low + 1u, BAKED_LEVELS - 1u), p), t);
}

@fragment
fn fs_baked(in: Out) -> @location(0) vec4<f32> {
    let p = in.covered + frame.camera.xyz;
    let dx = dpdx(in.from_camera);
    let dy = dpdy(in.from_camera);
    if cut_away(in, p) {
        discard;
    }
    let face = facing(in, dx, dy);
    let normal = face.xyz;
    let far = to_linear(textureLoad(colors, cell_at(in.local), in.layer, 0).rgb);
    let afar = vec4<f32>(far, textureLoad(colors, cell_at(in.local), in.layer, 0).a);
    var albedo = afar.rgb;
    var shines = afar.w;
    if face.w > 0.0 && baked.on.x > 0.5 {
        let detail = baked_color(afar.rgb, p.xz, dx.xz, dy.xz);
        // Where nothing's baked yet, it's the far colour, shining as that does.
        let unbaked = select(0.0, afar.w, all(detail.rgb == afar.rgb));
        albedo = mix(afar.rgb, detail.rgb, face.w);
        shines = mix(afar.w, max(detail.w, unbaked), face.w);
    }
    var placed = vec3<f32>(0.0);
    if baked.on.y > 0.5 {
        let uv = window_uv(p.xz);
        if all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
            placed = textureSampleLevel(baked_light, light_sampler, uv, 0.0).rgb;
        }
    } else if !left_out_shading(32u) {
        placed = ground_placed_light(p);
    }
    let color = to_srgb(glowing(lit(albedo, normal) + albedo * placed, albedo, shines));
    return vec4<f32>(fogged(color, p), 1.0);
}

// Lit ground's colour, linear, with what of albedo shines by itself shining, day or night.
fn glowing(color: vec3<f32>, albedo: vec3<f32>, shines: f32) -> vec3<f32> {
    return mix(color, albedo * GLOW_GAIN, shines);
}
