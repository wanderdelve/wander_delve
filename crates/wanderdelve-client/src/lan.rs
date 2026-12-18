//! Finding servers on the local network: browsing mDNS and DNS-SD, and listening for the UDP
//! beacons servers broadcast for networks that filter multicast. Either finding a server lists it.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent};
use wanderdelve_protocol::lan::{BEACON_PORT, Beacon, SERVICE};

/// How long a server found only by its beacon stays listed once they stop.
const FORGET: Duration = Duration::from_secs(10);

/// How long the listener waits for a beacon before looking whether it's been dropped.
const POLL: Duration = Duration::from_millis(200);

/// A server found on the local network.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub name: String,
    /// Where to connect, as `host:port`.
    pub addr: String,
    /// The hash of the world it runs.
    pub hash: String,
    pub protocol: u32,
}

#[derive(Default)]
struct Seen {
    /// By address, with when its beacon last came, or none if mDNS lists it.
    servers: BTreeMap<String, (Found, Option<Instant>)>,
    /// mDNS's names for the servers it lists, with their addresses.
    by_mdns: BTreeMap<String, String>,
}

/// Told as the app starts (true) and stops (false) listening to the whole local network, for a
/// phone, whose Wi-Fi passes over what isn't sent to it alone unless it's asked not to.
pub type Ear = Arc<dyn Fn(bool) + Send + Sync>;

/// The network being listened to, till it's dropped.
pub struct Listening(Ear);

impl Listening {
    pub fn with(ear: Ear) -> Listening {
        ear(true);
        Listening(ear)
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        (self.0)(false);
    }
}

/// Looks for servers on the local network till it's dropped.
pub struct Finder {
    seen: Arc<Mutex<Seen>>,
    stop: Arc<AtomicBool>,
    mdns: Option<ServiceDaemon>,
}

impl Finder {
    /// Looks by mDNS and for beacons on the usual port.
    pub fn start() -> Finder {
        Finder::listening(BEACON_PORT, true)
    }

    /// Looks for beacons on `port`, and by mDNS if `mdns` says to.
    pub fn listening(port: u16, mdns: bool) -> Finder {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let stop = Arc::new(AtomicBool::new(false));
        match listen(port) {
            Ok(socket) => {
                let (seen, stop) = (seen.clone(), stop.clone());
                std::thread::spawn(move || hear_beacons(&socket, &seen, &stop));
            }
            Err(e) => tracing::warn!("couldn't listen for servers' beacons on port {port}: {e}"),
        }
        let mdns = if mdns {
            browse(seen.clone())
                .map_err(|e| tracing::warn!("couldn't look for servers by mDNS: {e}"))
                .ok()
        } else {
            None
        };
        Finder { seen, stop, mdns }
    }

    /// The servers found, by name, leaving out those whose beacons have stopped.
    /// Takes what mDNS said, as browsing does.
    #[cfg(test)]
    pub(crate) fn hear(&self, event: ServiceEvent) {
        heard(&mut self.seen.lock().unwrap(), event);
    }

    pub fn found(&self) -> Vec<Found> {
        let mut seen = self.seen.lock().unwrap();
        seen.servers
            .retain(|_, (_, heard)| heard.is_none_or(|at| at.elapsed() < FORGET));
        let mut found: Vec<Found> = seen.servers.values().map(|(f, _)| f.clone()).collect();
        found.sort_by(|a, b| a.name.cmp(&b.name).then(a.addr.cmp(&b.addr)));
        found
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(daemon) = self.mdns.take() {
            let _ = daemon.shutdown();
        }
    }
}

/// A socket on `port` that other apps on this machine can listen on too.
fn listen(port: u16) -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.set_broadcast(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    let socket: UdpSocket = socket.into();
    socket.set_read_timeout(Some(POLL))?;
    Ok(socket)
}

fn hear_beacons(socket: &UdpSocket, seen: &Mutex<Seen>, stop: &AtomicBool) {
    let mut buf = [0; 2048];
    while !stop.load(Ordering::Relaxed) {
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        let Some(beacon) = Beacon::read(&buf[..n]) else {
            continue;
        };
        let addr = format!("{}:{}", from.ip(), beacon.port);
        let found = Found {
            name: beacon.name,
            addr: addr.clone(),
            hash: beacon.hash,
            protocol: beacon.protocol,
        };
        let mut seen = seen.lock().unwrap();
        let by_mdns = seen.servers.get(&addr).is_some_and(|(_, heard)| heard.is_none());
        if !by_mdns {
            seen.servers.insert(addr, (found, Some(Instant::now())));
        }
    }
}

/// Browses mDNS for servers, listing them as they resolve and dropping them as they go.
fn browse(seen: Arc<Mutex<Seen>>) -> Result<ServiceDaemon, mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    let events = daemon.browse(SERVICE)?;
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            heard(&mut seen.lock().unwrap(), event);
        }
    });
    Ok(daemon)
}

/// Lists a server mDNS has resolved, or drops one it says has gone.
fn heard(seen: &mut Seen, event: ServiceEvent) {
    match event {
        ServiceEvent::ServiceResolved(service) => {
            // An IPv4 address, if it has one, since that's what people type.
            let mut ips: Vec<_> = service.get_addresses_v4().into_iter().collect();
            ips.sort();
            let Some(ip) = ips.first() else { return };
            let addr = format!("{ip}:{}", service.get_port());
            let found = Found {
                name: mdns_sd::instance_name_unescaped(service.get_fullname()),
                addr: addr.clone(),
                hash: service.get_property_val_str("hash").unwrap_or_default().into(),
                protocol: service
                    .get_property_val_str("protocol")
                    .and_then(|p| p.parse().ok())
                    .unwrap_or_default(),
            };
            seen.by_mdns
                .insert(service.get_fullname().to_string(), addr.clone());
            seen.servers.insert(addr, (found, None));
        }
        ServiceEvent::ServiceRemoved(_, fullname) => {
            if let Some(addr) = seen.by_mdns.remove(&fullname) {
                seen.servers.remove(&addr);
            }
        }
        _ => {}
    }
}
