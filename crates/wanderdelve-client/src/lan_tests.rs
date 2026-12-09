use std::time::{Duration, Instant};

use wanderdelve_server::lan::{Announcer, Targets};

use mdns_sd::ServiceEvent;
use wanderdelve_protocol::lan::SERVICE;

use crate::lan::{Finder, Found};

/// Waits till `finder` finds what `done` wants, giving what it found then.
fn find_until(finder: &Finder, done: impl Fn(&[Found]) -> bool) -> Vec<Found> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = finder.found();
        if done(&found) {
            return found;
        }
        assert!(Instant::now() < deadline, "gave up; found {found:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A port nothing's on now.
fn free_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn a_servers_beacon_lists_it_where_it_came_from() {
    let port = free_port();
    let finder = Finder::listening(port, false);
    let to = format!("127.0.0.1:{port}").parse().unwrap();
    let _announcer = Announcer::start("Nev's server", "abc", 5150, Targets::Only(vec![to]));
    let found = find_until(&finder, |f| !f.is_empty());
    assert_eq!(
        found,
        vec![Found {
            name: "Nev's server".into(),
            addr: "127.0.0.1:5150".into(),
            hash: "abc".into(),
            protocol: wanderdelve_protocol::PROTOCOL_VERSION,
        }]
    );
}

#[test]
fn a_servers_mdns_record_lists_it_till_it_goes() {
    let finder = Finder::listening(free_port(), false);
    let beacon = wanderdelve_protocol::lan::Beacon {
        name: "Nev's server".into(),
        hash: "abc".into(),
        port: 5150,
        protocol: wanderdelve_protocol::PROTOCOL_VERSION,
        ..Default::default()
    };
    let record = wanderdelve_server::lan::record(&beacon, "nevs-mac.local.", "192.168.1.5").unwrap();
    let fullname = record.get_fullname().to_string();
    finder.hear(ServiceEvent::ServiceResolved(Box::new(
        record.as_resolved_service(),
    )));
    assert_eq!(
        finder.found(),
        vec![Found {
            name: "Nev's server".into(),
            addr: "192.168.1.5:5150".into(),
            hash: "abc".into(),
            protocol: beacon.protocol,
        }]
    );
    finder.hear(ServiceEvent::ServiceRemoved(SERVICE.into(), fullname));
    assert!(finder.found().is_empty());
}

/// The real thing: announces a server on this machine's network for a moment, which every
/// device there sees, and needs multicast, which some networks block.
#[test]
#[ignore = "announces on the real local network; run by hand"]
fn a_server_announced_by_mdns_is_found_and_goes_when_it_stops() {
    let finder = Finder::listening(free_port(), true);
    let port = free_port();
    // mDNS is the whole network's, and other checks on this machine may be announcing too, so
    // this run's server has a name of its own.
    let name = format!("Mdns test server {}-{port}", std::process::id());
    let announcer = Announcer::start(&name, "def", port, Targets::Only(vec![]));
    let found = find_until(&finder, |f| f.iter().any(|s| s.name == name));
    let ours = found.iter().find(|s| s.name == name).unwrap();
    assert_eq!(ours.hash, "def");
    assert!(ours.addr.ends_with(&format!(":{port}")), "{ours:?}");
    drop(announcer);
    find_until(&finder, |f| f.iter().all(|s| s.name != name));
}
