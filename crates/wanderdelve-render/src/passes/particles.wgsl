// Ability effects' particles (particles.rs): camera-facing quads, or ones lying flat, each worked
// out from when and how it was let go. Glowing and solid ones blend alike, by premultiplied alpha:
// a glowing one writes no alpha, so it only adds light.

struct Look {
    // The camera's right and up, and in right.w the scene's seconds now.
    right: vec4<f32>,
    up: vec4<f32>,
}

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var sheet: texture_2d_array<f32>;
@group(1) @binding(2) var sheet_sampler: sampler;

const FADE_OUT_S: f32 = 0.15;

struct ParticleIn {
    @location(0) origin: vec4<f32>,
    @location(1) velocity: vec4<f32>,
    @location(2) motion: vec4<f32>,
    @location(3) shape: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) color_end: vec4<f32>,
    @location(6) paint: vec4<f32>,
}

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) alpha: f32,
    @location(3) solid: f32,
    @location(4) @interpolate(flat) cell: i32,
}

@vertex
fn vs(@builtin(vertex_index) index: u32, p: ParticleIn) -> ParticleOut {
    var out: ParticleOut;
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let corner = corners[index];
    let now = look.right.w;
    let t = now - p.origin.w;
    let u = t / p.velocity.w;
    let fading = (now - p.shape.w) / FADE_OUT_S;
    if u < 0.0 || u >= 1.0 || fading >= 1.0 {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let gravity = p.motion.x;
    let drag = p.motion.y;
    var carried = t;
    if drag > 0.001 {
        carried = (1.0 - exp(-drag * t)) / drag;
    }
    var at = p.origin.xyz + p.velocity.xyz * carried;
    at.y = max(at.y - 0.5 * gravity * t * t, p.paint.x);
    let size = mix(p.motion.z, p.motion.w, u) * 0.5;
    var place: vec3<f32>;
    if p.paint.y > 0.5 {
        // Flat on the ground, a little over it.
        place = at + vec3<f32>(corner.x, 0.0, corner.y) * size + vec3<f32>(0.0, 0.15, 0.0);
    } else {
        let right = look.right.xyz;
        let up = look.up.xyz;
        var along = vec2<f32>(1.0, 0.0);
        var reach = 1.0;
        if p.shape.x > 0.0 {
            // Drawn out along the way it's going, as seen.
            var moving = p.velocity.xyz;
            if drag > 0.001 {
                moving *= exp(-drag * t);
            }
            moving.y -= gravity * t;
            let seen = vec2<f32>(dot(moving, right), dot(moving, up));
            let speed = length(seen);
            if speed > 0.01 {
                along = seen / speed;
                reach = 1.0 + p.shape.x * speed * 0.12;
            }
        } else {
            let turn = p.shape.z + p.shape.y * t * 6.2832;
            along = vec2<f32>(cos(turn), sin(turn));
        }
        let side = vec2<f32>(-along.y, along.x);
        let flat = (along * corner.x * reach + side * corner.y) * size;
        place = at + right * flat.x + up * flat.y;
    }
    out.clip = frame.view_projection * vec4<f32>(place, 1.0);
    out.uv = vec2<f32>(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5);
    out.color = mix(p.color.rgb, p.color_end.rgb, u);
    // In quickly, out over the rest, and thinned by the fog.
    let ft = length(place - frame.camera.xyz);
    let fog = clamp((ft - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    out.alpha = p.color.a * smoothstep(0.0, 0.08, u) * (1.0 - u * u) * (1.0 - clamp(fading, 0.0, 1.0)) * (1.0 - fog);
    out.solid = p.color_end.a;
    out.cell = i32(p.paint.z);
    return out;
}

@fragment
fn fs(in: ParticleOut) -> @location(0) vec4<f32> {
    let shape = textureSample(sheet, sheet_sampler, in.uv, in.cell).r;
    let alpha = shape * in.alpha;
    if alpha < 0.002 {
        discard;
    }
    return vec4<f32>(in.color * alpha, alpha * in.solid);
}
