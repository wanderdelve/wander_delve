//! quests_test.go's, talk_test.go's, vendor_test.go's and reputation_test.go's tests of talking
//! to NPCs, their shops, standing with factions and quests, on a world of their own: Captain
//! Hollis gives a chain of quests, a plain guard sends you up a hill, and a goblin stands about.

use std::sync::Arc;

use serde_json::{Value, json};
use wanderdelve_rules::items::{Entry, Item, Library};
use wanderdelve_world::areas::Area;
use wanderdelve_world::dialogues::Dialogue;
use wanderdelve_world::factions::Faction;
use wanderdelve_world::quests::{Quest, Quests};
use wanderdelve_world::{Creature, Levels, Placed, Spot, StandingChange, Vendor};

use crate::bags::Bags;
use crate::harness::{Fight, frost};
use crate::lore::{QuestState, QuestWorld};

pub(crate) const HOLS: i64 = -10;
const GARD: i64 = -11;
pub(crate) const MEAN: i64 = -12;
const SHOP: i64 = -13;

pub(crate) fn quests() -> Vec<Quest> {
    let list = json!([
        {"id": "kill0001", "name": "Goblin Trouble", "giver": "hols", "next": "pelt0002",
         "text": {"offer": "Kill it.", "waiting": "Still alive?", "done": "Thanks."},
         "objectives": [{"id": "a", "kill": "gobl0001"}],
         "rewards": {"money": 50, "reputation": [{"faction": "factguar", "amount": 100}]}},
        {"id": "pelt0002", "name": "Warm Pelts", "giver": "hols",
         "objectives": [{"id": "a", "bring": "pelt0001", "count": 3}],
         "rewards": {"choice": [{"item": "ring0001"}, {"item": "pelt0001"}]}},
        {"id": "last0001", "name": "Last Job", "giver": "hols", "after": ["kill0001", "pelt0002"]},
        {"id": "high0001", "name": "Too Hard", "giver": "hols", "requiredLevel": 9},
        {"id": "walk0001", "name": "Up the Hill", "giver": "gard", "turnIn": "hols", "failOnDeath": true,
         "objectives": [{"id": "a", "reach": "hill0001", "text": "Reach the hill", "doneText": "The wind turns cold."}]}
    ]);
    serde_json::from_value::<Vec<Quest>>(list)
        .unwrap()
        .into_iter()
        .map(|mut q| {
            q.continent = "main".into();
            q
        })
        .collect()
}

pub(crate) fn library() -> Library {
    let mut l = Library::default();
    let it = |v| serde_json::from_value::<Item>(v).unwrap();
    l.add_items(
        "test",
        vec![
            it(json!({"id": "pelt0001", "name": "Pelt", "quality": "common", "stack": 20, "price": 8})),
            it(json!({"id": "ring0001", "name": "Ring", "quality": "common", "itemLevel": 5, "slot": "finger", "price": 100})),
            it(json!({"id": "junk0001", "name": "Junk", "quality": "poor", "stack": 20, "price": 40})),
        ],
    );
    l
}

pub(crate) fn world() -> QuestWorld {
    let restore: Dialogue = serde_json::from_value(json!({"id": "rest0001", "start": "hi", "lines": {
        "hi": {"text": "Rest.", "choices": [{"text": "Heal me", "restore": true}, {"text": "Shop", "do": "vendor"}]}}}))
    .unwrap();
    let factions: Vec<Faction> = serde_json::from_value(json!([
        {"id": "factguar", "name": "The Watch", "links": [{"faction": "factport", "share": 0.5}]},
        {"id": "factport", "name": "Port Hollow"},
        {"id": "factgobs", "name": "Goblins", "start": "hostile"}
    ]))
    .unwrap();
    QuestWorld {
        quests: Quests::new(quests()),
        dialogues: [("rest0001".to_string(), restore)].into(),
        factions,
        areas: [(
            "main".to_string(),
            vec![Area {
                id: "hill0001".into(),
                points: vec![[500.0, 500.0], [600.0, 500.0], [600.0, 600.0], [500.0, 600.0]],
            }],
        )]
        .into(),
        ..QuestWorld::default()
    }
}

pub(crate) fn npc(id: &str, name: &str) -> Arc<Creature> {
    Arc::new(Creature {
        id: id.into(),
        name: name.into(),
        npc: true,
        reaction: "friendly".into(),
        says: vec!["Move along.".into()],
        ..Creature::default()
    })
}

