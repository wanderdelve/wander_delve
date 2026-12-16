//! Dressing a cave entrance's mouth with stones or timbers, after the old editor's
//! `mouthDressing.js`. What dresses it is a template tagged `mouth`, the entrance's style (`natural`
//! or `mine`) and the ground's slope there (`gentle`, `sloped`, `steep` or `cliff`), made for an
//! entrance `MADE_FOR_FT` wide, its anchor the middle of the mouth's floor and the way in along +z.
//! Its objects with heights of their own are fitted to the mouth: one up at the roof lies on the
//! mouth's rim where it reaches furthest in, and one lower stands on the entrance's floor. The rest
//! stand on the ground.
use crate::{
    Editing, cave_ground,
    cave_ops::{ENTRY, Entrance, entrance_of},
    placing::{new_id, quarter, turn_of},
    templates::{Template, TemplateEntry},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wanderdelve_ground::mouths::{Mouth, PIECE_FT};
use wanderdelve_source::{caves::Cave, edit::Stroke, placements::Placement};

/// The entrance width a mouth's template is made for.
pub const MADE_FOR_FT: f64 = 18.;
/// How far either side of each point, along the way in, the ground's slope is read.
const LOOK_FT: f64 = 8.;
/// How far what lies on the rim sinks into it.
const BED_FT: f64 = 0.5;

/// The tag for ground rising `deg` degrees the way in.
fn slope_tag(deg: f64) -> &'static str {
    match deg {
        d if d < 15. => "gentle",
        d if d < 35. => "sloped",
        d if d < 50. => "steep",
        _ => "cliff",
    }
}

/// How far in from the entrance's anchor `mouth` reaches, and how high over it its rim is there.
fn reach(e: &Entrance, mouth: &Mouth) -> (f64, f64) {
    let [x, y, z] = e.mouth;
    let (s, c) = e.yaw.to_radians().sin_cos();
    let along: Vec<f64> = mouth
        .points
        .iter()
        .map(|&[si, sj]| (si as f64 * PIECE_FT - x) * s + (sj as f64 * PIECE_FT - z) * c)
        .collect();
    let far = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let top: Vec<f64> = along
        .iter()
        .zip(&mouth.heights)
        .filter(|(a, _)| **a >= far - PIECE_FT)
        .map(|(_, h)| *h)
        .collect();
    (far.max(0.), top.iter().sum::<f64>() / top.len() as f64 - y)
}

/// Template `t` scaled to entrance `e`'s width and fitted to its mouth: its face where the mouth
/// ends, what's before that spread along the mouth, and what's past it as far past it as it was.
fn fitted(mut t: Template, e: &Entrance, mouth: &Mouth) -> Template {
    let k = e.width / MADE_FOR_FT;
    let (far, rise) = reach(e, mouth);
    // the face is the nearest of what's fitted, in from the anchor
    let face = t
        .objects
        .iter()
        .filter(|o| o.y.is_some() && o.at[1] > 0.)
        .map(|o| o.at[1])
        .fold(f64::INFINITY, f64::min);
    for o in &mut t.objects {
        let inward = match o.at[1] {
            v if v <= 0. || face.is_infinite() => v * k,
            v if v <= face => v * far / face,
            v => far + (v - face) * k,
        };
        o.at = [o.at[0] * k, inward];
        o.scale *= k;
        o.y = match o.y {
            Some(y) if y >= MADE_FOR_FT / 2. => Some(rise - BED_FT),
            Some(y) => {
                let floor = if e.slope == "down" { -0.2 * o.at[1] } else { 0. };
                Some(floor + y * k)
            }
            None => None,
        };
    }
    t
}

fn dresses(t: &TemplateEntry) -> bool {
    t.tags.iter().any(|tag| tag == "mouth")
}

impl Editing {
    /// The templates that can dress a mouth, of those the package and those it's read among have.
    pub fn mouth_templates(&self) -> Result<Vec<TemplateEntry>, String> {
        Ok(self.templates()?.into_iter().filter(dresses).collect())
    }

