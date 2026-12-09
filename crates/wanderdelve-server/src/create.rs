//! A player's characters (`/characters`): `GET` lists them, and `POST` makes one, the app sending
//! the player's choices and the server checking them against the world. The app never writes a
//! character itself.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use wanderdelve_protocol::create::{Created, NewCharacter, Owned};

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
    let player = new.player.trim();
    if player.is_empty() {
        return Err("give your name".into());
    }
    if player.chars().count() > MAX_NAME {
        return Err(format!("a name is at most {MAX_NAME} letters"));
    }
    if player.chars().any(|c| c.is_control()) || player.starts_with('#') {
        return Err("that name has letters a name can't have".into());
    }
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

pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Owned>>, (StatusCode, String)> {
    state
        .saver
        .characters_of(&q.player)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

pub async fn route(State(state): State<AppState>, Json(new): Json<NewCharacter>) -> Json<Created> {
    Json(match create(&state, new).await {
        Ok(id) => Created {
            id,
            error: String::new(),
        },
        Err(error) => Created { id: 0, error },
    })
}
