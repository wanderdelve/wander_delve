// The sky: one triangle over the whole screen, each pixel the sky's color the way it looks, with
// the sun's disc, the moon lit from the sun's side, and by night the stars wheeling round the pole.

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let ndc = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: Out;
    out.clip = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    return out;
}

// The cosines of the sun's and moon's half widths: 1.6 and 2.2 degrees.
const SUN_COS: f32 = 0.99961;
const MOON_COS: f32 = 0.99926;
// Stars: cells across a radian of sky, and the share of cells holding one.
const STAR_CELLS: f32 = 180.0;
const STAR_SHARE: f32 = 0.005;

fn hash(q: vec3<f32>) -> f32 {
    var p = fract(q * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.x + p.y) * p.z);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = frame.sky_from_clip * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(p.xyz / p.w);
    let up = max(dir.y, 0.0);
    var color = sky_color(dir);
    let sun_up = frame.sky_misc.x;
    let stars = frame.sky_misc.y;
    let above = smoothstep(-0.02, 0.0, dir.y);

    // Stars, one at a random spot in some cells of a grid turning with the sky.
    let sky = (frame.star_turn * vec4<f32>(dir, 0.0)).xyz * STAR_CELLS;
    let cell = floor(sky);
    if hash(cell) > 1.0 - STAR_SHARE {
        let spot = cell + 0.25 + 0.5 * vec3<f32>(hash(cell + 7.1), hash(cell + 3.7), hash(cell + 5.3));
        let bright = 0.35 + 0.65 * hash(cell + 1.9);
        color += vec3<f32>(0.85, 0.88, 1.0) * bright * smoothstep(0.32, 0.05, length(sky - spot))
            * stars * smoothstep(0.0, 0.12, up);
    }

    // The moon: a lit ball, so the side facing the sun shows; at night the rest hides the stars.
    let moon_dir = frame.moon_dir.xyz;
    let to_moon = dot(dir, moon_dir);
    if to_moon > MOON_COS {
        let across = (dir - moon_dir * to_moon) / sqrt(1.0 - MOON_COS * MOON_COS);
        let normal = across - moon_dir * sqrt(max(0.0, 1.0 - dot(across, across)));
        let lit = smoothstep(-0.04, 0.06, dot(normal, frame.sun_dir.xyz));
        let moon = mix(color * (1.0 - 0.1 * stars), vec3<f32>(0.9333, 0.9333, 0.8863), lit * (0.55 + 0.45 * stars));
        color = mix(color, moon, smoothstep(MOON_COS, MOON_COS + 0.00003, to_moon) * above);
    }
    color += vec3<f32>(0.55, 0.6, 0.72) * 0.12 * pow(max(to_moon, 0.0), 300.0) * stars * above;

    // The sun's disc.
    let disc = smoothstep(SUN_COS - 0.00004, SUN_COS + 0.00004, dot(dir, frame.sun_dir.xyz)) * sun_up;
    color = mix(color, vec3<f32>(1.0, 0.9647, 0.8784), disc);
    return vec4<f32>(color, 1.0);
}