    /// Dresses the mouth of the entrance `op` names by `id` with `template`, or the one that suits
    /// its style and slope, in place of what dressed it before. Its objects go in the entrance's
    /// network, so they move with it.
    pub(crate) fn dress_mouth(&mut self, op: &Value) -> Result<Value, String> {
        crate::cave_ops::only(op, &["id", "template"])?;
        let id = op["id"].as_str().ok_or("give an entrance id")?;
        let wanted = match op.get("template") {
            None | Some(Value::Null) => None,
            Some(Value::String(t)) => Some(t.as_str()),
            Some(_) => return Err("give template, a template's id".into()),
        };
        let land = &self.package.lands[&self.land];
        let record = land
            .records
            .get(ENTRY, id)
            .ok_or_else(|| format!("no cave entrance {id}"))?;
        let e = entrance_of(record)?;
        let net = record
            .get("net")
            .and_then(Value::as_str)
            .ok_or("missing cave network")?
            .to_string();
        let cave = land
            .caves
            .get(&net)
            .cloned()
            .ok_or_else(|| format!("no cave {net}"))?;
        let mouth = cave_ground::mouths(land, &net, &cave.voxels)
            .into_iter()
            .find(|m| m.entrance == id)
            .ok_or_else(|| format!("entrance {id} opens no mouth in the ground"))?;
        let [x, _, z] = e.mouth;
        let (s, c) = e.yaw.to_radians().sin_cos();
        let ground = |d: f64| {
            self.terrain
                .height_at(x + s * d, z + c * d)
                .ok_or("no ground at the mouth")
        };
        // the steepest it rises anywhere from the mouth's floor to where it ends
        let steps = (reach(&e, &mouth).0 / PIECE_FT).ceil() as usize;
        let mut rise: f64 = 0.;
        for d in (0..=steps).map(|n| n as f64 * PIECE_FT) {
            rise = rise.max(ground(d + LOOK_FT)? - ground(d - LOOK_FT)?);
        }
        let slope = slope_tag(rise.atan2(2. * LOOK_FT).to_degrees());
        let all = self.mouth_templates()?;
        let suits = |t: &&TemplateEntry| match wanted {
            Some(id) => t.id == id,
            None => [e.style.as_str(), slope]
                .iter()
                .all(|tag| t.tags.iter().any(|has| has == tag)),
        };
        // its own package's before another's
        let found = all
            .iter()
            .filter(suits)
            .min_by_key(|t| t.package != self.slug())
            .ok_or_else(|| match wanted {
                Some(id) => format!("there's no template {id} tagged mouth among the packages read"),
                None => format!(
                    "there's no template tagged mouth, {} and {slope} among the packages read",
                    e.style
                ),
            })?
            .id
            .clone();
        let t = self.template(&found)?;
        if t.objects.is_empty() || !t.slabs.is_empty() || !t.structures.is_empty() {
            return Err(format!(
                "template {found} has to be objects alone to dress a mouth"
            ));
        }
        let laid = self.preview(&fitted(t, &e, &mouth), &e.mouth, e.yaw)?;
        let origin = cave.voxels.origin.map(f64::from);
        // what dressed this mouth before: from a mouth's template, and nearer this mouth than others
        let others: Vec<[f64; 3]> = self.package.lands[&self.land]
            .records
            .of(ENTRY)
            .filter(|(other, r)| *other != id && r.get("net").and_then(Value::as_str) == Some(&net))
            .filter_map(|(_, r)| Some(entrance_of(r).ok()?.mouth))
            .collect();
        let dressed = |p: &Placement| {
            let from = p.settings.as_ref().and_then(|s| s.get("template"));
            let far = |m: &[f64; 3]| (p.x() + origin[0] - m[0]).hypot(p.z() + origin[2] - m[2]);
            all.iter().any(|t| from == Some(&json!(t.id))) && others.iter().all(|o| far(&e.mouth) <= far(o))
        };
        let mut objects: Vec<Placement> = cave.objects.iter().filter(|p| !dressed(p)).cloned().collect();
        let replaced = cave.objects.len() - objects.len();
        let mut taken: BTreeSet<String> = self
            .terrain
            .read_placed(|placed| placed.all().filter_map(|p| p.id.clone()).collect());
        for (_, c) in self.package.lands[&self.land]
            .caves
            .nets()
            .filter_map(|n| Some((n, self.package.lands[&self.land].caves.get(n)?)))
        {
            taken.extend(c.objects.iter().filter_map(|p| p.id.clone()));
        }
        let placed = laid.objects.len();
        for mut p in laid.objects {
            let y = match p.y() {
                Some(y) => y,
                None => self
                    .terrain
                    .height_at(p.x(), p.z())
                    .ok_or_else(|| format!("there's no ground at {},{}", p.x(), p.z()))?,
            };
            p.by_hand = true;
            p.turn = turn_of(p.turn);
            p.scale = p.scale.clamp(0.25, 5.);
            p.at = [p.x() - origin[0], y - origin[1], p.z() - origin[2]]
                .map(quarter)
                .to_vec();
            p.id = Some(new_id(&p, &mut taken));
            p.check().map_err(|why| format!("{}: {why}", p.kind))?;
            objects.push(p);
        }
        objects.sort_by(|a, b| a.order(b));
        let land = self.package.lands.get_mut(&self.land).expect("open Land");
        self.stroke
            .get_or_insert_with(Stroke::default)
            .set_cave(
                &mut land.caves,
                &net,
                Some(Cave {
                    voxels: cave.voxels,
                    objects,
                }),
            )
            .map_err(|e| e.to_string())?;
        self.rows_changed = true;
        self.show_caves();
        Ok(
            json!({"dressed":id,"net":net,"template":found,"slope":slope,"objects":placed,"replaced":replaced}),
        )
    }
}
