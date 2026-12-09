//! Structure themes (`data/stock/themes.json`): the surfaces a structure's walls outside and in,
//! floors, roofs, stairs, ramps and foundations wear. The structure's theme is its outside's, and a
//! floor's is its inside's. A structure with no theme, or one this game hasn't got, wears plain.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

const STOCK: &str = include_str!("../../../../data/stock/themes.json");
const PLAIN: &str = "plain";

/// A theme's surfaces, each as a slab's surface is written.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub id: String,
    pub walls: Walls,
    pub floor: Value,
    pub roof: Value,
    pub stairs: Value,
    pub ramp: Value,
    pub foundation: Value,
    /// Its trim: what its rails and trim wear, and which trim it has.
    pub trim: Value,
}

/// What a theme's walls wear outside and in.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Walls {
    pub outside: Value,
    pub inside: Value,
}

fn themes() -> &'static HashMap<String, Theme> {
    static THEMES: OnceLock<HashMap<String, Theme>> = OnceLock::new();
    THEMES.get_or_init(|| {
        #[derive(Deserialize)]
        struct Stock {
            themes: Vec<Theme>,
        }
        let stock: Stock = serde_json::from_str(STOCK).expect("the stock themes read");
        stock.themes.into_iter().map(|t| (t.id.clone(), t)).collect()
    })
}

/// The theme with the id, or plain for one this game hasn't got.
pub fn theme_of(id: &str) -> &'static Theme {
    themes().get(id).unwrap_or_else(|| &themes()[PLAIN])
}
