// Characters (characters/, passes/characters.rs), as the old client's character/characterMesh.js
// draws them: each corner moved by the bones it follows, each face flat-shaded in its color as a
// matte surface in the sun and sky's light, chain mail patterned with rows of rings, an edge turned
// from the camera catching a soft rim light that the dark dims and that fades out up close, and
// fogged. Each is lit as a whole
// by the placed lights at its middle, the side facing them brighter, and inside a structure the
// sun and sky reach it only as far as the day does (lighting/characters.js). One that glows, as a
// wisp does, shines in its own colors whatever the light.

// Every figure's bones, four columns to a bone. Read as columns, since some phones' GPUs read
// a whole matrix out of a storage buffer as zeros.
@group(1) @binding(0) var<storage, read> bones: array<vec4<f32>>;

fn bone(k: u32) -> mat4x4<f32> {
    let at = k * 4u;
    return mat4x4<f32>(bones[at], bones[at + 1u], bones[at + 2u], bones[at + 3u]);
}

// The rim's color, strength and falloff, and how much of it the dark takes away.
const RIM_COLOR = vec3<f32>(1.0, 0.95, 0.85);
const RIM_STRENGTH: f32 = 0.3;
const RIM_POWER: f32 = 3.0;
const RIM_DARK_CUT: f32 = 0.8;
// The rim sets a figure off from what's behind it far away. Up close it washes over whole faces,
// so it fades out from RIM_FULL_FT to nothing at RIM_GONE_FT.
const RIM_FULL_FT: f32 = 30.0;
const RIM_GONE_FT: f32 = 10.0;
// How wide a row of mail's rings is, in feet.
const MAIL_TILE_FT: f32 = 0.35;
// The share of the sky's light a structure keeps where the day doesn't reach.
const INDOOR_SKY: f32 = 0.35;

struct FigureIn {
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) bone_ids: vec4<u32>,
    @location(3) weights: vec4<f32>,
    @location(4) mail: f32,
    @location(5) normal: vec3<f32>,
    // 1 where it shines by itself.
    @location(13) glow: f32,
    // The figure's first bone among all this frame's.
    @location(6) first: u32,
    // How much of the day reaches it, its middle and its foot.
    @location(7) day: f32,
    @location(8) middle: vec3<f32>,
    @location(9) foot: vec3<f32>,
    // In a cave, the light through its air by channel, and the way it comes from with w 1.
    @location(10) cave_a: vec4<f32>,
    @location(11) cave_b: vec4<f32>,
    @location(12) cave_way: vec4<f32>,
}

struct FigureOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) mail: f32,
    @location(3) rest: vec3<f32>,
    @location(4) smooth_normal: vec3<f32>,
    // The placed lights' light at its middle, the way it comes from, and the day reaching it.
    @location(5) placed: vec3<f32>,
    @location(6) way: vec3<f32>,
    @location(7) day: f32,
    @location(8) glow: f32,
    // Where it is from the camera, which tells two pixels apart up close far out on a continent.
    @location(9) from_camera: vec3<f32>,
}

@vertex
fn vs(in: FigureIn) -> FigureOut {
    let w = in.weights;
    let skin = bone(in.first + in.bone_ids.x) * w.x + bone(in.first + in.bone_ids.y) * w.y
        + bone(in.first + in.bone_ids.z) * w.z + bone(in.first + in.bone_ids.w) * w.w;
    let at = (skin * vec4<f32>(in.at, 1.0)).xyz;
    var out: FigureOut;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    out.at = at;
    out.from_camera = at - frame.camera.xyz;
    out.color = in.color;
    out.mail = in.mail;
    out.glow = in.glow;
    out.rest = in.at;
    out.smooth_normal = (skin * vec4<f32>(in.normal, 0.0)).xyz;
    out.day = in.day;
    let light = thing_light(in.cave_a, in.cave_b, in.cave_way, in.middle, in.foot, in.day);
    out.placed = light.light;
    out.way = light.way;
    return out;
}

// Mail's rings at `uv`, in a tile's 64 texels: rows of overlapping rings of wire, each row half a
// ring along from the last, lit from above and shaded below, as the old client's mail texture
// paints them.
fn mail_rings(uv: vec2<f32>) -> f32 {
    let size = 64.0;
    let across = 16.0;
    let down = 8.0;
    let radius = 6.5;
    let wire = 1.6;
    let x = fract(uv.x / MAIL_TILE_FT) * size;
    let y = fract(uv.y / MAIL_TILE_FT) * size;
    var v = 0.15;
    for (var row = -1; row <= 8; row++) {
        for (var col = -1; col <= 4; col++) {
            var cx = f32(col) * across;
            if row % 2 != 0 {
                cx += across / 2.0;
            }
            let cy = f32(row) * down;
            let dx = (x - cx + size * 1.5) % size - size / 2.0;
            let dy = (y - cy + size * 1.5) % size - size / 2.0;
            let off = abs(length(vec2<f32>(dx, dy)) - radius);
            if off < wire {
                v = max(v, (1.0 - off / wire) * select(0.7, 1.0, dy < 0.0));
            }
        }
    }
    return v;
}

fn drawn(in: FigureOut) -> vec4<f32> {
    var color = in.color;
    if in.mail > 0.5 {
        let facing = abs(normalize(cross(dpdx(in.rest), dpdy(in.rest))));
        var uv = in.rest.xy;
        if facing.x > facing.y && facing.x > facing.z {
            uv = in.rest.zy;
        } else if facing.y > facing.z {
            uv = in.rest.xz;
        }
        color *= 0.4 + 1.1 * mail_rings(uv);
    }
    var normal = normalize(cross(dpdx(in.from_camera), dpdy(in.from_camera)));
    let to_eye = normalize(frame.camera.xyz - in.at);
    if dot(normal, to_eye) < 0.0 {
        normal = -normal;
    }
    if in.glow > 0.5 {
        // Its own light, whatever falls on it, a little less on its underside so it keeps its shape.
        return vec4<f32>(fogged(to_srgb(color * (0.8 + 0.2 * normal.y)), in.at), 1.0);
    }
    var shaded = lit_inside(color, normal, in.day, INDOOR_SKY)
        + color * in.placed * air_facing(in.way, normal);
    let dark = frame.sky_misc.w;
    let near = smoothstep(RIM_GONE_FT, RIM_FULL_FT, distance(frame.camera.xyz, in.at));
    let rim = RIM_STRENGTH * near * (1.0 - RIM_DARK_CUT * dark)
        * pow(1.0 - max(dot(normalize(in.smooth_normal), to_eye), 0.0), RIM_POWER);
    shaded += RIM_COLOR * rim;
    return vec4<f32>(fogged(to_srgb(shaded), in.at), 1.0);
}

@fragment
fn fs(in: FigureOut) -> @location(0) vec4<f32> {
    return drawn(in);
}

struct SeeThrough {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) mask: u32,
}

// Someone stealthed, see-through: drawn on half of each pixel's four samples, so what's behind
// keeps the other half. The nearest of its faces still hides the rest of it, in any order.
@fragment
fn fs_stealthed(in: FigureOut) -> SeeThrough {
    return SeeThrough(drawn(in), 0x6u);
}

// The same with one sample a pixel, which has no half to draw on: every other pixel instead.
@fragment
fn fs_stealthed_single(in: FigureOut) -> @location(0) vec4<f32> {
    if ((u32(in.clip.x) + u32(in.clip.y)) & 1u) == 0u {
        discard;
    }
    return drawn(in);
}
