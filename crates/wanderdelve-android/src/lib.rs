//! The game app on Android. The OS's native activity loads this library and runs `android_main`.
//! The only Java is `GameActivity`, over that one, which hears what only an activity's told, such
//! as the files picked. `bin/android-apk` builds it and packs it up. On anything else it's empty.
#![cfg(target_os = "android")]

mod cutouts;
mod edges;
mod files;
mod multicast;
mod share;

use std::ffi::CString;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context as _, anyhow};
use ndk::asset::AssetManager;
use wanderdelve::crashes::{Crashed, Crashes};
use wanderdelve::installing::Installing;
use wanderdelve::readout::Readout;
use wanderdelve::shell::{self, Extras};
use wanderdelve_client::options::Graphics;
use wanderdelve_client::screens::start::Start;
use wanderdelve_client::{App, Folders};
use winit::event_loop::EventLoop;
use winit::platform::android::EventLoopBuilderExtAndroid as _;
use winit::platform::android::activity::AndroidApp;

/// Where in the app's package the releases it comes with are.
const BUNDLED: &str = "bundled";

// SAFETY: the OS's glue looks for this name, and nothing else in the app has it.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(android: AndroidApp) {
    if let Err(e) = run(&android) {
        // With no window to say so in, the log goes to whoever can read it.
        tracing::error!("the app stopped: {e:#}");
        share::text(&android, &format!("{} stopped: {e:#}", wanderdelve::BUILD));
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    // The OS may keep the process for the next time it opens, and what's set up once can't be again.
    std::process::exit(0);
}

fn run(android: &AndroidApp) -> anyhow::Result<()> {
    let root = android
        .internal_data_path()
        .ok_or_else(|| anyhow!("Android gave no folder to keep files in"))?;
    let folders = Folders::at(root);
    let crashes = Crashes::of(&folders);
    // Read before the log starts again, so it ends with what happened.
    let last = crashes.take_last();
    crashes.write_down_panics();
    let _log = wanderdelve::keep_in(&folders)?;

    let fresh = !folders.options().exists();
    let mut shared = wanderdelve::shared(folders.clone());
    if fresh {
        shared.options.graphics = Graphics::for_a_phone();
    }
    shared.files = Some(Arc::new(files::Picker(android.clone())));
    let wifi = multicast::Multicast::new(android);
    shared.ear = Some(Arc::new({
        let wifi = wifi.clone();
        move |wanted| wifi.want(wanted)
    }));
    let mut app = App::new(Start::default(), shared);
    if let Some(last) = last {
        let (android, sent_crashes) = (android.clone(), crashes.clone());
        app.open(Crashed::new(
            last,
            Box::new(move |text| {
                let zip = sent_crashes.zipped(Some(("what-went-wrong.txt", text)));
                share::file(&android, &zip_name("crash"), ZIP, &zip);
            }),
        ));
    }
    let assets = android.asset_manager();
    app.open(Installing::new(move || {
        if let Err(e) = install(&assets, &folders) {
            tracing::error!("couldn't install what came with the app: {e:#}");
        }
    }));

    let (shared, measured, logs) = (android.clone(), android.clone(), crashes.clone());
    let extras = Extras {
        readout: Some(
            Readout::tapped(move || share::file(&shared, &zip_name("log"), ZIP, &logs.zipped(None)))
                .measured(move |results| {
                    share::text(&measured, &format!("{}\n{results}", wanderdelve::BUILD));
                }),
        ),
        in_front: Some(Box::new(move |front| {
            crashes.in_front(front);
            wifi.in_front(front);
        })),
        pipelines: Some(pipeline_cache),
        keyboard: Some(Box::new({
            let android = android.clone();
            move || keyboard_top(&android)
        })),
        cutouts: Some(Box::new({
            let (android, edges) = (android.clone(), edges::Edges::default());
            move || {
                edges.keep(&android);
                cutouts::of(&android)
            }
        })),
    };
    let events = EventLoop::builder()
        .with_android_app(android.clone())
        .build()
        .context("couldn't start the window system")?;
    shell::run(app, events, extras)
}

/// A cache of the GPU's pipelines, started from what an earlier run kept, if anything.
fn pipeline_cache(device: &wgpu::Device, kept: Option<&[u8]>) -> wgpu::PipelineCache {
    // SAFETY: what's kept was saved from this cache's `get_data` by an earlier run, in a file
    // named for the GPU and driver it came from; with `fallback`, a driver that won't use it
    // starts afresh.
    #[allow(unsafe_code)]
    unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("pipelines"),
            data: kept,
            fallback: true,
        })
    }
}

/// Installs the releases that came with the app and aren't installed yet. They're read out of its
/// package into a folder of their own first, since a release is a file to the rest of the game.
fn install(assets: &AssetManager, folders: &Folders) -> anyhow::Result<()> {
    let unpacked = folders.root().join("unpacked");
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked)?;
    let names: Vec<String> = assets
        .open_dir(&CString::new(BUNDLED)?)
        .map(|dir| dir.map(|name| name.to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    for name in names {
        if !folders.packages().join(&name).exists() {
            unpack(assets, &name, &unpacked.join(&name))
                .with_context(|| format!("couldn't unpack {name}"))?;
        }
    }
    folders.copy_in_bundled(&unpacked);
    std::fs::remove_dir_all(&unpacked)?;
    Ok(())
}

fn unpack(assets: &AssetManager, name: &str, to: &Path) -> anyhow::Result<()> {
    let mut asset = assets
        .open(&CString::new(format!("{BUNDLED}/{name}"))?)
        .context("it isn't in the app")?;
    std::io::copy(&mut asset, &mut std::fs::File::create(to)?)?;
    Ok(())
}

const ZIP: &str = "application/zip";

/// A shared zip's name, `what` it holds and when, so each is kept in Downloads beside the last.
fn zip_name(what: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("wanderdelve-{what}-{now}.zip")
}

/// How far down the screen the keyboard starts, in pixels, while it shows. The OS says only what
/// part of the window is left clear, which a bar along the bottom takes a little of too.
fn keyboard_top(android: &AndroidApp) -> Option<f32> {
    let height = android.native_window()?.height();
    let clear = android.content_rect().bottom;
    (clear > 0 && height - clear > height / 5).then_some(clear as f32)
}
