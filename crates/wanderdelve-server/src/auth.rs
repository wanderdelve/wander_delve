//! Logins: checking a player's name and password against the save file, as the server's mode
//! says, and the host's settings and invites. Passwords are kept as argon2id hashes.

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::http::HeaderMap;
use base64::Engine;
use wanderdelve_protocol::login::{Credentials, Mode, SHARED_HEADER};
use wanderdelve_saves::Saves;

/// The setting that says how players log in.
pub const MODE: &str = "login";
/// The setting that keeps the hash of the host's shared password.
pub const SHARED: &str = "shared_password";
/// The shortest password a player may set.
pub const MIN_PASSWORD: usize = 6;

/// How players log in to the server this save file is for.
pub fn mode(saves: &Saves) -> Result<Mode, String> {
    let set = saves.setting(MODE).map_err(|e| e.to_string())?;
    Ok(set.as_deref().and_then(Mode::parse).unwrap_or_default())
}

/// Sets how players log in, with the host's shared password for an open server.
pub fn set_mode(saves: &Saves, mode: Mode, shared: Option<&str>) -> Result<(), String> {
    if mode == Mode::Open {
        let shared = shared.unwrap_or_default();
        if shared.chars().count() < MIN_PASSWORD {
            return Err(format!(
                "an open server needs a shared password of {MIN_PASSWORD} letters or more"
            ));
        }
        saves
            .set_setting(SHARED, Some(&hash(shared)?))
            .map_err(|e| e.to_string())?;
    }
    if mode != Mode::Trusted {
        // Those who never set a password can't be told from anyone else now: the host gives
        // them one (see `set_password`).
        lock_players(saves)?;
    }
    saves
        .set_setting(MODE, Some(mode.as_str()))
        .map_err(|e| e.to_string())
}

/// Gives the player `name` a password, as the host does for one locked out, adding them if
/// they're new.
pub fn set_password(saves: &Saves, name: &str, password: &str) -> Result<i64, String> {
    crate::create::check_name(name.trim())?;
    long_enough(password)?;
    saves
        .set_password(name, &hash(password)?)
        .map_err(|e| e.to_string())
}

fn long_enough(password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!("choose a password of {MIN_PASSWORD} letters or more"));
    }
    Ok(())
}

/// Makes an invite for the host to hand a friend: a code the friend joins with, which is their
/// password from then on. Gives the code.
pub fn invite(saves: &Saves, made_at: &str) -> Result<String, String> {
    let code = code()?;
    saves
        .add_invite(&hash(&code)?, made_at)
        .map_err(|e| e.to_string())?;
    Ok(code)
}

/// An invite to hand a friend: where the server is, the code to join with, and the fingerprint of
/// the server's certificate, so their app knows it's the one.
pub fn invite_link(address: &str, code: &str, fingerprint: &str) -> String {
    format!("wanderdelve://{address}/invite/{code}?fingerprint={fingerprint}")
}

/// Checks a login, and on a first join claims the name as the mode allows. Gives the player's id.
pub fn log_in(saves: &Saves, who: &Credentials) -> Result<i64, String> {
    let name = who.name.trim();
    crate::create::check_name(name)?;
    let mode = mode(saves)?;
    let known = saves.player(name).map_err(|e| e.to_string())?;
    if let Some((id, _)) = &known {
        match saves.barred(*id).map_err(|e| e.to_string())? {
            Some(wanderdelve_saves::Barred::Deleted) => {
                return Err(format!("{name} has been removed from this Game"));
            }
            Some(wanderdelve_saves::Barred::Banned) => return Err(format!("{name} is banned here")),
            None => {}
        }
    }
    match (mode, known) {
        (_, Some((id, Some(hash)))) => {
            if verify(&who.password, &hash) {
                Ok(id)
            } else if who.password.is_empty() {
                Err(format!("{name} has a password: log in with it"))
            } else {
                Err(format!("that's not {name}'s password"))
            }
        }
        // On a trusted server a name alone will do, till its player sets a password by giving
        // one; then it takes that password.
        (Mode::Trusted, known) => {
            if who.password.is_empty() {
                return match known {
                    Some((id, _)) => Ok(id),
                    None => saves.add_player(name).map_err(|e| e.to_string()),
                };
            }
            long_enough(&who.password)?;
            saves
                .set_password(name, &hash(&who.password)?)
                .map_err(|e| e.to_string())
        }
        (Mode::Open, _) => {
            let shared = saves.setting(SHARED).map_err(|e| e.to_string())?;
            if !shared.is_some_and(|shared| verify(&who.shared, &shared)) {
                return Err(format!("{name} is new here: give the server's password too"));
            }
            long_enough(&who.password)?;
            saves
                .set_password(name, &hash(&who.password)?)
                .map_err(|e| e.to_string())
        }
        (Mode::Invite, _) => {
            let invites = saves.open_invites().map_err(|e| e.to_string())?;
            let Some((invite, code)) = invites.into_iter().find(|(_, code)| verify(&who.password, code))
            else {
                return Err(format!(
                    "{name} isn't known here: join with your invite's code as your password"
                ));
            };
            let id = saves.set_password(name, &code).map_err(|e| e.to_string())?;
            if !saves.claim_invite(invite, id).map_err(|e| e.to_string())? {
                return Err("that invite's been used".into());
            }
            Ok(id)
        }
    }
}

