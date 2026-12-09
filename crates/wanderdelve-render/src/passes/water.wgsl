// The water's surface (ground/water.rs): fresh water that moves, as the old client's
// render/waterMaterial.js draws it, deep. Ripples drift along each corner's flow, slid in two
// phases half a cycle apart so they never smear; deeper water is darker and more opaque, fast
// shallow water foams, and it fades in at its shore so the waterline is soft.

@group(1) @binding(4) var noise: texture_2d<f32>;
@group(1) @binding(7) var repeat: sampler;

// How far each ripple layer stretches, ft; how long each phase slides before it restarts, s; and
// how far ripples wander on still water, ft/s.
const RIPPLE_FT = vec2<f32>(26.0, 9.0);
const CYCLE_S: f32 = 1.6;
const DRIFT = vec2<f32>(0.35, 0.2);
// Water darker the deeper it is, to DEEP_FT, and see-through where it's shallow.
const DEEP_FT = vec2<f32>(0.5, 8.0);
const DEEP_DARK: f32 = 0.55;
const SHALLOW_OPACITY: f32 = 0.55;
// ft/s where shallow water starts foaming, and foams most.
const RUSH = vec2<f32>(2.0, 6.0);
// How deep the water is where it's no longer faded at its shore.
const SHORE_FADE_FT: f32 = 0.25;

struct WaterIn {
    @location(0) at: vec3<f32>,
    @location(1) depth: f32,
    @location(2) flow: vec2<f32>,
    @location(3) still: f32,
    @location(4) lava: f32,
    @location(5) color: vec4<f32>,
    @location(6) emissive: vec4<f32>,
}

struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) depth: f32,
    @location(2) flow: vec2<f32>,
    @location(3) still: f32,
    @location(4) color: vec4<f32>,
    @location(5) emissive: vec3<f32>,
}

@vertex
fn vs(in: WaterIn) -> WaterOut {
    var out: WaterOut;
    out.clip = frame.view_projection * vec4<f32>(in.at, 1.0);
    out.at = in.at;
    out.depth = in.depth;
    out.flow = in.flow;
    out.still = in.still;
    out.color = in.color;
    out.emissive = in.emissive.rgb;
    return out;
}

// The ripple layers at xz, slid back along the flow by `slide` seconds' worth.
fn ripples(xz: vec2<f32>, flow: vec2<f32>, slide: f32, seed: f32) -> vec2<f32> {
    let at = xz - flow * slide + DRIFT * frame.drift.z + seed;
    return vec2<f32>(
        textureSample(noise, repeat, at / RIPPLE_FT.x).g,
        textureSample(noise, repeat, at / RIPPLE_FT.y + 0.37).r,
    );
}

@fragment
fn fs(in: WaterOut) -> @location(0) vec4<f32> {
    let phase = fract(frame.drift.z / CYCLE_S);
    let other = fract(phase + 0.5);
    let weight = abs(1.0 - 2.0 * phase);
    let r = mix(
        ripples(in.at.xz, in.flow, phase * CYCLE_S, 0.0),
        ripples(in.at.xz, in.flow, other * CYCLE_S, 0.5),
        weight,
    );
    let ripple = ((r.x - 0.5) * 1.4 + (r.y - 0.5) * 1.0) * (1.0 - in.still);
    var color = to_linear(in.color.rgb) * (1.0 + 0.5 * ripple);
    // Glints on the crests.
    color += vec3<f32>(0.22) * smoothstep(0.12, 0.3, ripple);
    var alpha = in.color.a;
    let shallow = 1.0 - smoothstep(DEEP_FT.x, DEEP_FT.y, in.depth);
    color *= mix(DEEP_DARK, 1.0, shallow);
    alpha *= mix(1.0, SHALLOW_OPACITY, shallow * shallow);
    // Fast water over its shallows, at its edges and on its riffles, breaking white.
    let foamy = smoothstep(RUSH.x, RUSH.y, length(in.flow)) * (1.0 - smoothstep(0.3, 1.5, in.depth)) * 0.8;
    let foam = (1.0 - in.still) * foamy
        * smoothstep(0.6 - 0.12 * foamy, 0.66 - 0.12 * foamy, 0.6 * r.x + 0.4 * r.y);
    color = mix(color, to_linear(vec3<f32>(0.92, 0.96, 1.0)), foam);
    alpha = mix(alpha, 1.0, foam);
    alpha *= smoothstep(0.0, SHORE_FADE_FT, in.depth);
    let shaded = to_srgb(lit(color, vec3<f32>(0.0, 1.0, 0.0)) + to_linear(in.emissive));
    return vec4<f32>(fogged(shaded, in.at), alpha);
}