pub(crate) fn placing(id: &str, at: [f64; 2]) -> Placed {
    Placed {
        id: id.into(),
        continent: "main".into(),
        at: Spot([at[0], 0.0, at[1]]),
        levels: Some(Levels([5, 5])),
        ..Placed::default()
    }
}

/// A level 5 frost mage in the world, with Hollis, the guard, the goblin and a shopkeeper.
fn quester() -> (Fight, i64) {
    quester_in(world())
}

/// quester's mage and NPCs, in a world of quests of a test's own.
pub(crate) fn quester_in(world: QuestWorld) -> (Fight, i64) {
    let mut f = Fight::new();
    f.cm.set_items(Arc::new(library()));
    f.cm.set_quest_world(Arc::new(world));
    f.cm.add_placed(
        HOLS,
        &placing("hols", [200.0, 200.0]),
        npc("capt0001", "Captain Hollis"),
        None,
    );
    let mut gard = placing("gard", [300.0, 200.0]);
    gard.faction = "factguar".into();
    f.cm.add_placed(GARD, &gard, npc("guar0001", "Guard"), None);
    let mut mean = placing("mean", [800.0, 800.0]);
    mean.reputation = Some(vec![StandingChange {
        faction: "factguar".into(),
        amount: 10,
        up_to: String::new(),
    }]);
    let goblin = Arc::new(Creature {
        id: "gobl0001".into(),
        name: "Goblin".into(),
        ..Creature::default()
    });
    f.cm.add_placed(MEAN, &mean, goblin, None);
    let mut shop = placing("shop", [400.0, 200.0]);
    shop.dialogue = "rest0001".into();
    shop.vendor = Some(Vendor {
        sells: vec!["pelt0001".into(), "ring0001".into(), "gone0001".into()],
        markups: [("ring0001".to_string(), 2.5)].into(),
        ..Vendor::default()
    });
    f.cm.add_placed(SHOP, &shop, npc("shop0001", "Shopkeeper"), None);
    f.cm.set_bags(1, Bags::default());
    f.cm.set_lore(1, &[], &[], &[]);
    let p = f.enter(1, Some(Arc::new(serde_json::from_value(frost()).unwrap())), 5);
    f.tick();
    f.roomy(p);
    f.heard(p, &[]);
    (f, p)
}

pub(crate) fn stand_by(f: &mut Fight, p: i64, m: i64) {
    let at = f.at(m);
    f.cm.get_mut(p).unwrap().body.at = [at[0] + 5.0, 0.0, at[2]];
}

pub(crate) fn talk_to(f: &mut Fight, p: i64, m: i64) {
    stand_by(f, p, m);
    f.cm.talk(p, m);
    assert_eq!(
        f.cm.lore(p).talk.map(|t| t.npc),
        Some(m),
        "talking to {m} didn't start"
    );
}

pub(crate) fn quest(f: &Fight, p: i64, id: &str) -> Option<QuestState> {
    f.cm.lore(p).quests.get(id).cloned()
}

