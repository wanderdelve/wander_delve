// The ground over a camera in the rock under it (overhead.rs): a brown ceiling with a line every
// 64 ft, darkening off with distance, to tell how deep you are and where the land rises.

const COLOR = vec3<f32>(0.95, 0.62, 0.36);
const LINE = vec3<f32>(0.1647, 0.1098, 0.0627);
const EVERY_FT: f32 = 64.0;
const REACH_FT: f32 = 512.0;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
}

@vertex
fn vs(@location(0) at: vec3<f32>) -> Out {
    var out: Out;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let cells = in.at.xz / EVERY_FT;
    let width = max(fwidth(cells), vec2<f32>(1e-5));
    let off = abs(fract(cells - 0.5) - 0.5) / width;
    let line = 1.0 - clamp(min(off.x, off.y) - 0.5, 0.0, 1.0);
    // Each face a little lighter or darker by its slope, so the land's shape shows.
    let normal = normalize(cross(dpdx(in.at), dpdy(in.at)));
    let shade = max(0.0, 1.0 - length(in.at.xz - frame.camera.xz) / REACH_FT) * (0.2 + 0.25 * abs(normal.y));
    return vec4<f32>(mix(COLOR, LINE, line * 0.8) * shade, 1.0);
}
