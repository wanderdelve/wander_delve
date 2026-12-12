//! The Biome tool as the editor's view runs it: which biome it paints, or none to give the ground
//! back to its climate, its sparse ground or not, how (a brush, an area laid as a polygon, or a
//! fill from a click), and the ground it keeps to. The painting is `wanderdelve_edit`'s.

use wanderdelve_edit::biomes::paint::{Only, Shape};

use super::polygon::Polygon;

/// How the Biome tool paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// While the left button's held, in a circle the brush's size.
    Brush,
    /// Inside a polygon laid on the ground.
    Area,
    /// Over the squares painted as the one clicked is.
    Fill,
}

impl How {
    pub const ALL: [How; 3] = [How::Brush, How::Area, How::Fill];

    pub fn name(self) -> &'static str {
        match self {
            How::Brush => "Brush",
            How::Area => "Area",
            How::Fill => "Fill",
        }
    }

    /// What it does, said where it's chosen.
    pub fn tip(self) -> &'static str {
        match self {
            How::Brush => "Hold the left button to paint the biome",
            How::Area => "Click points round the ground, then Paint",
            How::Fill => "Click to paint over the ground painted as it is there",
        }
    }
}

/// The Biome tool.
#[derive(Clone, Debug, PartialEq)]
pub struct BiomeTool {
    /// The biome painted, by name; None gives the ground back to its climate.
    pub biome: Option<String>,
    /// Whether it paints the biome's sparse ground, with fewer trees.
    pub sparse: bool,
    pub how: How,
    /// The ground it keeps to, if asked: slope in degrees, height in feet, and within or, as
    /// negative, beyond so many feet of water.
    pub slope: Option<[f64; 2]>,
    pub height: Option<[f64; 2]>,
    pub water: Option<f64>,
    /// The area it paints, laid as a polygon.
    pub area: Polygon,
    /// Where the brush last painted while it's held.
    last: Option<[f64; 2]>,
}

impl Default for BiomeTool {
    fn default() -> BiomeTool {
        BiomeTool {
            biome: None,
            sparse: false,
            how: How::Brush,
            slope: None,
            height: None,
            water: None,
            area: Polygon::default(),
            last: None,
        }
    }
}

impl BiomeTool {
    /// The ground it keeps to.
    pub fn only(&self) -> Only {
        Only {
            slope: self.slope,
            height: self.height,
            water: self.water,
        }
    }

    /// What it paints, as the editor takes it: the biome and whether sparse, or None.
    pub fn painted(&self) -> Option<(&str, bool)> {
        self.biome.as_deref().map(|b| (b, self.sparse))
    }

    /// The circle the brush paints with the button held over `at`, `radius` ft: one where it's
    /// first pressed and then each time it's moved a third of its radius.
    pub fn dab(&mut self, at: [f64; 2], radius: f64) -> Option<Shape> {
        let moved = self
            .last
            .is_none_or(|l| (l[0] - at[0]).hypot(l[1] - at[1]) >= radius / 3.0);
        if !moved {
            return None;
        }
        self.last = Some(at);
        Some(Shape::Circle { at, radius })
    }

    /// The brush is let go.
    pub fn lift(&mut self) {
        self.last = None;
    }

    /// The area laid, once it has three points.
    pub fn area_shape(&self) -> Option<Shape> {
        self.area.ring().map(Shape::Area)
    }
}
