//! The commands for a package's own records: items, quests, classes, professions, origins, factions,
//! dialogues and loot tables.

use super::{OnPackage, Printed, catalog, catalog_saved, json_object, place};
use anyhow::{Context as _, Result, anyhow, bail};
use clap::Subcommand;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// What `item` does. An item is picked by its id.
#[derive(Subcommand, Debug)]
pub enum ItemCommand {
    /// Lists the package's items by name. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints an item, with its budget, what its stats come to and how they were arrived at.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds an item, uncommon, item level 50, for the chest in leather with standard stats unless
    /// its fields say, and saves the package. Prints it.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        /// Its fields, as JSON, such as {"slot": "twoHand", "weaponType": "staff", "itemLevel": 120}.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Changes an item's fields, null taking one away, and saves the package. Standard stats are
    /// worked out again when its slot, weapon type, quality or item level change. Prints it.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Gives an item standard stats, and saves the package. Prints them.
    Guide {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        /// primary for whichever the wearer uses, one of strength, agility or intellect, or none.
        #[arg(long, default_value = "primary")]
        primary: String,
        /// One to three of critRating, hasteRating, masteryRating and versatilityRating.
        #[arg(long = "secondary")]
        secondaries: Vec<String>,
        /// The first of two secondaries' percent.
        #[arg(long, default_value_t = 50)]
        split: u32,
    },
    /// Cuts an item's stats down to its budget, keeping their proportions, and saves the package.
    Fit {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Takes items away, and saves the package. One the package's loot tables name stays unless
    /// --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long = "id", required = true)]
        ids: Vec<String>,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `quest` does. A quest is picked by its id, an objective by its id in the quest.
#[derive(Subcommand, Debug)]
pub enum QuestCommand {
    /// Lists the quests on every Land by level, with how many problems each has. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a quest, what handing it in pays and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Prints the chain the quests make, as columns of cards and the links between them. Changes
    /// nothing.
    Chain {
        #[command(flatten)]
        on: OnPackage,
        /// Only the quests on this Land.
        #[arg(long)]
        land: Option<String>,
    },
    /// Adds a quest on a Land, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        land: String,
        #[arg(long)]
        name: String,
        /// The NPC placed on the Land that gives it.
        #[arg(long, default_value = "")]
        giver: String,
        #[arg(long, default_value = "")]
        zone: String,
    },
    /// Changes a quest's fields, given as JSON, null taking one away, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Adds an objective of a kind: kill, bring, talk, reach, use, act or standing. Saves the
    /// package and prints its id.
    AddObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        kind: String,
    },
    /// Puts an objective, given whole as JSON with its id, and saves the package.
    PutObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
    },
    /// Changes an objective's kind, keeping its id, text and map areas, and saves the package.
    ObjectiveKind {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
        #[arg(long)]
        kind: String,
    },
    /// Moves an objective to a place, from 1, and saves the package.
    MoveObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
        #[arg(long)]
        to: usize,
    },
    /// Takes an objective away, and saves the package.
    RemoveObjective {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        objective: String,
    },
    /// Takes a quest away, and saves the package. One another quest or a dialogue names stays
    /// unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `class` does. A class is picked by its id, a part by its id or a resource's key.
#[derive(Subcommand, Debug)]
pub enum ClassCommand {
    /// Lists the package's classes by name, with how many problems each has. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a class and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a class, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a class's own fields, given as JSON, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes a class away, and saves the package. One an offered origin opens stays unless
    /// --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a new part to one of a class's lists: abilities, statuses, units, specializations or
    /// resources. Saves the package and prints its id or key.
    AddPart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        /// A new resource's kind: mana, energy, rage or points.
        #[arg(long)]
        kind: Option<String>,
    },
    /// Puts a part, given whole as JSON, in one of a class's lists, and saves the package.
    PutPart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        part: String,
    },
    /// Takes a part away, and saves the package. One the class still names stays unless --anyway.
    RemovePart {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        part: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a new talent to the tier at a level, and saves the package. Prints its id.
    AddTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        level: i64,
    },
    /// Puts a talent, given whole as JSON, in the tier at a level, and saves the package.
    PutTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        level: i64,
        #[arg(long)]
        talent: String,
    },
    /// Takes a talent away, and saves the package.
    RemoveTalent {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        talent: String,
    },
    /// Simulates a class, as the package has it saved, against a same-level normal mob, and judges
    /// it against the base line. Changes nothing.
    Sim {
        #[command(flatten)]
        on: OnPackage,
        /// What to simulate, as JSON: class, level, specialization, talents, creature, quality,
        /// runs and seed.
        #[arg(long)]
        ask: String,
    },
}

