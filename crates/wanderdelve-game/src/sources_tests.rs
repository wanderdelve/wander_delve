use super::*;

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn release(slug: &str, url: &str) -> serde_json::Value {
    serde_json::json!({
        "manifest": {
            "slug": slug, "name": slug, "version": "0.1", "format": wanderdelve_source::FORMAT,
            "dependencies": [], "holds": {"records": ["world"], "lands": [], "assets": []},
        },
        "hash": HASH, "size": 10, "url": url,
    })
}

#[test]
fn the_built_in_sources_name_a_registry_for_every_stock_package_and_world() {
    let built_in = Sources::built_in();
    for slug in [
        "stock-gameplay",
        "stock-models",
        "fragment",
        "wizards-castle",
        "emberwake",
        "testbed",
    ] {
        assert!(built_in.packages[slug].ends_with("/registry.json"), "{slug}");
    }
}

#[test]
fn each_registry_is_read_once_for_the_packages_it_s_the_source_of() {
    let sources = Sources {
        packages: [
            ("ember", "https://a.test/registry.json"),
            ("moss", "https://a.test/registry.json"),
            ("ash", "https://b.test/r/registry.json"),
        ]
        .into_iter()
        .map(|(s, a)| (s.into(), a.into()))
        .collect(),
    };
    let asked = std::cell::RefCell::new(Vec::new());
    let fetch = |address: &str| -> Result<Vec<u8>, String> {
        asked.borrow_mut().push(address.to_string());
        let packages = match address {
            "https://a.test/registry.json" => vec![
                release("ember", "https://cdn.test/ember.zip"),
                release("moss", "moss/0.1.zip"),
                // Another registry is ash's source, so this one's word on it isn't taken.
                release("ash", "https://evil.test/ash.zip"),
            ],
            _ => vec![release("ash", "ash/0.1.zip")],
        };
        Ok(serde_json::json!({ "packages": packages })
            .to_string()
            .into_bytes())
    };
    let index = sources.gather(&fetch).unwrap();
    assert_eq!(asked.borrow().len(), 2);
    let urls: Vec<(&str, &str)> = index
        .packages
        .iter()
        .map(|p| (p.manifest.slug.as_str(), p.url.as_str()))
        .collect();
    assert_eq!(
        urls,
        [
            ("ember", "https://cdn.test/ember.zip"),
            ("moss", "https://a.test/moss/0.1.zip"),
            ("ash", "https://b.test/r/ash/0.1.zip"),
        ]
    );
}

#[test]
fn a_registry_that_cant_be_read_says_which() {
    let sources = Sources::at("https://a.test/registry.json", &["ember"]);
    let failed = sources.gather(&|_| Err("timed out".into())).unwrap_err();
    assert_eq!(failed, "https://a.test/registry.json: timed out");
}
