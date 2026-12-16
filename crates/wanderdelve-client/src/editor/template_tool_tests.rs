use wanderdelve_edit::templates::{Template, TemplateEntry};

use super::placing::RECENT;
use super::template_tool::{Chosen, TemplateTool, shelves};

fn entry(id: &str, package: &str, collection: Option<&str>) -> TemplateEntry {
    TemplateEntry {
        id: id.into(),
        name: id.to_uppercase(),
        tags: Vec::new(),
        collection: collection.map(str::to_string),
        package: package.into(),
    }
}

#[test]
fn the_library_shelves_templates_by_package_and_collection() {
    let listed = [
        entry("a", "hills", None),
        entry("b", "hills", Some("farm")),
        entry("c", "hills", Some("farm")),
        entry("bio:d", "bio", Some("farm")),
    ];
    let shelved: Vec<(String, Vec<String>)> = shelves(&listed)
        .into_iter()
        .map(|(name, list)| (name, list.into_iter().map(|c| c.id).collect()))
        .collect();
    assert_eq!(
        shelved,
        [
            ("hills: other".to_string(), vec!["a".to_string()]),
            ("hills: farm".to_string(), vec!["b".to_string(), "c".to_string()]),
            ("bio: farm".to_string(), vec!["bio:d".to_string()]),
        ]
    );
}

#[test]
fn the_strip_keeps_those_stamped_latest_first_once_each() {
    let mut tool = TemplateTool::default();
    for n in 0..RECENT + 2 {
        let chosen = Chosen {
            id: format!("t{n}"),
            name: format!("T{n}"),
        };
        tool.arm(chosen, Template::default());
        tool.stamped();
    }
    tool.stamped();
    assert_eq!(tool.recent.len(), RECENT);
    assert_eq!(tool.recent[0].id, format!("t{}", RECENT + 1));
    assert_eq!(TemplateTool::anchor([3.0, -3.0]), [4.0, -4.0]);
}
