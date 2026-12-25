// Objects' flowing surfaces (objects/flowing.rs, passes/moving.rs), as the old client's
// render/flowingMaterial.js draws them: each surface's pattern sliding along with the flow, its
// over's patches where their mask says, lit, shining by its glow, and eaten away where its dissolve
// says.

// What a piece's corners share (passes/moving.rs's GpuFlow).
struct Look {
    // Each colour linear; w is how far its surface's pattern lightens and darkens it.
    color: vec4<f32>,
    over_color: vec4<f32>,
    ramp: vec4<f32>,
    // Each surface's grain and stretch, how solid it is and its glow.
    surface: vec4<f32>,
    over_surface: vec4<f32>,
    // The share the over covers everywhere, toward the edges, the start and the end; then where
    // it's fast and slow, how soft its patches are, and 1 where there's an over.
    over_where: vec4<f32>,
    over_by: vec4<f32>,
    // How far it ripples, how far it sways and how fast.
    motion: vec4<f32>,
    // How far it's eaten away toward its end and its edges, and 1 where it is.
    eaten: vec4<f32>,
    // 1 for a surface in soft blobs, 0 for one in streaks: its own, then its over's.
    blobs: vec4<f32>,
}

@group(1) @binding(0) var noise: texture_2d<f32>;
@group(1) @binding(1) var repeat: sampler;
@group(1) @binding(2) var<storage, read> looks: array<Look>;

const TURN: f32 = 6.2831853;
// How soft a dissolve's holes are at their rims, in its pattern's shades.
const DISSOLVE_SOFT: f32 = 0.1;

struct FlowIn {
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Where it is on the pattern, across then along, and how fast that slides, along then round.
    @location(2) slide: vec4<f32>,
    // How far along, how near an edge and how fast, 0 to 1, and how far round it is, 0 for a ribbon.
    @location(8) mask: vec4<f32>,
    // Which ribbon or tube it's on, and its look.
    @location(9) own: vec2<u32>,
    // 1 where its piece lies flat, as a pool or a crack does, else 0.
    @location(10) lying: f32,
    // Each copy's, as objects.wgsl has them.
    @location(3) foot: vec3<f32>,
    @location(4) turn: vec3<f32>,
    @location(5) tint: vec3<f32>,
    @location(6) scale: f32,
    @location(7) reach: vec3<f32>,
    @location(11) cave_a: vec4<f32>,
    @location(12) cave_b: vec4<f32>,
    @location(13) cave_way: vec4<f32>,
    // How the surface beneath it rises, feet a foot east and south.
    @location(14) slope: vec2<f32>,
}

struct FlowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) over_color: vec3<f32>,
    @location(4) slide: vec4<f32>,
    @location(5) mask: vec4<f32>,
    @location(6) placed: vec3<f32>,
    @location(7) way: vec3<f32>,
    @location(8) @interpolate(flat) look: u32,
    // How much of its copy shows.
    @location(9) @interpolate(flat) shown: f32,
}

// How a ribbon or tube bends now, `along` the way along it: each way by two speeds out of step, its
// seed setting where in them it is.
fn swaying(along: f32, seed: f32, speed: f32) -> vec3<f32> {
    let t = frame.drift.z * TURN * speed;
    let a = along * 2.5;
    return vec3<f32>(
        sin(t * 0.85 + a * 2.1 + seed) * 0.6 + sin(t * 1.4 + a * 3.3 + seed * 1.9) * 0.4,
        (sin(t * 1.2 + seed * 3.1) * 0.6 + sin(t * 1.95 + seed * 5.7) * 0.4) * 0.7,
        sin(t * 0.65 + a * 1.7 - seed * 1.3) * 0.6 + sin(t * 1.55 + a * 2.9 + seed * 0.7) * 0.4,
    );
}

