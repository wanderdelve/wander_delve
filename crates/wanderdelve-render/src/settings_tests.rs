use crate::{Fog, Settings};

#[test]
fn high_sees_as_far_as_play_does_with_its_fog() {
    assert_eq!(Settings::default(), Settings::HIGH);
    assert_eq!(Settings::HIGH.fog(), Fog::PLAY);
    assert_eq!(Settings::LOW.fog().start_ft, 187.5);
}

#[test]
fn a_lower_render_scale_draws_fewer_pixels() {
    let low = Settings::LOW;
    assert_eq!(low.drawn((1280, 720)), (960, 540));
    assert_eq!(Settings::HIGH.drawn((1280, 720)), (1280, 720));
    let tiny = Settings {
        render_scale: 0.01,
        ..Settings::HIGH
    };
    assert_eq!(tiny.drawn((10, 10)), (1, 1));
}

#[test]
fn settings_missing_from_a_file_take_their_high_values() {
    let read: Settings = serde_json::from_str(r#"{"sight_ft": 750}"#).unwrap();
    assert_eq!(
        read,
        Settings {
            sight_ft: 750.0,
            ..Settings::HIGH
        }
    );
}

#[test]
fn a_place_draws_the_fog_closer_but_never_farther() {
    assert_eq!(Settings::HIGH.seeing(None), Settings::HIGH);
    let near = Settings::HIGH.seeing(Some(300.0));
    assert_eq!((near.sight_ft, near.fog().end_ft), (300.0, 300.0));
    assert_eq!(Settings::LOW.seeing(Some(2000.0)), Settings::LOW);
}
