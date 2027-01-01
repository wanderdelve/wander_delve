//! A ship's hull, as its decks are cut to it: the inside of its planking at a deck's top and under it.

use crate::plan_walls::{Point, Wall, number, on_grid, same};
use crate::polygons::{intersection, rings};
use serde_json::{Value, json};
use wanderdelve_ground::{Structure, StructureHull, StructureLooks};

/// How far apart a ship's decks are, feet.
pub const DECK_FT: f64 = 14.;
/// How finely a deck's corners are kept where its hull cuts it, feet.
const FINE_FT: f64 = 0.01;
/// How near the hull a point has to be to be on it, feet.
const ON_FT: f64 = 0.05;

/// The hull a ship's plan is built in, or None for a building.
pub fn hull_of(
    plan: &Value,
    looks: Option<&'static StructureLooks>,
) -> Result<Option<StructureHull>, String> {
    let hull = &plan["hull"];
    if plan["kind"] != "ship" || !hull.is_object() {
        return Ok(None);
    }
    let looks = looks.ok_or("give --packages to cut a ship's decks to its hull")?;
    let shape = hull["shape"].as_str().unwrap_or_default();
    let found = looks.hull(shape, hull["scale"].as_f64().unwrap_or(1.));
    found
        .ok_or_else(|| format!("no hull {shape} in these packages"))
        .map(Some)
}

/// How many decks `DECK_FT` apart fit in a hull, from a foot over its keel to its top.
pub fn decks_that_fit(hull: &StructureHull) -> usize {
    let room = hull.size().map_or(0., |s| s.top - s.keel - 1.);
    (room / DECK_FT).floor().max(0.) as usize + 1
}

/// A new ship's kind, hull and floors: its main deck cut to hull `shape`, boarded at.
pub fn new_ship(shape: &str, looks: &'static StructureLooks) -> Result<Value, String> {
    let missing = || format!("no hull {shape} in these packages");
    let hull = looks.hull(shape, 1.).ok_or_else(missing)?;
    let (y, bounds) = hull.main_deck().zip(hull.bounds()).ok_or_else(missing)?;
    let deck = json!({"id": "deck", "name": "main deck", "y": number(y), "height": 8, "areas": [], "walls": [],
        "pieces": [{"op": "add", "rect": bounds.map(number)}]});
    Ok(json!({"kind": "ship", "ground": "deck", "floors": [deck],
        "hull": {"shape": shape, "scale": number(hull.scale.unwrap_or(1.))}}))
}

/// Puts a ship in hull `shape` at `scale`, held to the shape's bounds. A main deck still as a new
/// ship's goes to where the new shape's does, and a piece round the whole of the old shape goes round
/// the new one, so the deck reaches its ends.
pub fn rehull(
    plan: &mut Value,
    shape: &str,
    scale: f64,
    looks: &'static StructureLooks,
) -> Result<(), String> {
    let next = looks
        .hull(shape, scale)
        .ok_or_else(|| format!("no hull {shape} in these packages"))?;
    let was = hull_of(plan, Some(looks)).ok().flatten();
    if let Some(was) = was.filter(|w| w.shape != shape)
        && let (Some(old), Some(new)) = (was.bounds(), next.bounds())
    {
        let decks = [&was, &next].map(StructureHull::main_deck);
        let ground = plan["ground"].clone();
        for f in plan["floors"].as_array_mut().into_iter().flatten() {
            if f["id"] == ground && f["y"].as_f64() == decks[0] {
                f["y"] = number(decks[1].unwrap_or(0.));
            }
            for p in f["pieces"].as_array_mut().into_iter().flatten() {
                if p["rect"] == json!(old.map(number)) {
                    p["rect"] = json!(new.map(number));
                }
            }
        }
    }
    plan["hull"] = json!({"shape": shape, "scale": number(next.scale.unwrap_or(1.))});
    Ok(())
}

/// What of a ship's floor its hull leaves room for.
pub struct Within {
    pub region: Vec<Vec<Point>>,
    edges: Vec<Vec<Point>>,
}