/// Why an admin login was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminRefused {
    /// The name and password aren't a player's. It says the same whoever's asked about, so it
    /// doesn't tell who plays here.
    Wrong,
    /// They're a player's, who isn't an admin, or is deleted or banned. Only one who knows the
    /// password hears it.
    NotAdmin(String),
    /// The save file couldn't be read.
    Failed(String),
}

impl std::fmt::Display for AdminRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdminRefused::Wrong => f.write_str("that isn't an admin's name and password"),
            AdminRefused::NotAdmin(why) | AdminRefused::Failed(why) => f.write_str(why),
        }
    }
}

/// Checks an admin's login: the name of a player who's an admin of the Game, with their password,
/// whatever the server's mode, never claiming a name. A deleted or banned admin can't log in.
/// Gives the player's id.
pub fn admin_log_in(saves: &Saves, who: &Credentials) -> Result<i64, AdminRefused> {
    let failed = |e: wanderdelve_saves::Error| AdminRefused::Failed(e.to_string());
    let name = who.name.trim();
    let Some((id, Some(hash))) = saves.player(name).map_err(failed)? else {
        // As long as a real check takes, so the time taken doesn't tell who's a player.
        verify(&who.password, unknowable());
        return Err(AdminRefused::Wrong);
    };
    if !verify(&who.password, &hash) {
        return Err(AdminRefused::Wrong);
    }
    if saves.barred(id).map_err(failed)?.is_some() {
        return Err(AdminRefused::NotAdmin(format!("{name} can't log in here")));
    }
    if !saves.is_admin(id).map_err(failed)? {
        return Err(AdminRefused::NotAdmin(format!(
            "{name} isn't an admin of this Game"
        )));
    }
    Ok(id)
}

/// A hash no password matches, made once.
fn unknowable() -> &'static str {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| code().and_then(|c| hash(&c)).unwrap_or_default())
}

/// The login a request carries: its basic auth, and the shared password header.
pub fn credentials(headers: &HeaderMap) -> Option<Credentials> {
    let basic = headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Basic ")?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(basic.trim())
        .ok()?;
    let (name, password) = std::str::from_utf8(&decoded).ok()?.split_once(':')?;
    let shared = headers
        .get(SHARED_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    Some(Credentials {
        name: name.into(),
        password: password.into(),
        shared: shared.into(),
    })
}

/// Makes the player `name` an admin of the Game, adding them if they're new, and gives
/// `password` to them if it's given. One who still has no password gets one made up, which it
/// gives back for the host to pass on, since an admin always logs in with a password.
pub fn make_admin(saves: &Saves, name: &str, password: Option<&str>) -> Result<Option<String>, String> {
    let name = name.trim();
    let known = saves.player(name).map_err(|e| e.to_string())?;
    let (id, made_up) = match (password, known) {
        (Some(password), _) => (set_password(saves, name, password)?, None),
        (None, Some((id, Some(_)))) => (id, None),
        (None, _) => {
            let made_up = passphrase()?;
            (set_password(saves, name, &made_up)?, Some(made_up))
        }
    };
    saves.set_admin(id, true).map_err(|e| e.to_string())?;
    Ok(made_up)
}

/// Keeps the players already in `saves` for whoever plays in it here: each with no password gets
/// one nobody knows, so no one can claim their name over the network.
pub fn lock_players(saves: &Saves) -> Result<usize, String> {
    let unknowable = hash(&code()?)?;
    saves.lock_passwordless(&unknowable).map_err(|e| e.to_string())
}

/// A password for a host to share: 8 letters, in groups of 4, from an alphabet with nothing to
/// mistake for anything else.
pub fn passphrase() -> Result<String, String> {
    Ok(code()?.chars().take(9).collect())
}

fn hash(secret: &str) -> Result<String, String> {
    Argon2::default()
        .hash_password(secret.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| format!("couldn't keep the password: {e}"))
}

fn verify(secret: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(secret.as_bytes(), &hash)
            .is_ok()
    })
}

