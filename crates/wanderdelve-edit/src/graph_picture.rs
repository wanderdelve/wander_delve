//! A dungeon's graph drawn as a picture: a box for each section, side by side in order, holding a
//! box for each of its spaces, with lines for the paths, dashed where gated, and a colour for each
//! route. Spaces are laid out the layered way: rows by how many paths they are from the dungeon's
//! first space, so a path into the next section steps down across the gap between them, and each
//! row ordered to cross as few paths as it can, by moving each space toward the middle of those
//! it's joined to. Spare rooms, masses made from no space, float in grey just under the first space
//! their markings reach, with a faint line to each, or under the sections if they reach none.

use std::collections::{BTreeMap, VecDeque};

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};

use crate::graph::{Graph, SpaceKind};

type Color = [u8; 3];

const PAPER: Color = [244, 241, 234];
const INK: Color = [32, 36, 44];
const FAINT: Color = [110, 114, 122];
const SECTION_FILLS: [Color; 2] = [[230, 226, 216], [222, 228, 232]];
/// Each route's colour, in turn.
const ROUTES: [Color; 6] = [
    [36, 110, 185],
    [196, 92, 32],
    [46, 140, 84],
    [142, 68, 160],
    [180, 40, 70],
    [20, 140, 150],
];

/// Spare rooms' boxes and their colours.
const SPARE_W: f32 = 150.0;
const SPARE_H: f32 = 30.0;
const SPARE_FILL: Color = [214, 214, 214];
const SPARE_INK: Color = [120, 120, 120];

/// A spare room: a mass made from no space, found while massing. It's drawn in grey, joined to the
/// spaces of the masses its markings reach.
#[derive(Clone, Debug, PartialEq)]
pub struct Spare {
    pub name: String,
    pub joins: Vec<String>,
}

/// The spare rooms among `masses`, each joined to the spaces its markings in `marks` reach.
pub fn spares(masses: &[crate::masses::Mass], marks: &[crate::masses::Mark]) -> Vec<Spare> {
    let space_of = |id: &str| masses.iter().find(|m| m.id == id).and_then(|m| m.space.clone());
    masses
        .iter()
        .filter(|m| m.space.is_none())
        .map(|m| {
            let mut joins: Vec<String> = marks
                .iter()
                .filter_map(|k| match (k.from.mass == m.id, k.to.mass == m.id) {
                    (true, false) => space_of(&k.to.mass),
                    (false, true) => space_of(&k.from.mass),
                    _ => None,
                })
                .collect();
            joins.sort();
            joins.dedup();
            Spare {
                name: m.name.clone(),
                joins,
            }
        })
        .collect()
}

/// A space's box, in pixels.
pub const BOX_W: f32 = 184.0;
pub const BOX_H: f32 = 50.0;
const GAP_X: f32 = 26.0;
const GAP_Y: f32 = 46.0;
const PAD: f32 = 18.0;
const TITLE: f32 = 34.0;
const BETWEEN: f32 = 40.0;
const MARGIN: f32 = 24.0;

/// A kind's fill.
fn fill(kind: SpaceKind) -> Color {
    match kind {
        SpaceKind::Plain => [255, 255, 255],
        SpaceKind::Boss => [242, 196, 189],
        SpaceKind::Rest => [201, 228, 197],
        SpaceKind::Event => [243, 223, 162],
    }
}

