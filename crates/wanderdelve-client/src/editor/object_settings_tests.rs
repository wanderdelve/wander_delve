use serde_json::{Value, json};
use wanderdelve_edit::placing::OwnOr;

use super::object_settings::{LABEL_MAX, Readable, night, night_change};

#[test]
fn a_readable_reads_from_settings_and_writes_only_what_isnt_the_default() {
    let none = Readable::of(None);
    assert_eq!((none.look.as_str(), none.in_library), ("parchment", false));
    let settings = none.settings();
    assert!(settings.values().all(Value::is_null), "{settings:?}");
    let mut r = Readable {
        label: "Old sign\nhere".into(),
        text: "# Road north".into(),
        look: "wood".into(),
        in_library: true,
        set: " signs ".into(),
    };
    let s = r.settings();
    assert_eq!(s["label"], "Old sign here");
    assert_eq!(
        (s["text"].clone(), s["look"].clone()),
        (json!("# Road north"), json!("wood"))
    );
    assert_eq!(
        (s["inLibrary"].clone(), s["set"].clone()),
        (json!(true), json!("signs"))
    );
    assert_eq!(Readable::of(Some(&s)).set, "signs");
    r.text = "  ".into();
    let s = r.settings();
    assert!(
        s["text"].is_null() && s["look"].is_null() && s["set"].is_null(),
        "no text, none of its own"
    );
    assert_eq!(s["label"], "Old sign here", "a label stands alone");
    r.label = "x".repeat(100);
    assert_eq!(r.settings()["label"].as_str().unwrap().len(), LABEL_MAX);
}

#[test]
fn only_at_night_is_its_own_only_where_it_differs_from_its_kinds() {
    assert!(night(None, true));
    let own = json!({"light": {"night": false}});
    assert!(!night(own.as_object(), true));
    assert_eq!(night_change(true, true), OwnOr::AsKind);
    assert_eq!(night_change(false, true), OwnOr::Own(false));
}
