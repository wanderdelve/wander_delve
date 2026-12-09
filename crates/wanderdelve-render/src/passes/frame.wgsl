// What every pass shares: the frame's uniforms (frame.rs), the sky's color and the fog.

struct Frame {
    view_projection: mat4x4<f32>,
    sky_from_clip: mat4x4<f32>,
    camera: vec4<f32>,
    fog: vec4<f32>,
    bands: array<vec4<f32>, 5>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

// The sky's color looking along `dir`, a unit vector, in sRGB (sky.rs's Sky::color).
fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    var color = frame.bands[0].rgb;
    color = mix(color, frame.bands[1].rgb, smoothstep(0.0, 0.06, up));
    color = mix(color, frame.bands[2].rgb, smoothstep(0.06, 0.25, up));
    color = mix(color, frame.bands[3].rgb, smoothstep(0.25, 0.6, up));
    color = mix(color, frame.bands[4].rgb, smoothstep(0.6, 1.0, up));
    return color;
}

// `color`, of something at `place` in the world, faded into the sky behind it by the fog.
fn fogged(color: vec3<f32>, place: vec3<f32>) -> vec3<f32> {
    let along = place - frame.camera.xyz;
    let ft = length(along);
    let fog = clamp((ft - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
    return mix(color, sky_color(along / max(ft, 0.0001)), fog);
}