/// Each space's row: how many paths it is from the dungeon's first space, gated ones too. A space
/// none of those reach starts again from the first row its section has, or the top.
pub fn ranks(graph: &Graph) -> BTreeMap<String, usize> {
    let near = |id: &str| -> Vec<String> {
        graph
            .paths
            .iter()
            .filter_map(|p| p.other(id))
            .map(String::from)
            .collect()
    };
    let mut order: Vec<&str> = graph
        .sections
        .iter()
        .flat_map(|s| s.spaces.iter().map(String::as_str))
        .collect();
    order.extend(graph.spaces.iter().map(|s| s.id.as_str()));
    let mut rank: BTreeMap<String, usize> = BTreeMap::new();
    for root in order {
        if rank.contains_key(root) || graph.space(root).is_none() {
            continue;
        }
        let kin = graph
            .section_of(root)
            .map(|s| s.spaces.as_slice())
            .unwrap_or_default();
        let start = kin.iter().filter_map(|o| rank.get(o)).min().copied().unwrap_or(0);
        rank.insert(root.to_string(), start);
        let mut queue = VecDeque::from([root.to_string()]);
        while let Some(id) = queue.pop_front() {
            let next = rank[&id] + 1;
            for other in near(&id) {
                if !rank.contains_key(&other) && graph.space(&other).is_some() {
                    rank.insert(other.clone(), next);
                    queue.push_back(other);
                }
            }
        }
    }
    rank
}

/// Section `section`'s spaces in rows: the first row's rank, and each row's spaces' ids in their
/// section's order.
pub fn layers(graph: &Graph, section: &str) -> (usize, Vec<Vec<String>>) {
    let Some(s) = graph.sections.iter().find(|s| s.id == section) else {
        return (0, Vec::new());
    };
    let rank = ranks(graph);
    let mine: Vec<(&String, usize)> = s
        .spaces
        .iter()
        .filter_map(|id| Some((id, *rank.get(id)?)))
        .collect();
    let Some(first) = mine.iter().map(|(_, r)| *r).min() else {
        return (0, Vec::new());
    };
    let last = mine.iter().map(|(_, r)| *r).max().unwrap_or(first);
    let mut rows = vec![Vec::new(); last - first + 1];
    for (id, r) in mine {
        rows[r - first].push(id.clone());
    }
    (first, rows)
}

/// Where everything in a graph goes, in pixels from its top left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub width: u32,
    pub height: u32,
    /// Each section's box, [left, top, right, bottom], in the graph's order.
    pub sections: Vec<[f32; 4]>,
    /// Each space's box's middle.
    pub spaces: BTreeMap<String, [f32; 2]>,
}

impl Laid {
    /// Space `id`'s box, [left, top, right, bottom].
    pub fn space_box(&self, id: &str) -> Option<[f32; 4]> {
        let [x, y] = self.spaces.get(id)?;
        Some([x - BOX_W / 2.0, y - BOX_H / 2.0, x + BOX_W / 2.0, y + BOX_H / 2.0])
    }
}

/// Where `graph`'s sections and spaces go, as the picture draws them.
pub fn layout(graph: &Graph) -> Laid {
    lay_out(graph, 0.0)
}

/// Each section's rows placed side by side, the spaces in each row in the order given.
fn place(rows: &[(usize, Vec<Vec<String>>)], legend: f32) -> Laid {
    let mut left = MARGIN;
    let mut sections = Vec::new();
    let mut spaces = BTreeMap::new();
    let mut bottom: f32 = MARGIN;
    let row_y = |rank: usize| MARGIN + TITLE + PAD + rank as f32 * (BOX_H + GAP_Y) + BOX_H / 2.0;
    for (first, layered) in rows {
        let widest = layered.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32;
        let width = PAD * 2.0 + widest * BOX_W + (widest - 1.0) * GAP_X;
        for (r, row) in layered.iter().enumerate() {
            let used = row.len() as f32 * BOX_W + (row.len() as f32 - 1.0) * GAP_X;
            let start = left + (width - used) / 2.0;
            for (i, id) in row.iter().enumerate() {
                let x = start + i as f32 * (BOX_W + GAP_X) + BOX_W / 2.0;
                spaces.insert(id.clone(), [x, row_y(first + r)]);
            }
        }
        let top = row_y(*first) - BOX_H / 2.0 - PAD - TITLE;
        let low = row_y(first + layered.len().max(1) - 1) + BOX_H / 2.0 + PAD;
        sections.push([left, top, left + width, low]);
        bottom = bottom.max(low);
        left += width + BETWEEN;
    }
    let width = (left - BETWEEN + MARGIN).max(320.0);
    Laid {
        width: width.ceil() as u32,
        height: (bottom + MARGIN + legend).ceil() as u32,
        sections,
        spaces,
    }
}