@vertex
fn vs(in: FlowIn) -> FlowOut {
    let look = looks[in.own.y];
    let along = in.mask.x;
    var p = in.at;
    let seed = f32(in.own.x) * 1.7 + in.foot.x * 0.37 + in.foot.z * 0.53;
    p += swaying(along, seed, look.motion.z) * look.motion.y * along * along;
    // Waves running with the flow, bending it either way along its normal.
    let across = select(in.slide.x, in.slide.x * in.mask.w, in.mask.w > 0.0);
    p += in.normal * look.motion.x
        * sin((in.slide.y - in.slide.z * frame.drift.z) * 0.45 + across * 0.3)
        * (0.6 + 0.4 * sin(across * 0.17 + in.slide.y * 0.11));
    let shown = fade(in.foot, in.reach);
    // Standing along the slope beneath, upright, as the rest of its copy does. A piece lying flat
    // faces along it too, as the copy's ground pieces do.
    let local = leaned(p * in.scale * select(0.0, 1.0, shown > 0.0), in.turn);
    let at = in.foot + local + vec3<f32>(0.0, dot(in.slope, local.xz), 0.0);
    let tilt = in.slope * in.lying;
    let normal = leaned(in.normal, in.turn);
    var out: FlowOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.normal = normalize(normal - vec3<f32>(tilt.x, 0.0, tilt.y) * normal.y);
    out.color = mix(look.color.rgb, look.ramp.rgb, along) * in.tint;
    out.over_color = look.over_color.rgb * in.tint;
    out.slide = in.slide;
    out.mask = in.mask;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, at, in.foot, 1.0);
    out.placed = light.light;
    out.way = light.way;
    out.look = in.own.y;
    out.shown = shown;
    return out;
}

// The shade, 0 to 1, of a surface of `grain` and `stretch` here, sliding with the flow.
fn pattern(in: FlowOut, surface: vec4<f32>, blobs: f32, seed: f32) -> f32 {
    let along = (in.slide.y - in.slide.z * frame.drift.z) / (surface.x * surface.y);
    let round = (in.slide.x - in.slide.w * frame.drift.z) * max(1.0, floor(in.mask.w / surface.x + 0.5));
    let across = select(in.slide.x / surface.x, round, in.mask.w > 0.0);
    let seen = textureSample(noise, repeat, vec2<f32>(across, along) + seed);
    return mix(seen.r, seen.g, blobs);
}

@fragment
fn fs(in: FlowOut) -> @location(0) vec4<f32> {
    let look = looks[in.look];
    let base = pattern(in, look.surface, look.blobs.x, 0.0);
    let over = pattern(in, look.over_surface, look.blobs.y, 0.37);
    var color = in.color * (1.0 + look.color.w * (base - 0.5) * 2.0);
    var alpha = look.surface.z;
    var glow = look.surface.w;
    let w = look.over_where;
    let by = look.over_by;
    let share = clamp(w.x
        + w.y * smoothstep(0.55, 1.0, in.mask.y)
        + w.z * (1.0 - smoothstep(0.0, 0.3, in.mask.x))
        + w.w * smoothstep(0.7, 1.0, in.mask.x)
        + by.x * in.mask.z
        + by.y * (1.0 - in.mask.z), 0.0, 1.0);
    if by.w > 0.0 && share > 0.0 {
        let show = smoothstep(1.0 - share - by.z, 1.0 - share + by.z, over);
        color = mix(color, in.over_color * (1.0 + look.over_color.w * (over - 0.5) * 2.0), show);
        alpha = mix(alpha, look.over_surface.z, show);
        glow = mix(glow, look.over_surface.w, show);
    }
    // Lit on the side that's seen.
    let to_eye = normalize(frame.camera.xyz - in.at);
    var normal = normalize(in.normal);
    let facing = dot(normal, to_eye);
    if facing < 0.0 {
        normal = -normal;
    }
    if look.eaten.z > 0.0 {
        // By its own pattern, darkest first, softly round the holes.
        let eaten = look.eaten.x * smoothstep(0.0, 1.0, in.mask.x)
            + look.eaten.y * (1.0 - pow(abs(facing), 0.7));
        if eaten > 0.0 {
            alpha *= smoothstep(eaten - DISSOLVE_SOFT, eaten + DISSOLVE_SOFT, base * 0.9 + 0.1);
        }
        if alpha < 0.01 {
            discard;
        }
    }
    // What glows shines by itself, and takes that much less light.
    let matte = color * (1.0 - glow);
    let light = lit(matte, normal) + matte * in.placed * air_facing(in.way, normal) + color * glow;
    return vec4<f32>(fogged(to_srgb(light), in.at), alpha * in.shown);
}
