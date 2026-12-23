//! Icons drawn on screen: each a package's SVG, found by name as `wanderdelve_source::icons` finds
//! it for the World being played, drawn off the main thread at each pixel size it's shown, once,
//! and kept as a texture till the packages change. Play says which packages it draws from each
//! frame (`show_from`); a cell asks for an icon as it paints (`paint`), and has none to draw till
//! it's ready, or where no package has it.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use wanderdelve_source::PackageSet;
use wanderdelve_source::icons::Icons;

/// An icon drawn, or why it isn't.
enum Made {
    /// Asked for, not drawn yet.
    Asked,
    /// No package has it, or it didn't draw.
    Missing,
    Drawn(egui::TextureHandle),
}

/// An icon to draw: the packages it's from, its name and its size in pixels.
struct Job {
    from: u64,
    packages: Arc<Packages>,
    name: String,
    px: u32,
}

/// An icon drawn, or not, for the packages counted `from`.
struct Done {
    from: u64,
    name: String,
    px: u32,
    image: Option<egui::ColorImage>,
}

/// The packages icons are drawn from, and their icons as the World finds them.
struct Packages {
    set: Arc<PackageSet>,
    world: Option<String>,
    icons: Icons,
}

/// The icons drawn, kept in the egui context's data.
#[derive(Default)]
struct Store {
    /// Counts the times the packages changed, so what's drawn for older ones is dropped.
    from: u64,
    packages: Option<Arc<Packages>>,
    made: HashMap<(String, u32), Made>,
    worker: Option<(Sender<Job>, Receiver<Done>)>,
    /// Draws each icon as it's asked for, on this thread, as tests want.
    inline: bool,
}

type Shared = Arc<Mutex<Store>>;

fn store(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Shared>(egui::Id::unique("icons"))
            .clone()
    })
}

/// Has the icons drawn as they're asked for, on this thread, in place of the worker's. For tests,
/// which have no frames to wait for them.
pub fn draw_inline(ctx: &egui::Context) {
    store(ctx).lock().expect("the icons' lock").inline = true;
}

/// Draws icons from packages `set`, as World `world` finds them, or none when there's no set.
/// What's drawn is kept while they're the same.
pub fn show_from(ctx: &egui::Context, set: Option<Arc<PackageSet>>, world: Option<&str>) {
    let shared = store(ctx);
    let mut store = shared.lock().expect("the icons' lock");
    let same = match (&store.packages, &set) {
        (Some(p), Some(set)) => Arc::ptr_eq(&p.set, set) && p.world.as_deref() == world,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    store.from += 1;
    store.made.clear();
    store.packages = set.and_then(|set| match Icons::of(&set, world.unwrap_or_default()) {
        Ok(icons) => Some(Arc::new(Packages {
            set,
            world: world.map(str::to_string),
            icons,
        })),
        Err(e) => {
            tracing::warn!("the packages' icons don't list: {e}");
            None
        }
    });
}

/// The colours an icon's drawn in: one, or two in a gradient from its top left to its bottom right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub from: egui::Color32,
    pub to: egui::Color32,
}

/// White, as an icon that names no colours is drawn.
impl Default for Tint {
    fn default() -> Self {
        egui::Color32::WHITE.into()
    }
}

impl From<egui::Color32> for Tint {
    fn from(color: egui::Color32) -> Self {
        Tint {
            from: color,
            to: color,
        }
    }
}

impl Tint {
    /// The tint `colors` say, `#rrggbb` each, one or two; none without any.
    pub fn of(colors: &[String]) -> Option<Tint> {
        let from = crate::look::color_of(colors.first()?);
        let to = colors.get(1).map_or(from, |c| crate::look::color_of(c));
        Some(Tint { from, to })
    }
}

/// Paints icon `name` filling `rect`, tinted `tint`, if it's ready, saying whether it did. Asks
/// for it if it hasn't been.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, name: &str, tint: Tint) -> bool {
    if name.is_empty() {
        return false;
    }
    let ctx = painter.ctx();
    let px = (rect.width().max(rect.height()) * ctx.pixels_per_point()).round() as u32;
    let Some(texture) = texture(ctx, name, px.max(1)) else {
        return false;
    };
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(rect, uv, tint.from);
    // Its corners top left, top right, bottom left and bottom right: the far ones halfway.
    let half = tint.from.lerp_to_gamma(tint.to, 0.5);
    for (vertex, color) in mesh.vertices.iter_mut().zip([tint.from, half, half, tint.to]) {
        vertex.color = color;
    }
    painter.add(egui::Shape::mesh(mesh));
    true
}

