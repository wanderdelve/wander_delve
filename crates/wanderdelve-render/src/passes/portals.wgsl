// Portals' light (the client's portals.rs): a sheet standing in its opening, dark within, with fog or
// light welling out of its middle and a bright rim. Every pattern is worked out here, with no textures.
// A shape pass shader: it's joined to shapes.wgsl, for its inputs and the frame.

fn cell_hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise_2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let low = mix(cell_hash(i), cell_hash(i + vec2<f32>(1.0, 0.0)), f.x);
    let high = mix(cell_hash(i + vec2<f32>(0.0, 1.0)), cell_hash(i + 1.0), f.x);
    return mix(low, high, f.y);
}

fn noise_3(p: vec3<f32>) -> f32 {
    let i = floor(p.z);
    var f = fract(p.z);
    f = f * f * (3.0 - 2.0 * f);
    // The layers come round again after 97, so a long time doesn't make them coarse.
    let low = i - 97.0 * floor(i / 97.0);
    let high = i + 1.0 - 97.0 * floor((i + 1.0) / 97.0);
    return mix(noise_2(p.xy + low * 17.3), noise_2(p.xy + high * 17.3), f);
}

// A slow stray that keeps the patterns from looking like circles.
fn stray(p: vec2<f32>, far: f32, t: f32) -> vec2<f32> {
    let x = noise_2(p * 3.0 + t * 0.06);
    let y = noise_2(p * 3.0 + 40.0 - t * 0.05);
    return far * 4.0 * (vec2<f32>(x, y) - 0.5);
}

const FOG: i32 = 0;
const BILLOWS: i32 = 1;
const VEINS: i32 = 2;

// Noise that grows for ever out of the middle as `t` goes up, and shrinks into it as it goes down.
// Each layer fades in small and out large, and the next takes its place.
fn welling(p: vec2<f32>, t: f32, kind: i32) -> f32 {
    let whole = floor(t);
    let part = t - whole;
    var sum = 0.0;
    var weight = 0.0;
    for (var i = 0; i < 6; i++) {
        let k = f32(i) - part;
        let n = whole + f32(i);
        let id = n - 211.0 * floor(n / 211.0);
        var w = sin(3.14159 * (k + 1.0) / 6.0);
        w = w * w * exp2(-0.75 * k);
        let c = cos(id * 2.4);
        let s = sin(id * 2.4);
        let turned = vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y) * exp2(k);
        let off = vec2<f32>(cell_hash(vec2<f32>(id, 1.0)), cell_hash(vec2<f32>(id, 2.0))) * 80.0;
        var x = noise_2(turned + off);
        if kind == VEINS {
            x = 1.0 - abs(2.0 * x - 1.0);
        } else if kind == BILLOWS {
            x = abs(2.0 * x - 1.0) * 0.75 + 0.25 * x + 0.15;
        }
        sum += w * x;
        weight += w;
    }
    let mean = sum / weight;
    if kind == FOG {
        return 0.5 + (mean - 0.5) * 1.25;
    }
    return mean;
}

