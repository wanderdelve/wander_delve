// How things fade (objects.wgsl, clutter.wgsl): by leaving out some of a pixel's samples, which
// average into steps of see-through, so nothing has to be sorted and no pattern of holes shows.

const SAMPLES: u32 = 4u;

// The samples, as a mask, that something showing `shown` of itself, 0 to 1, has of the pixel at
// `at`. How many goes by a fixed noise over the screen, which hides the steps, and which ones
// turn from pixel to pixel. `own` moves the pattern, so things one behind another don't leave out
// the same samples. What has 1 - `shown` of the same `own` is the mask's other samples.
fn samples_of(shown: f32, at: vec2<f32>, own: u32) -> u32 {
    let pixel = vec2<u32>(at) + vec2<u32>(own & 63u, (own >> 6u) & 63u);
    let noise = fract(52.9829189 * fract(dot(vec2<f32>(pixel), vec2<f32>(0.06711056, 0.00583715))));
    let count = min(u32(shown * f32(SAMPLES) + noise), SAMPLES);
    let some = (1u << count) - 1u;
    let turn = (pixel.x + 2u * pixel.y) % SAMPLES;
    return ((some << turn) | (some >> (SAMPLES - turn))) & ((1u << SAMPLES) - 1u);
}
