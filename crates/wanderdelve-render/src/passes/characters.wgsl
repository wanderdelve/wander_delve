// Characters (characters/, passes/characters.rs), as the old client's character/characterMesh.js
// draws them: each corner moved by the bones it follows, each face flat-shaded in its color as a
// matte surface in the sun and sky's light, chain mail patterned with rows of rings, an edge turned
// from the camera catching a soft rim light that the dark dims and that fades out up close, and
// fogged. Each is lit as a whole
// by the placed lights at its middle, the side facing them brighter, and inside a structure the
// sun and sky reach it only as far as the day does (lighting/characters.js). One that glows, as a
// wisp does, shines in its own colors whatever the light.

// Every figure's bones, four columns to a bone. Read as columns, since some phones' GPUs read
// a whole matrix out of a storage buffer as zeros.
@group(1) @binding(0) var<storage, read> bones: array<vec4<f32>>;

fn bone(k: u32) -> mat4x4<f32> {
    let at = k * 4u;
    return mat4x4<f32>(bones[at], bones[at + 1u], bones[at + 2u], bones[at + 3u]);
}

// The rim's color, strength and falloff, and how much of it the dark takes away.
const RIM_COLOR = vec3<f32>(1.0, 0.95, 0.85);
const RIM_STRENGTH: f32 = 0.3;
const RIM_POWER: f32 = 3.0;
const RIM_DARK_CUT: f32 = 0.8;
// The rim sets a figure off from what's behind it far away. Up close it washes over whole faces,
// so it fades out from RIM_FULL_FT to nothing at RIM_GONE_FT.
const RIM_FULL_FT: f32 = 30.0;
const RIM_GONE_FT: f32 = 10.0;
// How wide a row of mail's rings is, in feet.
const MAIL_TILE_FT: f32 = 0.35;
// The share of the sky's light a structure keeps where the day doesn't reach.
const INDOOR_SKY: f32 = 0.35;

struct FigureIn {
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) bone_ids: vec4<u32>,
    @location(3) weights: vec4<f32>,
    // 1 on chain mail, then 1 where it glows.
    @location(4) flags: vec2<f32>,
    @location(5) normal: vec3<f32>,
    // 1 where it shines by itself.
    // Two marks the shader draws over it, packed: color and style as bytes, scale in feet, two
    // numbers by style as half floats, and a seed.
    @location(13) mark_a: vec4<u32>,
    @location(14) mark_b: vec4<u32>,
    // Where its marks are drawn from: where it rests, or a serpent laid out straight.
    @location(15) pattern_at: vec3<f32>,
    // The figure's first bone among all this frame's.
    @location(6) first: u32,
    // How much of the day reaches it, its middle and its foot.
    @location(7) day: f32,
    @location(8) middle: vec3<f32>,
    @location(9) foot: vec3<f32>,
    // In a cave, the light through its air by channel, and the way it comes from with w 1.
    @location(10) cave_a: vec4<f32>,
    @location(11) cave_b: vec4<f32>,
    @location(12) cave_way: vec4<f32>,
}

struct FigureOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) mail: f32,
    @location(3) rest: vec3<f32>,
    @location(4) smooth_normal: vec3<f32>,
    // The placed lights' light at its middle, the way it comes from, and the day reaching it.
    @location(5) placed: vec3<f32>,
    @location(6) way: vec3<f32>,
    @location(7) day: f32,
    @location(8) glow: f32,
    // Where it is from the camera, which tells two pixels apart up close far out on a continent.
    @location(9) from_camera: vec3<f32>,
    @location(10) @interpolate(flat) mark_a: vec4<u32>,
    @location(11) @interpolate(flat) mark_b: vec4<u32>,
    // Where this unit's marks fall, added to each mark's own seed.
    @location(12) @interpolate(flat) mark_seed: u32,
}

// How a flowing tongue bends now, `along` the way to its tip: each way by two speeds out of
// step, as flowing.wgsl sways objects' flames.
fn flow_sway(along: f32, seed: f32) -> vec3<f32> {
    let t = frame.drift.z * 6.2831853;
    let a = along * 2.5;
    return vec3<f32>(
        sin(t * 0.85 + a * 2.1 + seed) * 0.6 + sin(t * 1.4 + a * 3.3 + seed * 1.9) * 0.4,
        (sin(t * 1.2 + seed * 3.1) * 0.6 + sin(t * 1.95 + seed * 5.7) * 0.4) * 0.7,
        sin(t * 0.65 + a * 1.7 - seed * 1.3) * 0.6 + sin(t * 1.55 + a * 2.9 + seed * 0.7) * 0.4,
    );
}

