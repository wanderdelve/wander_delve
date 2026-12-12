//! A grid things placed by hand snap to, for any tool that places them: its size, 6 in to 4 ft,
//! on or off, and its lines drawn over the ground round the pointer, every fourth brighter.

use super::view::View;

/// The sizes it offers, ft.
pub const SIZES: [f64; 4] = [0.5, 1.0, 2.0, 4.0];
/// How far round the pointer its lines are drawn, ft.
pub const REACH_FT: f64 = 16.0;
/// Every how many lines one's brighter.
pub const MAJOR: i64 = 4;

/// The grid: whether things snap to it, and how far apart its lines are, ft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapGrid {
    pub on: bool,
    pub size: f64,
}

impl Default for SnapGrid {
    fn default() -> SnapGrid {
        SnapGrid { on: false, size: 2.0 }
    }
}

/// What a size's called.
pub fn size_name(size: f64) -> String {
    if size < 1.0 {
        format!("{} in", (size * 12.0).round())
    } else {
        format!("{size} ft")
    }
}

/// A line of the grid: whether it's one of the brighter, and its points along the ground, x and
/// z in feet.
pub type Line = (bool, Vec<[f64; 2]>);

impl SnapGrid {
    /// `at` on the grid where it's on, as it is where it's off.
    pub fn snap(&self, at: [f64; 2]) -> [f64; 2] {
        if !self.on {
            return at;
        }
        at.map(|v| (v / self.size).round() * self.size)
    }

    /// Its lines within `REACH_FT` of `around`, each with a point a line apart or a foot,
    /// whichever's nearer, so they lie over the ground's bumps.
    pub fn lines(&self, around: [f64; 2]) -> Vec<Line> {
        let n = (REACH_FT / self.size).floor() as i64;
        let middle = around.map(|v| (v / self.size).round() as i64);
        let step = self.size.min(1.0);
        let along: Vec<f64> = {
            let count = (2.0 * REACH_FT / step).round() as i64;
            (0..=count).map(|i| -REACH_FT + i as f64 * step).collect()
        };
        let mut out = Vec::new();
        for axis in 0..2 {
            for i in -n..=n {
                let line = middle[axis] + i;
                let at = line as f64 * self.size;
                let across = middle[1 - axis] as f64 * self.size;
                let points = along
                    .iter()
                    .map(|&t| match axis {
                        0 => [at, across + t],
                        _ => [across + t, at],
                    })
                    .collect();
                out.push((line.rem_euclid(MAJOR) == 0, points));
            }
        }
        out
    }

    /// Draws its lines round `around` over the view, on the ground.
    pub fn draw(&self, painter: &egui::Painter, view: &dyn View, around: [f64; 2]) {
        let minor = egui::Stroke::new(1.0, egui::Color32::from_white_alpha(150));
        let major = egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 208, 64));
        for (bright, points) in self.lines(around) {
            let shown: Vec<Option<egui::Pos2>> = points
                .iter()
                .map(|&p| view.screen(p, view.ground(p)).map(|s| egui::pos2(s[0], s[1])))
                .collect();
            for pair in shown.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    painter.line_segment([*a, *b], if bright { major } else { minor });
                }
            }
        }
    }
}
