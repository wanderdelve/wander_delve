//! The collections the kit builds, a module each. A collection not listed here keeps the objects
//! the package already has.

use crate::kit::Made;

/// A collection: its name, as its objects' metadata gives it, and its recipes.
pub struct Collection {
    pub name: &'static str,
    pub build: fn() -> Vec<Made>,
}

pub const ALL: &[Collection] = &[
    Collection {
        name: "natural",
        build: crate::natural::build,
    },
    Collection {
        name: "furniture",
        build: crate::furniture::build,
    },
    Collection {
        name: "remains",
        build: crate::remains::build,
    },
    Collection {
        name: "household",
        build: crate::household::build,
    },
    Collection {
        name: "woodland",
        build: crate::woodland::build,
    },
    Collection {
        name: "trades",
        build: crate::trades::build,
    },
    Collection {
        name: "sacred",
        build: crate::sacred::build,
    },
    Collection {
        name: "farmyard",
        build: crate::farmyard::build,
    },
    Collection {
        name: "street",
        build: crate::street::build,
    },
    Collection {
        name: "village",
        build: crate::village::build,
    },
    Collection {
        name: "tableware",
        build: crate::tableware::build,
    },
    Collection {
        name: "dens",
        build: crate::dens::build,
    },
    Collection {
        name: "goblin",
        build: crate::goblin::build,
    },
    Collection {
        name: "ruins",
        build: crate::ruins::build,
    },
    Collection {
        name: "war",
        build: crate::war::build,
    },
    Collection {
        name: "mill",
        build: crate::mill::build,
    },
    Collection {
        name: "paintings",
        build: crate::paintings::build,
    },
    Collection {
        name: "harbour",
        build: crate::harbour::build,
    },
    Collection {
        name: "arcane",
        build: crate::arcane::build,
    },
    Collection {
        name: "bandit",
        build: crate::bandit::build,
    },
    Collection {
        name: "coast",
        build: crate::coast::build,
    },
    Collection {
        name: "market",
        build: crate::market::build,
    },
    Collection {
        name: "lands",
        build: crate::lands::build,
    },
    Collection {
        name: "waterfalls",
        build: crate::waterfalls::build,
    },
    Collection {
        name: "walls",
        build: crate::walls::build,
    },
    Collection {
        name: "fort",
        build: crate::fort::build,
    },
    Collection {
        name: "cave-mouths",
        build: crate::cave_mouths::build,
    },
    Collection {
        name: "roads",
        build: crate::roads::build,
    },
    Collection {
        name: "quest",
        build: crate::quest::build,
    },
    Collection {
        name: "clutter",
        build: crate::clutter::build,
    },
    Collection {
        name: "mines",
        build: crate::mines::build,
    },
    Collection {
        name: "volcanic",
        build: crate::volcanic::build,
    },
    Collection {
        name: "fungal",
        build: crate::fungal::build,
    },
    Collection {
        name: "foundry",
        build: crate::foundry::build,
    },
    Collection {
        name: "sunken",
        build: crate::sunken::build,
    },
    Collection {
        name: "hive",
        build: crate::hive::build,
    },
    Collection {
        name: "plague",
        build: crate::plague::build,
    },
    Collection {
        name: "jungle",
        build: crate::jungle::build,
    },
    Collection {
        name: "library",
        build: crate::library::build,
    },
    Collection {
        name: "lair",
        build: crate::lair::build,
    },
    Collection {
        name: "manor",
        build: crate::manor::build,
    },
    Collection {
        name: "fire-cult",
        build: crate::fire_cult::build,
    },
    Collection {
        name: "fen",
        build: crate::fen::build,
    },
    Collection {
        name: "bridge-town",
        build: crate::bridge_town::build,
    },
    Collection {
        name: "treetop",
        build: crate::treetop::build,
    },
    Collection {
        name: "sails",
        build: crate::sails::build,
    },
    Collection {
        name: "halfling",
        build: crate::halfling::build,
    },
];
