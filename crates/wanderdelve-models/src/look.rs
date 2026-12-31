//! A character's look with every choice made, as recipe.rs resolves it and body.rs builds it,
//! and the choices each setting has.

use serde_json::{Map, Value};

/// Hair styles: a person's, then what only creatures grow (a mushroom's cap, a tree's branches,
/// a crown of leaves).
pub const HAIR: [&str; 18] = [
    "bald",
    "short",
    "receding",
    "spiky",
    "topknot",
    "bun",
    "ponytail",
    "pigtails",
    "bob",
    "mullet",
    "long",
    "braids",
    "dreadlocks",
    "mohawk",
    "afro",
    "cap",
    "branches",
    "leaves",
];
/// The hair styles a person's body draws; a person's look with any other has the default.
pub const PERSON_HAIR: [&str; 6] = ["bald", "short", "long", "ponytail", "bun", "bob"];
/// A person's body types: a man's shape, a woman's, or partway between with no chest swell.
pub const BODY_TYPES: [&str; 3] = ["male", "andro", "female"];
/// Beards.
pub const BEARD: [&str; 6] = ["none", "goatee", "handlebar", "full", "long", "braided"];
/// The face's resting expressions.
pub const EXPRESSIONS: [&str; 5] = ["neutral", "smile", "grin", "smirk", "frown"];
/// The lips' shapes an expression is drawn on.
pub const LIPS: [&str; 3] = ["default", "thin", "full"];
/// Jewelry; a crown's gem is the paint color.
pub const JEWELRY: [&str; 3] = ["earrings", "necklace", "crown"];
/// Face markings and wear.
pub const FACE: [&str; 5] = ["glasses", "sideburns", "scar", "eyepatch", "warpaint"];
/// Ears' shapes.
pub const EARS: [&str; 11] = [
    "round", "peaked", "pointed", "long", "tipped", "swept", "leaf", "lofty", "trailing", "bear", "bat",
];
/// Noses' shapes.
pub const NOSE: [&str; 8] = [
    "human", "long", "broad", "bulbous", "large", "troll", "flat", "snake",
];
/// Tusks' sizes.
pub const TUSKS: [&str; 4] = ["none", "small", "large", "cheek"];
/// How eyes are drawn: a ring round a dark pupil, one solid color glowing, small and beady, one
/// beady eye in the middle of the brow, a reptile's with a slit pupil, or a narrow slit glowing in
/// a dark socket, as a creature's plain eyes are.
pub const EYE_STYLES: [&str; 6] = ["ring", "solid", "beady", "one", "slit", "glare"];
/// Snouts over the nose and mouth; a dragon's, a reptile's and a short snub one are the whole head.
pub const MUZZLE: [&str; 10] = [
    "none", "canine", "dragon", "reptile", "snub", "bovine", "frog", "boar", "bear", "insect",
];
/// Horns.
pub const HORNS: [&str; 7] = ["none", "small", "bull", "ram", "swept", "antennae", "antlers"];
/// Crests down the middle of the head.
pub const CREST: [&str; 3] = ["none", "spines", "webbed"];
/// Tails.
pub const TAIL: [&str; 9] = [
    "none", "reptile", "spined", "finned", "whip", "short", "thin", "tuft", "bushy",
];
/// Wings.
pub const WINGS: [&str; 4] = ["none", "bat", "small", "feather"];
/// Flesh: living, bone, and each that wears every face (body.rs's FLESH_WEAR).
pub const FLESH: [&str; 20] = [
    "living", "bone", "rotting", "stitched", "stone", "fire", "water", "air", "fur", "shell", "scaled",
    "chitin", "wrapped", "spirit", "shadow", "bark", "fungal", "molten", "drowned", "bog",
];
/// Hands, a crab's pincers, claws, a frog's webbed hands or a troll's great ones.
pub const HANDS: [&str; 6] = ["hands", "pincers", "claws", "webbed", "great", "bare"];
/// The orcs' trappings, which the look's `trappings` lists beside TRAPPINGS.
pub const ORC_TRAPPINGS: [&str; 28] = [
    "bare",
    "muscle",
    "piercings",
    "bones",
    "apron",
    "goggles-up",
    "coal",
    "tongs",
    "respirator",
    "furnace",
    "bellows",
    "rivets",
    "keys",
    "tokens",
    "chains",
    "hood",
    "tar-buckets",
    "canisters",
    "ironjaw",
    "iron-bulk",
    "javelins",
    "shovel",
    "slag-ladle",
    "cleaver",
    "maul",
    "chain-whip",
    "anchor",
    "censer",
];

