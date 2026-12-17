//! The looks ground is painted with (`data/stock/grounds.json`), and each one's colour from afar:
//! its texture's average colour (`data/stock/ground-colors.json`) times its tint, as the old client
//! works it out (`client/src/v2/grounds.js`). Plates keep a look by its id, its place in the list.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Grounds {
    textures: Vec<Texture>,
    looks: Vec<Look>,
}

#[derive(Deserialize)]
struct Texture {
    name: String,
}

#[derive(Deserialize)]
struct Look {
    name: String,
    texture: String,
    #[serde(default = "untinted")]
    tint: [f32; 3],
}

fn untinted() -> [f32; 3] {
    [1.0; 3]
}

/// The stock looks: each one's name, colour from afar, sRGB bytes, texture, by its place in
/// `textures`, and tint, by id; and the textures they name.
pub struct Looks {
    pub names: Vec<String>,
    pub rgb: Vec<[u8; 3]>,
    pub texture: Vec<u16>,
    pub tint: Vec<[f32; 3]>,
    pub textures: Vec<String>,
    by_name: HashMap<String, u16>,
}

pub static LOOKS: LazyLock<Looks> = LazyLock::new(|| {
    let grounds: Grounds = serde_json::from_str(include_str!("../../../data/stock/grounds.json"))
        .expect("the stock grounds read");
    let colors: HashMap<String, [f32; 3]> =
        serde_json::from_str(include_str!("../../../data/stock/ground-colors.json"))
            .expect("the ground colours read");
    let textures: Vec<&str> = grounds.textures.iter().map(|t| t.name.as_str()).collect();
    let mut looks = Looks {
        names: Vec::new(),
        rgb: Vec::new(),
        texture: Vec::new(),
        tint: Vec::new(),
        textures: grounds.textures.iter().map(|t| t.name.clone()).collect(),
        by_name: HashMap::new(),
    };
    for (id, look) in grounds.looks.iter().enumerate() {
        assert!(
            textures.contains(&look.texture.as_str()),
            "{} names no texture",
            look.name
        );
        let average = colors[&look.texture];
        let rgb = [0, 1, 2].map(|c| (average[c] * look.tint[c]).round().clamp(0.0, 255.0) as u8);
        looks.by_name.insert(look.name.clone(), id as u16);
        looks.names.push(look.name.clone());
        looks.rgb.push(rgb);
        let texture = textures.iter().position(|t| *t == look.texture).expect("checked");
        looks.texture.push(texture as u16);
        looks.tint.push(look.tint);
    }
    looks
});

impl Looks {
    /// A look drawn with texture `name`, by id; None where none is.
    pub fn with_texture(&self, name: &str) -> Option<usize> {
        let texture = self.textures.iter().position(|t| t == name)?;
        self.texture.iter().position(|&t| usize::from(t) == texture)
    }

    /// The colour of look `id`, sRGB bytes; a look this client doesn't know takes the first's.
    pub fn rgb(&self, id: u16) -> [u8; 3] {
        self.rgb.get(usize::from(id)).copied().unwrap_or(self.rgb[0])
    }

    /// The id of the look named `name`.
    pub fn id(&self, name: &str) -> Option<u16> {
        self.by_name.get(name).copied()
    }
}
