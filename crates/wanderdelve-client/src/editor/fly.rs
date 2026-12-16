//! The editor's camera, flown freely over the ground and into the caves under it, by their mouths:
//! turned by dragging, moved by keys, and faster the higher it is. Asked to, it goes through the
//! ground or a cave's roof into the rock, where the caves' shapes show.

use glam::Vec3;
use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::slabs::lids::in_ship;
use wanderdelve_render::{Camera, Within};

/// How far the camera stays above the ground, in feet.
const ABOVE_FT: f32 = 6.0;
/// How far it stays from a cave's floor and roof, in feet.
const FROM_ROCK_FT: f32 = 1.5;
/// Degrees turned per point dragged.
const TURN_PER_POINT: f32 = 0.25;
/// How fast it flies, per foot above the ground, each second, and its least and most.
const SPEED_PER_FT: f32 = 1.5;
const SLOWEST: f32 = 40.0;
const FASTEST: f32 = 6000.0;
/// In rock, how deep it flies no faster than, in feet.
const DEEP_FT: f32 = 100.0;
/// How soon a key's pressed again to be tapped twice, in seconds.
const TWICE_S: f64 = 0.3;
/// How near a ship is to keep the water off the camera, in feet.
const SHIP_FT: f64 = 400.0;

/// Whether it goes through rock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Rock {
    #[default]
    Stops,
    /// It goes into the next it meets.
    Opens,
    /// It's in it, and goes anywhere till it comes out, over the ground or in a cave.
    Inside,
}

/// Where the camera is and which way it looks: heading and tilt in degrees, as `Camera` has them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fly {
    pub at: Vec3,
    pub heading: f32,
    pub tilt: f32,
    rock: Rock,
    /// When the key to fly down or up was last pressed, and whether up, till it's tapped twice.
    tapped: Option<(f64, bool)>,
}

/// Which way to fly this frame: each of forward, right and up from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moving {
    pub forward: f32,
    pub right: f32,
    pub up: f32,
}

/// What the camera flies round: the ground it stays over, and the caves it can be in.
pub trait Room {
    /// The ground's height at (x, z), or None where there's none.
    fn ground(&self, x: f32, z: f32) -> Option<f32>;
    /// The caves' air over (x, z), each span's floor and ceiling.
    fn air(&self, _x: f32, _z: f32) -> Vec<[f32; 2]> {
        Vec::new()
    }
}

/// Level ground, or none, with no caves.
impl Room for Option<f32> {
    fn ground(&self, _x: f32, _z: f32) -> Option<f32> {
        *self
    }
}

impl Room for &Terrain {
    fn ground(&self, x: f32, z: f32) -> Option<f32> {
        self.height_at(f64::from(x), f64::from(z)).map(|h| h as f32)
    }

    fn air(&self, x: f32, z: f32) -> Vec<[f32; 2]> {
        let spans = self.cave_air(f64::from(x), f64::from(z));
        spans.iter().map(|s| s.map(|v| v as f32)).collect()
    }
}

/// The air at `p` in a cave, its floor and ceiling.
fn air_at(p: Vec3, room: &impl Room) -> Option<[f32; 2]> {
    let spans = room.air(p.x, p.z);
    spans.into_iter().find(|s| s[0] <= p.y && p.y <= s[1])
}

/// Whether `p` is under the ground and in no cave.
fn in_rock(p: Vec3, room: &impl Room) -> bool {
    room.ground(p.x, p.z).is_some_and(|g| p.y < g) && air_at(p, room).is_none()
}

impl Fly {
    /// Over the middle of `bounds` (west, north, east, south, feet), high enough to see much of
    /// it, looking north-ish and down.
    pub fn over(bounds: [f64; 4], ground: Option<f64>) -> Fly {
        let [west, north, east, south] = bounds.map(|b| b as f32);
        let (x, z) = ((west + east) / 2.0, (north + south) / 2.0);
        let y = ground.unwrap_or(0.0) as f32 + 800.0;
        Fly::at(Vec3::new(x, y, z), 0.0, -35.0)
    }

    /// At `at`, looking along `heading` and `tilt`.
    pub fn at(at: Vec3, heading: f32, tilt: f32) -> Fly {
        Fly {
            at,
            heading,
            tilt,
            ..Fly::default()
        }
    }