/// The goblins' trappings, which the look's `trappings` lists beside TRAPPINGS.
pub const GOBLIN_TRAPPINGS: [&str; 25] = [
    "gut",
    "brawn",
    "goggles",
    "kegpack",
    "colander",
    "door",
    "bonemask",
    "charms",
    "mushroom-cap",
    "spores",
    "net",
    "traps",
    "vials",
    "grimoire",
    "witchfire",
    "tiny-helm",
    "toolbelt",
    "gearpack",
    "fork",
    "skull-staff",
    "lantern-pole",
    "hook-pole",
    "flask",
    "club",
    "wrench",
];

/// The ogres' trappings, which the look's `trappings` lists beside TRAPPINGS.
/// What a cultist of the void wears, carries and has given up (character-models' toon/cult.rs);
/// its toon.rs sews shut the eyes and mouth and opens an eye in the brow.
pub const CULT_TRAPPINGS: [&str; 38] = [
    "void-eye",
    "lidless",
    "no-ears",
    "one-ear",
    "no-nose",
    "face-eyes",
    "carved-eye",
    "habit",
    "cowl",
    "tall-hood",
    "slit-mask",
    "eye-mask",
    "eyes-mask",
    "void-mask",
    "cracked-mask",
    "sewn-eyes",
    "brow-eye",
    "sewn-mouth",
    "cut-scars",
    "eye-sigil",
    "bandage",
    "stained-hands",
    "stole",
    "finger-chain",
    "cutter-apron",
    "jars",
    "reliquary",
    "void-orb",
    "palm-eye",
    "palm-mouth",
    "finger-hand",
    "tongue-arm",
    "wrong-arm",
    "stilt-leg",
    "eye-staff",
    "scourge",
    "bone-saw",
    "ritual-knife",
];

pub const OGRE_TRAPPINGS: [&str; 30] = [
    "brute-head",
    "ember-skin",
    "stone-skin",
    "bog-touch",
    "grave-touch",
    "loincloth",
    "fat",
    "ettin",
    "burlap",
    "hide",
    "sewn-bones",
    "skulls",
    "scars",
    "fist-rocks",
    "rock-net",
    "rock-sack",
    "boulder",
    "fire-spirit",
    "stone-growth",
    "pebble-spirit",
    "weeds",
    "bog-spirit",
    "skull-helm",
    "wisp",
    "log-club",
    "tree-club",
    "femur",
    "stone-axe",
    "ember-club",
    "mud-club",
];

/// What a troll grows or carries on a person's body (character-models' toon/troll.rs).
pub const TRAPPINGS: [&str; 23] = [
    "moss",
    "trees",
    "rockface",
    "reeds",
    "shag",
    "icicles",
    "worms",
    "hollow",
    "cauldron",
    "sack",
    "pot",
    "pouch",
    "plank",
    "ladle",
    "crook",
    "rock",
    "stone-shoulder",
    "stone-back",
    "stone-arm",
    "stone-hip",
    "stone-crown",
    "stone-knee",
    "stone-leg",
];
/// A second pair of arms, or none.
pub const LOWER_ARMS: [&str; 2] = ["none", "pair"];
/// What stands below the waist.
pub const LOWER: [&str; 6] = ["legs", "hocked", "horse", "drake", "serpent", "vortex"];
/// How it stands and moves.
pub const GAIT: [&str; 2] = ["normal", "shamble"];
/// How it fights with nothing in hand.
pub const UNARMED: [&str; 2] = ["punch", "claw"];
/// What a look can hold in its main hand.
pub const WEAPONS: [&str; 16] = [
    "none",
    "sword",
    "greatsword",
    "axe",
    "greataxe",
    "mace",
    "maul",
    "dagger",
    "fist",
    "polearm",
    "staff",
    "bow",
    "crossbow",
    "gun",
    "wand",
    "thrown",
];
/// What it can hold in its off hand alongside a one-handed weapon.
pub const OFFHANDS: [&str; 8] = ["none", "shield", "orb", "sword", "axe", "mace", "dagger", "fist"];
/// How a weapon is made.
pub const WEAPON_STYLES: [&str; 3] = ["fine", "crude", "savage"];
/// Armor's slots, in the order it's put on.
pub const ARMOR_SLOTS: [&str; 6] = ["head", "shoulders", "chest", "hands", "legs", "feet"];
/// Armor's types.
pub const ARMOR_TYPES: [&str; 4] = ["cloth", "leather", "chain", "plate"];
/// How armor is worn.
pub const ARMOR_STYLES: [&str; 3] = ["fine", "tattered", "savage"];

/// The main and trim colors each armor type has unless its piece gives its own.
pub fn armor_colors(kind: &str) -> [&'static str; 2] {
    match kind {
        "cloth" => ["#4a3e7a", "#c8b070"],
        "leather" => ["#6b4a2e", "#3a2a1a"],
        "chain" => ["#8a8e94", "#5a3a2a"],
        _ => ["#a8adb5", "#c8a040"],
    }
}

