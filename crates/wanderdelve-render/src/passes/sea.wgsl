// The open sea: a plane a little under sea level kept round the camera, showing where no ground's
// drawn. The ground and the water's surfaces, drawn after it, cover it where they're over it.

// How far it reaches each way from the camera, and how far under sea level it lies, ft.
const REACH_FT: f32 = 6000.0;
// And where there's no fog.
const CLEAR_REACH_FT: f32 = 160000.0;
const BELOW_FT: f32 = 2.0;
const COLOR = vec3<f32>(0.1804, 0.3765, 0.5490);

// The boxes of the cave networks near, west, north, east and south edges, which the sea's left
// out over: their rock may lie under it.
struct Holes {
    count: vec4<u32>,
    boxes: array<vec4<f32>, 16>,
}

@group(1) @binding(0) var<uniform> holes: Holes;

struct SeaOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> SeaOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let c = corners[i] * select(REACH_FT, CLEAR_REACH_FT, frame.fog.x > CLEAR_REACH_FT);
    let at = vec3<f32>(frame.camera.x + c.x, -BELOW_FT, frame.camera.z + c.y);
    var out: SeaOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    return out;
}

@fragment
fn fs(in: SeaOut) -> @location(0) vec4<f32> {
    for (var k = 0u; k < holes.count.x; k++) {
        let b = holes.boxes[k];
        if all(in.at.xz >= b.xy) && all(in.at.xz <= b.zw) {
            discard;
        }
    }
    let shaded = to_srgb(lit(to_linear(COLOR), vec3<f32>(0.0, 1.0, 0.0)));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}
