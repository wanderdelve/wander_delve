//! A player's characters (`/characters`): `GET` lists them, and `POST` makes one, the app sending
//! the player's choices and the server checking them against the world. The app never writes a
//! character itself.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use serde::Deserialize;
use wanderdelve_protocol::create::{Created, NewCharacter, Owned};
use wanderdelve_protocol::login::Mode;

use crate::AppState;

/// The longest a player's name may be.
pub const MAX_NAME: usize = 24;

/// Makes a character from a player's choices, if the world offers them, and gives its id.
pub async fn create(state: &AppState, mut new: NewCharacter) -> Result<i64, String> {
    new.player = new.player.trim().to_string();
    check(&state.world, &new)?;
    state.saver.create(new).await
}

/// Why the world won't make a character from these choices, if it won't.
pub fn check(world: &wanderdelve_world::World, new: &NewCharacter) -> Result<(), String> {
    check_name(new.player.trim())?;
    if !world.origins.iter().any(|o| o.origin == new.origin) {
        return Err(format!("this world offers no origin \"{}\"", new.origin));
    }
    if world.classes.is_empty() && new.class.is_empty() {
        return Ok(());
    }
    if world.class(&new.class).is_none() {
        return Err(format!("this world has no class \"{}\"", new.class));
    }
    if !world.allows(&new.origin, &new.class) {
        return Err(format!("that origin can't take \"{}\" here", new.class));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    player: String,
}

/// The player a request is for: the one it logs in as, or on a trusted server, the one it names.
async fn player(state: &AppState, headers: &HeaderMap, named: &str) -> Result<String, (StatusCode, String)> {
    match crate::auth::credentials(headers) {
        Some(who) => {
            let name = who.name.trim().to_string();
            state
                .saver
                .log_in(who)
                .await
                .map(|_| name)
                .map_err(|e| (StatusCode::UNAUTHORIZED, e))
        }
        None if state.about.login == Mode::Trusted => state
            .saver
            .log_in(crate::connection::by_name(named))
            .await
            .map(|_| named.trim().to_string())
            .map_err(|e| (StatusCode::UNAUTHORIZED, e)),
        None => Err((
            StatusCode::UNAUTHORIZED,
            "log in with your name and password".into(),
        )),
    }
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Owned>>, (StatusCode, String)> {
    let player = player(&state, &headers, &q.player).await?;
    state
        .saver
        .characters_of(&player)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// Why a player can't go by this name, if they can't.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("give your name".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("a name is at most {MAX_NAME} letters"));
    }
    if name.chars().any(|c| c.is_control() || c == ':') || name.starts_with('#') {
        return Err("that name has letters a name can't have".into());
    }
    Ok(())
}

pub async fn route(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut new): Json<NewCharacter>,
) -> Json<Created> {
    new.player = match player(&state, &headers, &new.player).await {
        Ok(player) => player,
        Err((_, error)) => return Json(Created { id: 0, error }),
    };
    Json(match create(&state, new).await {
        Ok(id) => Created {
            id,
            error: String::new(),
        },
        Err(error) => Created { id: 0, error },
    })
}