/// Lays `graph` out: each section's rows, then each row ordered, over a few sweeps, by the middle
/// of where the spaces it's joined to stand, in any section, so paths cross as little as they can.
fn lay_out(graph: &Graph, legend: f32) -> Laid {
    let mut rows: Vec<(usize, Vec<Vec<String>>)> =
        graph.sections.iter().map(|s| layers(graph, &s.id)).collect();
    let mut laid = place(&rows, legend);
    for _ in 0..4 {
        for (_, layered) in &mut rows {
            for row in layered.iter_mut() {
                let mut keyed: Vec<(f32, String)> = row
                    .iter()
                    .map(|id| {
                        let xs: Vec<f32> = graph
                            .paths
                            .iter()
                            .filter_map(|p| p.other(id))
                            .filter_map(|o| laid.spaces.get(o).map(|[x, _]| *x))
                            .collect();
                        let own = laid.spaces.get(id).map_or(0.0, |[x, _]| *x);
                        let key = match xs.is_empty() {
                            true => own,
                            false => (xs.iter().sum::<f32>() / xs.len() as f32 + own) / 2.0,
                        };
                        (key, id.clone())
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                *row = keyed.into_iter().map(|(_, id)| id).collect();
            }
        }
        laid = place(&rows, legend);
    }
    laid
}

/// An image to draw boxes, lines and text on.
pub(crate) struct Canvas<'f> {
    pub(crate) image: RgbaImage,
    font: FontRef<'f>,
}

/// The font pictures' text is in.
pub(crate) fn font() -> FontRef<'static> {
    FontRef::try_from_slice(include_bytes!(
        "../../wanderdelve-client/fonts/Inter-SemiBold.ttf"
    ))
    .expect("bundled font")
}

impl Canvas<'static> {
    /// A canvas over `image`.
    pub(crate) fn on(image: RgbaImage) -> Canvas<'static> {
        Canvas { image, font: font() }
    }
}