@vertex
fn vs(in: FigureIn) -> FigureOut {
    let w = in.weights;
    // Its first bone below FIRST_BITS (characters.rs), its marks' seed above.
    let first = in.first & 0xFFFFFu;
    let skin = bone(first + in.bone_ids.x) * w.x + bone(first + in.bone_ids.y) * w.y
        + bone(first + in.bone_ids.z) * w.z + bone(first + in.bone_ids.w) * w.w;
    var at = (skin * vec4<f32>(in.at, 1.0)).xyz;
    if in.flags.y > 1.5 {
        // A flowing tongue sways at its tip, each on its own.
        let share = in.pattern_at.z;
        let seed = f32(in.mark_b.y) * 1.7;
        at += flow_sway(share, seed) * bitcast<f32>(in.mark_b.x) * share * share;
    }
    var out: FigureOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.from_camera = at - frame.camera.xyz;
    out.color = in.color;
    out.mail = in.flags.x;
    out.glow = in.flags.y;
    out.rest = in.pattern_at;
    out.mark_a = in.mark_a;
    out.mark_b = in.mark_b;
    out.mark_seed = in.first >> 20u;
    out.smooth_normal = (skin * vec4<f32>(in.normal, 0.0)).xyz;
    out.day = in.day;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, in.middle, in.foot, in.day);
    out.placed = light.light;
    out.way = light.way;
    return out;
}

// Mail's rings at `uv`, in a tile's 64 texels: rows of overlapping rings of wire, each row half a
// ring along from the last, lit from above and shaded below, as the old client's mail texture
// paints them.
fn mail_rings(uv: vec2<f32>) -> f32 {
    let size = 64.0;
    let across = 16.0;
    let down = 8.0;
    let radius = 6.5;
    let wire = 1.6;
    let x = fract(uv.x / MAIL_TILE_FT) * size;
    let y = fract(uv.y / MAIL_TILE_FT) * size;
    var v = 0.15;
    for (var row = -1; row <= 8; row++) {
        for (var col = -1; col <= 4; col++) {
            var cx = f32(col) * across;
            if row % 2 != 0 {
                cx += across / 2.0;
            }
            let cy = f32(row) * down;
            let dx = (x - cx + size * 1.5) % size - size / 2.0;
            let dy = (y - cy + size * 1.5) % size - size / 2.0;
            let off = abs(length(vec2<f32>(dx, dy)) - radius);
            if off < wire {
                v = max(v, (1.0 - off / wire) * select(0.7, 1.0, dy < 0.0));
            }
        }
    }
    return v;
}

// A hash of a lattice cell, three numbers from 0 to 1.
fn cell_hash(c: vec3<i32>) -> vec3<f32> {
    var v = vec3<u32>(bitcast<vec3<u32>>(c)) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v & vec3<u32>(0xffffu)) / 65535.0;
}

// Smooth value noise at `p`, from 0 to 1.
fn noise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = cell_hash(i).x;
    let n100 = cell_hash(i + vec3<i32>(1, 0, 0)).x;
    let n010 = cell_hash(i + vec3<i32>(0, 1, 0)).x;
    let n110 = cell_hash(i + vec3<i32>(1, 1, 0)).x;
    let n001 = cell_hash(i + vec3<i32>(0, 0, 1)).x;
    let n101 = cell_hash(i + vec3<i32>(1, 0, 1)).x;
    let n011 = cell_hash(i + vec3<i32>(0, 1, 1)).x;
    let n111 = cell_hash(i + vec3<i32>(1, 1, 1)).x;
    return mix(
        mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
        mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y),
        u.z,
    );
}

// Three octaves of noise, from about 0 to 1.
fn fbm(p: vec3<f32>) -> f32 {
    return 0.55 * noise(p) + 0.3 * noise(p * 2.03 + 17.0) + 0.15 * noise(p * 4.1 + 31.0);
}

// A mask's edge smoothed over about a pixel: 1 inside where `field` is below 0.
fn inside(field: f32) -> f32 {
    let edge = max(fwidth(field), 0.01);
    return 1.0 - smoothstep(-edge, edge, field);
}

