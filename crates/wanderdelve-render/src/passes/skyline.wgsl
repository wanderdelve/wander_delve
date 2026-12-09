// The skyline (skyline.rs): far land's outlines, drawn flat after the sky and before everything
// else, so the ground covers them where it's drawn. Each takes the sky's colour just behind it,
// darkened, and fades toward it further off, carrying on from where the ground's fog stops, so
// nearer ranges stand out from further ones.

// The skyline's colour where the fog's thickest, as a share of the sky's.
const DARK = vec3<f32>(0.5, 0.55, 0.5);
// How far past the fog's thickest the rest of the way to the sky is mostly faded.
const FADE_FT = 15000.0;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vs(@location(0) at: vec3<f32>) -> Out {
    var out: Out;
    out.world = at;
    out.clip = frame.view_projection * vec4<f32>(at, 1.0);
    // At infinity's depth, so never clipped: it neither tests nor writes depth.
    out.clip.z = 0.0;
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let toward = in.world - frame.camera.xyz;
    let sky = sky_color(normalize(toward));
    let past = max(length(toward.xz) - frame.fog.y, 0.0);
    let haze = frame.fog.z + (1.0 - frame.fog.z) * (1.0 - exp(-past / FADE_FT));
    return vec4<f32>(mix(sky * DARK, sky, haze), 1.0);
}