impl Canvas<'_> {
    fn dot(&mut self, x: i32, y: i32, c: Color) {
        if x >= 0 && y >= 0 && (x as u32) < self.image.width() && (y as u32) < self.image.height() {
            self.image
                .put_pixel(x as u32, y as u32, Rgba([c[0], c[1], c[2], 255]));
        }
    }

    pub(crate) fn rect(&mut self, [l, t, r, b]: [f32; 4], c: Color) {
        for x in l.round() as i32..r.round() as i32 {
            for y in t.round() as i32..b.round() as i32 {
                self.dot(x, y, c);
            }
        }
    }

    fn frame(&mut self, [l, t, r, b]: [f32; 4], c: Color, thick: f32) {
        self.rect([l, t, r, t + thick], c);
        self.rect([l, b - thick, r, b], c);
        self.rect([l, t, l + thick, b], c);
        self.rect([r - thick, t, r, b], c);
    }

    /// A line `width` wide from `a` to `b`, with gaps where `dashed`.
    fn line(&mut self, a: [f32; 2], b: [f32; 2], c: Color, width: f32, dashed: bool) {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = length.ceil().max(1.0) as i32;
        let r = width / 2.0;
        for i in 0..=steps {
            let along = i as f32;
            if dashed && (along / 8.0) as i32 % 2 == 1 {
                continue;
            }
            let t = along / steps as f32;
            let [x, y] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let ri = r.ceil() as i32;
            for dx in -ri..=ri {
                for dy in -ri..=ri {
                    if ((dx * dx + dy * dy) as f32) <= r * r + 0.25 {
                        self.dot(x.round() as i32 + dx, y.round() as i32 + dy, c);
                    }
                }
            }
        }
    }

    pub(crate) fn text_width(&self, text: &str, size: f32) -> f32 {
        let scaled = self.font.as_scaled(PxScale::from(size));
        text.chars()
            .map(|ch| scaled.h_advance(self.font.glyph_id(ch)))
            .sum()
    }

    /// `text` cut to fit in `room` pixels, with an ellipsis where it's cut.
    fn fitted(&self, text: &str, size: f32, room: f32) -> String {
        if self.text_width(text, size) <= room {
            return text.to_string();
        }
        let mut out: String = text.to_string();
        while !out.is_empty() && self.text_width(&format!("{out}…"), size) > room {
            out.pop();
        }
        format!("{}…", out.trim_end())
    }

    /// `text` with its baseline's left end at `at`.
    pub(crate) fn text(&mut self, text: &str, at: [f32; 2], size: f32, c: Color) {
        let font = self.font.clone();
        let scaled = font.as_scaled(PxScale::from(size));
        let mut cursor = at[0];
        for ch in text.chars() {
            let mut glyph = scaled.scaled_glyph(ch);
            glyph.position = point(cursor, at[1]);
            cursor += scaled.h_advance(glyph.id);
            if let Some(outline) = font.outline_glyph(glyph) {
                let min = outline.px_bounds().min;
                outline.draw(|i, j, alpha| {
                    let (x, y) = (min.x as i32 + i as i32, min.y as i32 + j as i32);
                    if x < 0 || y < 0 || x as u32 >= self.image.width() || y as u32 >= self.image.height() {
                        return;
                    }
                    let under = self.image.get_pixel(x as u32, y as u32).0;
                    let mix = |k: usize| (under[k] as f32 * (1.0 - alpha) + c[k] as f32 * alpha) as u8;
                    self.dot(x, y, [mix(0), mix(1), mix(2)]);
                });
            }
        }
    }
}

