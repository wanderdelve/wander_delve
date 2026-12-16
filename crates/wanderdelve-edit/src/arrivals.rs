//! Arrivals, where characters start, as the old browser editor's spawn tool set them: the Land's
//! arrivals records, `{id, name, at, yaw}`, as many as it likes. The World's origins each pick
//! among them by id. Placing, moving, turning, renaming and removing one is each a change in the
//! stroke. Its yaw is in radians, as a character's is: 0 faces +z.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::new_id;

/// The Land records arrivals are.
pub const KIND: &str = "arrivals";

/// An arrival, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Arrival {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// [x, z] ft.
    pub at: [f64; 2],
    /// The way characters face as they arrive, radians.
    #[serde(default)]
    pub yaw: f64,
    /// Its notes and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// What to change of an arrival: each part given.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ArrivalChange {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub at: Option<[f64; 2]>,
    #[serde(default)]
    pub yaw: Option<f64>,
}

impl Editing {
    /// The Land's arrivals, in id order.
    pub fn arrivals(&self) -> Vec<Arrival> {
        self.rows(KIND)
    }

    /// The arrival with id `id`.
    pub fn arrival(&self, id: &str) -> Result<Arrival, String> {
        self.row(KIND, id)
            .ok_or_else(|| format!("there's no arrival {id}"))
    }

    fn put_arrival(&mut self, mut a: Arrival) -> Result<Arrival, String> {
        self.on_ground(a.at)?;
        if !a.yaw.is_finite() {
            return Err("a yaw is a number of radians".into());
        }
        a.yaw = a.yaw.rem_euclid(std::f64::consts::TAU);
        self.put_rows(KIND, std::slice::from_ref(&a), &[])?;
        Ok(a)
    }

    /// Places an arrival named `name` at `at`, characters facing `yaw` radians. Gives it.
    pub fn add_arrival(&mut self, name: &str, at: [f64; 2], yaw: f64) -> Result<Arrival, String> {
        let mut taken = self.taken(KIND);
        let a = Arrival {
            id: new_id("arrival", [at[0], 0.0, at[1]], &mut taken),
            name: name.to_string(),
            at,
            yaw,
            rest: Map::new(),
        };
        self.put_arrival(a)
    }

    /// Changes arrival `id` as `change` says. Gives it as changed.
    pub fn change_arrival(&mut self, id: &str, change: &ArrivalChange) -> Result<Arrival, String> {
        let mut a = self.arrival(id)?;
        if let Some(name) = &change.name {
            a.name = name.clone();
        }
        if let Some(at) = change.at {
            a.at = at;
        }
        if let Some(yaw) = change.yaw {
            a.yaw = yaw;
        }
        self.put_arrival(a)
    }

    /// Takes arrival `id` away.
    pub fn remove_arrival(&mut self, id: &str) -> Result<(), String> {
        let a = self.arrival(id)?;
        self.put_rows(KIND, &[], std::slice::from_ref(&a))
    }
}
