//! The ground the erosion tools work on: points clicked round it, joined into a ring, or the
//! whole Land.

/// The erosion tools' area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    /// The points clicked round it, x and z in feet, in order.
    pub points: Vec<[f64; 2]>,
    /// Whether it's all the Land's ground, whatever points there are.
    pub whole: bool,
}

impl Area {
    /// Adds a point at `at`, unless it's the whole Land.
    pub fn click(&mut self, at: [f64; 2]) {
        if !self.whole {
            self.points.push(at);
        }
    }

    /// Takes away the last point; false when there was none.
    pub fn take_last(&mut self) -> bool {
        self.points.pop().is_some()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    /// The ring to work on, None for the whole Land; or nothing while fewer than three points
    /// are down.
    pub fn ring(&self) -> Option<Option<Vec<[f64; 2]>>> {
        match (self.whole, self.points.len()) {
            (true, _) => Some(None),
            (false, n) if n >= 3 => Some(Some(self.points.clone())),
            _ => None,
        }
    }
}
