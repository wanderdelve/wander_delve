// The ground: one grid of a tile's 64 × 64 cells, drawn once a tile, each corner raised to its
// height from the tile's layer of the heights array. Flat-shaded, each cell in its colour.

@group(1) @binding(0) var heights: texture_2d_array<f32>;
@group(1) @binding(1) var colors: texture_2d_array<f32>;

const CORNERS: u32 = 65u;
const CELL_FT: f32 = 8.0;

struct In {
    @builtin(vertex_index) corner: u32,
    @location(0) origin: vec2<f32>,
    @location(1) layer: u32,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // From the camera, so the faces' slopes are worked out finely far from the continent's middle.
    @location(0) from_camera: vec3<f32>,
    // Feet across the tile from its corner.
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) layer: u32,
}

@vertex
fn vs(in: In) -> Out {
    let i = in.corner % CORNERS;
    let j = in.corner / CORNERS;
    let height = textureLoad(heights, vec2<u32>(i, j), in.layer, 0).r;
    let local = vec2<f32>(f32(i), f32(j)) * CELL_FT;
    let place = vec3<f32>(in.origin.x + local.x, height, in.origin.y + local.y);
    var out: Out;
    out.clip = frame.view_projection * vec4<f32>(place, 1.0);
    out.from_camera = place - frame.camera.xyz;
    out.local = local;
    out.layer = in.layer;
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    // Each face's own slope, so each cell's two triangles shade as the flat faces they are.
    var normal = normalize(cross(dpdy(in.from_camera), dpdx(in.from_camera)));
    normal = select(normal, -normal, normal.y < 0.0);
    let cell = vec2<u32>(clamp(floor(in.local / CELL_FT), vec2<f32>(0.0), vec2<f32>(63.0)));
    let albedo = to_linear(textureLoad(colors, cell, in.layer, 0).rgb);
    let color = to_srgb(lit(albedo, normal));
    return vec4<f32>(fogged(color, in.from_camera + frame.camera.xyz), 1.0);
}