// The nearest and second nearest distances to cell middles, and the nearest's hash, over the
// 27 cells round `q`; `cover` of the cells hold a place.
struct Cells {
    f1: f32,
    f2: f32,
    h: vec3<f32>,
    toward: vec3<f32>,
}

fn cells(q: vec3<f32>, cover: f32) -> Cells {
    let home = vec3<i32>(floor(q));
    var out = Cells(1.0e3, 1.0e3, vec3<f32>(0.0), vec3<f32>(0.0));
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dz = -1; dz <= 1; dz++) {
                let c = home + vec3<i32>(dx, dy, dz);
                let h = cell_hash(c);
                if fract(h.x * 7.31 + h.y * 3.17) >= cover {
                    continue;
                }
                let middle = vec3<f32>(c) + 0.25 + 0.5 * h;
                let d = length(q - middle);
                if d < out.f1 {
                    out.f2 = out.f1;
                    out.f1 = d;
                    out.h = h;
                    out.toward = q - middle;
                } else if d < out.f2 {
                    out.f2 = d;
                }
            }
        }
    }
    return out;
}

// The ways a stripe runs at `q`: along it and across it, by its `across` (0 lengthwise, 1 up
// the body, 2 slanting).
fn axes(q: vec3<f32>, across: f32) -> vec2<f32> {
    if across == 1.0 {
        return vec2<f32>(q.y, q.z);
    } else if across == 2.0 {
        return vec2<f32>(q.z + q.y, q.x);
    }
    return vec2<f32>(q.z, q.y);
}

// Angular: tattoo-like bands of sharp chevrons, broken into straight-edged pieces, some pieces
// doubled by a thin line beside them.
fn angular(q: vec3<f32>, along: f32, other: f32, width: f32, broken: f32) -> f32 {
    let zig = abs(fract(other * 0.6 + q.x * 0.35) - 0.5) * 2.0;
    let u = along + zig * 0.9;
    let band = floor(u);
    let into = u - band;
    let piece = floor(other * 0.6 + q.x * 0.35);
    let h = cell_hash(vec3<i32>(i32(band), i32(piece), 3));
    var on = inside(abs(into - 0.5) - width * 0.5);
    on = max(on, inside(abs(into - 0.5 - width * 0.9) - width * 0.12) * step(0.5, h.y));
    return on * step(broken, h.x);
}

// A band `width` wide at the middle of each whole step of `u`.
fn line_at(u: f32, width: f32) -> f32 {
    return inside(abs(fract(u) - 0.5) - width * 0.5);
}

// Tattoos: one of eight motifs, and its width, density and way, picked by the seed, so units
// wear different ones (with the look's width and breaks as where they start): 0 chevrons,
// 1 whorls, 2 ruled lines, 3 little shapes, 4 waves, 5 solid blocks, 6 a grid, 7 rows of dots.
// The mark's share, and its average.
fn tattoo(q: vec3<f32>, b: vec4<f32>) -> vec2<f32> {
    // The share of units left with only a few patches, in tenths, two to a step over the width.
    let seldom = floor(b.y / 2.0);
    let by = vec4<f32>(b.x, b.y - seldom * 2.0, b.z, b.w);
    let lucky = cell_hash(vec3<i32>(i32(by.w), 47, 3)).x * 10.0 >= seldom;
    let t = motif(q, by);
    if lucky {
        return t;
    }
    let spot = smoothstep(0.66, 0.7, noise(q * 0.35 + vec3<f32>(by.w * 0.37, 0.0, 0.0)));
    return vec2<f32>(t.x * spot, t.y * 0.15);
}

