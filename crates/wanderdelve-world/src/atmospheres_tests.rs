use crate::atmospheres::*;
use serde_json::json;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn in_a_cave_an_atmosphere_is_a_cave_s_cool_dark_where_it_says_nothing() {
    let plain = Atmosphere::default().whole();
    assert_eq!(plain, Whole::default());
    assert!(
        near(plain.light[0], 0.0976) && near(plain.light[2], 0.1683),
        "{plain:?}"
    );
    assert_eq!(
        (plain.fog, plain.fog_ft, plain.shade),
        (CAVE_FOG, [20.0, 160.0], [0.5, 1.2])
    );
    let warm = Atmosphere::of(Some(
        &json!({"light": "#ffffff", "strength": 0.5, "fog": "#401008"}),
    ))
    .unwrap()
    .whole();
    assert_eq!(warm.light, [0.5; 3]);
    assert_eq!(warm.fog_ft, CAVE_FOG_FT, "what it leaves out");
    assert_eq!(warm.fog, [64.0 / 255.0, 16.0 / 255.0, 8.0 / 255.0]);
    assert_eq!(Atmosphere::of(Some(&json!({"glow": 1}))), None, "not one");
    assert_eq!(Atmosphere::of(None), None);
}

#[test]
fn on_the_surface_an_atmosphere_tints_only_what_it_names() {
    let fog_only = Atmosphere::of(Some(&json!({"fog": "#808080", "share": 0.25})))
        .unwrap()
        .tint();
    assert_eq!(
        (fog_only.fog_share, fog_only.light_share, fog_only.fog_ft_share),
        (0.25, 0.0, 0.0)
    );
    assert_eq!(fog_only.strength, 1.0);
    let dim = Atmosphere::of(Some(&json!({"strength": 0.5}))).unwrap().tint();
    assert_eq!(dim.strength, 0.75, "half of the way, by the share");
    let to = Atmosphere::of(Some(&json!({"light": "#ffffff", "fogFt": [100, 300]})))
        .unwrap()
        .tint();
    let half = Tint::NONE.toward(&to, 0.5);
    assert_eq!(half.light, [1.0; 3], "a colour fades in rather than from black");
    assert_eq!((half.light_share, half.fog_ft), (0.25, [100.0, 300.0]));
    assert_eq!(Tint::NONE.toward(&to, 3.0), to, "no further than the other");
}

#[test]
fn an_atmosphere_says_what_s_wrong_with_it() {
    assert_eq!(Atmosphere::default().problem(), None);
    let backwards = Atmosphere {
        fog_ft: Some([50.0, 10.0]),
        ..Atmosphere::default()
    };
    assert!(backwards.problem().unwrap().contains("end further off"));
    let odd = Atmosphere {
        light: Some("orange".into()),
        ..Atmosphere::default()
    };
    assert!(odd.problem().unwrap().contains("isn't a colour"));
    let a = Whole::default();
    let b = Whole {
        fog_ft: [100.0, 300.0],
        ..a
    };
    assert_eq!(a.toward(&b, 0.5).fog_ft, [60.0, 230.0]);
}