/// What an NPC shows over its head for a player, by the last questMarks it heard.
fn marked(f: &mut Fight, p: i64, m: i64) -> Vec<(String, String)> {
    let marks = f.heard(p, &["questMarks"]);
    let last = marks.last().expect("no questMarks");
    last["marks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| k["npc"] == m)
        .flat_map(|k| k["quests"].as_array().unwrap().clone())
        .map(|q| {
            (
                q["id"].as_str().unwrap().to_string(),
                q["state"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn texts(heard: &[Value], kind: &str) -> Vec<String> {
    heard
        .iter()
        .filter(|m| m["type"] == "log" && m["kind"] == kind)
        .map(|m| m["text"].as_str().unwrap().to_string())
        .collect()
}

pub(crate) fn give(f: &mut Fight, p: i64, item: &str, n: i64) {
    let e = Entry {
        item: item.into(),
        ..Entry::default()
    };
    f.cm.give(p, &e, n).unwrap();
}

#[test]
fn an_npc_offers_only_the_quests_you_can_take() {
    let (mut f, p) = quester();
    f.cm.send_quest_marks(p);
    assert_eq!(
        marked(&mut f, p, HOLS),
        [("kill0001".to_string(), "offer".to_string())]
    );
    // And where it stands, for the maps.
    let body = f.cm.units[&HOLS].body.clone();
    f.cm.send_quest_marks(p);
    let marks = f.heard(p, &["questMarks"]);
    let hols = marks[0]["marks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["npc"] == HOLS);
    let hols = hols.unwrap();
    assert_eq!(hols["continent"], json!(body.continent));
    assert_eq!(hols["at"], json!([body.at[0], body.at[2]]));
}

#[test]
fn a_kill_quest_runs_from_offer_to_hand_in() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, HOLS);
    f.cm.quest_open(p, HOLS, "", "", "kill0001");
    let q = f.heard(p, &["quest"]);
    assert_eq!(
        (q.len(), &q[0]["text"], &q[0]["state"]),
        (1, &json!("Kill it."), &json!("offer"))
    );
    f.cm.quest_accept(p, HOLS, "", "", "kill0001");
    assert_eq!(marked(&mut f, p, HOLS)[0], ("kill0001".into(), "active".into()));
    f.cm.quest_hand_in(p, HOLS, "", "kill0001", 0);
    assert!(
        !quest(&f, p, "kill0001").unwrap().completed,
        "handed in with nothing done"
    );
    f.cm.credit_quest_kill(MEAN, &[p]);
    f.cm.credit_quest_kill(MEAN, &[p]);
    assert_eq!(
        quest(&f, p, "kill0001").unwrap().have("a:gobl0001"),
        1,
        "a kill past the count"
    );
    f.heard(p, &[]);
    f.cm.quest_hand_in(p, HOLS, "", "kill0001", 0);
    assert!(quest(&f, p, "kill0001").unwrap().completed);
    let next = f.heard(p, &["quest"]);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0]["id"], "pelt0002", "the next quest follows");
    assert_eq!(f.cm.bags(p).gold, 50);
    assert_eq!(f.cm.points_with(p, "factguar"), 100);
    assert_eq!(f.cm.points_with(p, "factport"), 50, "a linked faction's share");
    let saved = &f.cm.state.quests_saved;
    assert!(
        saved
            .iter()
            .any(|(id, q, s)| *id == p && q == "kill0001" && s.as_ref().is_some_and(|s| s.completed))
    );
}

#[test]
fn a_bring_quest_counts_the_bags_and_takes_them_at_hand_in() {
    let (mut f, p) = quester();
    let done = QuestState {
        completed: true,
        ..QuestState::default()
    };
    f.cm.lore_mut(p).quests.insert("kill0001".into(), done);
    talk_to(&mut f, p, HOLS);
    f.cm.quest_accept(p, HOLS, "", "", "pelt0002");
    give(&mut f, p, "pelt0001", 2);
    f.cm.quest_hand_in(p, HOLS, "", "pelt0002", 0);
    assert!(!quest(&f, p, "pelt0002").unwrap().completed, "two pelts of three");
    give(&mut f, p, "pelt0001", 2);
    f.heard(p, &[]);
    f.cm.quest_hand_in(p, HOLS, "", "pelt0002", -1);
    assert_eq!(texts(&f.heard(p, &["log"]), "error"), ["Choose a reward first."]);
    f.cm.quest_hand_in(p, HOLS, "", "pelt0002", 0);
    assert!(quest(&f, p, "pelt0002").unwrap().completed);
    let b = f.cm.bags(p);
    assert_eq!((b.holding("pelt0001"), b.holding("ring0001")), (1, 1));
    f.cm.send_quest_marks(p);
    assert_eq!(
        marked(&mut f, p, HOLS),
        [("last0001".to_string(), "offer".to_string())]
    );
}

#[test]
fn reaching_an_area_counts_and_another_npc_takes_the_quest() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, GARD);
    f.cm.quest_accept(p, GARD, "", "", "walk0001");
    f.cm.get_mut(p).unwrap().body.at = [550.0, 0.0, 550.0];
    f.heard(p, &[]);
    f.cm.credit_reach(p);
    assert_eq!(quest(&f, p, "walk0001").unwrap().have("a:hill0001"), 1);
    let moment = f.heard(p, &["questMoment"]);
    assert_eq!(moment[0]["text"], "The wind turns cold.");
    talk_to(&mut f, p, HOLS);
    f.cm.quest_hand_in(p, HOLS, "", "walk0001", 0);
    assert!(quest(&f, p, "walk0001").unwrap().completed);
}

#[test]
fn abandoning_forgets_a_quest_and_its_offered_again() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, HOLS);
    f.cm.quest_accept(p, HOLS, "", "", "kill0001");
    f.cm.quest_abandon(p, "kill0001");
    assert!(quest(&f, p, "kill0001").is_none());
    assert_eq!(f.cm.state.quests_saved.last().unwrap().2, None);
    assert_eq!(marked(&mut f, p, HOLS)[0], ("kill0001".into(), "offer".into()));
}