impl Within {
    /// The room floor `f` of a plan has in its hull, or None for a building's.
    pub fn of(
        plan: &Value,
        f: &Value,
        looks: Option<&'static StructureLooks>,
    ) -> Result<Option<Self>, String> {
        let Some(hull) = hull_of(plan, looks)? else {
            return Ok(None);
        };
        let top = f["y"].as_f64().unwrap_or(0.);
        let keel = hull.size().map_or(0., |s| s.keel);
        // Its underside has to fit too, where the hull's narrower.
        let under = (top - thickness(plan, f, looks)).max(keel + FINE_FT);
        let [above, below] = [top, under].map(|y| hull.outline(y));
        let region = rings(&intersection(&above, &below));
        let edges = above.into_iter().chain(below).collect();
        Ok(Some(Self { region, edges }))
    }

    /// Whether a point's on the hull.
    pub fn edges_at(&self, p: Point) -> bool {
        self.edges.iter().any(|ring| {
            (0..ring.len()).any(|k| {
                let side = Wall::along(ring[k], ring[(k + 1) % ring.len()], 0.);
                side.near(p).0 <= ON_FT
            })
        })
    }

    /// A corner where it's kept: fine on the hull, and on the 1 ft grid elsewhere.
    pub fn snapped(&self, p: Point) -> Point {
        if self.edges_at(p) {
            p.map(|v| (v / FINE_FT).round() / (1. / FINE_FT) + 0.)
        } else {
            on_grid(p)
        }
    }

    /// Edge `w` as a wall along it would run, or None along the hull, which is its wall there.
    pub fn walled(&self, mut w: Wall) -> Option<Wall> {
        if self.edges_at([0, 1].map(|k| (w.from[k] + w.to[k]) / 2.)) {
            return None;
        }
        (w.from, w.to) = (on_grid(w.from), on_grid(w.to));
        (!same(w.from, w.to)).then_some(w)
    }
}

