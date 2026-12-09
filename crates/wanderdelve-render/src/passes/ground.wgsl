// The ground: CDLOD nodes, each drawn from one grid of 8 × 8 quads, a node at level L spanning
// 2^L cells a quad. Each corner is raised to its height from its tile's layer of the heights
// array. Over the last part of its level's range, a corner slides onto the next level's grid, so
// where a node meets a coarser one their edges agree. Flat-shaded, each cell in its colour.

@group(1) @binding(0) var heights: texture_2d_array<f32>;
@group(1) @binding(1) var colors: texture_2d_array<f32>;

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
    @builtin(position) clip: vec4<f32>,
    // From the camera, so the faces' slopes are worked out finely far from the continent's middle.
    @location(0) from_camera: vec3<f32>,
    // Feet across the tile from its corner.
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) layer: u32,
}

fn height(corner: vec2<f32>, layer: u32) -> f32 {
    return textureLoad(heights, vec2<u32>(corner), layer, 0).r;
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
    let local = corner * CELL_FT;
    let place = vec3<f32>(in.origin.x + local.x, h, in.origin.y + local.y);
    var out: Out;
    out.clip = frame.view_projection * vec4<f32>(place, 1.0);
    out.from_camera = place - frame.camera.xyz;
    out.local = local;
    out.layer = in.layer;
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    // Each face's own slope, so each triangle shades as the flat face it is.
    var normal = normalize(cross(dpdy(in.from_camera), dpdx(in.from_camera)));
    normal = select(normal, -normal, normal.y < 0.0);
    let cell = vec2<u32>(clamp(floor(in.local / CELL_FT), vec2<f32>(0.0), vec2<f32>(63.0)));
    let albedo = to_linear(textureLoad(colors, cell, in.layer, 0).rgb);
    let color = to_srgb(lit(albedo, normal));
    return vec4<f32>(fogged(color, in.from_camera + frame.camera.xyz), 1.0);
}
