// The water's surface (ground/water.rs): fresh water that moves, as the old client's
// render/waterMaterial.js draws it, deep. Ripples drift along each corner's flow, slid in two
// phases half a cycle apart so they never smear; deeper water is darker and more opaque, fast
// shallow water foams, and it fades in at its shore so the waterline is soft. Where a biome's
// water is lava, it's molten rock instead, as render/lavaMaterial.js draws it. A cave's water and
// lava (emissive's w 1) are lit by the cave's light and fade into its fog, as its rock does, and
// so do the streaked falls between its pools (emissive's w 2).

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
// How much more of the cave's light its water takes than its rock, for being smooth and wet.
const CAVE_WATER_LIGHT: f32 = 1.8;
// How deep the water is where it's no longer faded at its shore.
const SHORE_FADE_FT: f32 = 0.25;
// A fall between a cave's pools (emissive's w 2): streaks this many feet across and long, sliding
// down this fast, ft/s.
const FALL_STREAK_FT = vec2<f32>(6.0, 40.0);
const FALL_FT: f32 = 9.0;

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
    @location(6) lava: f32,
    @location(7) cave: f32,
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
    out.lava = in.lava;
    out.cave = in.emissive.w;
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

// Lava: a crust of dark, cooled plates on glowing rock, its color from heat, from a dull red
// through orange to yellow-white. The plates creep along the flow at a share of the water's speed,
// so it oozes, and its shallow edges crust over.
const CREEP: f32 = 0.12;
const LAVA_CYCLE_S: f32 = 9.0;
const PLATE_FT: f32 = 7.0;
const COVER_FT: f32 = 60.0;
const CHURN_FT = vec2<f32>(24.0, 7.0);
const GLOW: f32 = 1.25;

// Molten rock's color at heat `h`, 0 to 1.
fn lava_heat(h: f32) -> vec3<f32> {
    let t = clamp(h, 0.0, 1.0);
    return vec3<f32>(0.42 + 0.58 * t, t * t * 0.9, t * t * t * t * 0.55);
}

fn lava_hash(q: vec2<f32>) -> vec2<f32> {
    let p = vec2<f32>(dot(q, vec2<f32>(127.1, 311.7)), dot(q, vec2<f32>(269.5, 183.3)));
    return fract(sin(p) * 43758.5453);
}

// How far `p` is from the nearest crack between plates of unit size: 0 on a crack, about 0.5 in
// the middle of a plate.
fn lava_cracks(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let inner = fract(p);
    var first = 8.0;
    var second = 8.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let at = vec2<f32>(f32(i), f32(j));
            let d = at + 0.15 + 0.7 * lava_hash(cell + at) - inner;
            let l = dot(d, d);
            if l < first {
                second = first;
                first = l;
            } else if l < second {
                second = l;
            }
        }
    }
    return sqrt(second) - sqrt(first);
}

// Its cracks and churn at `at`, ft.
fn lava_at(at: vec2<f32>) -> vec2<f32> {
    let t = frame.drift.z;
    let churn = textureSample(noise, repeat, at / CHURN_FT.x + vec2<f32>(t * 0.004, 0.0)).g * 0.65
        + textureSample(noise, repeat, at / CHURN_FT.y - vec2<f32>(0.0, t * 0.006)).g * 0.35;
    // Plates of every size and shape: the cells warped by smooth noise.
    let warp = vec2<f32>(
        textureSample(noise, repeat, at / 31.0 + 0.2).g,
        textureSample(noise, repeat, at / 29.0 + 0.6).g,
    ) - 0.5;
    return vec2<f32>(lava_cracks(at / PLATE_FT + warp * 2.2), churn);
}