/// What `profession` does. A profession is picked by the name the World lists it under, or by
/// its id for one of the package's own it doesn't list.
#[derive(Subcommand, Debug)]
pub enum ProfessionCommand {
    /// Lists the World's professions and the package's own. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a profession as the World makes it, and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Prints the World's professions' recipes, or one profession's: whether play has each, why not,
    /// and where what it uses comes from, with how easily near the recipe's level. Changes nothing.
    Sources {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: Option<String>,
    },
    /// Adds a profession of the package's own, listed in the World, and saves the package.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a profession's own fields, as JSON: name, kind, icon, description, ranks, needs,
    /// gathers and notes; another package's, only its notes. Saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        fields: String,
    },
    /// Sets an entry, given as JSON with its id, in one of a profession's lists: recipes, items,
    /// nodes, corpses, catches or drops. Saves the package.
    PutEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        entry: String,
    },
    /// Adds a new entry to a list, or a copy of one with --copy, and saves the package. Prints its
    /// id.
    AddEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        /// The id of the entry to copy.
        #[arg(long)]
        copy: Option<String>,
    },
    /// Takes an entry away, and saves the package.
    RemoveEntry {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        #[arg(long)]
        list: String,
        #[arg(long)]
        id: String,
    },
    /// Lists a profession in the World under a name, and saves the package.
    ListIn {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
        /// The package's own by id, or another's as <package>:<id>.
        #[arg(long)]
        id: String,
    },
    /// Stops the World listing a profession, and saves the package.
    Unlist {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Takes a profession of the package's own away, and its listing, and saves the package.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// What `origin` does. An origin is picked by its id, another package's as `<package>:<id>`.
#[derive(Subcommand, Debug)]
pub enum OriginCommand {
    /// Lists the package's origins, each saying whether the World offers it, and the World's
    /// offers in order. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Lists the bodies an origin can be built on. Changes nothing.
    Bodies {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Adds an origin, built on the humanoid body, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes an origin's name, description, body or notes, given as JSON, and saves the package.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes an origin away, and saves the package. One the World offers stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Offers an origin in the World, or changes its offer, and saves the package.
    Offer {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        /// A class its characters can take; every class the World has without.
        #[arg(long = "class")]
        classes: Vec<String>,
        /// Where its characters start, in the order character making shows them.
        #[arg(long = "arrival", required = true)]
        arrivals: Vec<String>,
    },
    /// Moves an offer to a place in the order, from 1, and saves the package.
    MoveOffer {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long = "to")]
        to: usize,
    },
    /// Stops offering an origin, and saves the package.
    Withdraw {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// What `faction` does. A faction is picked by its id.
#[derive(Subcommand, Debug)]
pub enum FactionCommand {
    /// Lists the package's factions by group, each with the standing characters start at.
    /// Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a faction, and what names it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a faction, and saves the package. Prints its id.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a faction's fields, as JSON: name, text, group, start, peaceful, links and closes,
    /// null taking one away. Checked first; saves the package and prints it.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Takes a faction away, and saves the package. One something names stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `flag` does. A flag is picked by its id.
#[derive(Subcommand, Debug)]
pub enum FlagCommand {
    /// Lists the package's flags by name. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Adds a flag, and saves the package. Prints its id, made from its name.
    Add {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        name: String,
    },
    /// Changes a flag's fields, as JSON: name and notes, null taking the notes away. Saves the
    /// package and prints it.
    Change {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
    /// Prints a flag, and how much of the package names it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Takes a flag away, and saves the package. One something names stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
}

/// What `dialogue` does. A dialogue is picked by its id, a line by its key, a choice by its number
/// from 1.
#[derive(Subcommand, Debug)]
pub enum DialogueCommand {
    /// Lists the package's dialogues, each by what it first says. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Prints a dialogue and what's wrong with it. Changes nothing.
    Show {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
    /// Adds a dialogue that says "Well met." and offers "Goodbye.", and saves the package.
    Add {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Takes a dialogue away, and saves the package. One a placed NPC says stays unless --anyway.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        anyway: bool,
    },
    /// Adds a line, and saves the package. Prints its key.
    AddLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        text: String,
        /// Where it sits in the graph, X,Y.
        #[arg(long, value_parser = place, allow_hyphen_values = true, default_value = "0,0")]
        at: [f64; 2],
    },
    /// Changes what a line says or where it sits, and saves the package.
    ChangeLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
    },
    /// Takes a line away, the choices that went to it closing the talk instead, and saves the
    /// package.
    RemoveLine {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
    /// Starts the dialogue at a line, and saves the package.
    Start {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
    /// Adds a choice to a line, and saves the package.
    AddChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        text: String,
        /// A line's key, or do:close, do:vendor, do:train, do:mail or do:home.
        #[arg(long = "to")]
        to: String,
    },
    /// Changes a choice, and saves the package.
    ChangeChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        choice: usize,
        #[arg(long)]
        text: Option<String>,
        #[arg(long = "to")]
        to: Option<String>,
        #[arg(long)]
        restore: Option<bool>,
        /// When it's offered, as JSON such as {"finished": ["q1"]}, or null for always.
        #[arg(long)]
        when: Option<String>,
    },
    /// Moves a choice to another place among its line's, or with no --to takes it away, and saves
    /// the package.
    MoveChoice {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        choice: usize,
        #[arg(long = "to")]
        to: Option<usize>,
    },
    /// Makes a line open the talk when its when holds, or with null no opening, and saves the
    /// package.
    Opening {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
        #[arg(long)]
        when: String,
    },
    /// Moves an opening one earlier, and saves the package.
    OpenEarlier {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        line: String,
    },
}

/// What `loot-table` does.
#[derive(Subcommand, Debug)]
pub enum LootTableCommand {
    /// Lists the package's loot tables. Changes nothing.
    List {
        #[command(flatten)]
        on: OnPackage,
    },
    /// Sets a loot table from JSON, {"name", "bands": [{"from", "gold", "gear", "pools": [{"chance",
    /// "items", "count"}]}]}, checked first, and saves the package.
    Put {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
        #[arg(long)]
        table: String,
    },
    /// Takes a loot table away, and saves the package.
    Remove {
        #[command(flatten)]
        on: OnPackage,
        #[arg(long)]
        id: String,
    },
}

/// Runs an `item` command.
pub(super) fn item(command: ItemCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ItemCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.items())?),
        ItemCommand::Show { on, id } => {
            let c = catalog(&on)?;
            Printed::json(
                &json!({ "item": c.item(&id).map_err(msg)?, "budget": c.item_budget(&id).map_err(msg)? }),
            )
        }
        ItemCommand::Add { on, name, fields } => {
            let fields = fields.map_or(Ok(Map::new()), |f| json_object(&f, "fields"))?;
            let mut c = catalog(&on)?;
            let id = c.add_item(&name, &fields).map_err(msg)?;
            let out = json!(c.item(&id).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_item(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Guide {
            on,
            id,
            primary,
            secondaries,
            split,
        } => {
            let primary = if primary == "none" { String::new() } else { primary };
            let mut secondaries = secondaries;
            if secondaries.is_empty() {
                secondaries = crate::catalog_items::Choice::default().secondaries;
            }
            let choice = crate::catalog_items::Choice {
                primary,
                secondaries,
                split,
            };
            let mut c = catalog(&on)?;
            let out = json!(c.guide_item(&id, &choice).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Fit { on, id } => {
            let mut c = catalog(&on)?;
            let out = json!(c.fit_item(&id).map_err(msg)?);
            catalog_saved(c, out)
        }
        ItemCommand::Remove { on, ids, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_items(&ids, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": ids }))
        }
    }
}

/// A when given on the command line: a JSON object, or null for none.
pub(super) fn when_given(text: &str) -> Result<Option<Map<String, Value>>> {
    match text.trim() {
        "null" => Ok(None),
        t => json_object(t, "the when").map(Some),
    }
}

/// A choice's number from 1, as an index.
pub(super) fn choice_index(n: usize) -> Result<usize> {
    n.checked_sub(1)
        .ok_or_else(|| anyhow!("choices are numbered from 1"))
}

/// Runs a `quest` command.
pub(super) fn quest(command: QuestCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        QuestCommand::List { on } => {
            Printed::json(&serde_json::to_value(catalog(&on)?.quests().map_err(msg)?)?)
        }
        QuestCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let (land, q) = c.quest(&id).map_err(msg)?;
            let pay = c.pay_of_quest(&id).map_err(msg)?;
            let problems = c.check_quest(&id).map_err(msg)?;
            Printed::json(&json!({ "land": land, "quest": q, "pay": pay, "problems": problems }))
        }
        QuestCommand::Chain { on, land } => Printed::json(&serde_json::to_value(
            catalog(&on)?.quest_chain(land.as_deref()).map_err(msg)?,
        )?),
        QuestCommand::Add {
            on,
            land,
            name,
            giver,
            zone,
        } => {
            let mut c = catalog(&on)?;
            let id = c.add_quest(&land, &name, &giver, &zone).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        QuestCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_quest(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        QuestCommand::AddObjective { on, id, kind } => {
            let mut c = catalog(&on)?;
            let o = c.add_objective(&id, &kind).map_err(msg)?;
            catalog_saved(c, json!({ "id": o }))
        }
        QuestCommand::PutObjective { on, id, objective } => {
            let o = Value::Object(json_object(&objective, "the objective")?);
            let mut c = catalog(&on)?;
            c.put_objective(&id, &o).map_err(msg)?;
            let problems = c.check_quest(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        QuestCommand::ObjectiveKind {
            on,
            id,
            objective,
            kind,
        } => {
            let mut c = catalog(&on)?;
            c.set_objective_kind(&id, &objective, &kind).map_err(msg)?;
            catalog_saved(c, json!({ "changed": objective }))
        }
        QuestCommand::MoveObjective {
            on,
            id,
            objective,
            to,
        } => {
            let mut c = catalog(&on)?;
            c.move_objective(&id, &objective, choice_index(to)?)
                .map_err(msg)?;
            catalog_saved(c, json!({ "moved": objective }))
        }
        QuestCommand::RemoveObjective { on, id, objective } => {
            let mut c = catalog(&on)?;
            c.remove_objective(&id, &objective).map_err(msg)?;
            catalog_saved(c, json!({ "removed": objective }))
        }
        QuestCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_quest(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `class` command.
pub(super) fn class(command: ClassCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ClassCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.classes())?),
        ClassCommand::Show { on, id } => {
            let c = catalog(&on)?;
            Printed::json(
                &json!({ "class": c.class(&id).map_err(msg)?, "problems": c.check_class(&id).map_err(msg)? }),
            )
        }
        ClassCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_class(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ClassCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_class(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        ClassCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_class(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        ClassCommand::AddPart { on, id, list, kind } => {
            let mut c = catalog(&on)?;
            let part = c.add_part(&id, &list, kind.as_deref()).map_err(msg)?;
            catalog_saved(c, json!({ "id": part }))
        }
        ClassCommand::PutPart { on, id, list, part } => {
            let part = Value::Object(json_object(&part, "the part")?);
            let mut c = catalog(&on)?;
            c.put_part(&id, &list, &part).map_err(msg)?;
            let problems = c.check_class(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        ClassCommand::RemovePart {
            on,
            id,
            list,
            part,
            anyway,
        } => {
            let mut c = catalog(&on)?;
            c.remove_part(&id, &list, &part, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": part }))
        }
        ClassCommand::AddTalent { on, id, level } => {
            let mut c = catalog(&on)?;
            let t = c.add_talent(&id, level).map_err(msg)?;
            catalog_saved(c, json!({ "id": t }))
        }
        ClassCommand::PutTalent {
            on,
            id,
            level,
            talent,
        } => {
            let talent = Value::Object(json_object(&talent, "the talent")?);
            let mut c = catalog(&on)?;
            c.put_talent(&id, level, &talent).map_err(msg)?;
            let problems = c.check_class(&id).map_err(msg)?;
            catalog_saved(c, json!({ "problems": problems }))
        }
        ClassCommand::RemoveTalent { on, id, talent } => {
            let mut c = catalog(&on)?;
            c.remove_talent(&id, &talent).map_err(msg)?;
            catalog_saved(c, json!({ "removed": talent }))
        }
        ClassCommand::Sim { on, ask } => {
            let ask: crate::class_sim::SimAsk =
                serde_json::from_value(Value::Object(json_object(&ask, "the ask")?))
                    .context("reading the ask")?;
            let packages: Vec<PathBuf> = on.packages.iter().cloned().collect();
            let report = crate::class_sim::simulate(&on.folder, &packages, &ask).map_err(msg)?;
            Printed::json(&serde_json::to_value(report)?)
        }
    }
}

/// Runs a `profession` command.
pub(super) fn profession(command: ProfessionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        ProfessionCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.professions())?),
        ProfessionCommand::Sources { on, name } => {
            let among: Vec<PathBuf> = on.packages.iter().cloned().collect();
            let source = crate::class_sim::source(&on.folder, &among).map_err(anyhow::Error::msg)?;
            let world = wanderdelve_world::World::read(source.alone())?;
            let mut report = crate::recipe_sources::recipe_report(&world);
            if let Some(name) = name {
                if !world.professions.contains_key(&name) {
                    bail!("the World has no profession {name}");
                }
                report.retain(|r| r.profession == name);
            }
            Printed::json(&serde_json::to_value(report)?)
        }
        ProfessionCommand::Show { on, name } => {
            let mut c = catalog(&on)?;
            let problems = c.check_profession(&name).map_err(msg)?;
            Printed::json(&json!({ "profession": c.profession(&name).map_err(msg)?, "problems": problems }))
        }
        ProfessionCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_profession(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ProfessionCommand::Change { on, name, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            c.change_profession(&name, &fields).map_err(msg)?;
            catalog_saved(c, json!({ "changed": name }))
        }
        ProfessionCommand::PutEntry {
            on,
            name,
            list,
            entry,
        } => {
            let entry = Value::Object(json_object(&entry, "the entry")?);
            let mut c = catalog(&on)?;
            c.put_entry(&name, &list, &entry).map_err(msg)?;
            catalog_saved(c, json!({ "put": entry["id"] }))
        }
        ProfessionCommand::AddEntry { on, name, list, copy } => {
            let mut c = catalog(&on)?;
            let base = match copy {
                Some(id) => Some(
                    c.profession(&name)
                        .map_err(msg)?
                        .get(&list)
                        .and_then(Value::as_array)
                        .and_then(|l| l.iter().find(|e| e["id"] == json!(id)).cloned())
                        .ok_or_else(|| anyhow!("{name} has no {list} entry {id}"))?,
                ),
                None => None,
            };
            let id = c.add_entry(&name, &list, base.as_ref()).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        ProfessionCommand::RemoveEntry { on, name, list, id } => {
            let mut c = catalog(&on)?;
            c.remove_entry(&name, &list, &id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        ProfessionCommand::ListIn { on, name, id } => {
            let mut c = catalog(&on)?;
            c.list_profession(&name, &id).map_err(msg)?;
            catalog_saved(c, json!({ "listed": name }))
        }
        ProfessionCommand::Unlist { on, name } => {
            let mut c = catalog(&on)?;
            c.unlist_profession(&name).map_err(msg)?;
            catalog_saved(c, json!({ "unlisted": name }))
        }
        ProfessionCommand::Remove { on, id } => {
            let mut c = catalog(&on)?;
            c.remove_profession(&id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs an `origin` command.
pub(super) fn origin(command: OriginCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        OriginCommand::List { on } => {
            let c = catalog(&on)?;
            Printed::json(&json!({ "origins": c.origins(), "offers": c.offers() }))
        }
        OriginCommand::Bodies { on } => Printed::json(&json!(catalog(&on)?.bodies())),
        OriginCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_origin(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        OriginCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_origin(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        OriginCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_origin(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        OriginCommand::Offer {
            on,
            id,
            classes,
            arrivals,
        } => {
            let offer = crate::catalog_origins::Offer {
                origin: id,
                classes: (!classes.is_empty()).then_some(classes),
                arrivals,
            };
            let mut c = catalog(&on)?;
            c.set_offer(&offer).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
        OriginCommand::MoveOffer { on, id, to } => {
            let mut c = catalog(&on)?;
            c.move_offer(&id, choice_index(to)?).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
        OriginCommand::Withdraw { on, id } => {
            let mut c = catalog(&on)?;
            c.withdraw_offer(&id).map_err(msg)?;
            let out = json!(c.offers());
            catalog_saved(c, out)
        }
    }
}

/// Runs a `faction` command.
pub(super) fn faction(command: FactionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        FactionCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.factions())?),
        FactionCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let uses = c.faction_uses(&id).map_err(msg)?;
            Printed::json(&json!({ "faction": c.faction(&id).map_err(msg)?, "uses": uses }))
        }
        FactionCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_faction(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        FactionCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_faction(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        FactionCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_faction(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `flag` command.
pub(super) fn flag(command: FlagCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        FlagCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.flags())?),
        FlagCommand::Add { on, name } => {
            let mut c = catalog(&on)?;
            let id = c.add_flag(&name).map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        FlagCommand::Change { on, id, fields } => {
            let fields = json_object(&fields, "fields")?;
            let mut c = catalog(&on)?;
            let out = json!(c.change_flag(&id, &fields).map_err(msg)?);
            catalog_saved(c, out)
        }
        FlagCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let uses = c.flag_uses(&id).map_err(msg)?;
            Printed::json(&json!({ "flag": c.flag(&id).map_err(msg)?, "uses": uses }))
        }
        FlagCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_flag(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}

/// Runs a `dialogue` command.
pub(super) fn dialogue(command: DialogueCommand) -> Result<Printed> {
    use crate::catalog_dialogues::{Aim, ChoiceChange};
    let msg = anyhow::Error::msg;
    match command {
        DialogueCommand::List { on } => Printed::json(&serde_json::to_value(catalog(&on)?.dialogues())?),
        DialogueCommand::Show { on, id } => {
            let mut c = catalog(&on)?;
            let problems = c.check_dialogue(&id).map_err(msg)?;
            Printed::json(&json!({ "dialogue": c.dialogue(&id).map_err(msg)?, "problems": problems }))
        }
        DialogueCommand::Add { on } => {
            let mut c = catalog(&on)?;
            let id = c.add_dialogue().map_err(msg)?;
            catalog_saved(c, json!({ "id": id }))
        }
        DialogueCommand::Remove { on, id, anyway } => {
            let mut c = catalog(&on)?;
            c.remove_dialogue(&id, anyway).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
        DialogueCommand::AddLine { on, id, text, at } => {
            let mut c = catalog(&on)?;
            let key = c.add_line(&id, at, &text).map_err(msg)?;
            catalog_saved(c, json!({ "line": key }))
        }
        DialogueCommand::ChangeLine {
            on,
            id,
            line,
            text,
            at,
        } => {
            let mut c = catalog(&on)?;
            c.change_line(&id, &line, text.as_deref(), at).map_err(msg)?;
            catalog_saved(c, json!({ "changed": line }))
        }
        DialogueCommand::RemoveLine { on, id, line } => {
            let mut c = catalog(&on)?;
            c.remove_line(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "removed": line }))
        }
        DialogueCommand::Start { on, id, line } => {
            let mut c = catalog(&on)?;
            c.set_start(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "start": line }))
        }
        DialogueCommand::AddChoice {
            on,
            id,
            line,
            text,
            to,
        } => {
            let mut c = catalog(&on)?;
            let n = c.add_choice(&id, &line, &text, &Aim::parse(&to)).map_err(msg)?;
            catalog_saved(c, json!({ "choice": n + 1 }))
        }
        DialogueCommand::ChangeChoice {
            on,
            id,
            line,
            choice,
            text,
            to,
            restore,
            when,
        } => {
            let change = ChoiceChange {
                text,
                aim: to.as_deref().map(Aim::parse),
                restore,
                when: when.as_deref().map(when_given).transpose()?,
            };
            let mut c = catalog(&on)?;
            c.change_choice(&id, &line, choice_index(choice)?, &change)
                .map_err(msg)?;
            catalog_saved(c, json!({ "changed": choice }))
        }
        DialogueCommand::MoveChoice {
            on,
            id,
            line,
            choice,
            to,
        } => {
            let to = to.map(choice_index).transpose()?;
            let mut c = catalog(&on)?;
            c.move_choice(&id, &line, choice_index(choice)?, to)
                .map_err(msg)?;
            catalog_saved(c, json!({ "moved": choice }))
        }
        DialogueCommand::Opening { on, id, line, when } => {
            let when = when_given(&when)?;
            let mut c = catalog(&on)?;
            c.set_opening(&id, &line, when.as_ref()).map_err(msg)?;
            catalog_saved(c, json!({ "opening": line }))
        }
        DialogueCommand::OpenEarlier { on, id, line } => {
            let mut c = catalog(&on)?;
            c.open_earlier(&id, &line).map_err(msg)?;
            catalog_saved(c, json!({ "earlier": line }))
        }
    }
}

/// Runs a `loot-table` command.
pub(super) fn loot_table(command: LootTableCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        LootTableCommand::List { on } => {
            let tables: Vec<Value> = catalog(&on)?
                .loot_tables_own()
                .into_iter()
                .map(|(id, name)| json!({ "id": id, "name": name }))
                .collect();
            Printed::json(&json!(tables))
        }
        LootTableCommand::Put { on, id, table } => {
            let table = json_object(&table, "the table")?;
            let mut c = catalog(&on)?;
            c.put_loot_table(&id, &table).map_err(msg)?;
            catalog_saved(c, json!({ "put": id }))
        }
        LootTableCommand::Remove { on, id } => {
            let mut c = catalog(&on)?;
            c.remove_loot_table(&id).map_err(msg)?;
            catalog_saved(c, json!({ "removed": id }))
        }
    }
}
