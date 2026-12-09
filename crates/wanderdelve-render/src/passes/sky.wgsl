// The sky: one triangle over the whole screen, each pixel the sky's color the way it looks.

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

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let p = frame.sky_from_clip * vec4<f32>(in.ndc, 1.0, 1.0);
    return vec4<f32>(sky_color(normalize(p.xyz / p.w)), 1.0);
}
