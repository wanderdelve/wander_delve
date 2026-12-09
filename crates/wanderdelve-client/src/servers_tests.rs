use crate::servers::{Invite, Saved, load, save};

#[test]
fn saved_servers_are_kept_in_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("servers.toml");
    assert!(load(&path).is_empty());
    let servers = vec![
        Saved {
            name: "Sam's".into(),
            address: "192.168.1.5:8090".into(),
        },
        Saved {
            name: "Club".into(),
            address: "club.example:8090".into(),
        },
    ];
    save(&path, &servers).unwrap();
    assert_eq!(load(&path), servers);
    std::fs::write(&path, "not [toml").unwrap();
    assert!(load(&path).is_empty());
}

#[test]
fn invites_read_their_address_code_and_fingerprint() {
    let print = "AB".repeat(32);
    let link = format!("wanderdelve://192.168.1.5:8090/invite/ABCD-EFGH?fingerprint={print}");
    assert_eq!(
        Invite::parse(&format!(" {link} ")),
        Some(Invite {
            address: "192.168.1.5:8090".into(),
            code: "ABCD-EFGH".into(),
            fingerprint: "ab".repeat(32),
        })
    );
    assert_eq!(Invite::parse("192.168.1.5:8090"), None);
    assert_eq!(
        Invite::parse("wanderdelve://x:1/invite/CODE?fingerprint=short"),
        None
    );
}
