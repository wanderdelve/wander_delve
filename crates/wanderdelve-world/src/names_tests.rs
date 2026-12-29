use crate::names::{Lean, NameList};
use crate::testworld::TestWorld;

fn world() -> TestWorld {
    TestWorld::new(r#"{"name": "T"}"#, &[])
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| n.to_string()).collect()
}

#[test]
fn an_origins_names_records_add_together() {
    let w = world()
        .record(
            "names",
            "folk",
            r#"{"id": "folk", "origin": "stock-gameplay:human", "feminine": ["Ada"], "family": ["Hill"]}"#,
        )
        .record(
            "names",
            "more",
            r#"{"id": "more", "origin": "stock-gameplay:human", "feminine": ["Ada", "Bea"], "masculine": ["Cal"]}"#,
        )
        .open();
    let human = w.names.of("stock-gameplay:human");
    assert_eq!(human.feminine, names(&["Ada", "Bea"]));
    assert_eq!(human.masculine, names(&["Cal"]));
    assert_eq!(human.family, names(&["Hill"]));
}

#[test]
fn an_origin_with_no_given_names_gets_the_games_own() {
    let w = world()
        .record(
            "names",
            "folk",
            r#"{"id": "folk", "origin": "stock-gameplay:elf", "family": ["Hill"]}"#,
        )
        .open();
    let game = w.names.of("nowhere");
    assert!(!game.feminine.is_empty() && !game.masculine.is_empty() && !game.family.is_empty());
    assert_eq!(w.names.of("stock-gameplay:elf"), game);
}

#[test]
fn a_names_record_naming_no_origin_is_left_out() {
    let w = world()
        .record("names", "folk", r#"{"id": "folk", "feminine": ["Ada"]}"#)
        .open();
    assert!(!w.names.of("").feminine.contains(&"Ada".to_string()));
}

#[test]
fn given_names_follow_the_looks_lean() {
    let list = NameList {
        feminine: names(&["Ada"]),
        masculine: names(&["Cal"]),
        either: names(&["Kit"]),
        family: vec![],
    };
    assert_eq!(list.given(Lean::Feminine), ["Ada", "Kit"]);
    assert_eq!(list.given(Lean::Masculine), ["Cal", "Kit"]);
    assert_eq!(list.given(Lean::Neither), ["Ada", "Cal", "Kit"]);
    let only = NameList {
        feminine: names(&["Ada"]),
        ..NameList::default()
    };
    assert_eq!(
        only.given(Lean::Masculine),
        ["Ada"],
        "every given name where its way has none"
    );
}