// How bright a pattern is at `p`, with the sheet 1 high and its middle at 0, `r` of the way out to
// the edge, at `t` seconds. They're numbered as the client's `pattern_number` gives them.
fn pattern_light(pattern: i32, p: vec2<f32>, r: f32, t: f32) -> f32 {
    let out = length(p);
    let way = p / max(out, 0.0001);
    switch pattern {
        // Welling fog.
        case 0 {
            return smoothstep(0.36, 0.78, welling(p * 2.2 + stray(p, 0.10, t), t * 0.28, FOG));
        }
        // Opening clouds.
        case 1 {
            let v = smoothstep(0.42, 0.86, welling(p * 1.7 + stray(p, 0.14, t), t * 0.26, BILLOWS));
            return v * v * 1.25;
        }
        // Pool rings.
        case 2 {
            let bent = noise_2(p * 5.0 + t * 0.15) * 3.2 + noise_2(p * 11.0 - t * 0.1);
            let ring = pow(0.5 + 0.5 * sin(r * 19.0 - t * 1.7 + bent), 4.0);
            let fog = welling(p * 2.5, t * 0.2, FOG);
            return ring * (1.0 - 0.45 * r) * (0.45 + 0.8 * fog) + 0.22 * smoothstep(0.3, 0.8, fog);
        }
        // Slow breath.
        case 3 {
            let fog = smoothstep(0.3, 0.78, welling(p * 2.3 + stray(p, 0.1, t), t * 0.24, FOG));
            let at = r + 0.28 * (noise_2(p * 4.0 + t * 0.1) - 0.5);
            var swell = 0.0;
            for (var i = 0; i < 2; i++) {
                let h = fract(t * 0.13 + f32(i) * 0.5);
                let behind = h * 1.9 - at;
                swell += smoothstep(-0.06, 0.10, behind) * exp(-max(behind, 0.0) * 3.4) * (1.0 - h * 0.5);
            }
            return fog * (0.34 + 1.7 * swell) + 0.3 * swell;
        }
        // Drawn threads.
        case 4 {
            let l = log(out + 0.06);
            let wide = noise_3(vec3<f32>(way * 3.2, l * 1.5 - t * 0.45));
            let fine = noise_3(vec3<f32>(way * 8.0, l * 1.9 - t * 0.7) + 9.0);
            let v = smoothstep(0.42, 0.82, 0.6 * wide + 0.4 * fine) * smoothstep(0.0, 0.35, r);
            return v + 0.5 * exp(-out * out * 60.0);
        }
        // Deep well.
        case 5 {
            let far = smoothstep(0.45, 0.8, welling(p * 4.4, t * 0.16, FOG)) * smoothstep(0.05, 0.55, r);
            let mid = smoothstep(0.45, 0.8, welling(p * 2.8, t * 0.27 + 5.3, FOG)) * smoothstep(0.2, 0.8, r);
            let near = smoothstep(0.42, 0.8, welling(p * 1.5 + stray(p, 0.1, t), t * 0.42 + 11.7, FOG));
            return far * 0.35 + mid * 0.6 + near * smoothstep(0.4, 1.0, r);
        }
        // Rising motes.
        case 6 {
            var v = 0.55 * smoothstep(0.36, 0.8, welling(p * 2.2 + stray(p, 0.1, t), t * 0.24, FOG));
            for (var i = 0; i < 26; i++) {
                let n = f32(i);
                let x = t * 0.11 + cell_hash(vec2<f32>(n, 3.0));
                let k = fract(x);
                let angle = 6.283 * cell_hash(vec2<f32>(n, floor(x) + 7.0));
                let far = 0.03 + 0.5 * k * k;
                let at = vec2<f32>(cos(angle), sin(angle) * 1.2) * far + 0.02 * sin(t * 0.8 + n);
                let size = 0.0035 + 0.010 * k;
                let off = p - at;
                let shown = smoothstep(0.0, 0.2, k) * (1.0 - smoothstep(0.75, 1.0, k));
                v += 1.1 * shown * exp(-dot(off, off) / (size * size));
            }
            return v;
        }
        // Ink veins.
        default {
            let f = welling(p * 1.5 + stray(p, 0.2, t), t * 0.22, VEINS);
            return pow(smoothstep(0.45, 0.98, f), 2.6) * 1.5 + 0.22 * smoothstep(0.4, 0.8, f);
        }
    }
}

// A portal: `color` its light's, `hot` its brightest parts', `repeat_scroll` its width over its
// height and its pattern, and `play` its own clock and how still it is, 0 to 1.
@fragment
fn fs_portal(in: ShapeOut) -> @location(0) vec4<f32> {
    let t = in.play.x;
    let still = in.play.y;
    let p = in.uv * vec2<f32>(in.repeat_scroll.x, 1.0);
    let edge = abs(in.uv) * 2.0;
    // A square with rounded corners, 1 at its edge, and circles toward its middle.
    let box = pow(pow(edge.x, 8.0) + pow(edge.y, 8.0), 0.125);
    if box > 1.0 {
        discard;
    }
    let r = mix(length(p) / 0.5, box, smoothstep(0.2, 1.0, box));
    let lit = in.color.rgb;
    let hot = in.hot.rgb;
    let deep = lit * 0.15 + vec3<f32>(0.005, 0.008, 0.02);
    let cover = 1.0 - smoothstep(0.965, 1.015, box);
    var v = 0.0;
    if cover > 0.0 {
        v = clamp(pattern_light(i32(in.repeat_scroll.y), p, r, t), 0.0, 1.25) * mix(1.0, 0.42, still);
    }
    var light = deep + lit * v * 0.85 + max(hot - lit * 0.6, vec3<f32>(0.0)) * smoothstep(0.55, 1.2, v) * 0.8;
    let way = p / max(length(p), 0.0001);
    let uneven = noise_3(vec3<f32>(way * 4.0, t * 0.35 - box * 2.0));
    let from_rim = (box - 0.955) / (0.022 + 0.03 * uneven);
    let rim = exp(-from_rim * from_rim) * mix(1.0, 0.16, still);
    light += (lit * 0.9 + hot * 0.5 * uneven) * rim * (0.45 + 0.8 * uneven);
    // A haze at its rim, which only adds light. The sheet ends at the opening, so it stays inside.
    let haze = lit * exp(-max(box - 0.97, 0.0) * 16.0) * 0.35;
    let shown = 1.0 - clamp((length(in.view) - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    let color = light * cover + haze * mix(1.0, 0.25, still) * (1.0 - cover);
    return vec4<f32>(color * shown, cover * shown);
}