/// Paints icon `name` in tile `rect`, a little in from its edge and tinted `tint`, or where it has
/// none to paint, `letters` in its middle in `font` and `color`.
pub fn paint_or_letters(
    painter: &egui::Painter,
    rect: egui::Rect,
    name: &str,
    tint: Tint,
    letters: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    let icon = rect.shrink(rect.width().min(rect.height()) * INSET);
    if !paint(painter, icon, name, tint) {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, letters, font, color);
    }
}

/// How far in from a tile's edge its icon sits, a share of its side.
const INSET: f32 = 0.1;

/// Icon `name` drawn `px` pixels square, if it's ready.
fn texture(ctx: &egui::Context, name: &str, px: u32) -> Option<egui::TextureHandle> {
    let shared = store(ctx);
    let mut store = shared.lock().expect("the icons' lock");
    store.take_done(ctx);
    let packages = store.packages.clone()?;
    let key = (name.to_string(), px);
    match store.made.get(&key) {
        Some(Made::Drawn(texture)) => return Some(texture.clone()),
        Some(Made::Asked | Made::Missing) => return None,
        None => {}
    }
    if store.inline {
        let image = draw(&packages, name, px);
        let made = made(ctx, name, px, image);
        let texture = match &made {
            Made::Drawn(texture) => Some(texture.clone()),
            _ => None,
        };
        store.made.insert(key, made);
        return texture;
    }
    let from = store.from;
    let job = Job {
        from,
        packages,
        name: name.to_string(),
        px,
    };
    let (jobs, _) = store.worker.get_or_insert_with(|| worker(ctx.clone()));
    let asked = jobs.send(job).is_ok();
    store
        .made
        .insert(key, if asked { Made::Asked } else { Made::Missing });
    None
}

impl Store {
    /// Keeps what the worker's drawn for the packages drawn from now.
    fn take_done(&mut self, ctx: &egui::Context) {
        let Some((_, done)) = &self.worker else {
            return;
        };
        let done: Vec<Done> = done.try_iter().collect();
        for d in done.into_iter().filter(|d| d.from == self.from) {
            let made = made(ctx, &d.name, d.px, d.image);
            self.made.insert((d.name, d.px), made);
        }
    }
}

/// The texture of icon `name` at `px` pixels, from its image, or missing without one.
fn made(ctx: &egui::Context, name: &str, px: u32, image: Option<egui::ColorImage>) -> Made {
    match image {
        Some(image) => {
            let texture = ctx.load_texture(format!("icon {name} {px}"), image, egui::TextureOptions::LINEAR);
            Made::Drawn(texture)
        }
        None => Made::Missing,
    }
}

/// Starts the thread that draws icons as they're asked for, asking for a frame as each is done.
fn worker(ctx: egui::Context) -> (Sender<Job>, Receiver<Done>) {
    let (jobs, asked) = channel::<Job>();
    let (done, finished) = channel();
    let spawned = std::thread::Builder::new().name("icons".into()).spawn(move || {
        for job in asked {
            let image = draw(&job.packages, &job.name, job.px);
            let sent = done.send(Done {
                from: job.from,
                name: job.name,
                px: job.px,
                image,
            });
            if sent.is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("the icons' thread didn't start: {e}");
    }
    (jobs, finished)
}

/// Icon `name` from `packages`, drawn `px` pixels square, or none where no package has it or it
/// doesn't draw.
fn draw(packages: &Packages, name: &str, px: u32) -> Option<egui::ColorImage> {
    let svg = match packages.icons.read(&packages.set, name) {
        Ok(svg) => svg?,
        Err(e) => {
            tracing::warn!("icon {name} doesn't read: {e}");
            return None;
        }
    };
    rasterize(&svg, px).or_else(|| {
        tracing::warn!("icon {name} doesn't draw");
        None
    })
}

/// SVG `svg` drawn `px` pixels square, fitted and centred, or none where it doesn't parse.
pub fn rasterize(svg: &[u8], px: u32) -> Option<egui::ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let (dx, dy) = (
        (px as f32 - size.width() * scale) / 2.0,
        (px as f32 - size.height() * scale) / 2.0,
    );
    let at = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, at, &mut pixmap.as_mut());
    let side = px as usize;
    Some(egui::ColorImage::from_rgba_premultiplied(
        [side, side],
        pixmap.data(),
    ))
}
