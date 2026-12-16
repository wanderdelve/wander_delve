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
    // their breaks start easing away, in feet.
    near: vec4<f32>,
    // The patch noise's value each share, in 63rds, of it is over.
    cuts: array<vec4<f32>, 16>,
    // Where structures leave the ground out: the mask's north-west corner and how far across it
    // is, 0 for none.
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
    @location(7) layer: u32,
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

// The painted ground's colour at p, local across its tile, linear; or none, where the tile has no
// paint, as w < 0.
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
        let over = look_at(ids[l], p, at);
        under = mix(under, over, height_blend(under.a, over.a, t));
    }
    return vec4<f32>(under.rgb, 1.0);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = in.covered + frame.camera.xyz;
    if ground.holes.z > 0.0 {
        let uv = (p.xz - ground.holes.xy) / ground.holes.z;
        if all(uv >= vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0)) {
            let size = vec2<f32>(textureDimensions(holes_mask));
            if textureLoad(holes_mask, vec2<i32>(floor(uv * size)), 0).r > 0.5 {
                discard;
            }
        }
    }
    // Far, each face's own slope, so each triangle shades as the flat face it is; near, smoothly,
    // as the old client shades ground drawn in full.
    var flat = normalize(cross(dpdy(in.from_camera), dpdx(in.from_camera)));
    flat = select(flat, -flat, flat.y < 0.0);
    let near = 1.0 - smoothstep(ground.near.x * 0.85, ground.near.x, length(in.covered));
    let normal = normalize(mix(flat, normalize(in.normal), near));
    let at = Laid(sideways(normal), dpdx(in.from_camera), dpdy(in.from_camera));
    let cell = vec2<u32>(clamp(floor(in.local / CELL_FT), vec2<f32>(0.0), vec2<f32>(63.0)));
    // Cells broken cliff faces draw are theirs, but for a hair along an edge whose other side is
    // the ground's, so rounding where a pixel falls never leaves the edge uncovered.
    if in.cliff == 0u && left_out(vec2<i32>(cell), in.layer, p.xz - in.local) {
        let within = in.local / CELL_FT - vec2<f32>(cell);
        let c = vec2<i32>(cell);
        let origin = p.xz - in.local;
        let hair = 0.05;
        var keep = false;
        if within.x < hair && grounds_edge(c, c - vec2<i32>(1, 0), in.layer, origin) {
            keep = true;
        }
        if within.x > 1.0 - hair && grounds_edge(c, c + vec2<i32>(1, 0), in.layer, origin) {
            keep = true;
        }
        if within.y < hair && grounds_edge(c, c - vec2<i32>(0, 1), in.layer, origin) {
            keep = true;
        }
        if within.y > 1.0 - hair && grounds_edge(c, c + vec2<i32>(0, 1), in.layer, origin) {
            keep = true;
        }
        if !keep {
            discard;
        }
    }
    let far = to_linear(textureLoad(colors, cell, in.layer, 0).rgb);
    var albedo = far;
    if near > 0.0 {
        let paint = painted(p, in.local, in.layer, at);
        var grain = vec3<f32>(laid(p, at, 1.0 / GRAIN_FT.x, 0.0).r, laid(p, at, 1.0 / GRAIN_FT.y, 0.31).g, laid(p, at, 1.0 / GRAIN_FT.z, 0.67).g);
        var detail = far;
        if paint.w >= 0.0 {
            detail = paint.rgb;
            grain = mix(vec3<f32>(0.5), grain, PAINT_GRAIN);
        }
        detail *= 0.6 + 0.3 * grain.x + 0.35 * grain.y + 0.25 * grain.z;
        albedo = mix(far, detail, near);
    }
    let color = to_srgb(lit(albedo, normal) + albedo * ground_placed_light(p));
    return vec4<f32>(fogged(color, p), 1.0);
}
