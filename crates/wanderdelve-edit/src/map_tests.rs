use super::map::{Area, MOST_PIXELS, draw};

fn area(to: [f64; 2], ft_per_px: f64) -> Area {
    Area {
        from: [0.0, 0.0],
        to,
        ft_per_px,
    }
}

#[test]
fn an_area_is_its_size_in_pixels_within_bounds() {
    assert_eq!(area([800.0, 400.0], 8.0).pixels(), Ok((100, 50)));
    assert!(area([-8.0, 400.0], 8.0).pixels().is_err());
    assert!(area([800.0, 400.0], 0.0).pixels().is_err());
    let huge = f64::from(MOST_PIXELS + 1) * 8.0;
    assert!(
        area([huge, 8.0], 8.0)
            .pixels()
            .unwrap_err()
            .contains("more feet a pixel")
    );
}

#[test]
fn higher_ground_is_paler_and_off_the_ground_is_clear() {
    // Ground rising to the east, none past x = 600.
    let map = draw(
        area([800.0, 80.0], 8.0),
        |x, _| (x < 600.0).then_some(x / 10.0),
        |_, _| None,
    )
    .unwrap();
    let px = |i| map.picture.get_pixel(i, 5).0;
    let brightness = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(
        brightness(px(70)) > brightness(px(5)),
        "{:?} over {:?}",
        px(70),
        px(5)
    );
    assert_eq!(px(90)[3], 0, "clear off the ground");
    assert_eq!(map.lowest, Some(0.4));
    assert!(map.highest.unwrap() > 59.0);
}

#[test]
fn slopes_facing_the_northwest_light_are_brighter_than_those_facing_away() {
    // A ridge running north to south at x = 400: its west side faces the light.
    let ridge = |x: f64, _z: f64| Some(200.0 - (x - 400.0).abs() / 2.0);
    let map = draw(area([800.0, 80.0], 8.0), ridge, |_, _| None).unwrap();
    let west = map.picture.get_pixel(30, 5).0;
    let east = map.picture.get_pixel(70, 5).0;
    assert!(west[0] > east[0] && west[1] > east[1], "{west:?} beside {east:?}");
}

#[test]
fn water_over_the_ground_is_blue_and_darker_deeper_and_leaves_the_colours_to_dry_ground() {
    // Ground sloping up east from -100 ft, under sea at 0 west of x = 200.
    let ground = |x: f64, _z: f64| Some(x / 2.0 - 100.0);
    let map = draw(area([800.0, 80.0], 8.0), ground, |_, _| Some(0.0)).unwrap();
    let px = |i| map.picture.get_pixel(i, 5).0;
    assert!(
        px(2)[2] > px(2)[0] && px(20)[2] > px(20)[0],
        "blue: {:?} {:?}",
        px(2),
        px(20)
    );
    assert!(px(2)[2] < px(20)[2], "deeper is darker");
    // Just ashore is the lowest dry ground: the ramp's first green, not halfway up it.
    assert!(px(26)[1] > px(26)[2], "{:?}", px(26));
    assert_eq!(map.lowest, Some(-98.0));
}
