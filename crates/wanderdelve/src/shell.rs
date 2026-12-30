//! The window: winit opens it, wgpu draws into it, and egui draws the client's screens over
//! that.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, anyhow};
use wanderdelve_client::options::Graphics;
use wanderdelve_client::{App, WorldView, theme};
use wanderdelve_render::Renderer;

use crate::display;
use crate::frame_times::{self, FrameTimes, Parts, PassTimes};
use crate::measure::Step;
use crate::readout::Readout;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// How soon the world's drawn again while some of it's still being made ready.
const BUSY_FRAME: Duration = Duration::from_millis(33);

/// What the window does besides showing the app.
#[derive(Default)]
pub struct Extras {
    /// Frame time and memory, shown over the screens.
    pub readout: Option<Readout>,
    /// Told as the window comes to the front (true) and goes away (false).
    pub in_front: Option<Box<dyn Fn(bool)>>,
    /// Finds the parts of the screen its camera takes, in its pixels as left, top, right and
    /// bottom, asked about once a second, since turning the screen round moves them.
    pub cutouts: Option<Box<dyn Fn() -> Vec<[f32; 4]>>>,
    /// Says how far down the screen a phone's keyboard starts, in its pixels, while it shows.
    pub keyboard: Option<Box<dyn Fn() -> Option<f32>>>,
    /// Makes a cache of the GPU's pipelines from the file an earlier run saved, to build them
    /// faster: a phone's GPU takes seconds to build them afresh.
    pub pipelines: Option<wanderdelve_render::gpu::MakeCache>,
}

impl Extras {
    /// The readout, shown as Options says, or always if `WANDERDELVE_READOUT` asks for it.
    pub fn from_env() -> Extras {
        let readout = Readout::default();
        Extras {
            readout: Some(if std::env::var_os("WANDERDELVE_READOUT").is_some() {
                readout.always()
            } else {
                readout
            }),
            in_front: None,
            cutouts: None,
            keyboard: None,
            pipelines: None,
        }
    }
}

/// What brings the window its events.
pub fn event_loop() -> anyhow::Result<EventLoop<()>> {
    EventLoop::new().context("couldn't start the window system")
}

/// Opens the window and shows `app` in it until it's closed or the app quits.
pub fn run(app: App, event_loop: EventLoop<()>, extras: Extras) -> anyhow::Result<()> {
    let egui = egui::Context::default();
    theme::install(&egui);
    let waker = event_loop.create_proxy();
    wake_on_repaint(&egui, move || {
        // It only fails once the window system's stopped, with nothing left to draw.
        let _ = waker.send_event(());
    });
    let mut shell = Shell {
        app,
        egui,
        extras,
        open: None,
        failed: None,
    };
    event_loop.run_app(&mut shell)?;
    shell.failed.map_or(Ok(()), Err)
}

/// Calls `wake` whenever a frame's asked for at once, as work on other threads asks when it's done:
/// the window's asleep then, and wouldn't know.
fn wake_on_repaint(egui: &egui::Context, wake: impl Fn() + Send + Sync + 'static) {
    egui.set_request_repaint_callback(move |asked| {
        if asked.delay.is_zero() {
            wake();
        }
    });
}

struct Shell {
    app: App,
    egui: egui::Context,
    extras: Extras,
    /// The window and what draws into it, once the OS lets us make them.
    open: Option<Open>,
    failed: Option<anyhow::Error>,
}

/// A picture of `size` pixels to draw the world in, for egui to show.
fn world_texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("world's view"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wanderdelve_render::renderer::COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Builds the world's drawing for `graphics`, and a picture of `size` to draw it in, on a thread of its own while the app opens, its
/// GPU pipelines kept for next time, and gives it, for the first screen to draw the world to
/// take. Only where the pipelines are kept.
fn warm_pipelines(gpu: &wanderdelve_render::Gpu, graphics: &Graphics, size: (u32, u32)) -> Option<Warmed> {
    gpu.pipeline_cache()?;
    let (gpu, settings) = (gpu.clone(), Step::usual(graphics.detail).settings);
    let (give, warmed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = Instant::now();
        let renderer = Renderer::drawing(&gpu, settings);
        let picture = world_texture(&gpu.device, size);
        let _ = give.send((renderer, (picture, size)));
        gpu.save_pipelines();
        tracing::info!(
            ms = started.elapsed().as_millis() as u64,
            "built the GPU's pipelines ahead"
        );
    });
    Some(warmed)
}