fn motif(q: vec3<f32>, by: vec4<f32>) -> vec2<f32> {
    let pick = cell_hash(vec3<i32>(i32(by.w), 41, 5));
    let more = cell_hash(vec3<i32>(i32(by.w), 43, 9));
    let motif = min(u32(pick.x * 8.0), 7u);
    let across = floor(by.z / 10.0);
    let width = clamp(by.y * (0.7 + 0.7 * pick.y), 0.04, 0.6);
    let broken = clamp((by.z - across * 10.0) * (0.5 + pick.z), 0.0, 0.85);
    let ax = axes(q, floor(more.x * 3.0));
    let along = ax.x;
    let other = ax.y;
    switch motif {
        case 0u: {
            return vec2<f32>(angular(q, along, other, width, broken), width * 0.6);
        }
        case 1u: {
            // Whorls: spirals coiling in from a ring, some places bare.
            let c = cells(q * 0.6, 0.75);
            let turn = atan2(c.toward.y, c.toward.z + c.toward.x * 0.5) / 6.2832;
            let coil = select(1.0, -1.0, c.h.y < 0.5);
            let on = line_at(c.f1 * 3.2 + turn * coil, width * 1.2) * inside(c.f1 - 0.5);
            return vec2<f32>(on, width * 0.35);
        }
        case 2u: {
            // Ruled lines: thin straight lines in threes, gaps between the sets, some cut short.
            let u = along * 2.0;
            let group = floor(u / 4.0);
            let on = line_at(u, width * 0.7) * step(fract(u / 4.0), 0.74);
            let cut = noise(vec3<f32>(group * 2.3, other * 0.7, q.x * 0.7)) < broken;
            return vec2<f32>(select(on, 0.0, cut), width * 0.4);
        }
        case 3u: {
            // Little shapes: diamonds, triangles and squares, each alone, scattered in rows.
            let c = cells(q * 1.1, 0.85 - broken * 0.3);
            let d = c.toward;
            let r = 0.2 + width * 0.3;
            var f = abs(d.x) + abs(d.y) + abs(d.z) - r * 1.3;
            if c.h.z > 0.66 {
                f = max(max(abs(d.x), abs(d.y)), abs(d.z)) - r;
            } else if c.h.z > 0.33 {
                f = max(abs(d.z + d.x) * 0.87 + d.y * 0.5, -d.y) - r * 0.6;
            }
            return vec2<f32>(inside(f), 0.15);
        }
        case 4u: {
            // Waves: smooth wavy lines, side by side.
            let u = along * 1.3 + 0.35 * sin(other * 3.0 + q.x * 1.7);
            let cut = noise(vec3<f32>(floor(u) * 3.1, other * 0.5, q.x * 0.5)) < broken * 0.8;
            return vec2<f32>(select(line_at(u, width), 0.0, cut), width * 0.6);
        }
        case 5u: {
            // Solid blocks: great straight-edged areas filled, with a thin bare seam between.
            let c = cells(q * 0.9, 1.0);
            let filled = select(0.0, 1.0, c.h.y < 0.12 + 0.2 * (1.0 - broken));
            return vec2<f32>(filled * (1.0 - inside(c.f2 - c.f1 - 0.05)), 0.4);
        }
        case 6u: {
            // A grid: squares of lines, some squares left out.
            let a = along * 1.2;
            let b = (other + q.x * 0.5) * 1.2;
            let on = max(line_at(a, width * 0.6), line_at(b, width * 0.6));
            let h = cell_hash(vec3<i32>(i32(floor(a)), i32(floor(b)), 17));
            return vec2<f32>(on * step(broken * 1.2, h.x), width * 0.6);
        }
        default: {
            // Rows of dots, each row a little along from the last, some rows left out.
            let u = along * 1.6;
            let row = floor(u);
            let v = (other + q.x * 0.5) * 2.4 + row * 0.5;
            let d = length(vec2<f32>(fract(u) - 0.5, (fract(v) - 0.5) * 0.66));
            let h = cell_hash(vec3<i32>(i32(row), 23, 5));
            return vec2<f32>(inside(d - 0.08 - width * 0.3) * step(broken, h.x), 0.2);
        }
    }
}

// Where `q` is against the nearest edge between two cells: how far across it (signed), how far
// along it, and 1 where there's an edge near at all.
fn edge(q: vec3<f32>, cover: f32) -> vec3<f32> {
    let home = vec3<i32>(floor(q));
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var d1 = 1.0e3;
    var d2 = 1.0e3;
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dz = -1; dz <= 1; dz++) {
                let c = home + vec3<i32>(dx, dy, dz);
                let middle = vec3<f32>(c) + 0.25 + 0.5 * cell_hash(c);
                let d = length(q - middle);
                if d < d1 {
                    d2 = d1;
                    m2 = m1;
                    d1 = d;
                    m1 = middle;
                } else if d < d2 {
                    d2 = d;
                    m2 = middle;
                }
            }
        }
    }
    let n = normalize(m2 - m1);
    let from_mid = q - (m1 + m2) * 0.5;
    let across = dot(from_mid, n);
    let side = normalize(cross(n, normalize(vec3<f32>(0.31, 1.0, 0.17))));
    return vec3<f32>(across, dot(from_mid, side), select(0.0, 1.0, d2 < 1.0e3));
}

