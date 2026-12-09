//! Finding servers on the local network: by mDNS and DNS-SD, and by a UDP broadcast beacon for
//! networks that filter multicast.

use serde::{Deserialize, Serialize};

/// The DNS-SD service a server registers.
pub const SERVICE: &str = "_wanderdelve._tcp.local.";

/// The UDP port beacons go to.
pub const BEACON_PORT: u16 = 47624;

/// What a server's beacon says: who it is, and the port it plays on. Its address is where the
/// beacon came from.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Beacon {
    /// Marks the datagram as ours, so other traffic on the port is passed over.
    pub game: String,
    pub name: String,
    pub port: u16,
    /// The hash of the world it runs.
    pub hash: String,
    pub protocol: u32,
}

/// What every beacon's `game` says.
pub const BEACON_GAME: &str = "wanderdelve";

impl Beacon {
    /// The beacon read from a datagram, if it's one of ours.
    pub fn read(bytes: &[u8]) -> Option<Beacon> {
        serde_json::from_slice::<Beacon>(bytes)
            .ok()
            .filter(|b| b.game == BEACON_GAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacons_read_only_our_own() {
        let beacon = Beacon {
            game: BEACON_GAME.into(),
            name: "Nev's".into(),
            port: 5150,
            hash: "abc".into(),
            protocol: 3,
        };
        let bytes = serde_json::to_vec(&beacon).unwrap();
        assert_eq!(Beacon::read(&bytes), Some(beacon));
        assert_eq!(
            Beacon::read(br#"{"game":"other","name":"x","port":1,"hash":"","protocol":1}"#),
            None
        );
        assert_eq!(Beacon::read(b"noise"), None);
    }
}