/// The world's drawing being built ahead (`warm_pipelines`), and the picture it's drawn in with
/// its size: a window's whole, as play fills it.
type Warmed = std::sync::mpsc::Receiver<(Renderer, (wgpu::Texture, (u32, u32)))>;

/// How often the screen's cutouts are looked for again.
const CUTOUTS_EVERY: Duration = Duration::from_secs(1);

struct Open {
    /// When the screen's cutouts were last looked for.
    cutouts_found: Option<Instant>,
    window: Arc<Window>,
    gpu: Gpu,
    input: egui_winit::State,
    painter: egui_wgpu::Renderer,
    /// When egui asked to be drawn again, if it did.
    repaint_at: Option<Instant>,
    /// When the last frame began, to keep to the frame rate cap.
    last_frame: Option<Instant>,
    /// Whether the window is out of sight, as behind another app's or minimized. Then the app
    /// keeps up at a slow pace and draws nothing, since macOS holds on to frames drawn for a window
    /// it doesn't show, and waits a second for each when it's back.
    hidden: bool,
    /// How long frames take, for the log.
    times: FrameTimes,
    /// How long the world's passes take on the GPU, while `WANDERDELVE_GPU_TIMES` asks.
    pass_times: PassTimes,
    /// The graphics options the window was last put in place for.
    placed_for: Graphics,
    /// What draws the world's view, once a screen's asked for it.
    world: Option<WorldPicture>,
    /// The world's drawing being built ahead, till it's taken or not ready when first wanted.
    warmed: Option<Warmed>,
    /// What draws objects' thumbnails, once a screen's asked for one.
    thumbnailer: Option<wanderdelve_render::thumbnails::Thumbnailer>,
    /// What draws a scene turning, once a screen's asked for one.
    previewer: Option<wanderdelve_render::thumbnails::Thumbnailer>,
}

/// The renderer, and the picture it draws the world's view into for egui to show.
struct WorldPicture {
    renderer: Renderer,
    /// The picture and its size, and what egui knows it as.
    picture: Option<(wgpu::Texture, (u32, u32))>,
    id: Option<egui::TextureId>,
}