/// How an item is held: the bone it rides on, the way its grip points with the arm hanging, and
/// whether it takes both hands. The old client's `weapons.js` HELD, as much as a body needs.
pub struct Held {
    pub bone: &'static str,
    pub toward: [f64; 3],
    pub two_handed: bool,
}

/// How each item is held, or None for one there's no such item.
pub fn held(kind: &str) -> Option<Held> {
    const DOWN_AHEAD: [f64; 3] = [0.0, -0.38, 0.92];
    const UP_AHEAD: [f64; 3] = [0.0, 0.8, 0.6];
    let (bone, toward, two_handed) = match kind {
        "sword" | "axe" | "mace" | "dagger" | "wand" | "thrown" => ("hand_r", DOWN_AHEAD, false),
        "greatsword" | "greataxe" | "maul" | "staff" | "crossbow" | "gun" => ("hand_r", DOWN_AHEAD, true),
        "fist" => ("hand_r", [0.0, -1.0, 0.0], false),
        "polearm" => ("hand_r", [0.0, -0.35, 0.94], true),
        "bow" => ("hand_l", UP_AHEAD, true),
        "shield" => ("lowerarm_l", [0.0, 0.17, 0.98], false),
        "orb" => ("hand_l", [0.0, 0.0, 1.0], false),
        _ => return None,
    };
    Some(Held {
        bone,
        toward,
        two_handed,
    })
}

/// Where an item rides; weapons held in the off hand move to the left hand.
pub fn held_by(kind: &str, offhand: bool) -> Option<Held> {
    let mut held = held(kind)?;
    if offhand && held.bone == "hand_r" {
        held.bone = "hand_l";
    }
    Some(held)
}

/// A piece of armor: its type, how it's worn, and its main and trim colors.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmorPiece {
    pub kind: String,
    pub style: String,
    pub colors: [String; 2],
}

/// A look with every choice made. Numbers are 0 to 1 but height (feet to the top of the head);
/// strings are one of this module's lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub body: String,
    pub height: f64,
    pub build: f64,
    pub limbs: f64,
    pub shoulders: f64,
    pub waist: f64,
    pub hips: f64,
    pub jaw: f64,
    pub arms: f64,
    pub legs: f64,
    pub head: f64,
    pub face_length: f64,
    pub chin: f64,
    pub eye_size: f64,
    pub feet: f64,
    pub horn_thickness: f64,
    pub snout: f64,
    pub brow: f64,
    pub ears: String,
    pub nose: String,
    pub tusks: String,
    pub muzzle: String,
    pub horns: String,
    pub crest: String,
    pub tail: String,
    pub wings: String,
    pub flesh: String,
    pub gait: String,
    pub unarmed: String,
    pub lower: String,
    pub hands: String,
    pub lower_arms: String,
    pub bust: f64,
    pub rear: f64,
    pub hair: String,
    /// One of BODY_TYPES.
    pub body_type: String,
    pub beard: String,
    pub expression: String,
    pub lips: String,
    pub jewelry: Vec<String>,
    pub face: Vec<String>,
    pub weapon: String,
    pub offhand: String,
    pub weapon_style: String,
    pub offhand_style: String,
    pub sheathed: bool,
    /// Whether it carries its head in its hand rather than on its neck.
    pub headless: bool,
    /// Whether it's built as a child of its kind: a big head on a round, short body.
    pub young: bool,
    /// How its eyes are drawn, from EYE_STYLES.
    pub eye_style: String,
    /// What it grows or carries, from TRAPPINGS.
    pub trappings: Vec<String>,
    /// How far its body's an orc's, long-armed and bulked out, 0 to 1: 1 where it has the
    /// trapping `muscle`, unless it's given.
    pub muscle: f64,
    /// How far its body's an ogre's, thick everywhere, 0 to 1: 1 where it has the trapping
    /// `fat`, unless it's given.
    pub fat: f64,
    /// Armor by slot, in ARMOR_SLOTS' order.
    pub armor: Vec<(String, ArmorPiece)>,
    /// `#rrggbb` colors by slot: skin, hair, eyes, primary, secondary, metal, steel, wood, paint,
    /// horn and leaf.
    pub colors: Vec<(String, String)>,
    pub weapon_colors: Option<[String; 2]>,
    pub offhand_colors: Option<[String; 2]>,
    /// The body's coloration it's painted by, for a body that has them.
    pub coloration: Option<String>,
    /// Colors over its coloration's, by name.
    pub paints: Vec<(String, String)>,
    /// A creature's size against its body's.
    pub scale: Option<f64>,
    /// A creature's reach, in feet.
    pub reach: Option<f64>,
    /// Built to be written to a file: every slider keeps the same corners at every setting, so
    /// it can be a morph target. Never read from a look's JSON.
    pub steady: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self::from_value(&Value::Object(Map::new()))
    }
}

