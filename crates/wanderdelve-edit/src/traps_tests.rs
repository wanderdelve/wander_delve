use crate::cli_tests::{delvedit, hills};
use serde_json::json;
use wanderdelve_source::Package;

#[test]
fn traps_only_report_reachable_pits_in_the_area_without_an_exit() {
    let dir = hills();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.set_height((100, 100), -40);
    e.save().unwrap();
    let traps = |at: &str| {
        delvedit(&[
            "check",
            "traps",
            dir.path().to_str().unwrap(),
            "--at",
            at,
            "--radius",
            "32",
        ])
        .unwrap()
    };
    assert_eq!(
        traps("800,800"),
        json!([{"at":[800.,800.],"low":-10.,"depth":20.,"size":64,"bounds":[800.,800.,800.,800.]}])
    );
    assert_eq!(traps("900,800"), json!([]));
    e.set_height((100, 100), 32);
    e.save().unwrap();
    assert_eq!(traps("800,800"), json!([]));
}

#[test]
fn cave_traps_follow_air_spans_back_to_a_mouth() {
    use wanderdelve_source::caves::{Cave, Span, Voxels};
    let dir = hills();
    let mut p = Package::read(dir.path()).unwrap();
    let mut v = Voxels::empty([800, 0, 800], [0, -12, 0], [12, 20, 4]);
    v.columns[0].push(Span {
        floor: 3,
        height: 4,
        open: true,
    });
    v.columns[1].push(Span {
        floor: 1,
        height: 4,
        open: false,
    });
    let c = &mut p.lands.get_mut("main").unwrap().caves;
    c.insert(
        "hole",
        Cave {
            decals: Vec::new(),
            regions: Vec::new(),
            voxels: v,
            objects: vec![],
        },
    )
    .unwrap();
    p.write(dir.path()).unwrap();
    let traps = || {
        crate::Editing::open(dir.path(), None)
            .unwrap()
            .traps(None, Some(([800., 800.], 40.)))
            .unwrap()
    };
    assert_eq!(traps()[0]["at"], json!([806., -8., 802.]));
    assert_eq!(traps()[0]["cave"], "hole");
    p.lands
        .get_mut("main")
        .unwrap()
        .caves
        .get_mut("hole")
        .unwrap()
        .voxels
        .columns[1][0] = Span {
        floor: 2,
        height: 3,
        open: false,
    };
    p.write(dir.path()).unwrap();
    assert_eq!(traps(), json!([]));
}

#[test]
fn a_deep_pool_can_be_swum_out_of_when_the_shore_is_low_enough() {
    let dir = hills();
    let mut p = Package::read(dir.path()).unwrap();
    let ground = &mut p.lands.get_mut("main").unwrap().ground;
    ground.set_height(100, 100, -40);
    for ((i, j), water) in crate::water::fill(ground, [800., 800.], 8., crate::water::Kind::Lake).unwrap() {
        ground.set_water(i, j, water);
    }
    p.write(dir.path()).unwrap();
    let mut e = crate::Editing::open(dir.path(), None).unwrap();
    e.add_zone("Lake", &[[750., 750.], [850., 750.], [850., 850.], [750., 850.]])
        .unwrap();
    let z = e.zones()[0].id.clone();
    assert_eq!(e.traps(Some(&z), None).unwrap(), json!([]));
}
