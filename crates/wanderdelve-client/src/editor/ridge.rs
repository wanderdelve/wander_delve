//! The ridge tool's ridge while it's being shaped: points joined by crests in a tree, three crests
//! at most meeting at a point, each crest's sides' angles at both its ends. It's raised by
//! `wanderdelve_edit::ridge` (`op`), and becomes plain ground when the tool's left.

use wanderdelve_edit::ops::Op;
use wanderdelve_edit::ridge::{MOST_CRESTS, Peak, SIDE_DEG};

/// How high a new point's crest is over the ground, feet.
pub const RISE_FT: f64 = 100.0;

/// How far along a crest from a point its side handles sit: a fifth of the way, this at most.
const SIDE_HANDLE_FT: f64 = 80.0;

/// A point of the ridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// X, Z in feet.
    pub at: [f64; 2],
    /// The ground's height here before the ridge, feet.
    pub ground: f64,
    /// Its crest's height when it's not an end, feet.
    pub height: f64,
}

/// A crest between two points, `a` and `b`, with its sides' angles, [left, right] looking from
/// `a` to `b`, at each end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crest {
    pub a: usize,
    pub b: usize,
    pub at_a: [f64; 2],
    pub at_b: [f64; 2],
}

/// Which side of a crest, looking from its `a` to its `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// The ridge being shaped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ridge {
    pub nodes: Vec<Node>,
    pub crests: Vec<Crest>,
    /// How jagged, a percent, 0 to 10.
    pub roughness: f64,
    pub seed: u64,
}

impl Ridge {
    /// How many crests meet at point `i`.
    pub fn crests_at(&self, i: usize) -> usize {
        self.crests.iter().filter(|c| c.a == i || c.b == i).count()
    }

    /// Whether point `i` is an end, on the ground.
    pub fn is_end(&self, i: usize) -> bool {
        self.crests_at(i) <= 1
    }

    /// Whether another crest can start at point `i`.
    pub fn can_branch(&self, i: usize) -> bool {
        self.crests_at(i) < MOST_CRESTS
    }

    /// Point `i`'s crest height: the ground at an end.
    pub fn height(&self, i: usize) -> f64 {
        let n = self.nodes[i];
        if self.is_end(i) { n.ground } else { n.height }
    }

    /// Adds a point at `at` over ground `ground`, joined to point `from` if given and another
    /// crest can start there; its index, or None.
    pub fn add(&mut self, at: [f64; 2], ground: f64, from: Option<usize>) -> Option<usize> {
        if from.is_some_and(|f| !self.can_branch(f)) {
            return None;
        }
        let i = self.nodes.len();
        self.nodes.push(Node {
            at,
            ground,
            height: ground + RISE_FT,
        });
        if let Some(a) = from {
            self.crests.push(Crest {
                a,
                b: i,
                at_a: [SIDE_DEG; 2],
                at_b: [SIDE_DEG; 2],
            });
        }
        Some(i)
    }

    /// Moves point `i` to `at` over ground `ground`, keeping its crest above the ground.
    pub fn place(&mut self, i: usize, at: [f64; 2], ground: f64) {
        let n = &mut self.nodes[i];
        n.at = at;
        n.ground = ground;
        n.height = n.height.max(ground + 1.0);
    }

    /// Sets point `i`'s crest height, kept above the ground.
    pub fn set_height(&mut self, i: usize, height: f64) {
        let n = &mut self.nodes[i];
        n.height = height.max(n.ground + 1.0);
    }

    /// Splits crest `c` with a new point `t` of the way along it, over ground `ground`, at the
    /// crest's height there; the new point's index.
    pub fn split(&mut self, c: usize, t: f64, ground: f64) -> usize {
        let crest = self.crests[c];
        let (a, b) = (self.nodes[crest.a], self.nodes[crest.b]);
        let at = [
            a.at[0] + (b.at[0] - a.at[0]) * t,
            a.at[1] + (b.at[1] - a.at[1]) * t,
        ];
        let height = self.height(crest.a) + (self.height(crest.b) - self.height(crest.a)) * t;
        let middle = [
            crest.at_a[0] + (crest.at_b[0] - crest.at_a[0]) * t,
            crest.at_a[1] + (crest.at_b[1] - crest.at_a[1]) * t,
        ];
        let i = self.nodes.len();
        self.nodes.push(Node {
            at,
            ground,
            height: height.max(ground + 1.0),
        });
        self.crests[c] = Crest {
            b: i,
            at_b: middle,
            ..crest
        };
        self.crests.push(Crest {
            a: i,
            b: crest.b,
            at_a: middle,
            at_b: crest.at_b,
        });
        i
    }

    /// Takes point `i` away into point `into`, a point it's joined to: `into` takes its other
    /// crests. False, changing nothing, when they aren't joined or too many crests would meet.
    pub fn merge(&mut self, i: usize, into: usize) -> bool {
        let Some(between) = self
            .crests
            .iter()
            .position(|c| (c.a, c.b) == (i, into) || (c.a, c.b) == (into, i))
        else {
            return false;
        };
        if self.crests_at(into) - 1 + self.crests_at(i) - 1 > MOST_CRESTS {
            return false;
        }
        self.crests.remove(between);
        for c in &mut self.crests {
            if c.a == i {
                c.a = into;
            }
            if c.b == i {
                c.b = into;
            }
        }
        self.remove_node(i);
        true
    }

    /// Takes point `i` away with its crests, for a point only just added.
    pub fn remove(&mut self, i: usize) {
        self.crests.retain(|c| c.a != i && c.b != i);
        self.remove_node(i);
    }

    fn remove_node(&mut self, i: usize) {
        self.nodes.remove(i);
        for c in &mut self.crests {
            c.a -= usize::from(c.a > i);
            c.b -= usize::from(c.b > i);
        }
    }