/// The GPU, as the renderer takes it, and the window's surface on it.
struct Gpu {
    instance: wgpu::Instance,
    render: wanderdelve_render::Gpu,
    /// None while the OS has taken the window's picture away, as Android does with the app in the
    /// background.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(told) = &self.extras.in_front {
            told(true);
        }
        let opened = match &mut self.open {
            Some(open) => open.come_back(),
            None => Open::new(event_loop, &self.egui, &mut self.app, self.extras.pipelines)
                .map(|open| self.open = Some(open)),
        };
        if let Err(err) = opened {
            self.failed = Some(err);
            event_loop.exit();
        }
    }

    /// Only phones do this: the window's picture goes, and has to be let go of before we return.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(open) = &mut self.open {
            open.gpu.render.save_pipelines();
            open.gpu.surface = None;
            open.repaint_at = None;
        }
        if let Some(told) = &self.extras.in_front {
            told(false);
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(open)) = (cause, &self.open) {
            open.window.request_redraw();
        }
    }

    /// Something asked for a frame.
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        // egui asks for a redraw even of the event that is one, which would have us draw without end.
        let asked = open.input.on_window_event(&open.window, &event).repaint;
        if asked && event != WindowEvent::RedrawRequested {
            open.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // Not left to the next frame, since a minimized window may draw none.
            WindowEvent::Focused(false) => self.app.left_window(),
            WindowEvent::Occluded(hidden) => {
                tracing::info!(hidden, "the window's sight changed");
                open.hidden = hidden;
                if !hidden {
                    open.gpu.reconfigure();
                    open.window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                open.gpu.resize(size.width, size.height);
                open.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Some(find) = &self.extras.cutouts
                    && open.cutouts_found.is_none_or(|at| at.elapsed() >= CUTOUTS_EVERY)
                {
                    open.cutouts_found = Some(Instant::now());
                    let found = find();
                    let shared = self.app.shared_mut();
                    if found != shared.cutouts {
                        tracing::info!(?found, "the screen's cutouts");
                        shared.cutouts = found;
                    }
                }
                if let Some(top) = &self.extras.keyboard {
                    self.app.shared_mut().keyboard_top = top();
                }
                open.frame(event_loop, &mut self.app, &self.egui, &mut self.extras.readout);
                if self.app.wants_quit() {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let wake = self.open.as_ref().and_then(|open| open.repaint_at);
        event_loop.set_control_flow(match wake {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

impl Open {
    fn new(
        event_loop: &ActiveEventLoop,
        egui: &egui::Context,
        app: &mut App,
        pipelines: Option<wanderdelve_render::gpu::MakeCache>,
    ) -> anyhow::Result<Open> {
        let attributes = Window::default_attributes()
            .with_title("WanderDelve")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(960.0, 600.0));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .context("couldn't open a window")?,
        );
        crate::icon::show(&window);
        let graphics = app.shared().options.graphics.clone();
        window.set_fullscreen(display::fullscreen_for(&window, &graphics));
        app.shared_mut().resolutions = display::resolutions(&window);
        let mut gpu = pollster::block_on(Gpu::new(event_loop, window.clone()))?;
        let mut warmed = None;
        if let Some(make) = pipelines {
            gpu.render.keep_pipelines_in(app.shared().folders.root(), make);
            warmed = warm_pipelines(
                &gpu.render,
                &app.shared().options.graphics,
                (gpu.config.width.max(1), gpu.config.height.max(1)),
            );
        }
        let input = egui_winit::State::new(
            egui.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None,
            Some(gpu.render.device.limits().max_texture_dimension_2d as usize),
        );
        let painter = egui_wgpu::Renderer::new(
            &gpu.render.device,
            gpu.config.format,
            egui_wgpu::RendererOptions::default(),
        );
        Ok(Open {
            cutouts_found: None,
            window,
            gpu,
            input,
            painter,
            repaint_at: None,
            hidden: false,
            last_frame: None,
            times: FrameTimes::new(Instant::now()),
            pass_times: PassTimes::default(),
            placed_for: graphics,
            world: None,
            warmed,
            thumbnailer: None,
            previewer: None,
        })
    }

    /// Draws into the window again after the OS took its picture away.
    fn come_back(&mut self) -> anyhow::Result<()> {
        if self.gpu.surface.is_some() {
            return Ok(());
        }
        let surface = self
            .gpu
            .instance
            .create_surface(self.window.clone())
            .context("couldn't draw into the window again")?;
        self.gpu.surface = Some(surface);
        let size = self.window.inner_size();
        self.gpu.resize(size.width, size.height);
        self.window.request_redraw();
        Ok(())
    }

    /// Runs the app for a frame and draws it. The event loop makes the cursors the app draws.
    fn frame(
        &mut self,
        event_loop: &ActiveEventLoop,
        app: &mut App,
        egui: &egui::Context,
        readout: &mut Option<Readout>,
    ) {
        if self.gpu.surface.is_none() {
            return;
        }
        let start = Instant::now();
        let cap = frame_gap(app.shared().options.graphics.frame_cap.least_gap(), self.hidden);
        if let Some(at) = held_till(self.last_frame, start, cap) {
            self.repaint_at = Some(self.repaint_at.map_or(at, |was| was.min(at)));
            return;
        }
        self.last_frame = Some(start);
        let mut parts = Parts::default();
        let mut input = self.input.take_egui_input(&self.window);
        back_is_escape(&mut input.events);
        let output = egui.run_ui(input, |ui| {
            app.ui(ui);
            if let Some(readout) = readout
                && readout.shown(app.shared().options.interface.readout)
            {
                readout.show(ui.ctx());
            }
        });
        parts.ui = start.elapsed();
        self.place(&app.shared().options.graphics);
        self.input
            .handle_platform_output_with_event_loop(&self.window, event_loop, output.platform_output);

        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        self.repaint_at = if delay.is_zero() {
            self.window.request_redraw();
            None
        } else {
            Instant::now().checked_add(delay)
        };

        let world = Instant::now();
        let mut drawn = None;
        // The world's picture alone, with no interface over it, as a measurement may ask.
        let mut world_only = None;
        if let Some(view) = app.shared_mut().view.take().filter(|_| !self.hidden) {
            let ready_at = app.shared_mut().ready_at.take();
            let graphics = app.shared().options.graphics.clone();
            let step = readout.as_ref().and_then(Readout::step).cloned();
            let id = match step.as_ref().filter(|step| !step.world) {
                // Measuring the rest, the last picture of the world shows again.
                Some(_) => self.world.as_ref().and_then(|w| w.id),
                None => Some(self.draw_world(view, &graphics, step.as_ref())),
            };
            if step.as_ref().is_some_and(|step| !step.interface) {
                world_only = id;
            }
            drawn = self
                .world
                .as_ref()
                .map(|w| (w.renderer.can_leave_out(), w.renderer.busy()));
            // What's still being made ready shows once it's drawn again, whatever the app waits for.
            if self.world.as_ref().is_some_and(|w| w.renderer.busy()) {
                let soon = Instant::now() + BUSY_FRAME;
                self.repaint_at = Some(self.repaint_at.map_or(soon, |at| at.min(soon)));
            }
            let shared = app.shared_mut();
            shared.view_texture = id;
            if let (Some([x, z]), Some(world)) = (ready_at, &self.world) {
                shared.view_ready = Some(world.renderer.ready_around(x, z));
            }
            if std::mem::take(&mut shared.screenshot_wanted)
                && let Some((texture, _)) = self.world.as_ref().and_then(|w| w.picture.as_ref())
            {
                shared.screenshot = Some(wanderdelve_render::offscreen::read_texture(
                    &self.gpu.render,
                    texture,
                ));
            }
        }
        if !self.hidden {
            self.draw_thumbnails(app, egui);
        }
        parts.world = world.elapsed();

        let mut shapes = output.shapes;
        if let Some(id) = world_only {
            let rect = egui.content_rect();
            let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            shapes = vec![egui::epaint::ClippedShape {
                clip_rect: rect,
                shape: egui::Shape::image(id, rect, whole, egui::Color32::WHITE),
                transform_after_tessellation: egui::emath::TSTransform::IDENTITY,
            }];
        }
        let timed = wanderdelve_render::timing::part("laying out the interface");
        let shapes = egui.tessellate(shapes, output.pixels_per_point);
        drop(timed);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.gpu.config.width, self.gpu.config.height],
            pixels_per_point: output.pixels_per_point,
        };
        let drawing = Instant::now();
        parts.acquire = self.draw(&shapes, &output.textures_delta, &screen);
        parts.present = drawing.elapsed().saturating_sub(parts.acquire);
        let end = Instant::now();
        let summary = self.times.record(start, parts, end);
        if let Some(readout) = readout {
            readout.frame(drawn, end);
            if let Some(summary) = &summary {
                readout.take(summary);
            }
        }
        let passes = summary.as_ref().and_then(|_| self.pass_times.take_line());
        frame_times::log(&parts, summary, &wanderdelve_render::timing::take());
        if let Some(passes) = passes {
            tracing::info!(gpu_ms = passes, "passes");
        }
    }

    /// Draws the thumbnails the screens asked for, as many as fit a few milliseconds, asking for
    /// another frame while more wait.
    fn draw_thumbnails(&mut self, app: &mut App, egui: &egui::Context) {
        const BUDGET: Duration = Duration::from_millis(8);
        const PX: u32 = 96;
        let start = Instant::now();
        let thumbnails = &mut app.shared_mut().thumbnails;
        while start.elapsed() < BUDGET
            && let Some(wanted) = thumbnails.take_next()
        {
            let gpu = &self.gpu.render;
            let thumbnailer = self
                .thumbnailer
                .get_or_insert_with(|| wanderdelve_render::thumbnails::Thumbnailer::new(gpu, PX));
            let picture = thumbnailer.draw(gpu, wanted.catalogue, &wanted.kind, wanted.height, wanted.reach);
            let image =
                egui::ColorImage::from_rgba_unmultiplied([PX as usize, PX as usize], picture.as_raw());
            let texture = egui.load_texture(
                format!("thumbnail {}", wanted.kind),
                image,
                egui::TextureOptions::LINEAR,
            );
            thumbnails.made(wanted.kind, texture);
            egui.request_repaint();
        }
        if thumbnails.waiting() {
            egui.request_repaint();
        }
        // A scene turning is drawn again each frame it's asked for, into the picture it had.
        if let Some(turning) = thumbnails.turning.take() {
            const TURNING_PX: u32 = 192;
            let gpu = &self.gpu.render;
            let previewer = self
                .previewer
                .get_or_insert_with(|| wanderdelve_render::thumbnails::Thumbnailer::new(gpu, TURNING_PX));
            let picture =
                previewer.draw_scene(gpu, turning.scene, turning.aim, turning.size, turning.heading);
            let side = TURNING_PX as usize;
            let image = egui::ColorImage::from_rgba_unmultiplied([side, side], picture.as_raw());
            match &mut thumbnails.turned {
                Some((key, texture)) if *key == turning.key => {
                    texture.set(image, egui::TextureOptions::LINEAR)
                }
                turned => {
                    let texture = egui.load_texture("turning", image, egui::TextureOptions::LINEAR);
                    *turned = Some((turning.key, texture));
                }
            }
            egui.request_repaint();
        }
    }

    /// Draws the world's view a screen asked for into its picture, and gives what egui knows the
    /// picture as, drawn as a measurement's `step` says if there's one.
    fn draw_world(&mut self, view: WorldView, graphics: &Graphics, step: Option<&Step>) -> egui::TextureId {
        let gpu = &self.gpu;
        let usual = Step::usual(graphics.detail);
        let step = step.unwrap_or(&usual);
        let warmed = match self.world {
            None => self.warmed.take().and_then(|warmed| warmed.try_recv().ok()),
            Some(_) => None,
        };
        let (warmed, warmed_picture) = warmed.unzip();
        let timed = wanderdelve_render::timing::part("starting the world's drawing");
        let world = self.world.get_or_insert_with(|| {
            let mut renderer = match warmed {
                Some(mut warmed) => {
                    warmed.settings = step.settings;
                    warmed
                }
                None => Renderer::drawing(&gpu.render, step.settings),
            };
            // Every pass's pipelines are built now, to keep for next time.
            gpu.render.save_pipelines();
            if std::env::var_os("WANDERDELVE_GPU_TIMES").is_some() {
                let timing = renderer.time_passes(&gpu.render);
                tracing::info!(
                    timing,
                    "timing the world's passes on the GPU, each its own render pass"
                );
            }
            WorldPicture {
                renderer,
                picture: None,
                id: None,
            }
        });
        drop(timed);
        world.renderer.settings = step.settings.seeing(view.sight_ft);
        world.renderer.left_out.clone_from(&step.without);
        world.renderer.left_out.extend(&view.left_out);
        world.renderer.ground_left_out = step.ground;
        world.renderer.placed_lights = step.placed_lights;
        world.renderer.object_reach_ft = step.object_reach_ft;
        world.renderer.sky = view.sky;
        world.renderer.backdrop = view.backdrop;
        world.renderer.fogged = view.fogged;
        world.renderer.behind = view.behind;
        let same = match (&world.renderer.ground, &view.ground) {
            (Some(drawn), Some(asked)) => Arc::ptr_eq(drawn, asked),
            (drawn, asked) => drawn.is_none() && asked.is_none(),
        };
        if !same {
            world.renderer.ground = view.ground;
        }
        world.renderer.within = view.within;
        world.renderer.air = view.air;
        world.renderer.particles = view.particles;
        world.renderer.shapes = view.shapes;
        world.renderer.figures = view.figures;
        world.renderer.marks = view.marks;
        if world.picture.as_ref().is_none_or(|(_, size)| *size != view.size) {
            let _timed = wanderdelve_render::timing::part("the world's view");
            let texture = match warmed_picture {
                Some((texture, size)) if size == view.size => texture,
                _ => world_texture(&gpu.render.device, view.size),
            };
            let shown = texture.create_view(&Default::default());
            match world.id {
                Some(id) => self.painter.update_egui_texture_from_wgpu_texture(
                    &gpu.render.device,
                    &shown,
                    wgpu::FilterMode::Linear,
                    id,
                ),
                None => {
                    world.id = Some(self.painter.register_native_texture(
                        &gpu.render.device,
                        &shown,
                        wgpu::FilterMode::Linear,
                    ));
                }
            }
            world.picture = Some((texture, view.size));
        }
        let (texture, size) = world.picture.as_ref().expect("just made");
        world.renderer.budget.begin_frame();
        world.renderer.draw(
            &gpu.render,
            &view.camera,
            &texture.create_view(&Default::default()),
            *size,
        );
        if let Some(times) = world.renderer.pass_times() {
            self.pass_times.add(&times);
        }
        world.id.expect("registered")
    }

    /// Puts the window in or out of full screen when the options have changed how it should be.
    fn place(&mut self, graphics: &Graphics) {
        let before = &self.placed_for;
        if graphics.window == before.window && graphics.resolution == before.resolution {
            return;
        }
        self.window
            .set_fullscreen(display::fullscreen_for(&self.window, graphics));
        self.placed_for = graphics.clone();
    }

    fn draw(
        &mut self,
        shapes: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
        screen: &egui_wgpu::ScreenDescriptor,
    ) -> Duration {
        let Gpu {
            render: wanderdelve_render::Gpu { device, queue, .. },
            surface,
            config,
            ..
        } = &self.gpu;
        let Some(surface) = surface else {
            return Duration::ZERO;
        };
        let timed = wanderdelve_render::timing::part("uploading the interface's textures");
        for (id, deltas) in &textures.set {
            for delta in deltas {
                self.painter.update_texture(device, queue, *id, delta);
            }
        }
        drop(timed);
        if self.hidden {
            for id in &textures.free {
                self.painter.free_texture(id);
            }
            return Duration::ZERO;
        }

        let acquiring = Instant::now();
        let acquired = surface.get_current_texture();
        let acquire = acquiring.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                surface.configure(device, config);
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(device, config);
                self.window.request_redraw();
                return acquire;
            }
            other => {
                tracing::debug!(?other, "skipped a frame");
                return acquire;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let mut commands = self
            .painter
            .update_buffers(device, queue, &mut encoder, shapes, screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("screens"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear_color()),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.painter.render(&mut pass, shapes, screen);
        }
        commands.push(encoder.finish());
        queue.submit(commands);
        self.window.pre_present_notify();
        queue.present(frame);

        for id in &textures.free {
            self.painter.free_texture(id);
        }
        acquire
    }
}

/// A phone's back button does what Escape does.
fn back_is_escape(events: &mut [egui::Event]) {
    for event in events {
        if let egui::Event::Key { key, .. } = event
            && *key == egui::Key::BrowserBack
        {
            *key = egui::Key::Escape;
        }
    }
}

/// The background, as the surface stores it: sRGB values, unconverted.
fn clear_color() -> wgpu::Color {
    let [r, g, b, a] = theme::BACKGROUND.to_array().map(|c| f64::from(c) / 255.0);
    wgpu::Color { r, g, b, a }
}

impl Gpu {
    async fn new(event_loop: &ActiveEventLoop, window: Arc<Window>) -> anyhow::Result<Gpu> {
        let mut described = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
            event_loop.owned_display_handle(),
        ));
        if cfg!(target_os = "android") {
            described.backends = wgpu::Backends::VULKAN;
        }
        let instance = wgpu::Instance::new(described);
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .context("couldn't draw into the window")?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .context("found no GPU that can draw into the window")?;
        let info = adapter.get_info();
        tracing::info!(gpu = %info.name, backend = ?info.backend, "drawing with");
        let usual = wgpu::Limits::default();
        let limits = usual.clone().or_worse_values_from(&adapter.limits());
        if limits != usual {
            tracing::warn!(?limits, "the GPU can't do all we'd ask of it");
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("wanderdelve"),
                required_limits: limits,
                required_features: wanderdelve_render::gpu::features(&adapter),
                ..Default::default()
            })
            .await
            .context("couldn't open the GPU")?;

        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| anyhow!("the GPU can't draw into this window"))?;
        // egui blends in sRGB, so it wants a surface that stores its colors as they are.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(plain) = formats.iter().find(|format| !format.is_srgb()) {
            config.format = *plain;
        }
        // At the screen's own rate, which every GPU can do. The default's only the first way the GPU
        // lists, and a phone's draws frames nobody sees.
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);
        Ok(Gpu {
            instance,
            render: wanderdelve_render::Gpu {
                adapter,
                device,
                queue,
                pipelines: None,
            },
            surface: Some(surface),
            config,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.render.device, &self.config);
        }
    }

    /// Sets the window's surface up again as it was, for fresh frames to draw into.
    fn reconfigure(&mut self) {
        if let Some(surface) = &self.surface {
            surface.configure(&self.render.device, &self.config);
        }
    }
}

