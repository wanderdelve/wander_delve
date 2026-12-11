//! `GET /content/{hash}`: one of the releases a Game's server runs, for players who haven't got
//! it, handed out as it is.

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::AppState;

pub async fn route(State(state): State<AppState>, Path(hash): Path<String>) -> Response {
    release(&state.about, &hash).await
}

/// One of a Game's packages, its release as it is.
async fn release(about: &crate::status::About, hash: &str) -> Response {
    if !about.downloads {
        return (StatusCode::NOT_FOUND, "this server doesn't hand out what it runs").into_response();
    }
    let Some(served) = about.packages.iter().find(|p| p.hash == hash) else {
        return (StatusCode::NOT_FOUND, "this server doesn't run that").into_response();
    };
    let path = served.path.clone();
    match tokio::task::spawn_blocking(move || std::fs::read(path)).await {
        Ok(Ok(bytes)) => ([(header::CONTENT_TYPE, "application/zip")], bytes).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
