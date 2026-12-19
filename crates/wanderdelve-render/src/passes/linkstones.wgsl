// Linkstones' light (the client's linkstones.rs): a sphere with the portals' patterns wrapped round
// it, fog or light running up or down its surface, and a faint halo. It's a shape pass shader joined
// to portals.wgsl, for its noise. Its mesh is two balls round the stone's middle: one just over the
// stone, which the stone's drawn in, and a bigger one for the halo.

// Fog running along a sphere from the bottom of its axis to the top: even in size but for the ends.
// `way` is which way round the axis, and `u` how far along.
fn running(way: vec2<f32>, u: f32, t: f32, k: f32) -> f32 {
    let a = vec3<f32>(way * k, u * k - t);
    return 0.52 * noise_3(a + 5.0) + 0.28 * noise_3(a * 2.1 + 11.0) + 0.2 * noise_3(a * 4.4 + 2.0);
}

fn cloudy(p: vec3<f32>) -> f32 {
    return 0.5 * noise_3(p) + 0.27 * noise_3(p.yzx * 2.1 + 7.0) + 0.15 * noise_3(p.zxy * 4.3 + 3.0)
        + 0.08 * noise_3(p * 8.7);
}

fn crest(x: f32) -> f32 {
    return 1.0 - abs(2.0 * x - 1.0);
}

// How bright a pattern is at `q` on a sphere 1 in radius, seen along `ray`, at `t` seconds. They're
// numbered as the client's `pattern_number` gives them.
fn stone_light(pattern: i32, q: vec3<f32>, ray: vec3<f32>, t: f32) -> f32 {
    let way = q.xz / max(length(q.xz), 0.001);
    let u = 0.5 * log((1.0005 + q.y) / (1.0005 - q.y));
    let ends = 1.0 - smoothstep(0.90, 0.999, abs(q.y));
    let bent = vec2<f32>(noise_3(q * 2.0 + t * 0.05), noise_3(q * 2.0 + 9.0 - t * 0.05));
    let w = way + 0.35 * (bent - 0.5);
    let wu = u + 0.5 * (noise_3(q * 2.3 + 20.0 + t * 0.04) - 0.5);
    switch pattern {
        // Welling fog.
        case 0 {
            return smoothstep(0.36, 0.72, running(w, wu, t * 0.3, 1.25)) * ends;
        }
        // Opening clouds.
        case 1 {
            let f = running(w * 1.1, wu * 1.3, t * 0.28, 1.0);
            return (smoothstep(0.1, 0.62, abs(2.0 * f - 1.0) * 1.5) + smoothstep(0.55, 0.75, f)) * 0.6 * ends;
        }
        // Pool rings.
        case 2 {
            let ring = 0.5 + 0.5 * sin(u * 6.5 - t * 1.5 + 3.0 * noise_3(q * 2.6 + t * 0.1));
            return pow(ring, 4.0) * 0.95 * ends + 0.22 * smoothstep(0.35, 0.7, running(w, wu, t * 0.25, 1.2));
        }
        // Slow breath.
        case 3 {
            let fog = smoothstep(0.34, 0.7, running(w, wu, t * 0.26, 1.25)) * ends;
            let rough = 0.3 * (noise_3(q * 2.5) - 0.5);
            var swell = 0.0;
            for (var i = 0; i < 2; i++) {
                let h = fract(t * 0.13 + f32(i) * 0.5);
                let behind = h * 3.0 - 0.4 - (q.y + 1.0 + rough);
                swell += smoothstep(-0.1, 0.15, behind) * exp(-max(behind, 0.0) * 2.2);
            }
            return fog * (0.35 + 1.4 * swell) + 0.28 * swell;
        }
        // Drawn threads.
        case 4 {
            let wide = noise_3(vec3<f32>(way * 3.4, u * 0.8 - t * 0.4));
            let fine = noise_3(vec3<f32>(way * 8.0, u * 1.1 - t * 0.65) + 9.0);
            return smoothstep(0.42, 0.78, 0.6 * wide + 0.4 * fine) * ends;
        }
        // Deep well: layers of fog seen through the stone, the nearer ones quicker.
        case 5 {
            var v = 0.0;
            for (var i = 0; i < 4; i++) {
                let k = f32(i);
                let at = q + ray * (0.12 + 0.36 * k);
                let within = 1.0 - smoothstep(0.85, 1.02, length(at));
                let x = (at - vec3<f32>(0.0, t * (0.16 - 0.03 * k), 0.0)) * 1.9 + k * 9.0;
                let fog = smoothstep(0.46, 0.72, cloudy(x + 0.5 * noise_3(x * 1.1)));
                v += fog * within * (1.0 - 0.2 * k) * 0.72;
            }
            return v;
        }
        // Rising motes.
        case 6 {
            var v = 0.5 * smoothstep(0.38, 0.74, running(w, wu, t * 0.26, 1.25)) * ends;
            for (var i = 0; i < 40; i++) {
                let n = f32(i);
                let x = t * 0.10 + cell_hash(vec2<f32>(n, 3.0));
                let k = fract(x);
                let y = 1.9 * k - 0.95;
                let turn = floor(x) - 211.0 * floor(floor(x) / 211.0);
                let angle = 6.283 * cell_hash(vec2<f32>(n, turn + 7.0)) + k * 1.6;
                let off = q - vec3<f32>(vec2<f32>(cos(angle), sin(angle)) * sqrt(1.0 - y * y), y).xzy;
                let shown = smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.85, 1.0, k));
                v += 1.2 * shown * exp(-dot(off, off) / 0.0016);
            }
            return v;
        }
        // Ink veins.
        default {
            let fine = crest(noise_3(vec3<f32>(w * 3.0, wu * 3.0 - t * 0.55)));
            let f = 0.62 * crest(running(w * 1.15, wu * 1.15, t * 0.22, 1.2)) + 0.38 * fine;
            return (pow(smoothstep(0.72, 1.0, f), 2.2) * 1.35 + 0.2 * smoothstep(0.45, 0.9, f)) * ends;
        }
    }
}

