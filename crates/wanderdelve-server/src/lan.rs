//! Telling the local network a server is here: by mDNS and DNS-SD, and by a UDP beacon broadcast
//! on every interface every few seconds, for networks that filter multicast. Both go out on every
//! interface, since VPNs and virtual machines' adapters make the default one the wrong one.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceInfo};
use wanderdelve_protocol::lan::{BEACON_GAME, BEACON_PORT, Beacon, SERVICE};

/// How often the beacon goes out.
const EVERY: Duration = Duration::from_secs(2);

/// Where beacons go.
pub enum Targets {
    /// Each network interface's broadcast address, found afresh each time, as they change.
    Broadcast,
    /// These addresses, for tests.
    Only(Vec<SocketAddr>),
}

/// A server telling the network it's here, till it's dropped.
pub struct Announcer {
    stop: Arc<AtomicBool>,
    beacons: Option<JoinHandle<()>>,
    mdns: Option<(ServiceDaemon, String)>,
}

impl Announcer {
    /// Announces the server called `name`, running the world with `hash`, playing on `port`:
    /// by mDNS, and by beacons to `targets`. Either failing to start leaves the other going.
    pub fn start(name: &str, hash: &str, port: u16, targets: Targets) -> Announcer {
        let beacon = Beacon {
            game: BEACON_GAME.into(),
            name: name.into(),
            port,
            hash: hash.into(),
            protocol: wanderdelve_protocol::PROTOCOL_VERSION,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let beacons = {
            let stop = stop.clone();
            let bytes = serde_json::to_vec(&beacon).expect("a beacon is JSON");
            std::thread::Builder::new()
                .name("lan-beacon".into())
                .spawn(move || send_beacons(&bytes, &targets, &stop))
                .map_err(|e| tracing::warn!("couldn't start the LAN beacon: {e}"))
                .ok()
        };
        let mdns = register(&beacon)
            .map_err(|e| tracing::warn!("couldn't announce the server by mDNS: {e}"))
            .ok();
        Announcer { stop, beacons, mdns }
    }
}

impl Drop for Announcer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some((daemon, fullname)) = self.mdns.take() {
            // Saying goodbye lets those browsing drop the server at once.
            if let Ok(done) = daemon.unregister(&fullname) {
                let _ = done.recv_timeout(Duration::from_secs(1));
            }
            let _ = daemon.shutdown();
        }
        if let Some(beacons) = self.beacons.take() {
            let _ = beacons.join();
        }
    }
}

/// Registers the server by DNS-SD, with its world's hash and protocol in its TXT record. The
/// daemon announces it on every interface, and follows their addresses as they change.
fn register(beacon: &Beacon) -> Result<(ServiceDaemon, String), mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    let host = format!("{}.local.", host_name());
    let info = record(beacon, &host, "")?.enable_addr_auto();
    let fullname = info.get_fullname().to_string();
    daemon.register(info)?;
    Ok((daemon, fullname))
}

/// The DNS-SD record for a server on `host`, at `ips` (none, to fill them in later), with its
/// world's hash and protocol in its TXT record.
pub fn record(beacon: &Beacon, host: &str, ips: &str) -> Result<ServiceInfo, mdns_sd::Error> {
    let protocol = beacon.protocol.to_string();
    let properties = [("hash", beacon.hash.as_str()), ("protocol", protocol.as_str())];
    ServiceInfo::new(SERVICE, &beacon.name, host, ips, beacon.port, &properties[..])
}

/// This machine's name for mDNS: letters, digits and dashes.
fn host_name() -> String {
    let raw = std::env::var("HOSTNAME")
        .ok()
        .or_else(|| {
            std::process::Command::new("hostname")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
        })
        .unwrap_or_default();
    let name: String = raw
        .trim()
        .trim_end_matches(".local")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    if name.trim_matches('-').is_empty() {
        "wanderdelve-server".into()
    } else {
        name
    }
}

fn send_beacons(bytes: &[u8], targets: &Targets, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        match targets {
            Targets::Only(addrs) => {
                if let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
                    for addr in addrs {
                        let _ = socket.send_to(bytes, addr);
                    }
                }
            }
            Targets::Broadcast => {
                for (ip, broadcast) in interfaces() {
                    // Bound to the interface's own address, so the beacon leaves by it.
                    let Ok(socket) = UdpSocket::bind((ip, 0)) else {
                        continue;
                    };
                    if socket.set_broadcast(true).is_ok()
                        && let Err(e) = socket.send_to(bytes, (broadcast, BEACON_PORT))
                    {
                        tracing::debug!(%ip, "couldn't send the LAN beacon: {e}");
                    }
                }
            }
        }
        // Sleeps in short steps, so dropping the announcer doesn't wait out a whole one.
        for _ in 0..20 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(EVERY / 20);
        }
    }
}

/// Each IPv4 network interface but loopback: its address and its broadcast address.
pub fn interfaces() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) if !v4.is_loopback() => {
                Some((v4.ip, v4.broadcast.unwrap_or(Ipv4Addr::BROADCAST)))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beacon_says_who_the_server_is_till_the_announcer_goes() {
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        listener.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let to = listener.local_addr().unwrap();
        let announcer = Announcer::start("Nev's server", "abc", 5150, Targets::Only(vec![to]));
        let mut buf = [0; 2048];
        let (n, _) = listener.recv_from(&mut buf).unwrap();
        let beacon = Beacon::read(&buf[..n]).unwrap();
        assert_eq!(beacon.name, "Nev's server");
        assert_eq!(beacon.port, 5150);
        assert_eq!(beacon.hash, "abc");

        drop(announcer);
        listener
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        while listener.recv_from(&mut buf).is_ok() {}
        listener.set_read_timeout(Some(EVERY + EVERY / 2)).unwrap();
        assert!(listener.recv_from(&mut buf).is_err(), "beacons kept coming");
    }

    #[test]
    fn host_names_are_letters_digits_and_dashes() {
        let name = host_name();
        assert!(!name.is_empty());
        assert!(
            name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{name}"
        );
    }
}
