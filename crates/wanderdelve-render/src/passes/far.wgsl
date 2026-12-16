// Far ground (ground/far.rs): a tile or plate an instance, 8 × 8 parts, each two flat-shaded
// triangles in the part's colour, with a skirt hanging from each edge to hide the gaps where one
// drawn more finely meets it.

struct Far {
    heights: array<f32, 81>,
    // sRGB bytes; 0 for a part with no ground.
    colors: array<u32, 64>,
    low: f32,
    high: f32,
}
@group(1) @binding(0) var<storage, read> fars: array<Far>;

const PARTS: u32 = 8u;
const CORNERS: u32 = 9u;
// How far a skirt hangs, as a share of a part's size, and how dark it is.
const SKIRT: f32 = 0.75;
const SKIRT_SHADE: f32 = 0.6;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) color: vec3<f32>,
}

@vertex
fn vs(
    @builtin(vertex_index) v: u32,
    // Its northwest corner, ft, how big a part of it is, and which of `fars` it is.
    @location(0) origin: vec2<f32>,
    @location(1) part_ft: f32,
    @location(2) index: u32,
) -> Out {
    let quad = v / 6u;
    let n = v % 6u;
    var part: vec2<u32>;
    // The part's corner this is, and whether it's a skirt's foot.
    var corner: vec2<u32>;
    var foot = false;
    var triangle = array<vec2<u32>, 3>(vec2<u32>(0u, 0u), vec2<u32>(0u, 1u), vec2<u32>(1u, 1u));
    if quad < PARTS * PARTS {
        part = vec2<u32>(quad % PARTS, quad / PARTS);
        if n >= 3u {
            triangle = array<vec2<u32>, 3>(vec2<u32>(0u, 0u), vec2<u32>(1u, 1u), vec2<u32>(1u, 0u));
        }
        corner = triangle[n % 3u];
    } else {
        let edge = (quad - PARTS * PARTS) / PARTS;
        let along = (quad - PARTS * PARTS) % PARTS;
        // Two triangles: ends a and b at the top, then at the foot.
        let end = u32(n == 1u || n == 3u || n == 5u);
        foot = n == 2u || n == 4u || n == 5u;
        switch edge {
            case 0u: { part = vec2<u32>(along, 0u); corner = vec2<u32>(end, 0u); }
            case 1u: { part = vec2<u32>(along, PARTS - 1u); corner = vec2<u32>(end, 1u); }
            case 2u: { part = vec2<u32>(0u, along); corner = vec2<u32>(0u, end); }
            default: { part = vec2<u32>(PARTS - 1u, along); corner = vec2<u32>(1u, end); }
        }
    }
    var out: Out;
    let packed = fars[index].colors[part.y * PARTS + part.x];
    if packed == 0u {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    var ends: array<vec3<f32>, 3>;
    for (var k = 0u; k < 3u; k++) {
        let c = part + triangle[k];
        ends[k] = vec3<f32>(f32(c.x) * part_ft, fars[index].heights[c.y * CORNERS + c.x], f32(c.y) * part_ft);
    }
    out.normal = normalize(cross(ends[1] - ends[0], ends[2] - ends[0]));
    let c = part + corner;
    var height = fars[index].heights[c.y * CORNERS + c.x];
    out.color = to_linear(unpack4x8unorm(packed).rgb);
    if quad >= PARTS * PARTS {
        out.color *= SKIRT_SHADE;
    }
    if foot {
        height -= SKIRT * part_ft;
    }
    out.at = vec3<f32>(origin.x + f32(c.x) * part_ft, height, origin.y + f32(c.y) * part_ft);
    out.clip = frame.view_projection * vec4<f32>(out.at, 1.0);
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(fogged(to_srgb(lit(in.color, in.normal)), in.at), 1.0);
}
