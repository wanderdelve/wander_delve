// The scenery round a dungeon: a round grid about its middle, its rings wider apart the farther
// out, its height worked out here for each scenery. Flat under the dungeon's structures and a
// little below their foot, rising past them.

// How many rings and how many parts round each, and how far out the last is, ft.
const RINGS: u32 = 64u;
const ROUND: u32 = 128u;
const FAR_FT: f32 = 24000.0;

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
}

// How far out ring `i` is: the first ones under the structures, then wider and wider apart.
fn ring_ft(i: u32) -> f32 {
    let inner = max(scenery.place.z, 16.0);
    let u = f32(i) / f32(RINGS);
    return select(inner * 2.0 * pow(FAR_FT / (inner * 2.0), (u - 0.125) / 0.875), inner * 2.0 * u / 0.125, u < 0.125);
}

// Its height at (x, z), `out` ft from the middle.
fn height(x: f32, z: f32, out: f32) -> f32 {
    let foot = scenery.place.w - 0.5;
    switch scenery.kind.x {
        default: { return foot; }
    }
}

@vertex
fn vs(@builtin(vertex_index) v: u32) -> Out {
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
    let at = vec3<f32>(x, height(x, z, out_ft), z);
    var o: Out;
    o.clip = frame.view_projection * vec4<f32>(at, 1.0);
    o.at = at;
    return o;
}

// Its colour, sRGB, at `at`, its face turned `up` from level, 1 flat.
fn color(at: vec3<f32>, up: f32) -> vec3<f32> {
    switch scenery.kind.x {
        default: { return vec3<f32>(0.42, 0.47, 0.30); }
    }
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    // Faceted, each face lit by which way it looks.
    var normal = normalize(cross(dpdx(in.at), dpdy(in.at)));
    if normal.y < 0.0 {
        normal = -normal;
    }
    let shaded = to_srgb(lit(to_linear(color(in.at, normal.y)), normal));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}
