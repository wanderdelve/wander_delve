//! Things picked on the screen, for any tool that picks them: a click picks the thing under the
//! pointer, keeping those picked when it's one of them so they drag together; Shift-click adds it
//! or takes it away; a press on nothing lets go of them all and drags a box, and what's in the box
//! when it's let go is picked, added to those picked with Shift.

/// How far a box has to be dragged to count, points.
pub const BOX_PX: f32 = 4.0;

/// The things picked, and the box being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection<T> {
    pub picked: Vec<T>,
    boxing: Option<Boxing>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Boxing {
    from: [f32; 2],
    to: [f32; 2],
    add: bool,
}

impl<T> Default for Selection<T> {
    fn default() -> Selection<T> {
        Selection {
            picked: Vec::new(),
            boxing: None,
        }
    }
}

/// Whether the box from corner `corners[0]` to `corners[1]` holds `p`, on the screen.
pub fn holds(corners: [[f32; 2]; 2], p: [f32; 2]) -> bool {
    let [a, b] = corners;
    (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0]) && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
}

impl<T: Clone + PartialEq> Selection<T> {
    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    pub fn clear(&mut self) {
        self.picked.clear();
        self.boxing = None;
    }

    /// A press at `at` on the screen, over `hit`, with Shift held for `add`. Gives whether what's
    /// pressed is picked after, to drag.
    pub fn press(&mut self, at: [f32; 2], hit: Option<T>, add: bool) -> bool {
        let Some(hit) = hit else {
            if !add {
                self.picked.clear();
            }
            self.boxing = Some(Boxing {
                from: at,
                to: at,
                add,
            });
            return false;
        };
        let had = self.picked.iter().position(|p| *p == hit);
        match (add, had) {
            (true, Some(i)) => {
                self.picked.remove(i);
                return false;
            }
            (true, None) => self.picked.push(hit),
            (false, Some(_)) => {}
            (false, None) => self.picked = vec![hit],
        }
        true
    }

    /// The pointer moved to `at` with the button held.
    pub fn drag_to(&mut self, at: [f32; 2]) {
        if let Some(b) = &mut self.boxing {
            b.to = at;
        }
    }

    /// The box being dragged, its corners on the screen, once it's dragged far enough to count.
    pub fn boxed(&self) -> Option<[[f32; 2]; 2]> {
        let b = self.boxing?;
        let far = (b.to[0] - b.from[0]).hypot(b.to[1] - b.from[1]);
        (far >= BOX_PX).then_some([b.from, b.to])
    }

    /// The button's let go: what `inside` gives of what's in the box is picked, if it counts.
    pub fn release(&mut self, inside: impl FnOnce([[f32; 2]; 2]) -> Vec<T>) {
        let boxed = self.boxed();
        let Some(boxing) = self.boxing.take() else {
            return;
        };
        let Some(corners) = boxed else {
            return;
        };
        if !boxing.add {
            self.picked.clear();
        }
        for t in inside(corners) {
            if !self.picked.contains(&t) {
                self.picked.push(t);
            }
        }
    }
}