// How much of the mark's color goes on at rest point `p` (0 to 1), and how far it is blurred
// to its average where it's smaller than pixels. Styles: spots 1 round, 2 rosette, 3 dapple,
// 4 reticulated; patches 5 piebald, 6 mottled, 7 splash; stripes 8 tiger, 9 mackerel,
// 10 bands, 11 brindle, 12 dorsal, 13 angular, 14 tattoo.
fn marked(p_in: vec3<f32>, scale: f32, by: vec4<f32>, up: f32) -> f32 {
    let style = u32(by.x + 0.5);
    let p = p_in + cell_hash(vec3<i32>(i32(by.w), 7, 13)) * 97.0;
    let q = p / scale;
    let blur = length(fwidth(q));
    let far = smoothstep(0.25, 0.6, blur);
    var m = 0.0;
    var average = 0.3;
    switch style {
        case 1u: {
            let c = cells(q, by.y);
            m = inside(c.f1 - (0.3 + 0.14 * c.h.z));
            average = by.y * 0.4;
        }
        case 2u: {
            // A broken dark ring round a tinted middle.
            let c = cells(q, by.y);
            let r = 0.4 + 0.1 * c.h.z;
            let a = atan2(c.toward.y, c.toward.z + c.toward.x);
            let broken = step(0.42, noise(vec3<f32>(a * 1.6, c.h.x * 9.0, c.h.y * 9.0)));
            let ring = inside(abs(c.f1 - r * 0.78) - r * 0.2) * broken;
            m = max(ring, 0.3 * inside(c.f1 - r * 0.6));
            average = by.y * 0.35;
        }
        case 3u: {
            // Soft pale spots of many sizes.
            let c = cells(q, min(by.y * 1.4, 0.98));
            m = 1.0 - smoothstep(0.12 + 0.2 * c.h.z, 0.3 + 0.2 * c.h.z, c.f1);
            m *= 0.85;
            average = by.y * 0.4;
        }
        case 4u: {
            // Patches packed close, parted by narrow lines of the ground color.
            let c = cells(q * 0.8, 1.0);
            m = 1.0 - inside(c.f2 - c.f1 - 0.2);
            average = 0.75;
        }
        case 5u, 7u: {
            var w = q;
            if style == 7u {
                // A splash runs down the sides in great sweeps.
                w = vec3<f32>(q.x * 0.6, q.y * 0.45, q.z * 0.8);
            }
            let n = fbm(w + 0.4 * vec3<f32>(noise(w * 1.7), noise(w * 1.7 + 5.0), 0.0));
            m = inside(0.5 + (0.5 - by.y) * 0.55 - n);
            average = by.y;
        }
        case 6u: {
            let n = fbm(q * 2.2) + 0.25 * noise(q * 9.0);
            m = inside(0.62 + (0.5 - by.y) * 0.5 - n);
            average = by.y * 0.8;
        }
        case 8u, 9u, 10u, 11u: {
            let across = floor(by.z / 10.0);
            let broken = by.z - across * 10.0;
            var along = q.z;
            var other = q.y;
            if across == 1.0 {
                along = q.y;
                other = q.z;
            } else if across == 2.0 {
                along = q.z + q.y;
                other = q.x;
            }
            var width = by.y;
            var u = along;
            if style == 8u {
                // Tiger: bands warped, thick and thin, tapering off and breaking, forking.
                // Low along the body and high across it, so bands lean and bend, and thin out
                // toward the belly.
                u += 1.4 * (fbm(vec3<f32>(q.x * 0.5, other * 0.35, along * 0.25)) - 0.5) * 2.0;
                width *= (0.45 + 1.1 * fbm(q * 0.6 + 3.0)) * (0.55 + 0.45 * smoothstep(-0.6, 0.6, up));
            } else if style == 9u {
                // Mackerel: fine close stripes, gently waving.
                u = along * 1.7 + 0.3 * sin(other * 2.6 + q.x * 1.3);
                width *= 0.7;
            } else if style == 11u {
                // Brindle: many fine faint streaks.
                u = along * 2.6 + 1.2 * (fbm(q * 1.3) - 0.5) * 2.0;
                width *= 0.9 + 0.6 * noise(q * 4.0);
            }
            let band = floor(u);
            let into = u - band;
            var on = inside(abs(into - 0.5) - width * 0.5);
            if broken > 0.0 && noise(vec3<f32>(band * 3.1, other * 1.3, q.x)) < broken * 1.4 {
                on = 0.0;
            }
            if style == 11u {
                on *= 0.55;
            }
            m = on;
            average = width * select(0.8, 0.45, style == 11u);
        }
        case 13u: {
            let across = floor(by.z / 10.0);
            let ax = axes(q, across);
            m = angular(q, ax.x, ax.y, by.y, by.z - across * 10.0);
            average = by.y * (1.0 - by.z + across * 10.0) * 0.8;
        }
        case 14u: {
            let t = tattoo(q, by);
            m = t.x;
            average = t.y;
        }
        case 15u: {
            // Seams: the skin sewn back together from pieces, each piece's edge a thin line,
            // short stitches across it.
            let e = edge(q, 1.0);
            let line = inside(abs(e.x) - by.y * 0.22);
            let stitch = inside(abs(e.x) - by.y * 1.0) * inside(abs(fract(e.y * 3.0) - 0.5) - 0.12);
            m = max(line * 0.45, stitch) * e.z;
            average = by.y * 0.2;
        }
        case 16u: {
            // Cracks: the skin split along warped edges, some edges whole.
            let w = q + 0.35 * vec3<f32>(noise(q * 1.9), noise(q * 1.9 + 7.0), noise(q * 1.9 + 13.0));
            let e = edge(w, 1.0);
            let open = step(by.z, cell_hash(vec3<i32>(floor(w * 0.5))).x);
            m = inside(abs(e.x) - by.y * (0.25 + 0.2 * noise(w * 6.0))) * open * e.z;
            average = by.y * 0.15;
        }
        case 12u: {
            // One stripe down the middle of the back.
            m = inside(abs(p_in.x) / scale - by.y * 1.5) * smoothstep(0.1, 0.5, up);
            average = 0.0;
        }
        default: {}
    }
    return mix(m, average, far);
}