    /// The crest nearest `at`, with how far along it the nearest place is and how far off.
    pub fn nearest_crest(&self, at: [f64; 2]) -> Option<(usize, f64, f64)> {
        self.crests
            .iter()
            .enumerate()
            .map(|(c, crest)| {
                let (t, off) = along(self.nodes[crest.a].at, self.nodes[crest.b].at, at);
                (c, t, off)
            })
            .min_by(|x, y| x.2.total_cmp(&y.2))
    }

    /// Crest `c`'s sides' angles at point `i`, one of its ends, [left, right] looking from `a`.
    pub fn sides_at(&self, c: usize, i: usize) -> [f64; 2] {
        let crest = self.crests[c];
        if crest.a == i { crest.at_a } else { crest.at_b }
    }

    /// Sets crest `c`'s side's angle at point `i`, 5° to 85°.
    pub fn set_side(&mut self, c: usize, i: usize, side: Side, angle: f64) {
        let crest = &mut self.crests[c];
        let sides = if crest.a == i {
            &mut crest.at_a
        } else {
            &mut crest.at_b
        };
        sides[side as usize] = angle.clamp(5.0, 85.0);
    }

    /// Where crest `c`'s handles near point `i` sit along it: x, z and the crest's height there.
    pub fn handle_spot(&self, c: usize, i: usize) -> ([f64; 2], f64) {
        let crest = self.crests[c];
        let other = if crest.a == i { crest.b } else { crest.a };
        let (p, q) = (self.nodes[i].at, self.nodes[other].at);
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        let t = (length / 5.0).min(SIDE_HANDLE_FT) / length.max(1.0);
        let h = self.height(i) + (self.height(other) - self.height(i)) * t;
        ([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t], h)
    }

    /// Which way crest `c`'s side `side` faces, a unit vector in x, z.
    pub fn outward(&self, c: usize, side: Side) -> [f64; 2] {
        let crest = self.crests[c];
        let (a, b) = (self.nodes[crest.a].at, self.nodes[crest.b].at);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dz).max(1e-9);
        // Looking along +x, the left is -z, north.
        let left = [dz / length, -dx / length];
        match side {
            Side::Left => left,
            Side::Right => [-left[0], -left[1]],
        }
    }

    /// Where crest `c`'s side `side` handle near point `i` sits: at the foot of that side, over
    /// ground `ground_at` gives, x and z.
    pub fn side_handle(
        &self,
        c: usize,
        i: usize,
        side: Side,
        ground_at: impl Fn([f64; 2]) -> f64,
    ) -> [f64; 2] {
        let (spot, h) = self.handle_spot(c, i);
        let angle = self.sides_at(c, i)[side as usize].to_radians();
        let out = self.outward(c, side);
        // The foot's where the side meets the ground: walk out to it, as the ground may rise.
        let mut d = (h - ground_at(spot)).max(1.0) / angle.tan();
        for _ in 0..4 {
            let foot = [spot[0] + out[0] * d, spot[1] + out[1] * d];
            d = (h - ground_at(foot)).max(1.0) / angle.tan();
        }
        [spot[0] + out[0] * d, spot[1] + out[1] * d]
    }

    /// The angle crest `c`'s side has near point `i` with its foot at `foot`, over ground
    /// `ground` there.
    pub fn angle_to(&self, c: usize, i: usize, side: Side, foot: [f64; 2], ground: f64) -> f64 {
        let (spot, h) = self.handle_spot(c, i);
        let out = self.outward(c, side);
        let d = ((foot[0] - spot[0]) * out[0] + (foot[1] - spot[1]) * out[1]).max(1.0);
        (h - ground).max(1.0).atan2(d).to_degrees().clamp(5.0, 85.0)
    }

    /// The operation that raises it, when it has a peak: three points or more.
    pub fn op(&self) -> Option<Op> {
        if self.nodes.len() < 3 || self.crests.len() != self.nodes.len() - 1 {
            return None;
        }
        // Lay the tree out from point 0, each point after the one it joins.
        let mut order = vec![0];
        let mut place = vec![usize::MAX; self.nodes.len()];
        place[0] = 0;
        let mut points = vec![self.peak(0)];
        let mut k = 0;
        while k < order.len() {
            let here = order[k];
            for crest in &self.crests {
                let (next, from, to) = if crest.a == here {
                    (crest.b, crest.at_a, crest.at_b)
                } else if crest.b == here {
                    (crest.a, swap(crest.at_b), swap(crest.at_a))
                } else {
                    continue;
                };
                if place[next] != usize::MAX {
                    continue;
                }
                place[next] = order.len();
                order.push(next);
                let mut peak = self.peak(next);
                peak.joins = Some(place[here] + 1);
                peak.sides = Some(to);
                peak.from_sides = Some(from);
                points.push(peak);
            }
            k += 1;
        }
        (points.len() == self.nodes.len()).then_some(Op::Ridge {
            points,
            roughness: self.roughness,
            seed: self.seed,
        })
    }

    fn peak(&self, i: usize) -> Peak {
        let n = self.nodes[i];
        match self.is_end(i) {
            true => Peak::end(n.at),
            false => Peak::new(n.at, n.height),
        }
    }
}

fn swap(sides: [f64; 2]) -> [f64; 2] {
    [sides[1], sides[0]]
}

/// How far along the line from `a` to `b` the nearest place to `p` is, 0 to 1, and how far off.
pub fn along(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> (f64, f64) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length2 = (dx * dx + dz * dz).max(1e-9);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / length2).clamp(0.0, 1.0);
    (t, (a[0] + t * dx - p[0]).hypot(a[1] + t * dz - p[1]))
}
