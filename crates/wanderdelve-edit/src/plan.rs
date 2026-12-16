//! Plan overlays and terrain-only sight from each hub to every other hub.
use crate::{Editing, map::Area, outlines::inside};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};
use wanderdelve_ground::CELL_FT;
type Point = [f64; 2];
type Color = [u8; 3];
const INK: Color = [19, 25, 35];

impl Editing {
    pub fn hub_sight(&self, zone: &str) -> Result<Value, String> {
        let z = self.zone(zone)?;
        let hubs: Vec<_> = self
            .pins("hubs")?
            .into_iter()
            .filter(|h| inside(&z.points, h.at))
            .collect();
        let heights = hubs
            .iter()
            .map(|h| {
                self.terrain
                    .height_at(h.at[0], h.at[1])
                    .ok_or_else(|| format!("no ground at hub {}", h.id))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut visible = vec![];
        let mut checked = 0;
        for (i, a) in hubs.iter().enumerate() {
            for (j, b) in hubs.iter().enumerate().skip(i + 1) {
                checked += 1;
                let [dx, dz] = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
                let distance = dx.hypot(dz);
                let steps = (distance / CELL_FT).ceil() as usize;
                let mut ab = true;
                let mut ba = true;
                for k in 1..steps {
                    let t = k as f64 / steps as f64;
                    if let Some(h) = self.terrain.height_at(a.at[0] + dx * t, a.at[1] + dz * t) {
                        let rise = h - (heights[i] * (1. - t) + heights[j] * t);
                        ab &= rise <= 6. + 14. * t;
                        ba &= rise <= 20. - 14. * t;
                        if !ab && !ba {
                            break;
                        }
                    }
                }
                if ab || ba {
                    visible
                        .push(json!({"from":a.id,"to":b.id,"distance":distance,"forward":ab,"reverse":ba}));
                }
            }
        }
        Ok(json!({"hubs":hubs,"checked":checked,"visible":visible}))
    }

    pub fn draw_plan(
        &self,
        picture: &mut RgbaImage,
        area: Area,
        zone: Option<&str>,
    ) -> Result<Value, String> {
        let zone = zone.map(|id| self.zone(id)).transpose()?;
        let here = |p| zone.as_ref().is_none_or(|z| inside(&z.points, p));
        let mut canvas = Canvas {
            picture,
            area,
            labels: vec![],
        };
        let mut counts = json!({"locations":0,"regions":0,"forces":0,"hubs":0,"camps":0});
        if let Some(z) = &zone {
            canvas.ring(&z.points, [255, 255, 255]);
        }
        for l in self.locations() {
            if l.points.is_empty() {
                continue;
            }
            let center = [0, 1].map(|d| l.points.iter().map(|p| p[d]).sum::<f64>() / l.points.len() as f64);
            if !here(center) {
                continue;
            }
            if !l.region.is_empty() {
                canvas.ring(&l.region, [159, 202, 255]);
                inc(&mut counts, "regions");
            }
            canvas.ring(&l.points, [255, 242, 156]);
            canvas.labels.push((center, l.name, [255, 242, 156]));
            inc(&mut counts, "locations");
        }
        for (id, r) in self.package.lands[&self.land].records.of("forces") {
            if zone.as_ref().is_some_and(|z| {
                r.get("zone")
                    .and_then(Value::as_str)
                    .or_else(|| id.split_once('/').map(|p| p.0))
                    != Some(&z.id)
            }) {
                continue;
            }
            let c = r
                .get("color")
                .and_then(Value::as_str)
                .and_then(|v| u32::from_str_radix(v.trim_start_matches('#'), 16).ok())
                .unwrap_or(0xed7542);
            let color = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
            let mut label = None;
            for stroke in r.get("strokes").and_then(Value::as_array).into_iter().flatten() {
                let path: Vec<Point> =
                    serde_json::from_value(stroke.clone()).map_err(|_| format!("invalid force {id}"))?;
                for pair in path.windows(2) {
                    canvas.line(pair[0], pair[1], color);
                }
                if let [.., a, b] = path.as_slice() {
                    let angle = (b[1] - a[1]).atan2(b[0] - a[0]);
                    for d in [-0.5, 0.5] {
                        canvas.line(
                            *b,
                            [
                                b[0] - 10. * area.ft_per_px * (angle + d).cos(),
                                b[1] - 10. * area.ft_per_px * (angle + d).sin(),
                            ],
                            color,
                        );
                    }
                    label.get_or_insert(*a);
                }
            }
            for p in r.get("loci").and_then(Value::as_array).into_iter().flatten() {
                let p = serde_json::from_value(p.clone()).map_err(|_| format!("invalid locus in {id}"))?;
                canvas.pin(p, color, 6);
                label = Some(p);
            }
            if let Some(p) = label {
                canvas.labels.push((
                    p,
                    r.get("name").and_then(Value::as_str).unwrap_or(id).to_string(),
                    color,
                ));
            }
            inc(&mut counts, "forces");
        }
        for (kind, c, radius) in [("camps", [255, 154, 105], 3), ("hubs", [116, 254, 234], 5)] {
            for h in self.pins(kind)?.into_iter().filter(|h| here(h.at)) {
                canvas.pin(h.at, c, radius);
                canvas
                    .labels
                    .push((h.at, if h.name.is_empty() { h.id } else { h.name }, c));
                inc(&mut counts, kind);
            }
        }
        // Prioritize landmarks over dense clusters of camps.
        canvas.labels.sort_by_key(|(_, _, c)| match c {
            [255, 154, 105] => 0,
            [255, 242, 156] => 1,
            [116, 254, 234] => 3,
            _ => 2,
        });
        counts["unplacedLabels"] = Value::Array(canvas.names());
        Ok(counts)
    }
}
fn inc(v: &mut Value, key: &str) {
    v[key] = json!(v[key].as_u64().unwrap_or(0) + 1);
}
struct Canvas<'a> {
    picture: &'a mut RgbaImage,
    area: Area,
    labels: Vec<(Point, String, Color)>,
}
impl Canvas<'_> {
    fn px(&self, p: Point) -> Point {
        [0, 1].map(|i| (p[i] - self.area.from[i]) / self.area.ft_per_px)
    }
    fn dot(&mut self, x: i32, y: i32, c: Color) {
        if let Some(pixel) = self.picture.get_pixel_mut_checked(x as u32, y as u32) {
            *pixel = Rgba([c[0], c[1], c[2], 255]);
        }
    }
    fn line(&mut self, a: Point, b: Point, c: Color) {
        let [x, y] = self.px(a);
        let [u, v] = self.px(b);
        let (dx, dy) = (u - x, v - y);
        // Clip the segment before stepping along it, including at high zoom.
        let (mut start, mut end) = (0f64, 1f64);
        for (p, d, limit) in [(x, dx, self.picture.width()), (y, dy, self.picture.height())] {
            if d == 0. {
                if p < 0. || p > limit as f64 {
                    return;
                }
                continue;
            }
            let (a, b) = (-p / d, (limit as f64 - p) / d);
            start = start.max(a.min(b));
            end = end.min(a.max(b));
        }
        if start > end {
            return;
        }
        let n = ((end - start) * dx.abs().max(dy.abs())).ceil().max(1.) as i32;
        for i in 0..=n {
            let t = start + (end - start) * i as f64 / n as f64;
            self.dot((x + dx * t).round() as i32, (y + dy * t).round() as i32, c);
        }
    }
    fn ring(&mut self, points: &[Point], c: Color) {
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            self.line(a, b, c);
        }
    }
    fn pin(&mut self, p: Point, c: Color, r: i32) {
        let [x, y] = self.px(p);
        if !self.in_view(x, y) {
            return;
        }
        for dx in -r..=r {
            for dy in -r..=r {
                let d = dx * dx + dy * dy;
                if d <= r * r {
                    self.dot(
                        x as i32 + dx,
                        y as i32 + dy,
                        if d <= (r - 1) * (r - 1) { c } else { INK },
                    );
                }
            }
        }
    }
    fn in_view(&self, x: f64, y: f64) -> bool {
        x >= 0. && y >= 0. && x < self.picture.width() as f64 && y < self.picture.height() as f64
    }
    fn names(&mut self) -> Vec<Value> {
        let mut unplaced = vec![];
        let font = FontRef::try_from_slice(include_bytes!(
            "../../wanderdelve-client/fonts/Inter-SemiBold.ttf"
        ))
        .expect("bundled map font");
        let scaled = font.as_scaled(PxScale::from(15.));
        let mut used: Vec<[i32; 4]> = vec![];
        for (p, name, c) in std::mem::take(&mut self.labels).into_iter().rev() {
            let [x, y] = self.px(p);
            if !self.in_view(x, y) || name.is_empty() {
                continue;
            }
            let w = name
                .chars()
                .map(|ch| scaled.h_advance(font.glyph_id(ch)))
                .sum::<f32>()
                .ceil() as i32
                + 8;
            let (x, y) = (x as i32, y as i32);
            let candidates = [
                (x + 8, y - 9),
                (x - 8 - w, y - 9),
                (x - w / 2, y + 8),
                (x - w / 2, y - 26),
            ];
            let Some((left, top)) = candidates.into_iter().find(|&(l, t)| {
                l >= 0
                    && l + w <= self.picture.width() as i32
                    && t >= 0
                    && t + 18 <= self.picture.height() as i32
                    && !used
                        .iter()
                        .any(|&[a, b, d, e]| l < d && l + w > a && t < e && t + 18 > b)
            }) else {
                unplaced.push(json!({"name":name,"at":p}));
                continue;
            };
            used.push([left - 5, top - 5, left + w + 5, top + 23]);
            for i in left..(left + w).min(self.picture.width() as i32) {
                for j in top..top + 18 {
                    self.dot(i, j, INK);
                }
            }
            let mut cursor = left as f32 + 4.;
            for ch in name.chars() {
                let mut glyph = scaled.scaled_glyph(ch);
                glyph.position = point(cursor, top as f32 + 13.);
                cursor += scaled.h_advance(glyph.id);
                if let Some(outline) = font.outline_glyph(glyph) {
                    let min = outline.px_bounds().min;
                    outline.draw(|i, j, alpha| {
                        self.dot(
                            min.x as i32 + i as i32,
                            min.y as i32 + j as i32,
                            [0, 1, 2].map(|k| (INK[k] as f32 * (1. - alpha) + c[k] as f32 * alpha) as u8),
                        )
                    });
                }
                if cursor > self.picture.width() as f32 {
                    break;
                }
            }
        }
        unplaced
    }
}