// Lava's colour, linear, and the heat it gives off, at a fragment.
fn lava(in: WaterOut) -> array<vec3<f32>, 2> {
    let t = frame.drift.z;
    let phase = fract(t / LAVA_CYCLE_S);
    let other = fract(phase + 0.5);
    let slide = in.flow * CREEP * LAVA_CYCLE_S;
    let l = mix(
        lava_at(in.at.xz - slide * phase),
        lava_at(in.at.xz - slide * other + 8.5),
        abs(1.0 - 2.0 * phase),
    );
    let crack = l.x;
    let churn = l.y;
    let cover = textureSample(noise, repeat, (in.at.xz - in.flow * CREEP * t) / COVER_FT).g;
    var crusted = 0.7
        - 0.35 * smoothstep(1.0, 5.0, length(in.flow))
        + 0.35 * (1.0 - smoothstep(0.0, 1.5, in.depth))
        + (cover - 0.5) * 0.9 * 2.0;
    crusted = clamp(crusted + (0.5 - churn) * 0.4, 0.0, 1.0);
    // A plate covers where it's farther from a crack than the crust leaves open.
    let open = 0.5 * (1.0 - crusted);
    let plate = smoothstep(open, open + 0.06, crack);
    var heat = min(0.92, churn * 0.65 + 0.28 + 0.06 * sin(t * 0.9 + churn * 12.0));
    // Hotter in the cracks' middles, cooling toward the plates.
    heat *= 1.0 - 0.45 * smoothstep(0.0, open + 0.06, crack);
    let molten = lava_heat(heat);
    // The crust is dark rock, glowing dully red at its edges.
    let rim = 1.0 - smoothstep(open, open + 0.18, crack);
    let color = mix(molten * 0.3, vec3<f32>(0.035, 0.03, 0.03) + vec3<f32>(0.03, 0.006, 0.0) * churn, plate);
    let glow = molten * GLOW * (1.0 - plate) + vec3<f32>(0.35, 0.06, 0.0) * rim * plate;
    return array<vec3<f32>, 2>(color, glow);
}

@fragment
fn fs(in: WaterOut) -> @location(0) vec4<f32> {
    // Worked out everywhere and picked between after, since textures are sampled in both.
    let molten = lava(in);
    let lava_shade = to_srgb(lit(molten[0], vec3<f32>(0.0, 1.0, 0.0)) + molten[1]);
    let streak = textureSample(
        noise,
        repeat,
        vec2<f32>(in.at.x + in.at.z, in.at.y + frame.drift.z * FALL_FT) / FALL_STREAK_FT,
    ).g;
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
    let water_shade = to_srgb(lit(color, vec3<f32>(0.0, 1.0, 0.0)) + to_linear(in.emissive));
    // Lava's opaque.
    let is_lava = in.lava > 0.5;
    let shaded = select(water_shade, lava_shade, is_lava);
    let out_alpha = select(alpha, 1.0, is_lava);
    if in.cave > 1.5 {
        // A fall: white water in streaks over its darker water, or streaked lava glowing.
        let air = frame.cave_light.rgb * frame.cave_air.y;
        let white = mix(to_linear(in.color.rgb), vec3<f32>(0.9, 0.95, 1.0), smoothstep(0.35, 0.65, streak));
        let falling_water = to_srgb(white * (air * CAVE_WATER_LIGHT + vec3<f32>(0.06)));
        let hot = molten[1] * (0.6 + 0.8 * streak);
        let falling_lava = to_srgb(molten[0] * air + hot);
        let fog = smoothstep(frame.cave_air.z, frame.cave_air.w, distance(frame.camera.xyz, in.at));
        let murk = select(fog, fog * 0.5, is_lava);
        let shade = mix(select(falling_water, falling_lava, is_lava), frame.cave_fog.rgb, murk);
        return vec4<f32>(shade, select(0.55 + 0.4 * streak, 1.0, is_lava));
    }
    if in.cave > 0.5 {
        let air = frame.cave_light.rgb * frame.cave_air.y;
        // Seen at a glance, still water mirrors the cave's murk over it.
        let to_eye = normalize(frame.camera.xyz - in.at);
        let glance = pow(1.0 - abs(to_eye.y), 3.0);
        let cave_water = mix(to_srgb(color * air * CAVE_WATER_LIGHT), frame.cave_fog.rgb * 1.4 + vec3<f32>(0.03), glance * 0.6);
        let cave_lava = to_srgb(molten[0] * air + molten[1]);
        let fog = smoothstep(frame.cave_air.z, frame.cave_air.w, distance(frame.camera.xyz, in.at));
        // Lava's glow carries farther through the murk than lit water does.
        let murk = select(fog, fog * 0.5, is_lava);
        return vec4<f32>(mix(select(cave_water, cave_lava, is_lava), frame.cave_fog.rgb, murk), out_alpha);
    }
    return vec4<f32>(fogged(shaded, in.at), out_alpha);
}
