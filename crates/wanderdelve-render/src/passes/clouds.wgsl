// Objects' clouds (objects/clouds.rs, passes/moving.rs), as the old client's render/cloudMaterial.js
// draws them: each puff moved along its path, facing the camera, shaped and faded in and out, lit,
// and shining by its glow.

// What a cloud's puffs share (passes/moving.rs's GpuCloud).
struct Look {
    // Their colour, linear, and how solid they are at their most.
    color: vec4<f32>,
    // Their widths as they appear and go, how long they last, and how much they shine.
    puffs: vec4<f32>,
    // Their shape, by its number in objects/clouds.rs's Puff.
    shape: vec4<u32>,
}

@group(1) @binding(2) var<storage, read> looks: array<Look>;

const TURN: f32 = 6.2831853;
// Puffs fade in over the first share of their lives, and out over the last.
const FADE_IN: f32 = 0.15;
const FADE_OUT: f32 = 0.4;

struct PuffIn {
    // Where it starts and ends, its swing's half-axes, when in its cycle it starts and how many
    // times round it swings in one, in the object's feet.
    @location(0) start_at: vec3<f32>,
    @location(1) end_at: vec3<f32>,
    @location(2) sway_a: vec4<f32>,
    @location(8) sway_b: vec4<f32>,
    // Its look.
    @location(9) look: u32,
    // Each copy's, as objects.wgsl has them.
    @location(3) foot: vec3<f32>,
    // Its yaw, tilt and spin; smoke goes by its yaw alone, rising straight up as it leans.
    @location(4) turn: vec3<f32>,
    @location(5) tint: vec3<f32>,
    @location(6) scale: f32,
    @location(7) reach: vec3<f32>,
    @location(11) cave_a: vec4<f32>,
    @location(12) cave_b: vec4<f32>,
    @location(13) cave_way: vec4<f32>,
}

struct PuffOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    // Where it is on the puff, -1 to 1 each way.
    @location(2) corner: vec2<f32>,
    @location(3) placed: vec3<f32>,
    @location(4) @interpolate(flat) fade: f32,
    @location(5) @interpolate(flat) look: u32,
}

// Each puff's corners are the same point, told apart by their number.
@vertex
fn vs(@builtin(vertex_index) index: u32, in: PuffIn) -> PuffOut {
    let look = looks[in.look];
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let corner = corners[index % 6u];
    let life = fract(frame.drift.z / look.puffs.z + in.sway_a.w);
    let angle = TURN * (in.sway_b.w * life + in.sway_a.w);
    let p = mix(in.start_at, in.end_at, life) + in.sway_a.xyz * cos(angle) + in.sway_b.xyz * sin(angle);
    let shown = fade(in.foot, in.reach);
    let size = in.scale * select(0.0, 1.0, shown > 0.0);
    let middle = in.foot + turned(p * size, in.turn.x);
    // Square to the camera, whose right and up are the first rows of its matrix.
    let m = frame.view_projection;
    let right = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let up = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    let half = mix(look.puffs.x, look.puffs.y, life) * 0.5 * size;
    let at = middle + (right * corner.x + up * corner.y) * half;
    var out: PuffOut;
    out.clip = m * vec4<f32>(at, 1.0);
    out.at = at;
    out.color = look.color.rgb * in.tint;
    out.corner = corner;
    out.placed = thing_light(in.cave_a, in.cave_b, in.cave_way, middle, in.foot, 1.0).light;
    out.fade = shown * smoothstep(0.0, FADE_IN, life) * (1.0 - smoothstep(1.0 - FADE_OUT, 1.0, life));
    out.look = in.look;
    return out;
}

// How solid a puff of a shape is at `c`.
fn shaped(shape: u32, c: vec2<f32>) -> f32 {
    let r2 = dot(c, c);
    let r = sqrt(r2);
    switch shape {
        // A soft round blob, for mist, spray, smoke and steam.
        case 0u: { return pow(max(0.0, 1.0 - r2), 1.6); }
        // A hot bright point with a faint halo.
        case 1u: { return exp(-r2 * 20.0) + 0.25 * exp(-r2 * 4.0); }
        // A glowing coal, a small dot with a soft edge.
        case 2u: { return exp(-r2 * 9.0); }
        // A speck of dust or a firefly.
        case 3u: { return exp(-r2 * 14.0); }
        // A soft white flake.
        case 4u: { return 1.0 - smoothstep(0.25, 1.0, r); }
        // A leaf: a pointed oval with a crisp edge.
        case 5u: { return step(length(vec2<f32>(c.x * 1.9, c.y)) + abs(c.y) * 0.25, 1.0); }
        // A bubble: a bright rim round a faint middle.
        default: {
            return smoothstep(0.6, 0.85, r) * (1.0 - smoothstep(0.9, 1.0, r)) + 0.12 * (1.0 - r2);
        }
    }
}

@fragment
fn fs(in: PuffOut) -> @location(0) vec4<f32> {
    let look = looks[in.look];
    let alpha = clamp(shaped(look.shape.x, in.corner), 0.0, 1.0) * in.fade * look.color.w;
    if alpha < 0.004 {
        discard;
    }
    // Lit as if it faced up, and shining by its glow, which takes that much from its light.
    let matte = in.color * (1.0 - look.puffs.w);
    let light = lit(matte, vec3<f32>(0.0, 1.0, 0.0)) + matte * in.placed + in.color * look.puffs.w;
    return vec4<f32>(fogged(to_srgb(light), in.at), alpha);
}
