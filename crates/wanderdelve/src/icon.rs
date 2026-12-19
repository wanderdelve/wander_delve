//! The app's icon on a desktop: on its window, or on a Mac, in the Dock. `scripts/icon.py` draws it.

use winit::window::Window;

/// Shows the icon for `window`, where the OS takes one from the app as it runs.
#[cfg(not(any(target_os = "macos", target_os = "android")))]
pub fn show(window: &Window) {
    match window_icon() {
        Ok(icon) => window.set_window_icon(Some(icon)),
        Err(e) => tracing::warn!("no icon for the window: {e}"),
    }
}

/// A phone's is in its APK.
#[cfg(target_os = "android")]
pub fn show(_window: &Window) {}

/// Shows the icon in the Dock, which knows no other for a program that isn't in an app's bundle.
#[cfg(target_os = "macos")]
pub fn show(_window: &Window) {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let data = NSData::with_bytes(include_bytes!("../icon/dock.png"));
    let (Some(main), Some(image)) = (
        MainThreadMarker::new(),
        NSImage::initWithData(NSImage::alloc(), &data),
    ) else {
        tracing::warn!("no icon for the Dock");
        return;
    };
    // SAFETY: it's only unsafe to give it no image, and this gives it one.
    #[allow(unsafe_code)]
    unsafe {
        NSApplication::sharedApplication(main).setApplicationIconImage(Some(&image));
    }
}

/// The icon as a window takes it.
#[cfg(any(test, not(any(target_os = "macos", target_os = "android"))))]
fn window_icon() -> anyhow::Result<winit::window::Icon> {
    let image = image::load_from_memory(include_bytes!("../icon/window.png"))?.into_rgba8();
    let (width, height) = image.dimensions();
    Ok(winit::window::Icon::from_rgba(image.into_raw(), width, height)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_windows_icon_is_one_a_window_takes() {
        super::window_icon().unwrap();
    }

    #[test]
    fn the_icons_are_square_with_their_corners_clear_and_the_axe_in_the_middle() {
        for png in [
            &include_bytes!("../icon/window.png")[..],
            include_bytes!("../icon/dock.png"),
        ] {
            let image = image::load_from_memory(png).unwrap().into_rgba8();
            let side = image.width();
            assert_eq!(image.height(), side);
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            assert_eq!(image.get_pixel(side - 1, side - 1).0[3], 0);
            assert_eq!(image.get_pixel(side / 2, side / 2).0[3], 255);
        }
    }
}
