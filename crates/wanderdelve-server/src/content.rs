//! `GET /content/{hash}`: the world a server runs, as a zip, for players who haven't got it. The
//! server packs it once, on a thread of its own as it starts, and hands it out while that's on.

use std::io::Write;
use std::sync::{Arc, OnceLock};

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use wanderdelve_world::World;
use wanderdelve_world::files::Files;
use zip::write::SimpleFileOptions;

use crate::AppState;

/// The world, packed as a zip, once it is.
#[derive(Clone, Debug, Default)]
pub struct Content(Arc<OnceLock<Result<Arc<Vec<u8>>, String>>>);

impl Content {
    /// Packs `world` on a thread of its own.
    pub fn pack(world: Arc<World>) -> Content {
        let content = Content::default();
        let packed = content.0.clone();
        let started = std::thread::Builder::new().name("content".into()).spawn(move || {
            let zip = zip_of(&world.files);
            if let Err(e) = &zip {
                tracing::warn!("couldn't pack the world to hand out: {e}");
            }
            let _ = packed.set(zip.map(Arc::new));
        });
        if let Err(e) = started {
            let _ = content
                .0
                .set(Err(format!("couldn't start packing the world: {e}")));
        }
        content
    }

    /// The zip's size, once it's packed.
    pub fn size(&self) -> Option<u64> {
        match self.0.get() {
            Some(Ok(zip)) => Some(zip.len() as u64),
            _ => None,
        }
    }

    /// The zip, once it's packed.
    pub fn zip(&self) -> Option<Result<Arc<Vec<u8>>, String>> {
        self.0.get().cloned()
    }
}

/// A zip of every file of the world, by its path in the world.
pub fn zip_of(files: &Files) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for path in files.all().map_err(|e| e.to_string())? {
        let bytes = files.read(&path).map_err(|e| e.to_string())?.unwrap_or_default();
        zip.start_file(path.as_str(), options)
            .map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

pub async fn route(State(state): State<AppState>, Path(hash): Path<String>) -> Response {
    if !state.about.packages.is_empty() {
        return release(&state.about, &hash).await;
    }
    let Some(content) = &state.content else {
        return (StatusCode::NOT_FOUND, "this server doesn't hand out what it runs").into_response();
    };
    if hash != state.about.world_hash {
        return (StatusCode::NOT_FOUND, "this server doesn't run that").into_response();
    }
    match content.zip() {
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            "still packing it: try again in a moment",
        )
            .into_response(),
        Some(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
        Some(Ok(zip)) => ([(header::CONTENT_TYPE, "application/zip")], zip.as_ref().clone()).into_response(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zip_holds_the_same_world() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("world.json"), "{}").unwrap();
        std::fs::create_dir_all(dir.path().join("places")).unwrap();
        std::fs::write(dir.path().join("places/a.json"), "[1]").unwrap();
        let files = Files::open(dir.path()).unwrap();
        let zip = zip_of(&files).unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let path = elsewhere.path().join("world.zip");
        std::fs::write(&path, zip).unwrap();
        assert_eq!(Files::open(&path).unwrap().hash().unwrap(), files.hash().unwrap());
    }
}