/// When a frame asked for at `now` may be drawn, if not yet: the frame rate `cap`'s gap after the
/// last one began. A little early is let by, so a frame waiting on the display isn't put off a
/// whole refresh.
fn held_till(last: Option<Instant>, now: Instant, cap: Option<Duration>) -> Option<Instant> {
    let next = last? + cap?;
    (now + CAP_SLACK < next).then_some(next)
}

/// The least time between frames: the cap's, or while the window's out of sight, `HIDDEN_GAP`
/// at least.
fn frame_gap(cap: Option<Duration>, hidden: bool) -> Option<Duration> {
    match (cap, hidden) {
        (cap, false) => cap,
        (cap, true) => Some(cap.map_or(HIDDEN_GAP, |cap| cap.max(HIDDEN_GAP))),
    }
}

/// The least time between frames while the window's out of sight: enough to keep up with the
/// server and to hear sounds' ends, not to draw.
const HIDDEN_GAP: Duration = Duration::from_millis(100);

/// How early a capped frame may start.
const CAP_SLACK: Duration = Duration::from_millis(3);

#[cfg(test)]
mod tests {
    #[test]
    fn out_of_sight_frames_come_a_tenth_of_a_second_apart_at_most_often() {
        use super::{HIDDEN_GAP, frame_gap};
        use std::time::Duration;
        let short = Duration::from_millis(16);
        let long = Duration::from_millis(500);
        assert_eq!(frame_gap(None, false), None);
        assert_eq!(frame_gap(Some(short), false), Some(short));
        assert_eq!(frame_gap(None, true), Some(HIDDEN_GAP));
        assert_eq!(frame_gap(Some(short), true), Some(HIDDEN_GAP));
        assert_eq!(frame_gap(Some(long), true), Some(long));
    }