/// `graph` drawn, for the dungeon called `name`.
pub fn picture(graph: &Graph, name: &str, spare: &[Spare]) -> RgbaImage {
    let legend = 36.0 + 22.0 * graph.routes.len() as f32;
    let sized = lay_out(graph, 0.0);
    let anchor = |s: &Spare| s.joins.iter().find_map(|id| sized.space_box(id));
    let loose = spare.iter().filter(|s| anchor(s).is_none()).count();
    let across = (((sized.width as f32 - MARGIN * 2.0 + GAP_X) / (SPARE_W + GAP_X)).floor() as usize).max(1);
    let strip = match loose.div_ceil(across) {
        0 => 0.0,
        n => GAP_Y + n as f32 * (SPARE_H + GAP_X),
    };
    let laid = lay_out(graph, legend + strip);
    let spare_top = laid.height as f32 - legend - strip + GAP_Y;
    let (mut under, mut strayed) = (BTreeMap::<String, usize>::new(), 0);
    let spare_boxes: Vec<[f32; 4]> = spare
        .iter()
        .map(|s| match anchor(s) {
            // In the gap under its space, side by side with others there.
            Some([l, _, r, b]) => {
                let n = under.entry(format!("{l},{b}")).or_default();
                let left = (l + r) / 2.0 - SPARE_W / 2.0 + *n as f32 * (SPARE_W + 8.0);
                *n += 1;
                [left, b + 8.0, left + SPARE_W, b + 8.0 + SPARE_H]
            }
            None => {
                let (row, col) = (strayed / across, strayed % across);
                strayed += 1;
                let l = MARGIN + col as f32 * (SPARE_W + GAP_X);
                let t = spare_top + row as f32 * (SPARE_H + GAP_X);
                [l, t, l + SPARE_W, t + SPARE_H]
            }
        })
        .collect();
    let font = font();
    let mut c = Canvas {
        image: RgbaImage::from_pixel(laid.width, laid.height, Rgba([PAPER[0], PAPER[1], PAPER[2], 255])),
        font,
    };
    for (i, (s, rect)) in graph.sections.iter().zip(&laid.sections).enumerate() {
        c.rect(*rect, SECTION_FILLS[i % 2]);
        c.frame(*rect, FAINT, 1.0);
        let title = format!("{}. {}", s.order, s.name);
        let room = rect[2] - rect[0] - PAD * 2.0;
        let title = c.fitted(&title, 17.0, room);
        c.text(&title, [rect[0] + PAD, rect[1] + 24.0], 17.0, INK);
    }
    for p in &graph.paths {
        let (Some(a), Some(b)) = (laid.spaces.get(&p.between[0]), laid.spaces.get(&p.between[1])) else {
            continue;
        };
        c.line(*a, *b, INK, 2.0, p.gate);
    }
    for (s, rect) in spare.iter().zip(&spare_boxes) {
        let middle = [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0];
        for space in &s.joins {
            if let Some(at) = laid.spaces.get(space) {
                c.line(middle, *at, SPARE_INK, 1.0, true);
            }
        }
    }
    let gated: std::collections::HashSet<[&str; 2]> = graph
        .paths
        .iter()
        .filter(|p| p.gate)
        .flat_map(|p| {
            let [a, b] = [p.between[0].as_str(), p.between[1].as_str()];
            [[a, b], [b, a]]
        })
        .collect();
    let count = graph.routes.len() as f32;
    for (i, route) in graph.routes.iter().enumerate() {
        let shift = (i as f32 - (count - 1.0) / 2.0) * 6.0;
        let color = ROUTES[i % ROUTES.len()];
        let at = |id: &String| laid.spaces.get(id).map(|[x, y]| [x + shift, y + shift]);
        for step in route.spaces.windows(2) {
            if let (Some(a), Some(b)) = (at(&step[0]), at(&step[1])) {
                let gate = gated.contains(&[step[0].as_str(), step[1].as_str()]);
                c.line(a, b, color, 4.0, gate);
            }
        }
    }
    for space in &graph.spaces {
        let Some(rect) = laid.space_box(&space.id) else {
            continue;
        };
        c.rect(rect, fill(space.kind));
        c.frame(rect, INK, 2.0);
        let name = c.fitted(&space.name, 15.0, BOX_W - 16.0);
        c.text(&name, [rect[0] + 8.0, rect[1] + 21.0], 15.0, INK);
        let mut under = space.kind.name().to_string();
        if space.encounters > 0 {
            let groups = match space.encounters {
                1 => "1 encounter".to_string(),
                n => format!("{n} encounters"),
            };
            under = format!("{under} · {groups}");
        }
        c.text(&under, [rect[0] + 8.0, rect[1] + 40.0], 12.0, FAINT);
    }
    for (s, rect) in spare.iter().zip(&spare_boxes) {
        c.rect(*rect, SPARE_FILL);
        c.frame(*rect, SPARE_INK, 1.0);
        let name = c.fitted(&s.name, 13.0, SPARE_W - 14.0);
        c.text(&name, [rect[0] + 7.0, rect[1] + 20.0], 13.0, SPARE_INK);
    }
    let top = laid.height as f32 - legend + 6.0;
    let key = match spare.is_empty() {
        true => format!("{name}. Dashed paths are gated."),
        false => format!("{name}. Dashed paths are gated. Spare rooms are grey."),
    };
    c.text(&key, [MARGIN, top + 16.0], 14.0, INK);
    for (i, route) in graph.routes.iter().enumerate() {
        let y = top + 38.0 + 22.0 * i as f32;
        let color = ROUTES[i % ROUTES.len()];
        c.line([MARGIN, y - 5.0], [MARGIN + 28.0, y - 5.0], color, 4.0, false);
        c.text(&route.name, [MARGIN + 38.0, y], 14.0, INK);
    }
    c.image
}
