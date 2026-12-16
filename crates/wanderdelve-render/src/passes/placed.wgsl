// What placed copies' shaders share (objects.wgsl, flowing.wgsl, clouds.wgsl): how a copy's turned, and how it
// shrinks away over the end of its reach and grows in over the FADE_FT before its start.

const FADE_FT: f32 = 40.0;

// `p` turned by `yaw` about up, as three.js turns it.
fn turned(p: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

// How much of its size a copy standing at `foot` has, 0 to 1, its reach from where it's drawn (if
// more than 0), and from where to where it shrinks away.
fn grown(foot: vec3<f32>, reach: vec3<f32>) -> f32 {
    let gone = distance(foot.xz, frame.camera.xz);
    var share = 1.0 - smoothstep(reach.y, reach.z, gone);
    if reach.x > 0.0 {
        share *= smoothstep(reach.x - FADE_FT, reach.x, gone);
    }
    return share;
}
