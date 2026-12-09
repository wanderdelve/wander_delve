//! Putting the window where the options say: in a window, or full screen.

use wanderdelve_client::options::{Graphics, Resolution, WindowMode};
use winit::monitor::VideoModeHandle;
use winit::window::{Fullscreen, Window};

/// The resolutions the window's screen can show in full screen, biggest first.
pub fn resolutions(window: &Window) -> Vec<Resolution> {
    let Some(monitor) = window.current_monitor() else {
        return Vec::new();
    };
    let mut sizes: Vec<Resolution> = monitor.video_modes().map(|mode| resolution_of(&mode)).collect();
    sizes.sort_by(|a, b| b.cmp(a));
    sizes.dedup();
    sizes
}

fn resolution_of(mode: &VideoModeHandle) -> Resolution {
    let size = mode.size();
    Resolution {
        width: size.width,
        height: size.height,
    }
}

/// How the window should sit for these options. Full screen at a resolution the screen can't
/// show, or with no screen found, is borderless instead.
pub fn fullscreen_for(window: &Window, graphics: &Graphics) -> Option<Fullscreen> {
    match graphics.window {
        WindowMode::Windowed => None,
        WindowMode::Borderless => Some(Fullscreen::Borderless(None)),
        WindowMode::Fullscreen => {
            let exclusive = window.current_monitor().and_then(|monitor| {
                let wanted = graphics.resolution.unwrap_or_else(|| {
                    let size = monitor.size();
                    Resolution {
                        width: size.width,
                        height: size.height,
                    }
                });
                let modes: Vec<VideoModeHandle> = monitor.video_modes().collect();
                let found: Vec<(Resolution, u32, u16)> = modes
                    .iter()
                    .map(|mode| {
                        (
                            resolution_of(mode),
                            mode.refresh_rate_millihertz(),
                            mode.bit_depth(),
                        )
                    })
                    .collect();
                pick_mode(&found, wanted).map(|index| modes[index].clone())
            });
            Some(exclusive.map_or(Fullscreen::Borderless(None), Fullscreen::Exclusive))
        }
    }
}

/// Of a screen's modes (resolution, refresh rate in millihertz, bits a pixel), the one at
/// `wanted` with the fastest refresh and then the most color.
fn pick_mode(modes: &[(Resolution, u32, u16)], wanted: Resolution) -> Option<usize> {
    modes
        .iter()
        .enumerate()
        .filter(|(_, (resolution, ..))| *resolution == wanted)
        .max_by_key(|(_, (_, refresh, depth))| (*refresh, *depth))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn r(width: u32, height: u32) -> Resolution {
        Resolution { width, height }
    }

    #[test]
    fn the_fastest_mode_at_the_resolution_wins() {
        let modes = [
            (r(1920, 1080), 60_000, 32),
            (r(2560, 1440), 144_000, 32),
            (r(1920, 1080), 120_000, 24),
            (r(1920, 1080), 120_000, 32),
        ];
        assert_eq!(pick_mode(&modes, r(1920, 1080)), Some(3));
        assert_eq!(pick_mode(&modes, r(2560, 1440)), Some(1));
        assert_eq!(pick_mode(&modes, r(800, 600)), None);
    }
}