#[test]
fn dying_fails_a_quest_that_says_so() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, GARD);
    f.cm.quest_accept(p, GARD, "", "", "walk0001");
    f.heard(p, &[]);
    f.cm.fail_quests_on_death(p);
    assert!(quest(&f, p, "walk0001").unwrap().failed);
    assert_eq!(
        texts(&f.heard(p, &["log"]), "error"),
        ["Quest failed: Up the Hill"]
    );
}

#[test]
fn entering_keeps_what_still_matches() {
    let (mut f, p) = quester();
    let saved = |quest: &str, objectives: &[(&str, i64)]| wanderdelve_protocol::rails::QuestProgress {
        quest: quest.into(),
        objectives: objectives.iter().map(|(k, n)| (k.to_string(), *n)).collect(),
        ..Default::default()
    };
    f.cm.set_lore(
        p,
        &[
            saved("kill0001", &[("a:gobl0001", 5), ("b:wolf0001", 2)]),
            saved("gone0001", &[]),
        ],
        &[],
        &["cellar".to_string()],
    );
    assert!(f.cm.flags(p).contains("cellar"));
    let lore = f.cm.lore(p);
    assert_eq!(lore.quests["kill0001"].have("a:gobl0001"), 1, "held to its need");
    assert!(!lore.quests.contains_key("gone0001"));
    assert!(
        f.cm.state
            .quests_saved
            .iter()
            .any(|(_, q, s)| q == "gone0001" && s.is_none())
    );
}

#[test]
fn you_cant_talk_from_far_off_or_to_a_mob() {
    let (mut f, p) = quester();
    f.cm.talk(p, HOLS);
    f.cm.talk(p, MEAN);
    assert_eq!(
        texts(&f.heard(p, &["log"]), "error"),
        [
            "You're too far away to talk to them.",
            "There's no one there to talk to."
        ]
    );
}

#[test]
fn walking_off_ends_a_talk_and_the_npc_goes_on_after() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, HOLS);
    assert!(
        f.cm.get(HOLS)
            .unwrap()
            .mob
            .as_ref()
            .unwrap()
            .talkers
            .contains_key(&p)
    );
    f.cm.get_mut(p).unwrap().body.at = [260.0, 0.0, 200.0];
    f.tick();
    assert!(f.cm.lore(p).talk.is_none());
    assert_eq!(f.heard(p, &["dialogueEnd"]).len(), 1);
    assert!(f.cm.get(HOLS).unwrap().mob.as_ref().unwrap().talkers.is_empty());
}

#[test]
fn a_choice_can_have_the_npc_restore_you() {
    let (mut f, p) = quester();
    f.cm.get_mut(p).unwrap().health = 10.0;
    talk_to(&mut f, p, HOLS);
    f.cm.talk_do(p, HOLS, "restore");
    assert_eq!(texts(&f.heard(p, &["log"]), "error"), ["They can't do that."]);
    talk_to(&mut f, p, SHOP);
    f.cm.talk_do(p, SHOP, "restore");
    let u = f.cm.get(p).unwrap();
    assert_eq!(u.health, u.max_health);
}

