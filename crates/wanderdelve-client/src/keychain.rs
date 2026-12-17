//! Remembered logins, one per server, kept in the OS's keychain: Keychain Services on macOS, the
//! Credential Manager on Windows, the Secret Service elsewhere. Android's isn't used yet, so logins
//! there last only while the app runs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};

/// The service every login is kept under.
const SERVICE: &str = "WanderDelve";

/// A login remembered for a server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Remembered {
    pub name: String,
    pub password: String,
}

/// Where logins are remembered.
pub trait Keychain: Send + Sync {
    /// The login remembered for the server at `server`.
    fn get(&self, server: &str) -> Option<Remembered>;
    /// Remembers `login` for the server at `server`, over any there was.
    fn set(&self, server: &str, login: &Remembered) -> Result<(), String>;
    /// Forgets the login for the server at `server`, if there is one.
    fn forget(&self, server: &str);
}

/// Logins remembered only while the app runs, for tests and for machines with no keychain.
#[derive(Debug, Default)]
pub struct InMemory(Mutex<HashMap<String, Remembered>>);

impl Keychain for InMemory {
    fn get(&self, server: &str) -> Option<Remembered> {
        self.0.lock().unwrap().get(server).cloned()
    }

    fn set(&self, server: &str, login: &Remembered) -> Result<(), String> {
        self.0.lock().unwrap().insert(server.into(), login.clone());
        Ok(())
    }

    fn forget(&self, server: &str) {
        self.0.lock().unwrap().remove(server);
    }
}

/// The OS's keychain.
pub struct Os;

impl Os {
    /// The OS's keychain, if it has one that works, or logins kept only while the app runs.
    pub fn or_in_memory() -> Arc<dyn Keychain> {
        match store() {
            Ok(()) => Arc::new(Os),
            Err(why) => {
                tracing::warn!("logins won't be remembered: there's no keychain to keep them in ({why})");
                Arc::new(InMemory::default())
            }
        }
    }
}

/// Sets the OS's keychain up as where entries go, once.
fn store() -> Result<(), String> {
    static STORE: OnceLock<Result<(), String>> = OnceLock::new();
    STORE
        .get_or_init(|| {
            #[cfg(target_os = "macos")]
            let store = apple_native_keyring_store::keychain::Store::new();
            #[cfg(target_os = "windows")]
            let store = windows_native_keyring_store::Store::new();
            #[cfg(target_os = "android")]
            let store: Result<Arc<keyring_core::CredentialStore>, _> = Err("Android's isn't used yet");
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
            let store = zbus_secret_service_keyring_store::Store::new();
            keyring_core::set_default_store(store.map_err(|e| e.to_string())?);
            Ok(())
        })
        .clone()
}

fn entry(server: &str) -> Option<keyring_core::Entry> {
    keyring_core::Entry::new(SERVICE, server)
        .map_err(|e| tracing::warn!("couldn't reach the keychain: {e}"))
        .ok()
}

impl Keychain for Os {
    fn get(&self, server: &str) -> Option<Remembered> {
        let secret = entry(server)?.get_password().ok()?;
        serde_json::from_str(&secret).ok()
    }

    fn set(&self, server: &str, login: &Remembered) -> Result<(), String> {
        let secret = serde_json::to_string(login).map_err(|e| e.to_string())?;
        entry(server)
            .ok_or("couldn't reach the keychain")?
            .set_password(&secret)
            .map_err(|e| format!("couldn't keep the login: {e}"))
    }

    fn forget(&self, server: &str) {
        if let Some(entry) = entry(server)
            && let Err(e) = entry.delete_credential()
            && !matches!(e, keyring_core::Error::NoEntry)
        {
            tracing::warn!("couldn't forget the login for {server}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins_are_remembered_by_server_and_forgotten() {
        let keychain = InMemory::default();
        assert_eq!(keychain.get("a:1"), None);
        let nev = Remembered {
            name: "Nev".into(),
            password: "secret1".into(),
        };
        keychain.set("a:1", &nev).unwrap();
        assert_eq!(keychain.get("a:1"), Some(nev));
        assert_eq!(keychain.get("b:2"), None);
        keychain.forget("a:1");
        assert_eq!(keychain.get("a:1"), None);
    }

    #[test]
    #[ignore = "uses this machine's own keychain, which may ask first; run by hand"]
    fn the_os_keychain_remembers_and_forgets() {
        let keychain = Os::or_in_memory();
        let server = "wanderdelve-test.invalid:1";
        let nev = Remembered {
            name: "Nev".into(),
            password: "secret1".into(),
        };
        keychain.set(server, &nev).unwrap();
        assert_eq!(keychain.get(server), Some(nev));
        keychain.forget(server);
        assert_eq!(keychain.get(server), None);
    }
}
