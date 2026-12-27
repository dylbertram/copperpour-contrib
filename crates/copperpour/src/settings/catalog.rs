//! Downloads and removes the JLCPCB parts catalog, only when the user asks.

use super::{Session, SettingsResult, file_error};
use crate::config::Config;
use axum::{Json, extract::State, http::StatusCode};
use copperpour_core::{CatalogInstall, default_jlcpcb_db_path, install_jlcpcb_catalog};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::Ordering},
};
use tokio::task::JoinHandle;

/// What a download takes at its peak, measured at 1.46 GB: the feed's archive, its
/// database and the finished catalog exist at the same time.
const SPACE_NEEDED: u64 = 1_500_000_000;

/// The session's download, running or finished.
#[derive(Default)]
pub(super) struct Download(Mutex<Option<Running>>);

struct Running {
    install: Arc<CatalogInstall>,
    outcome: Arc<Mutex<Option<Result<(), String>>>>,
    task: JoinHandle<()>,
}

impl Running {
    fn active(&self) -> bool {
        self.outcome.lock().unwrap().is_none() && !self.install.canceled.load(Ordering::Relaxed)
    }
}

impl Download {
    /// Ends the waiting for the network at once. A catalog that is already being built is
    /// dropped at its next step, and either way its temporary folder goes with it.
    pub(super) fn stop(&self) {
        if let Some(running) = &*self.0.lock().unwrap()
            && running.active()
        {
            running.install.canceled.store(true, Ordering::Relaxed);
            running.task.abort();
        }
    }
}

/// The file that Copperpour uses with the saved settings.
pub(super) fn path(config: &Config) -> Option<PathBuf> {
    config
        .jlcpcb_db_path
        .clone()
        .filter(|path| !path.to_string_lossy().trim().is_empty())
        .or_else(default_jlcpcb_db_path)
}

fn conflict(message: &str) -> super::SettingsError {
    (StatusCode::CONFLICT, message.to_owned())
}

pub(super) async fn start(State(session): State<Session>) -> SettingsResult<StatusCode> {
    let config = super::load_config(&session.path).map_err(file_error)?;
    let path = path(&config)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| conflict("Enter the full path of the catalog file first."))?;
    let mut download = session.catalog.0.lock().unwrap();
    if download.as_ref().is_some_and(Running::active) {
        return Ok(StatusCode::NO_CONTENT);
    }
    if path.exists() {
        return Err(conflict(
            "A file already exists at this location. Reload the page.",
        ));
    }
    // The folder may not exist yet.
    let free = path
        .ancestors()
        .find(|dir| dir.is_dir())
        .and_then(|dir| fs4::available_space(dir).ok());
    if let Some(free) = free.filter(|free| *free < SPACE_NEEDED) {
        return Err(conflict(&format!(
            "Not enough free space. Preparing the catalog needs 1.5 GB; {:.1} GB is free.",
            free as f64 / 1e9
        )));
    }
    let install = Arc::new(CatalogInstall::default());
    let outcome = Arc::new(Mutex::new(None));
    let task = tokio::spawn({
        let (install, outcome) = (install.clone(), outcome.clone());
        async move {
            let result = install_jlcpcb_catalog(&path, install).await;
            let result = result.map(|_| ()).map_err(|error| error.to_string());
            *outcome.lock().unwrap() = Some(result);
        }
    });
    *download = Some(Running {
        install,
        outcome,
        task,
    });
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn progress(State(session): State<Session>) -> Json<Value> {
    let download = session.catalog.0.lock().unwrap();
    let Some(running) = &*download else {
        return Json(json!({"state": "none"}));
    };
    let state = match &*running.outcome.lock().unwrap() {
        Some(Ok(())) => "done",
        _ if running.install.canceled.load(Ordering::Relaxed) => "canceled",
        Some(Err(reason)) => return Json(json!({"state": "failed", "reason": reason})),
        None if running.install.preparing.load(Ordering::Relaxed) => "preparing",
        None => "downloading",
    };
    let bytes = running.install.downloaded_bytes.load(Ordering::Relaxed);
    Json(json!({"state": state, "bytes": bytes}))
}

pub(super) async fn cancel(State(session): State<Session>) -> StatusCode {
    session.catalog.stop();
    StatusCode::NO_CONTENT
}

/// Deletes the catalog at Copperpour's own location, never a file that the user chose.
pub(super) async fn remove(State(session): State<Session>) -> SettingsResult<StatusCode> {
    let config = super::load_config(&session.path).map_err(file_error)?;
    let path = path(&config)
        .filter(|path| is_default(path))
        .ok_or_else(|| conflict("Copperpour removes only the catalog at its default location."))?;
    fs::remove_file(&path).map_err(|error| {
        file_error(format!(
            "Could not remove the catalog. Close your AI client and try again. ({error})"
        ))
    })?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn is_default(path: &Path) -> bool {
    default_jlcpcb_db_path().is_some_and(|default| default == path)
}