// A stone: `color` its light's, `hot` its brightest parts', `repeat_scroll` its radius in feet, its
// pattern and 1 for fog that runs down, and `play` its clock. A corner's normal is its place from the
// stone's middle, and its first texture coordinate is 1 on the halo's ball.
@fragment
fn fs_linkstone(in: ShapeOut) -> @location(0) vec4<f32> {
    let radius = in.repeat_scroll.x;
    let eye = (in.normal + in.view) / radius;
    let ray = normalize(-in.view);
    // How near the line of sight comes to the stone's middle, and where, in its radii.
    let along = dot(eye, ray);
    let nearest = length(eye - ray * along);
    let soft = max(fwidth(nearest), 0.0005);
    let cover = 1.0 - smoothstep(1.0 - soft, 1.0, nearest);
    let lit = in.color.rgb;
    let hot = in.hot.rgb;
    let shown = 1.0 - clamp((length(in.view) - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0) * frame.fog.z;
    if in.uv.x > 0.5 {
        // Only the far side of its ball, so it's there once each way you look.
        if dot(in.normal, ray) < 0.0 {
            discard;
        }
        // The halo, all but gone at its ball's edge, which only adds light.
        let halo = exp(-max(nearest - 1.0, 0.0) * 3.25) * (1.0 - smoothstep(1.4, 1.98, nearest));
        return vec4<f32>(lit * 0.22 * halo * (1.0 - cover) * shown, 0.0);
    }
    if cover <= 0.0 {
        discard;
    }
    let side = vec3<f32>(1.0, 1.0 - 2.0 * in.repeat_scroll.z, 1.0);
    let at = normalize(eye + ray * (-along - sqrt(max(1.0 - nearest * nearest, 0.0))));
    let v = clamp(stone_light(i32(in.repeat_scroll.y), at * side, ray * side, in.play.x), 0.0, 1.25);
    let turned = 1.0 - max(dot(at, -ray), 0.0);
    let deep = lit * 0.15 + vec3<f32>(0.005, 0.008, 0.02);
    var light = deep + lit * v * 0.85;
    light += max(hot - lit * 0.6, vec3<f32>(0.0)) * smoothstep(0.55, 1.2, v) * 0.8;
    light += lit * pow(turned, 2.4) * 0.75 + hot * pow(turned, 7.0) * 0.35;
    return vec4<f32>(light, 1.0) * cover * shown;
}