    #[test]
    fn a_frame_rate_cap_holds_frames_till_their_gap_is_up() {
        use super::held_till;
        let gap = Duration::from_millis(33);
        let last = Instant::now();
        assert_eq!(held_till(None, last, Some(gap)), None);
        assert_eq!(held_till(Some(last), last, None), None);
        let soon = last + Duration::from_millis(17);
        assert_eq!(held_till(Some(last), soon, Some(gap)), Some(last + gap));
        assert_eq!(
            held_till(Some(last), last + Duration::from_millis(31), Some(gap)),
            None
        );
    }

    use super::*;

    #[test]
    fn a_phones_back_button_is_escape_and_other_keys_are_themselves() {
        let pressed = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut events = [pressed(egui::Key::BrowserBack), pressed(egui::Key::W)];
        back_is_escape(&mut events);
        assert_eq!(events, [pressed(egui::Key::Escape), pressed(egui::Key::W)]);
    }

    #[test]
    fn work_on_another_thread_wakes_the_window_when_its_done() {
        let egui = egui::Context::default();
        let (woken, wakes) = std::sync::mpsc::channel();
        let woken = std::sync::Mutex::new(woken);
        wake_on_repaint(&egui, move || woken.lock().unwrap().send(()).unwrap());
        // Let the frames it asks for as it starts go by.
        for _ in 0..3 {
            let mut out = egui.run_ui(Default::default(), |_| {});
            out.textures_delta.clear();
        }
        while wakes.try_recv().is_ok() {}
        let loading = wanderdelve_client::loading::Loading::start(&egui, || "done");
        wakes
            .recv_timeout(Duration::from_secs(5))
            .expect("the window was never woken");
        assert_eq!(loading.take(), Some("done"));
    }
}
