// Placed objects (objects/, passes/objects.rs): each kind's mesh drawn once for each copy, turned
// about up, scaled and stood where it's placed, its colours times its tint, lit as the ground is
// and fogged. A copy shrinks away over the last FADE_FT of its reach from the camera, so it doesn't
// pop.

const FADE_FT: f32 = 40.0;

struct ObjectIn {
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    // Each copy's: where its foot stands, its turn about up, its tint, its scale, and how far
    // from the camera it's drawn.
    @location(3) foot: vec3<f32>,
    @location(4) yaw: f32,
    @location(5) tint: vec3<f32>,
    @location(6) scale: f32,
    @location(7) reach: f32,
}

struct ObjectOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
}

// `p` turned by `yaw` about up, as three.js turns it.
fn turned(p: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

@vertex
fn vs(in: ObjectIn) -> ObjectOut {
    let gone = distance(in.foot.xz, frame.camera.xz);
    let shrink = 1.0 - smoothstep(in.reach - FADE_FT, in.reach, gone);
    let at = in.foot + turned(in.at * in.scale * shrink, in.yaw);
    var out: ObjectOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = in.color * in.tint;
    out.normal = turned(in.normal, in.yaw);
    return out;
}

@fragment
fn fs(in: ObjectOut) -> @location(0) vec4<f32> {
    let shaded = to_srgb(lit(in.color, normalize(in.normal)));
    return vec4<f32>(fogged(shaded, in.at), 1.0);
}