#[test]
fn an_npc_comes_with_what_play_needs_to_talk_to_it() {
    let (f, _) = quester();
    let t = f.cm.talk_of(SHOP).unwrap();
    assert_eq!(
        (t.dialogue.as_str(), t.sells.len(), t.wares.len()),
        ("rest0001", 3, 2)
    );
    assert_eq!(t.offers[0].r#do, "vendor");
    assert!(f.cm.talk_of(MEAN).is_none());
    assert_eq!(f.cm.talk_of(HOLS).unwrap().says, ["Move along."]);
}

#[test]
fn a_tavern_offers_its_hirelings_and_shows_them_out_of_its_talk() {
    let (mut f, p) = quester();
    const INN: i64 = -40;
    let mut inn = placing("inn", [400.0, 200.0]);
    inn.hirelings = Some(Vec::new());
    f.cm.add_placed(INN, &inn, npc("inn00001", "Innkeeper"), None);
    let t = f.cm.talk_of(INN).unwrap();
    let offers: Vec<(&str, &str)> = t
        .offers
        .iter()
        .map(|o| (o.r#do.as_str(), o.text.as_str()))
        .collect();
    assert_eq!(offers, [("hirelings", "Who's looking for work?")]);
    talk_to(&mut f, p, SHOP);
    f.cm.talk_do(p, SHOP, "hirelings");
    assert_eq!(
        texts(&f.heard(p, &["log"]), "error"),
        ["They have no one for hire."]
    );
    talk_to(&mut f, p, INN);
    f.heard(p, &[]);
    f.cm.talk_do(p, INN, "hirelings");
    assert!(f.cm.lore(p).talk.is_none(), "its talk ends as the roster shows");
    assert_eq!(f.heard(p, &["dialogueEnd"]).len(), 1);
}

#[test]
fn buying_and_selling_at_a_vendor() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, SHOP);
    f.cm.buy(p, SHOP, "vendor:0", 1);
    assert_eq!(f.cm.bags(p).holding("pelt0001"), 0, "bought with the shop closed");
    f.cm.talk_do(p, SHOP, "vendor");
    let shop = f.heard(p, &["vendor"]);
    assert_eq!(shop[0]["items"].as_array().unwrap().len(), 2);
    f.cm.buy(p, SHOP, "vendor:0", 2);
    assert_eq!(texts(&f.heard(p, &["log"]), "error"), ["You can't afford that."]);
    f.cm.add_gold(p, 100);
    f.cm.buy(p, SHOP, "vendor:0", 2);
    f.cm.buy(p, SHOP, "vendor:2", 1);
    assert_eq!(texts(&f.heard(p, &["log"]), "error"), ["They don't sell that."]);
    assert_eq!((f.cm.bags(p).holding("pelt0001"), f.cm.bags(p).gold), (2, 84));
    f.cm.sell(p, SHOP, "bag:0");
    assert_eq!(
        (f.cm.bags(p).holding("pelt0001"), f.cm.bags(p).gold),
        (0, 88),
        "a quarter each"
    );
    give(&mut f, p, "junk0001", 3);
    f.cm.sell(p, SHOP, "junk");
    assert_eq!(f.cm.bags(p).gold, 88 + 30);
    f.cm.sell(p, SHOP, "junk");
    assert_eq!(
        texts(&f.heard(p, &["log"]), "error"),
        ["You have no junk to sell."]
    );
}

#[test]
fn a_vendor_asks_its_markup_on_an_item_and_pays_as_ever_for_it() {
    let (mut f, p) = quester();
    talk_to(&mut f, p, SHOP);
    f.cm.talk_do(p, SHOP, "vendor");
    let shop = f.heard(p, &["vendor"]);
    let prices: Vec<&Value> = shop[0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["price"])
        .collect();
    assert_eq!(prices, [&json!(8), &json!(250)], "the ring at 2.5 times its 100");
    assert_eq!(f.cm.wares_of(SHOP)[1].item.price, 250, "its list of wares too");
    f.cm.add_gold(p, 249);
    f.cm.buy(p, SHOP, "vendor:1", 1);
    assert_eq!(texts(&f.heard(p, &["log"]), "error"), ["You can't afford that."]);
    f.cm.add_gold(p, 1);
    f.cm.buy(p, SHOP, "vendor:1", 1);
    assert_eq!((f.cm.bags(p).holding("ring0001"), f.cm.bags(p).gold), (1, 0));
    f.cm.sell(p, SHOP, "bag:0");
    assert_eq!(f.cm.bags(p).gold, 25, "a quarter of its own price back");
}

#[test]
fn standing_changes_are_told_kept_and_capped() {
    let (mut f, p) = quester();
    assert_eq!(f.cm.change_standing(p, "factguar", 5000, "friendly"), 3000);
    let st = f.heard(p, &["standing"]);
    assert_eq!(
        (&st[0]["gained"], &st[0]["reached"]),
        (&json!(3000), &json!("friendly"))
    );
    assert_eq!(
        f.cm.change_standing(p, "factguar", 500, "friendly"),
        0,
        "already there"
    );
    assert_eq!(f.cm.points_with(p, "factport"), 1500);
    assert!(
        f.cm.state
            .standings_saved
            .iter()
            .any(|(_, s)| s.faction == "factguar" && s.points == 3000)
    );
    f.cm.keep_standing(p, "factguar", "watched", true);
    f.cm.keep_standing(p, "factport", "watched", true);
    let lore = f.cm.lore(p);
    assert!(!lore.standings["factguar"].watched && lore.standings["factport"].watched);
}

#[test]
fn a_factions_npc_treats_you_by_your_standing() {
    let (mut f, p) = quester();
    f.cm.change_standing(p, "factguar", -2000, "");
    f.heard(p, &[]);
    stand_by(&mut f, p, GARD);
    f.cm.talk(p, GARD);
    assert!(f.cm.lore(p).talk.is_none());
    assert_eq!(
        texts(&f.heard(p, &["log"]), "error"),
        ["Guard won't deal with you."]
    );
    assert_eq!(f.cm.stance_for(GARD, p).unwrap().0, "neutral");
    f.cm.change_standing(p, "factguar", -10000, "");
    assert_eq!(f.cm.stance_for(GARD, p), Some(("hostile".into(), true, true)));
}

#[test]
fn kills_change_standing() {
    let (mut f, p) = quester();
    f.cm.get_mut(MEAN).unwrap().health = 1.0;
    let m = f.cm.get(MEAN).unwrap().body.at;
    f.cm.get_mut(p).unwrap().body.at = [m[0] + 5.0, 0.0, m[2]];
    f.cm.killed(MEAN, &[p], f.now());
    assert_eq!(f.cm.points_with(p, "factguar"), 10);
}

#[test]
fn a_flag_is_given_and_taken_once_and_kept() {
    let (mut f, p) = quester();
    assert!(f.cm.set_flag(p, "cellar", true));
    assert!(!f.cm.set_flag(p, "cellar", true), "it has it already");
    f.cm.greet_flags(p);
    let told = f.heard(p, &["flags"]);
    assert_eq!(told.len(), 2, "told as it changed, and on entering");
    assert!(told.iter().all(|m| m["flags"] == serde_json::json!(["cellar"])));
    assert!(f.cm.flags(p).contains("cellar"));
    assert!(f.cm.set_flag(p, "cellar", false));
    assert!(!f.cm.set_flag(p, "cellar", false));
    assert!(f.cm.flags(p).is_empty());
    f.heard(p, &[]);
    f.cm.greet_flags(p);
    assert!(
        f.heard(p, &["flags"]).is_empty(),
        "with none, entering says nothing"
    );
    let kept = |on| (p, "cellar".to_string(), on);
    assert_eq!(f.cm.state.flags_saved, [kept(true), kept(false)]);
}

#[test]
fn quests_give_flags_as_theyre_accepted_and_handed_in() {
    let mut w = world();
    let mut list = quests();
    list[0].flags.accept = vec!["cellar".into()];
    list[0].flags.finish = vec!["thanked".into()];
    w.quests = Quests::new(list);
    let (mut f, p) = quester_in(w);
    let has = |f: &Fight| f.cm.flags(p).iter().cloned().collect::<Vec<_>>();
    talk_to(&mut f, p, HOLS);
    assert!(has(&f).is_empty());
    f.cm.quest_accept(p, HOLS, "", "", "kill0001");
    assert_eq!(has(&f), ["cellar"]);
    f.cm.quest_abandon(p, "kill0001");
    assert_eq!(has(&f), ["cellar"], "giving it up takes nothing back");
    f.cm.quest_accept(p, HOLS, "", "", "kill0001");
    f.cm.lore_mut(p)
        .quests
        .get_mut("kill0001")
        .unwrap()
        .have
        .insert("a:gobl0001".into(), 1);
    f.cm.quest_hand_in(p, HOLS, "", "kill0001", 0);
    assert!(quest(&f, p, "kill0001").unwrap().completed);
    assert_eq!(has(&f), ["cellar", "thanked"]);
}

/// An ability can make items in its user's bags.
#[test]
fn an_effect_can_make_an_item() {
    let (mut f, p) = quester();
    f.add_abilities(
        p,
        serde_json::json!([{"id": "conj", "name": "Conjure", "target": "self", "gcd": 0,
            "effects": [{"type": "makeItem", "affects": "self", "item": "pelt0001", "count": 3}]}]),
    );
    f.use_(p, "conj");
    f.pass(0.1);
    let id = f.cm.items().item_id("pelt0001").to_string();
    assert_eq!(f.cm.bags(p).holding(&id), 3);
}
