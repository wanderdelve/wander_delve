//! Thumbnails the screens ask the window for: a small picture of one object each, which the
//! window draws a few at a time between frames, kept for as long as the app runs; and a picture of
//! a scene turning, drawn again each frame it's asked for.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use wanderdelve_render::objects::Catalogue;

/// A thumbnail asked for: the object, from its catalogue, and its size.
pub struct Wanted {
    pub kind: String,
    pub catalogue: Arc<Catalogue>,
    /// Feet tall.
    pub height: f64,
    /// How far it reaches from its middle, feet.
    pub reach: f64,
}

/// A scene to draw turning: what it is, known by `key`, where to aim and how much to fit, ft, and
/// the heading to see it from this frame, degrees.
pub struct Turning {
    pub key: String,
    pub scene: wanderdelve_render::ground::loader::Shared,
    pub aim: [f32; 3],
    pub size: f32,
    pub heading: f32,
}

/// The thumbnails asked for and those drawn, by object kind.
#[derive(Default)]
pub struct Thumbnails {
    wanted: VecDeque<Wanted>,
    asked: HashSet<String>,
    made: HashMap<String, egui::TextureHandle>,
    /// The scene asked for this frame, the window's to take, and the last drawn, by its key.
    pub turning: Option<Turning>,
    pub turned: Option<(String, egui::TextureHandle)>,
}

impl Thumbnails {
    /// Kind `wanted.kind`'s thumbnail, asking the window to draw it if it hasn't.
    pub fn get(&mut self, wanted: Wanted) -> Option<egui::TextureId> {
        if let Some(made) = self.made.get(&wanted.kind) {
            return Some(made.id());
        }
        if self.asked.insert(wanted.kind.clone()) {
            self.wanted.push_back(wanted);
        }
        None
    }

    /// The next thumbnail to draw, the window's to take.
    pub fn take_next(&mut self) -> Option<Wanted> {
        self.wanted.pop_front()
    }

    /// Whether there are thumbnails waiting to be drawn.
    pub fn waiting(&self) -> bool {
        !self.wanted.is_empty()
    }

    /// The picture of the scene known by `key`, once the window's drawn it.
    pub fn turned_picture(&self, key: &str) -> Option<egui::TextureId> {
        self.turned
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, t)| t.id())
    }

    /// Keeps a thumbnail the window drew.
    pub fn made(&mut self, kind: String, texture: egui::TextureHandle) {
        self.made.insert(kind, texture);
    }
}

#[cfg(test)]
mod tests {
    use super::{Thumbnails, Wanted};

    fn wanted(kind: &str) -> Wanted {
        Wanted {
            kind: kind.into(),
            catalogue: Default::default(),
            height: 4.0,
            reach: 1.0,
        }
    }

    #[test]
    fn a_thumbnail_is_asked_for_once_and_kept_once_drawn() {
        let mut thumbs = Thumbnails::default();
        assert!(thumbs.get(wanted("a")).is_none());
        assert!(thumbs.get(wanted("a")).is_none());
        assert!(thumbs.get(wanted("b")).is_none());
        let next = thumbs.take_next().unwrap();
        assert_eq!(next.kind, "a");
        assert_eq!(thumbs.take_next().unwrap().kind, "b");
        assert!(
            thumbs.take_next().is_none() && !thumbs.waiting(),
            "each asked for once"
        );
        let ctx = egui::Context::default();
        let image = egui::ColorImage::filled([2, 2], egui::Color32::RED);
        let texture = ctx.load_texture("a", image, Default::default());
        let id = texture.id();
        thumbs.made("a".into(), texture);
        assert_eq!(thumbs.get(wanted("a")), Some(id));
    }
}