/// How thick floor `f` of a plan is, its own or its theme's.
pub fn thickness(plan: &Value, f: &Value, looks: Option<&'static StructureLooks>) -> f64 {
    let alone = json!({"id": "", "name": "", "version": 1, "ground": f["id"], "floors": [f], "theme": plan["theme"].as_str().unwrap_or_default()});
    serde_json::from_value::<Structure>(alone).map_or(1., |mut s| {
        s.wear(looks);
        s.floor_thickness(&s.floors[0])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_shapes::{reshape_within, settle, shaped};

    /// The stock looks, by their packages' names.
    fn looks() -> &'static StructureLooks {
        let stock = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/packages");
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = wanderdelve_source::Manifest::new("yard", "Yard");
        manifest.dependencies.push(wanderdelve_source::Dependency {
            slug: "stock-objects".into(),
            version: Some("1.0".parse().unwrap()),
            hash: None,
        });
        wanderdelve_source::Package::new(manifest)
            .write(dir.path())
            .unwrap();
        let set = wanderdelve_source::PackageSet::among(dir.path(), &[stock]).unwrap();
        StructureLooks::of(&set, "yard")
    }
    const CARRACK: &str = "stock-objects:carrack";

    /// A carrack's deck of `rect` at `y`, as its areas are cut.
    fn deck(y: i32, rect: [i32; 4]) -> Vec<Vec<Vec<f64>>> {
        let ship = json!({"kind": "ship", "hull": {"shape": CARRACK, "scale": 1}});
        let f = json!({"id": "deck", "y": y, "height": 10, "thickness": 1});
        let within = Within::of(&ship, &f, Some(looks())).unwrap();
        shaped(&[json!({"op": "add", "rect": rect})], within.as_ref())
            .unwrap()
            .0
    }
    const ALL: [i32; 4] = [-80, -30, 80, 30];

    #[test]
    fn a_deck_is_cut_to_the_inside_of_the_hull_as_the_old_client_cut_it() {
        let areas = deck(3, ALL);
        assert_eq!(areas.len(), 1);
        let most = |k: usize| areas[0].iter().map(|p| p[k]).fold(f64::MIN, f64::max);
        let stern = areas[0].iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        assert_eq!((stern, most(0), most(1)), (-68.5, 72., 21.11));
        let inside = vec![vec![-20., -10.], vec![20., -10.], vec![20., 10.], vec![-20., 10.]];
        let mut kept = deck(3, [-20, -10, 20, 10]).remove(0);
        let start = kept.iter().position(|p| *p == inside[0]).unwrap();
        kept.rotate_left(start);
        assert_eq!(kept, inside, "inside it, it's left alone");
        let hold = deck(-12, ALL).remove(0);
        assert!(hold.iter().all(|p| p[1] < 8.), "its underside fits too");
        assert_eq!(deck(18, ALL).len(), 2, "either side of her waist");
        assert!(deck(30, ALL).is_empty(), "over her top");
    }

    #[test]
    fn a_new_ship_has_a_deck_that_follows_its_hull_and_no_walls_along_it() {
        let looks = looks();
        let mut ship = new_ship(CARRACK, looks).unwrap();
        settle(&mut ship, Some(looks)).unwrap();
        let long = |ship: &Value| {
            let xs = ship["floors"][0]["areas"][0].as_array().unwrap().iter();
            let xs: Vec<f64> = xs.map(|p| p[0].as_f64().unwrap()).collect();
            xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
        };
        let was = long(&ship);
        assert!(was > 130., "{was}");
        let within = Within::of(&ship, &ship["floors"][0], Some(looks)).unwrap();
        // Cut square across amidships, it's walled there and nowhere along the hull.
        reshape_within(&mut ship["floors"][0], within.as_ref(), |f| {
            let cut = json!({"op": "cut", "rect": [0, -40, 100, 40]});
            f["pieces"].as_array_mut().unwrap().push(cut);
        })
        .unwrap();
        let walls = ship["floors"][0]["walls"].as_array().unwrap().clone();
        assert_eq!(walls.len(), 1, "{walls:?}");
        assert_eq!((&walls[0]["from"][0], &walls[0]["to"][0]), (&json!(0), &json!(0)));
        ship["hull"]["scale"] = json!(1.2);
        ship["floors"][0]["pieces"].as_array_mut().unwrap().pop();
        settle(&mut ship, Some(looks)).unwrap();
        assert!(long(&ship) > was * 1.1);
        assert!(settle(&mut ship, None).unwrap_err().contains("--packages"));
        ship["hull"]["shape"] = json!("ark");
        assert!(
            settle(&mut ship, Some(looks))
                .unwrap_err()
                .contains("no hull ark")
        );
    }

    #[test]
    fn a_ship_put_in_a_bigger_hull_has_a_deck_all_the_way_along_it() {
        let looks = looks();
        let mut ship = new_ship("stock-objects:rowboat", looks).unwrap();
        let galleon = "stock-objects:galleon";
        rehull(&mut ship, galleon, 1., looks).unwrap();
        assert_eq!(ship, {
            let mut new = new_ship(galleon, looks).unwrap();
            new["hull"]["scale"] = json!(1);
            new
        });
        ship["floors"][0]["pieces"][0]["rect"] = json!([0, -5, 10, 5]);
        ship["floors"][0]["y"] = json!(-3);
        rehull(&mut ship, CARRACK, 1., looks).unwrap();
        let f = &ship["floors"][0];
        assert_eq!(
            (&f["pieces"][0]["rect"], &f["y"]),
            (&json!([0, -5, 10, 5]), &json!(-3))
        );
    }

    #[test]
    fn a_hull_says_how_big_it_is_and_how_many_decks_fit() {
        let hull = looks().hull(CARRACK, 1.).unwrap();
        let size = hull.size().unwrap();
        assert_eq!(size.keel, -14.);
        assert_eq!(decks_that_fit(&hull), ((size.top + 13.) / 14.) as usize + 1);
        assert_eq!(looks().hull(CARRACK, 99.).unwrap().scale, Some(hull.scales()[1]));
        assert!(
            looks()
                .hull_shapes()
                .any(|(id, name)| (id, name) == (CARRACK, "carrack"))
        );
    }
}
