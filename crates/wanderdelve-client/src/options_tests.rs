use crate::options::{FrameCap, Graphics, Options, Quality, Resolution, WindowMode};

#[test]
fn options_save_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("options.toml");
    let mut options = Options::default();
    options.graphics.quality = Quality::Low;
    options.graphics.window = WindowMode::Fullscreen;
    options.graphics.resolution = Some(Resolution {
        width: 2560,
        height: 1440,
    });
    options.graphics.frame_cap = FrameCap::Fps144;
    options.graphics.detail.sight_ft = 2500.0;
    options.graphics.detail.render_scale = 0.75;
    options.audio.music = 15;
    options.editor.show_steep = true;
    options.keys.bind("map", "Shift+KeyM");
    options.save(&path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(r#"resolution = "2560x1440""#), "{text}");
    assert!(text.contains(r#"frame_cap = "144""#), "{text}");
    assert!(text.contains(r#"map = "Shift+KeyM""#), "{text}");
    assert!(text.contains("sight_ft = 2500.0"), "{text}");

    let loaded = Options::load(&path);
    assert_eq!(loaded.problem, None);
    assert_eq!(loaded.options, options);
}

#[test]
fn no_file_means_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = Options::load(&dir.path().join("options.toml"));
    assert_eq!(loaded.problem, None);
    assert_eq!(loaded.options, Options::default());
}

#[test]
fn a_hand_edited_file_keeps_what_it_says_and_defaults_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("options.toml");
    std::fs::write(
        &path,
        "[audio]\nmaster = 250\nsurround = true\n\n[keys]\njump = \"KeyF\"\nfly = \"KeyG\"\n",
    )
    .unwrap();
    let loaded = Options::load(&path);
    assert_eq!(loaded.problem, None);
    let options = loaded.options;
    assert_eq!(options.audio.master, 100);
    assert_eq!(options.audio.music, Options::default().audio.music);
    assert_eq!(options.graphics, Options::default().graphics);
    assert_eq!(options.keys.key_of("jump"), "KeyF");
    assert_eq!(options.keys.changes().len(), 1);
}

#[test]
fn a_broken_file_is_set_aside() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("options.toml");
    std::fs::write(&path, "[graphics]\nquality = \"astonishing\"\n").unwrap();
    let loaded = Options::load(&path);
    assert!(loaded.problem.unwrap().contains("options.toml.broken"));
    assert_eq!(loaded.options, Options::default());
    assert!(!path.exists());
    assert!(dir.path().join("options.toml.broken").exists());
}

#[test]
fn resolutions_read_only_as_width_x_height() {
    assert_eq!(
        "1920x1080".parse::<Resolution>().unwrap(),
        Resolution {
            width: 1920,
            height: 1080
        }
    );
    assert!("1920 by 1080".parse::<Resolution>().is_err());
    assert!("x1080".parse::<Resolution>().is_err());
}

#[test]
fn a_muted_volume_is_heard_as_silence_and_keeps_its_level() {
    let mut audio = crate::options::Audio::default();
    assert_eq!(audio.heard(), [100, 60, 100, 80]);
    audio.music_muted = true;
    audio.master = 40;
    assert_eq!(audio.heard(), [40, 0, 100, 80]);
    assert_eq!(audio.music, 60);
}

#[test]
fn a_phone_starts_with_its_own_quality_at_30_frames_a_second() {
    let phone = Graphics::for_a_phone();
    assert_eq!(phone.quality, Quality::Phone);
    assert_eq!(phone.detail, Quality::Phone.settings());
    assert!(phone.detail.baked_ground && !phone.detail.flat_ground && !phone.detail.placed_lights);
    assert_eq!(phone.frame_cap, FrameCap::Fps30);
}

#[test]
fn a_cap_keeps_frames_apart() {
    assert_eq!(FrameCap::Display.least_gap(), None);
    assert_eq!(FrameCap::Unlimited.least_gap(), None);
    assert_eq!(
        FrameCap::Fps30.least_gap(),
        Some(std::time::Duration::from_secs(1) / 30)
    );
}
