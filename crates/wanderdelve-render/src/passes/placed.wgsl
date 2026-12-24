// What placed copies' shaders share (objects.wgsl, flowing.wgsl, clouds.wgsl): how a copy's turned, and how it
// fades away over the end of its reach and fades in over the FADE_FT before its start.

const FADE_FT: f32 = 40.0;

// `p` turned by `yaw` about up, as three.js turns it.
fn turned(p: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

// `p` turned as a copy is, by its `turn`: its spin (z) about its own up, then its tilt (y) about
// its own x, leaning its front (+z) over, then its yaw (x) about up, as the ground's solids turn.
fn leaned(p: vec3<f32>, turn: vec3<f32>) -> vec3<f32> {
    let spun = turned(p, turn.z);
    let c = cos(turn.y);
    let s = sin(turn.y);
    return turned(vec3<f32>(spun.x, spun.y * c - spun.z * s, spun.y * s + spun.z * c), turn.x);
}

// How much a copy standing at `foot` shows, 0 to 1: how much is left of it as it goes at the end
// of its reach, then how much of it's still held back before its start, where its reach from where
// it's drawn is more than 0. Its whole rendition goes just as its lo-fi one stops being held back.
fn fades(foot: vec3<f32>, reach: vec3<f32>) -> vec2<f32> {
    let gone = distance(foot.xz, frame.camera.xz);
    let left = 1.0 - smoothstep(reach.y, reach.z, gone);
    if reach.x <= 0.0 {
        return vec2<f32>(left, 0.0);
    }
    return vec2<f32>(left, 1.0 - smoothstep(reach.x - FADE_FT, reach.x, gone));
}

// The same as one share, for what's see-through anyway.
fn fade(foot: vec3<f32>, reach: vec3<f32>) -> f32 {
    let f = fades(foot, reach);
    return f.x * (1.0 - f.y);
}