// `color` with a packed mark drawn over it at rest point `p`.
// `unit` moves the mark's seed, so each unit wears it differently.
fn with_mark(color: vec3<f32>, mark: vec4<u32>, unit: u32, p: vec3<f32>, up: f32) -> vec3<f32> {
    let bytes = unpack4x8unorm(mark.x);
    let style = round(bytes.w * 255.0);
    let scale = bitcast<f32>(mark.y);
    if style < 0.5 || scale <= 0.0 {
        return color;
    }
    // Two sixteen-bit fractions of 32, as the client packs them.
    let ab = unpack2x16unorm(mark.z) * 32.0;
    let tint = pow(bytes.rgb, vec3<f32>(2.2));
    return mix(color, tint, marked(p, scale, vec4<f32>(style, ab.x, ab.y, f32((mark.w + unit) % 997u)), up));
}

// `shaded` with a packed mark that shines by itself, a crack's, drawn over it in its own light.
fn shining(shaded: vec3<f32>, mark: vec4<u32>, unit: u32, p: vec3<f32>, up: f32) -> vec3<f32> {
    let bytes = unpack4x8unorm(mark.x);
    let style = round(bytes.w * 255.0);
    let scale = bitcast<f32>(mark.y);
    if style != 16.0 || scale <= 0.0 {
        return shaded;
    }
    let ab = unpack2x16unorm(mark.z) * 32.0;
    let tint = pow(bytes.rgb, vec3<f32>(2.2));
    let m = marked(p, scale, vec4<f32>(style, ab.x, ab.y, f32((mark.w + unit) % 997u)), up);
    return mix(shaded, tint * 1.6, m);
}

