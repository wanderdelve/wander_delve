//! A character's own keys (`/characters/{id}/keys`): `GET` gives them, and `PUT` keeps them.
//! With `own` false the character plays with its player's keys, and has its own still. Only its
//! player may.

use axum::Json;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use wanderdelve_protocol::create::CharacterKeys;

use crate::AppState;
use crate::create::ListQuery;

/// The most actions a character may keep keys for, and the longest an action's id or key may be.
pub const MAX_KEYS: usize = 200;
pub const MAX_KEY_TEXT: usize = 64;

pub async fn get(
    state: AppState,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<ListQuery>,
) -> Result<Json<CharacterKeys>, (StatusCode, String)> {
    let player = crate::create::player(&state, &headers, &q.player).await?;
    state
        .saver
        .keys(&player, id, None)
        .await
        .map(Json)
        .map_err(not_found)
}

pub async fn put(
    state: AppState,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<ListQuery>,
    Json(keys): Json<CharacterKeys>,
) -> Result<Json<CharacterKeys>, (StatusCode, String)> {
    let player = crate::create::player(&state, &headers, &q.player).await?;
    check(&keys).map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;
    state
        .saver
        .keys(&player, id, Some(keys))
        .await
        .map(Json)
        .map_err(not_found)
}

/// Why the server won't keep these keys, if it won't.
pub fn check(keys: &CharacterKeys) -> Result<(), String> {
    let Some(keys) = &keys.keys else {
        return Ok(());
    };
    if keys.len() > MAX_KEYS {
        return Err(format!("a character keeps keys for {MAX_KEYS} actions at most"));
    }
    if keys
        .iter()
        .any(|(action, combo)| action.is_empty() || action.len() > MAX_KEY_TEXT || combo.len() > MAX_KEY_TEXT)
    {
        return Err("those keys don't read".into());
    }
    Ok(())
}

fn not_found(e: String) -> (StatusCode, String) {
    (StatusCode::NOT_FOUND, e)
}
