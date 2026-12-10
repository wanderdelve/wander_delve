//! A World package's platters, made from its grids as the ground loads, against the platters the
//! world's files keep. Run with `WORLDS` and `PACKAGES`, as ground_parity is.

use std::path::Path;
use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_ground::platter::Rendition;
use wanderdelve_world::World;

/// How two renditions differ by more than a quarter foot, or None. The converter settled the
/// seams between plates, which moved some edges' heights by a quarter foot.
fn differs(a: &Rendition, b: &Rendition) -> Option<String> {
    let most = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| (p - q).abs()).fold(0.0f32, f32::max);
    if most(&a.heights, &b.heights) > 0.25 {
        return Some(format!("heights, by {}", most(&a.heights, &b.heights)));
    }
    if let (Some(p), Some(q)) = (&a.peak, &b.peak)
        && most(p, q) > 0.25
    {
        return Some(format!("peaks, by {}", most(p, q)));
    }
    let wet = |w: &Option<Vec<Option<f32>>>| {
        w.as_ref()
            .map(|w| w.iter().map(|l| l.is_some()).collect::<Vec<_>>())
    };
    if wet(&a.water) != wet(&b.water) {
        return Some(format!("wet parts {:?} vs {:?}", wet(&a.water), wet(&b.water)));
    }
    if let (Some(p), Some(q)) = (&a.water, &b.water) {
        let by = p
            .iter()
            .zip(q)
            .filter_map(|(x, y)| Some((x.as_ref()? - y.as_ref()?).abs()))
            .fold(0.0f32, f32::max);
        if by > 0.25 {
            return Some(format!("water levels, by {by}"));
        }
    }
    if a.steep != b.steep {
        let n = |s: &Option<Vec<u8>>| s.as_ref().map(|s| s.iter().map(|&v| v as u32).sum::<u32>());
        return Some(format!("steep {:?} vs {:?}", n(&a.steep), n(&b.steep)));
    }
    None
}

#[test]
#[ignore = "needs WORLDS and PACKAGES"]
fn packages_make_the_platters_their_worlds_kept() {
    let worlds = std::env::var("WORLDS").expect("WORLDS names the world folders");
    let packages = std::env::var("PACKAGES").expect("PACKAGES names their packages");
    for (w, p) in worlds.split(':').zip(packages.split(':')) {
        let files = World::open(Path::new(w)).unwrap();
        let set = Arc::new(wanderdelve_source::PackageSet::open(&[p.into()]).unwrap());
        let slug = set.members()[0].slug().to_string();
        let package = World::read_package(set, &slug).unwrap();
        for c in &files.continents {
            let (old, new) = (
                Ground::of(files.source.clone(), &c.key),
                Ground::of(package.source.clone(), &c.key),
            );
            let started = std::time::Instant::now();
            let made = new.platters().unwrap();
            let took = started.elapsed();
            let (mut wrong, mut tiles, mut plates, mut stale) = (Vec::new(), 0, 0, 0);
            let kept = old.platters().unwrap();
            assert_eq!(
                kept.iter().map(|p| p.0).collect::<Vec<_>>(),
                made.iter().map(|p| p.0).collect::<Vec<_>>()
            );
            for ((at, a), (_, b)) in kept.iter().zip(&made) {
                for (k, r) in &a.tiles {
                    tiles += 1;
                    match b.tiles.get(k) {
                        Some(s) => {
                            if let Some(why) = differs(r, s) {
                                let (tx, tz) = (at.0 * 64 + *k as i64 % 64, at.1 * 64 + *k as i64 / 64);
                                let (px, pz) = (tx.div_euclid(8), tz.div_euclid(8));
                                let plate = Path::new(w)
                                    .join(format!("places/continents/{}/plates/{px}_{pz}.plate", c.key));
                                let tiles = wanderdelve_ground::plate::read_plate(
                                    &std::fs::read(plate).unwrap(),
                                    px,
                                    pz,
                                )
                                .unwrap();
                                let own = wanderdelve_ground::platter::tile_rendition(
                                    &tiles[&((tz.rem_euclid(8) * 8 + tx.rem_euclid(8)) as usize)],
                                );
                                // A platter the editor didn't make again when its plate changed is
                                // stale: the rendition its plate makes has to match.
                                if let Some(also) = differs(&own, s) {
                                    wrong.push(format!("{at:?} tile {k}: {why}, and {also} from its plate"));
                                } else {
                                    stale += 1;
                                }
                            }
                        }
                        None => wrong.push(format!("{at:?} tile {k}: not made")),
                    }
                }
                for (k, r) in &a.plates {
                    plates += 1;
                    match b.plates.get(k) {
                        Some(s) => {
                            if let Some(why) = differs(r, s) {
                                wrong.push(format!("{at:?} plate {k}: {why}"));
                            }
                        }
                        None => wrong.push(format!("{at:?} plate {k}: not made")),
                    }
                }
            }
            eprintln!(
                "{w} {}: {tiles} tiles, {plates} plates, {} differ, {stale} stale, made in {took:?}",
                c.key,
                wrong.len()
            );
            assert!(wrong.is_empty(), "first: {:#?}", &wrong[..wrong.len().min(8)]);
        }
    }
}