    /// Turns it by a drag of (dx, dy) points: right turns right, down looks down.
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.heading = (self.heading - dx * TURN_PER_POINT).rem_euclid(360.0);
        self.tilt = (self.tilt - dy * TURN_PER_POINT).clamp(-89.0, 89.0);
    }

    /// Flat forward, the way it heads.
    fn ahead(&self) -> Vec3 {
        let h = self.heading.to_radians();
        Vec3::new(h.sin(), 0.0, h.cos())
    }

    /// To its right.
    fn right(&self) -> Vec3 {
        self.ahead().cross(Vec3::Y)
    }

    /// How fast it flies at height `above` feet over the ground, feet a second.
    pub fn speed(above: f32) -> f32 {
        (above * SPEED_PER_FT).clamp(SLOWEST, FASTEST)
    }

    /// Flies it `moving` for `dt` seconds in `room`, keeping it above the ground or in a cave.
    pub fn fly(&mut self, moving: Moving, dt: f32, room: impl Room) {
        let was = self.at;
        let above = self.above(&room);
        let above = match self.rock {
            Rock::Inside => above.abs().min(DEEP_FT),
            _ => above,
        };
        let step = Fly::speed(above) * dt;
        self.at += (self.ahead() * moving.forward + self.right() * moving.right + Vec3::Y * moving.up) * step;
        self.keep_in(was, &room);
    }

    /// Moves it along the way it looks by a scroll of `scrolled` points, further the higher it is.
    pub fn scroll(&mut self, scrolled: f32, room: impl Room) {
        let was = self.at;
        let above = self.above(&room);
        let camera = self.camera(1.0);
        self.at += camera.forward() * scrolled * Fly::speed(above) * 0.004;
        self.keep_in(was, &room);
    }

    /// How far over the ground it is.
    fn above(&self, room: &impl Room) -> f32 {
        let ground = room.ground(self.at.x, self.at.z);
        ground.map_or(800.0, |g| self.at.y - g)
    }

    /// The key to fly `up`, or down, is pressed at `now`, in seconds. Twice running, and it goes
    /// through the rock that way while it's held.
    pub fn tap(&mut self, up: bool, now: f64) {
        let twice = self
            .tapped
            .is_some_and(|(at, was)| was == up && now - at <= TWICE_S);
        self.tapped = (!twice).then_some((now, up));
        if twice && self.rock == Rock::Stops {
            self.rock = Rock::Opens;
        }
    }

    /// Neither of those keys is held: rock it's not in stops it again.
    pub fn let_go(&mut self) {
        if self.rock == Rock::Opens {
            self.rock = Rock::Stops;
        }
    }

    /// Whether it's in the rock under the ground, gone into on purpose.
    pub fn in_rock(&self, room: impl Room) -> bool {
        self.rock == Rock::Inside && in_rock(self.at, &room)
    }

    /// What it's in, over `terrain`. Ground raised over it doesn't count as rock.
    pub fn within(&self, terrain: &Terrain) -> Within {
        if self.in_rock(terrain) {
            return Within::Rock;
        }
        let [x, y, z] = self.at.to_array().map(f64::from);
        let wet = terrain.water_at(x, z).is_some_and(|level| y < level);
        if !wet || self.above(&terrain) < 0.0 {
            return Within::Air;
        }
        let water = |x: f64, z: f64| terrain.water_at(x, z);
        let aboard = terrain.structures().iter().any(|(placed, plan)| {
            (placed.at[0] - x).hypot(placed.at[2] - z) < SHIP_FT && in_ship(placed, plan, &water, x, z)
        });
        if aboard { Within::Air } else { Within::Water }
    }

    /// Whether it's in a cave, under the ground.
    pub fn in_cave(&self, room: impl Room) -> bool {
        self.above(&room) < 0.0 && air_at(self.at, &room).is_some()
    }

    /// Keeps it in `room` as it moves from `was`: over the ground, or in a cave's air, which it
    /// gets into by a mouth and out by one. It slides along rock it runs into, unless it goes
    /// through it.
    fn keep_in(&mut self, was: Vec3, room: &impl Room) {
        if self.rock != Rock::Stops && in_rock(self.at, room) {
            self.rock = Rock::Inside;
            return;
        }
        match self.rock {
            Rock::Stops => {}
            Rock::Opens => return,
            Rock::Inside => self.rock = Rock::Stops,
        }
        let over = |p: Vec3| room.ground(p.x, p.z).is_none_or(|g| p.y >= g + ABOVE_FT);
        if over(self.at) {
            return;
        }
        let inside = |p: Vec3| {
            let [floor, roof] = air_at(p, room)?;
            let y = p.y.min(roof - FROM_ROCK_FT).max(floor + FROM_ROCK_FT);
            Some(Vec3::new(p.x, y, p.z))
        };
        let to = self.at;
        // Up out of a mouth it's over the ground, and down into rock from there it stays over it.
        let under = |p: Vec3| room.ground(p.x, p.z).is_some_and(|g| p.y < g);
        self.at = match (inside(to), inside(was)) {
            (Some(p), _) => p,
            (None, Some(stay)) if under(to) && under(was) => {
                let ways = [
                    Vec3::new(to.x, was.y, to.z),
                    Vec3::new(to.x, to.y, was.z),
                    Vec3::new(was.x, to.y, to.z),
                    Vec3::new(to.x, was.y, was.z),
                    Vec3::new(was.x, was.y, to.z),
                ];
                ways.into_iter().find_map(inside).unwrap_or(stay)
            }
            _ => {
                let ground = room.ground(to.x, to.z).unwrap_or(to.y);
                Vec3::new(to.x, ground + ABOVE_FT, to.z)
            }
        };
    }

    /// Looks at `target` from `distance` feet off, keeping the way it heads, and looking down
    /// if it was looking near level or up.
    pub fn look_at(&mut self, target: Vec3, distance: f32) {
        if self.tilt > -15.0 {
            self.tilt = -35.0;
        }
        self.at = target - self.camera(1.0).forward() * distance;
    }

    /// The camera, for a picture `aspect` wide over high.
    pub fn camera(&self, aspect: f32) -> Camera {
        Camera {
            at: self.at,
            heading: self.heading,
            tilt: self.tilt,
            fov: 60.0,
            aspect,
        }
    }
}