// A flowing surface's corner (flame 1, lava 2): its pattern rising along it, brighter toward its
// tip, and a flame eaten away toward its tip and its edges, as flowing.wgsl draws objects'.
fn flowing(in: FigureOut) -> vec4<f32> {
    let kind = round(in.glow - 1.0);
    let round_by = in.rest.x;
    let along = in.rest.y;
    let share = in.rest.z;
    let seed = f32(in.mark_b.y);
    let lava = kind > 1.5;
    let speed = select(1.4, 0.25, lava);
    let grain = select(0.6, 1.6, lava);
    let p = vec3<f32>(round_by * 4.0, (along - speed * frame.drift.z) / grain, seed * 3.7);
    let base = fbm(p + 0.5 * vec3<f32>(noise(p * 1.9), 0.0, 0.0));
    var color = in.color * (1.0 + 0.55 * (base - 0.5) * 2.0);
    if lava {
        // Crusting dark where it cools, white-hot where it runs.
        let hot = smoothstep(0.38, 0.68, base);
        color = mix(in.color * 0.3, min(in.color * 1.5 + vec3<f32>(0.2, 0.12, 0.0), vec3<f32>(1.0)), hot);
    } else {
        color = min(color * mix(0.7, 1.3, share), vec3<f32>(1.0));
        let to_eye = normalize(frame.camera.xyz - in.at);
        let facing = abs(dot(normalize(in.smooth_normal), to_eye));
        let eaten = 0.55 * smoothstep(0.0, 1.0, share) + 0.7 * (1.0 - pow(facing, 0.7));
        if base * 0.9 + 0.1 < eaten {
            discard;
        }
    }
    return vec4<f32>(fogged(to_srgb(color), in.at), 1.0);
}

fn drawn(in: FigureOut) -> vec4<f32> {
    if in.glow > 1.5 {
        return flowing(in);
    }
    var color = in.color;
    let up = normalize(in.smooth_normal).y;
    color = with_mark(color, in.mark_a, in.mark_seed, in.rest, up);
    color = with_mark(color, in.mark_b, in.mark_seed, in.rest, up);
    if in.mail > 0.5 {
        let facing = abs(normalize(cross(dpdx(in.rest), dpdy(in.rest))));
        var uv = in.rest.xy;
        if facing.x > facing.y && facing.x > facing.z {
            uv = in.rest.zy;
        } else if facing.y > facing.z {
            uv = in.rest.xz;
        }
        color *= 0.4 + 1.1 * mail_rings(uv);
    }
    // Each face flat where the settings ask for it, else smoothed where its faces meet gently.
    let to_eye = normalize(frame.camera.xyz - in.at);
    var normal = normalize(in.smooth_normal);
    if frame.look.y > 0.5 {
        // A face's own normal, turned toward the eye, since which way it comes out is a toss-up.
        normal = normalize(cross(dpdx(in.from_camera), dpdy(in.from_camera)));
        if dot(normal, to_eye) < 0.0 {
            normal = -normal;
        }
    }
    if in.glow > 0.5 {
        // Its own light, whatever falls on it, a little less on its underside so it keeps its shape.
        return vec4<f32>(fogged(to_srgb(color * (0.8 + 0.2 * normal.y)), in.at), 1.0);
    }
    var shaded = lit_inside(color, normal, in.day, INDOOR_SKY)
        + color * in.placed * air_facing(in.way, normal);
    // Cracks shine by themselves, whatever light falls on them.
    shaded = shining(shaded, in.mark_a, in.mark_seed, in.rest, up);
    shaded = shining(shaded, in.mark_b, in.mark_seed, in.rest, up);
    let dark = frame.sky_misc.w;
    let near = smoothstep(RIM_GONE_FT, RIM_FULL_FT, distance(frame.camera.xyz, in.at));
    let rim = RIM_STRENGTH * near * (1.0 - RIM_DARK_CUT * dark)
        * pow(1.0 - max(dot(normalize(in.smooth_normal), to_eye), 0.0), RIM_POWER);
    shaded += RIM_COLOR * rim;
    return vec4<f32>(fogged(to_srgb(shaded), in.at), 1.0);
}

@fragment
fn fs(in: FigureOut) -> @location(0) vec4<f32> {
    return drawn(in);
}

struct SeeThrough {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) mask: u32,
}

// Someone stealthed, see-through: drawn on half of each pixel's four samples, so what's behind
// keeps the other half. The nearest of its faces still hides the rest of it, in any order.
@fragment
fn fs_stealthed(in: FigureOut) -> SeeThrough {
    return SeeThrough(drawn(in), 0x6u);
}

// The same with one sample a pixel, which has no half to draw on: every other pixel instead.
@fragment
fn fs_stealthed_single(in: FigureOut) -> @location(0) vec4<f32> {
    if ((u32(in.clip.x) + u32(in.clip.y)) & 1u) == 0u {
        discard;
    }
    return drawn(in);
}