/// A new invite's code: 16 letters, in groups of 4, from an alphabet with nothing to mistake for
/// anything else.
fn code() -> Result<String, String> {
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("couldn't make a code: {e}"))?;
    let letters: Vec<char> = bytes
        .iter()
        .map(|b| LETTERS[usize::from(*b) % LETTERS.len()] as char)
        .collect();
    Ok(letters
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(name: &str, password: &str, shared: &str) -> Credentials {
        Credentials {
            name: name.into(),
            password: password.into(),
            shared: shared.into(),
        }
    }

    #[test]
    fn a_trusted_server_takes_a_name_alone_till_its_player_sets_a_password() {
        let saves = Saves::in_memory().unwrap();
        let id = log_in(&saves, &who("Nev", "", "")).unwrap();
        assert_eq!(log_in(&saves, &who("nev", "", "")).unwrap(), id);
        assert_eq!(log_in(&saves, &who(" ", "", "")).unwrap_err(), "give your name");
        assert!(log_in(&saves, &who("Nev", "short", "")).is_err());

        assert_eq!(log_in(&saves, &who("Nev", "secret1", "")).unwrap(), id);
        assert_eq!(
            log_in(&saves, &who("Nev", "", "")).unwrap_err(),
            "Nev has a password: log in with it"
        );
        assert_eq!(
            log_in(&saves, &who("Nev", "secret2", "")).unwrap_err(),
            "that's not Nev's password"
        );
        assert_eq!(log_in(&saves, &who("Nev", "secret1", "")).unwrap(), id);
    }

    #[test]
    fn an_open_server_takes_newcomers_with_its_password_then_their_own() {
        let saves = Saves::in_memory().unwrap();
        assert!(set_mode(&saves, Mode::Open, Some("short")).is_err());
        set_mode(&saves, Mode::Open, Some("letmein")).unwrap();
        assert_eq!(mode(&saves).unwrap(), Mode::Open);

        assert_eq!(
            log_in(&saves, &who("Nev", "secret1", "wrong")).unwrap_err(),
            "Nev is new here: give the server's password too"
        );
        assert_eq!(
            log_in(&saves, &who("Nev", "short", "letmein")).unwrap_err(),
            "choose a password of 6 letters or more"
        );
        let id = log_in(&saves, &who("Nev", "secret1", "letmein")).unwrap();
        assert_eq!(log_in(&saves, &who("NEV", "secret1", "")).unwrap(), id);
        assert_eq!(
            log_in(&saves, &who("Nev", "secret2", "letmein")).unwrap_err(),
            "that's not Nev's password"
        );
    }

    #[test]
    fn an_invite_goes_to_the_first_to_join_with_it() {
        let saves = Saves::in_memory().unwrap();
        set_mode(&saves, Mode::Invite, None).unwrap();
        let code = invite(&saves, "2026-12-09").unwrap();
        assert_eq!(code.len(), 19);

        assert!(log_in(&saves, &who("Bob", "guess", "")).is_err());
        let id = log_in(&saves, &who("Bob", &code, "")).unwrap();
        assert_eq!(log_in(&saves, &who("bob", &code, "")).unwrap(), id);
        assert_eq!(
            log_in(&saves, &who("Eve", &code, "")).unwrap_err(),
            "Eve isn't known here: join with your invite's code as your password"
        );
    }

    #[test]
    fn switching_from_trusted_locks_those_without_a_password_till_the_host_gives_one() {
        let saves = Saves::in_memory().unwrap();
        let ada = log_in(&saves, &who("Ada", "secret1", "")).unwrap();
        let nev = log_in(&saves, &who("Nev", "", "")).unwrap();
        set_mode(&saves, Mode::Open, Some("letmein")).unwrap();
        assert_eq!(log_in(&saves, &who("Ada", "secret1", "")).unwrap(), ada);
        assert!(log_in(&saves, &who("Nev", "", "letmein")).is_err());
        assert!(log_in(&saves, &who("Nev", "secret1", "letmein")).is_err());
        assert!(set_password(&saves, "Nev", "short").is_err());
        assert_eq!(set_password(&saves, "Nev", "given1").unwrap(), nev);
        assert_eq!(log_in(&saves, &who("Nev", "given1", "")).unwrap(), nev);
    }

    #[test]
    fn locked_players_cant_be_claimed_by_name() {
        let saves = Saves::in_memory().unwrap();
        log_in(&saves, &who("Nev", "", "")).unwrap();
        assert_eq!(lock_players(&saves).unwrap(), 1);
        set_mode(&saves, Mode::Open, Some("letmein")).unwrap();
        assert!(log_in(&saves, &who("Nev", "secret1", "letmein")).is_err());
        assert!(log_in(&saves, &who("Sam", "secret1", "letmein")).is_ok());
        let phrase = passphrase().unwrap();
        assert_eq!(phrase.len(), 9);
        assert_eq!(phrase.chars().nth(4), Some('-'));
    }

    #[test]
    fn deleted_and_banned_players_cant_log_in() {
        let saves = Saves::in_memory().unwrap();
        let id = log_in(&saves, &who("Ada", "", "")).unwrap();
        saves.set_player_banned(id, Some("now")).unwrap();
        assert!(
            log_in(&saves, &who("ada", "", ""))
                .unwrap_err()
                .contains("banned")
        );
        saves.set_player_banned(id, None).unwrap();
        saves.set_player_deleted(id, Some("now")).unwrap();
        assert!(
            log_in(&saves, &who("Ada", "", ""))
                .unwrap_err()
                .contains("removed")
        );
        saves.set_player_deleted(id, None).unwrap();
        assert_eq!(log_in(&saves, &who("Ada", "", "")).unwrap(), id);
    }

    #[test]
    fn an_admin_logs_in_with_a_password_on_any_server() {
        let saves = Saves::in_memory().unwrap();
        let refused = AdminRefused::Wrong;
        assert_eq!(
            admin_log_in(&saves, &who("Nev", "secret1", "")).unwrap_err(),
            refused
        );
        assert!(saves.player("Nev").unwrap().is_none(), "no name's claimed");

        let nev = saves.add_player("Nev").unwrap();
        saves.set_admin(nev, true).unwrap();
        assert_eq!(
            admin_log_in(&saves, &who("Nev", "", "")).unwrap_err(),
            refused,
            "a trusted server's name alone won't do"
        );
        make_admin(&saves, "Nev", Some("secret1")).unwrap();
        assert_eq!(admin_log_in(&saves, &who("nev", "secret1", "")).unwrap(), nev);
        assert_eq!(
            admin_log_in(&saves, &who("Nev", "secret2", "")).unwrap_err(),
            refused
        );

        set_password(&saves, "Ada", "secret3").unwrap();
        assert_eq!(
            admin_log_in(&saves, &who("Ada", "secret3", "")).unwrap_err(),
            AdminRefused::NotAdmin("Ada isn't an admin of this Game".into()),
            "a player who isn't an admin, told so as they know their password"
        );
        saves.set_player_banned(nev, Some("now")).unwrap();
        assert_eq!(
            admin_log_in(&saves, &who("Nev", "secret1", "")).unwrap_err(),
            AdminRefused::NotAdmin("Nev can't log in here".into())
        );
    }

    #[test]
    fn a_request_carries_its_login() {
        let mut headers = HeaderMap::new();
        assert_eq!(credentials(&headers), None);
        let basic = base64::engine::general_purpose::STANDARD.encode("Nev:pa:ss");
        headers.insert("authorization", format!("Basic {basic}").parse().unwrap());
        headers.insert(SHARED_HEADER, "letmein".parse().unwrap());
        assert_eq!(credentials(&headers), Some(who("Nev", "pa:ss", "letmein")));
    }
}
