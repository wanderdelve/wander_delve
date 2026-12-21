// The marks over NPCs' heads (marks.rs): a ! or a ? in its colour with a dark edge, facing the
// camera, the same size on screen however far, tested against the scene's depth where it stands,
// so whatever's nearer hides it, a trunk cutting across it as it would anything.

struct View {
    // The picture's width over its height.
    aspect: vec4<f32>,
}

@group(1) @binding(0) var<uniform> view: View;

struct MarkIn {
    // Where it stands, and in w how far up the screen from there its foot is, as a share of the
    // picture's height.
    @location(0) at: vec4<f32>,
    // Its colour, and in w its height as a share of the picture's.
    @location(1) look: vec4<f32>,
    // In x, 1 for a ? and 0 for a !.
    @location(2) kind: vec4<f32>,
}

struct MarkOut {
    @builtin(position) clip: vec4<f32>,
    // Where in the mark, in its heights: x across from its middle, y up from its foot.
    @location(0) p: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) @interpolate(flat) ask: f32,
}

// How far past its shape the box reaches, for the edge.
const MARGIN: f32 = 0.12;
const HALF_WIDE: f32 = 0.3;
// How thick the dark edge is, in heights.
const EDGE: f32 = 0.055;
const DARK = vec3<f32>(0.0, 0.0, 0.0);

@vertex
fn vs(@builtin(vertex_index) index: u32, m: MarkIn) -> MarkOut {
    var out: MarkOut;
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
        vec2(-1.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let corner = corners[index];
    let p = vec2<f32>(corner.x * (HALF_WIDE + MARGIN), mix(-MARGIN, 1.0 + MARGIN, corner.y));
    let height = m.look.w;
    var clip = frame.view_projection * vec4<f32>(m.at.xyz, 1.0);
    // Clip space spans 2 for the picture's height, and across for its width.
    let up = (m.at.w + p.y * height) * 2.0;
    let across = p.x * height * 2.0 / view.aspect.x;
    clip.x += across * clip.w;
    clip.y += up * clip.w;
    out.clip = clip;
    out.p = p;
    out.color = m.look.rgb;
    out.ask = m.kind.x;
    return out;
}

// How far `p` is from the segment `a` to `b`, less `r`.
fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let along = b - a;
    let t = clamp(dot(p - a, along) / dot(along, along), 0.0, 1.0);
    return length(p - a - along * t) - r;
}

// How far `p` is outside a !, in heights.
fn bang(p: vec2<f32>) -> f32 {
    let bar = segment(p, vec2(0.0, 0.42), vec2(0.0, 0.9), 0.1);
    let dot_ = length(p - vec2(0.0, 0.1)) - 0.1;
    return min(bar, dot_);
}

// How far `p` is outside a ?, in heights: a hook over the right, down to a short stem, and a dot.
fn ask(p: vec2<f32>) -> f32 {
    let middle = vec2<f32>(0.0, 0.7);
    let radius = 0.21;
    let thick = 0.075;
    let off = p - middle;
    let angle = atan2(off.y, off.x);
    // The hook runs from its tip on the left, over the top and round the right to its bottom.
    let tip = middle + radius * vec2<f32>(cos(2.7), sin(2.7));
    let foot = middle + vec2<f32>(0.0, -radius);
    var hook: f32;
    if angle > 2.7 || angle < -1.5708 {
        hook = min(length(p - tip), length(p - foot)) - thick;
    } else {
        hook = abs(length(off) - radius) - thick;
    }
    let stem = segment(p, foot, vec2(0.0, 0.4), thick);
    let dot_ = length(p - vec2(0.0, 0.1)) - 0.095;
    return min(min(hook, stem), dot_);
}

@fragment
fn fs(in: MarkOut) -> @location(0) vec4<f32> {
    var d: f32;
    if in.ask > 0.5 {
        d = ask(in.p);
    } else {
        d = bang(in.p);
    }
    let px = max(fwidth(d), 1e-4);
    let fill = clamp(0.5 - d / px, 0.0, 1.0);
    let edged = clamp(0.5 - (d - EDGE) / px, 0.0, 1.0);
    if edged < 0.002 {
        discard;
    }
    let color = mix(DARK, in.color, fill);
    let alpha = max(fill, edged * 0.85);
    return vec4<f32>(color * alpha, alpha);
}
