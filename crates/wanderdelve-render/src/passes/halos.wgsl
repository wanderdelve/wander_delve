// Placed lights' glows (lighting/halos.rs): each a disc facing the camera, its light's color as
// the palette has it now, added over what's drawn. As many pixels across as the old client draws
// it, between MIN_PX and MAX_PX.

struct HaloLook {
    // The camera's right and up; right.w is how many feet a pixel spans a foot off.
    right: vec4<f32>,
    up: vec4<f32>,
}

@group(1) @binding(0) var<uniform> look: HaloLook;

const MIN_PX: f32 = 4.0;
const MAX_PX: f32 = 220.0;

struct HaloIn {
    // Where it is, and how big across.
    @location(0) at: vec4<f32>,
    // Its palette entry, how bright, and how much it's shown.
    @location(1) light: vec4<f32>,
}

struct HaloOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
}

@vertex
fn vs(@builtin(vertex_index) index: u32, h: HaloIn) -> HaloOut {
    var out: HaloOut;
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let corner = corners[index];
    if h.light.z <= 0.0 {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let pixel = look.right.w * distance(h.at.xyz, frame.camera.xyz);
    let half = clamp(h.at.w, MIN_PX * pixel, MAX_PX * pixel) * 0.5;
    let place = h.at.xyz + (look.right.xyz * corner.x + look.up.xyz * corner.y) * half;
    out.clip = frame.view_projection * vec4<f32>(place, 1.0);
    out.uv = corner * 0.5 + 0.5;
    out.color = light_entry(u32(h.light.x + 0.5), lights.focus.w, h.at.xyz) * h.light.z * h.light.y;
    return out;
}

@fragment
fn fs(in: HaloOut) -> @location(0) vec4<f32> {
    let d = length(in.uv - 0.5) * 2.0;
    let glow = pow(max(0.0, 1.0 - d), 2.5);
    if glow <= 0.0 {
        discard;
    }
    return vec4<f32>(to_srgb(in.color * glow * 1.4), glow);
}