impl Look {
    /// The look a resolved look's JSON holds, with defaults for what it lacks.
    pub fn from_value(value: &Value) -> Self {
        let num = |key: &str, default: f64| value.get(key).and_then(Value::as_f64).unwrap_or(default);
        let text = |key: &str, default: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or(default)
                .to_string()
        };
        let texts = |key: &str| -> Vec<String> {
            value
                .get(key)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default()
        };
        let pairs = |v: Option<&Value>| -> Vec<(String, String)> {
            v.and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default()
        };
        let two = |key: &str| -> Option<[String; 2]> {
            let a = value.get(key)?.as_array()?;
            Some([a.first()?.as_str()?.to_string(), a.get(1)?.as_str()?.to_string()])
        };
        let armor = value
            .get("armor")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(slot, p)| {
                        let colors = p.get("colors")?.as_array()?;
                        Some((
                            slot.clone(),
                            ArmorPiece {
                                kind: p.get("type")?.as_str()?.to_string(),
                                style: p
                                    .get("style")
                                    .and_then(Value::as_str)
                                    .unwrap_or("fine")
                                    .to_string(),
                                colors: [
                                    colors.first()?.as_str()?.to_string(),
                                    colors.get(1)?.as_str()?.to_string(),
                                ],
                            },
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut colors = pairs(super::recipe::default_look().get("colors"));
        for (k, v) in pairs(value.get("colors")) {
            match colors.iter_mut().find(|(c, _)| *c == k) {
                Some(slot) => slot.1 = v,
                None => colors.push((k, v)),
            }
        }
        Self {
            body: text("body", "humanoid"),
            height: num("height", 6.0),
            build: num("build", 0.5),
            limbs: num("limbs", 0.5),
            shoulders: num("shoulders", 0.5),
            waist: num("waist", 0.5),
            hips: num("hips", 0.5),
            jaw: num("jaw", 0.5),
            arms: num("arms", 0.5),
            legs: num("legs", 0.5),
            head: num("head", 0.5),
            face_length: num("faceLength", 0.5),
            chin: num("chin", 0.0),
            eye_size: num("eyeSize", 0.5),
            feet: num("feet", 0.5),
            horn_thickness: num("hornThickness", 0.5),
            snout: num("snout", 0.5),
            brow: num("brow", 0.5),
            ears: text("ears", "round"),
            nose: text("nose", "human"),
            tusks: text("tusks", "none"),
            muzzle: text("muzzle", "none"),
            horns: text("horns", "none"),
            crest: text("crest", "none"),
            tail: text("tail", "none"),
            wings: text("wings", "none"),
            flesh: text("flesh", "living"),
            gait: text("gait", "normal"),
            unarmed: text("unarmed", "punch"),
            lower: text("lower", "legs"),
            hands: text("hands", "hands"),
            lower_arms: text("lowerArms", "none"),
            bust: num("bust", 0.0),
            rear: num("rear", 0.3),
            hair: text("hair", "short"),
            body_type: text("bodyType", "male"),
            beard: text("beard", "none"),
            expression: text("expression", "neutral"),
            lips: text("lips", "default"),
            jewelry: texts("jewelry"),
            face: texts("face"),
            weapon: text("weapon", "none"),
            offhand: text("offhand", "none"),
            weapon_style: text("weaponStyle", "fine"),
            offhand_style: text("offhandStyle", "fine"),
            sheathed: value.get("sheathed").and_then(Value::as_bool).unwrap_or(false),
            headless: value.get("headless").and_then(Value::as_bool).unwrap_or(false),
            // Given as a slider's end too, 0 or 1, by a model's young end.
            young: value.get("young").is_some_and(|v| {
                v.as_bool()
                    .unwrap_or_else(|| v.as_f64().is_some_and(|n| n >= 0.5))
            }),
            eye_style: text("eyeStyle", "ring"),
            trappings: texts("trappings"),
            muscle: num(
                "muscle",
                if texts("trappings").iter().any(|t| t == "muscle") {
                    1.0
                } else {
                    0.0
                },
            ),
            fat: num(
                "fat",
                if texts("trappings").iter().any(|t| t == "fat") {
                    1.0
                } else {
                    0.0
                },
            ),
            armor,
            colors,
            weapon_colors: two("weaponColors"),
            offhand_colors: two("offhandColors"),
            coloration: value
                .get("coloration")
                .and_then(Value::as_str)
                .map(str::to_string),
            paints: pairs(value.get("paints")),
            scale: value.get("scale").and_then(Value::as_f64),
            reach: value.get("reach").and_then(Value::as_f64),
            steady: false,
        }
    }

    /// The armor piece in a slot.
    pub fn armor_in(&self, slot: &str) -> Option<&ArmorPiece> {
        self.armor.iter().find(|(s, _)| s == slot).map(|(_, p)| p)
    }
}
