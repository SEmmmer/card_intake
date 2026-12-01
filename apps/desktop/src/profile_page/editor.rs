use super::{AppState, source_for};
use card_intake_core::profiles::{
    emulator::{self, Base, Change, Edit, Menu, Revision},
    restore::{self, CardId, Outcome},
};
use serde::Serialize;
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

struct WriteRequest {
    token: Uuid,
    base: Base,
    card: CardId,
    path: PathBuf,
}
#[derive(Default)]
pub struct PendingWrite(Mutex<Option<WriteRequest>>);

#[derive(Serialize)]
pub struct Destination {
    token: Uuid,
    path: PathBuf,
}

#[tauri::command]
pub async fn saved_profile_edits(state: State<'_, AppState>) -> Result<Vec<Revision>, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || emulator::saved_copies(&root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_profile_emulator(state: State<'_, AppState>, base: Base) -> Result<Menu, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || emulator::open(&root, &base))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn preview_profile_edits(
    state: State<'_, AppState>,
    base: Base,
    edits: Vec<Edit>,
) -> Result<Vec<Change>, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || emulator::preview(&root, &base, &edits))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_profile_edits(
    app: AppHandle,
    base: Base,
    edits: Vec<Edit>,
    label: String,
    id: Uuid,
) -> Result<Revision, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let source = if base.version.is_none() {
            source_for(&state, &base.key, &base.digest)?
        } else {
            None
        };
        emulator::save(
            &state.local_data.join("profile"),
            &base,
            &edits,
            &label,
            id,
            source,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn prepare_edited_profile_write(
    app: AppHandle,
    base: Base,
    target: CardId,
) -> Result<Destination, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _reading = state.imports.reading_card()?;
        let cards = state
            .ledger
            .lock()
            .map_err(|e| e.to_string())?
            .cards
            .clone();
        restore::check_target(&target, &cards)?;
        state.check_card_is_itself(&target.root)?;
        let path = emulator::card_path(&state.local_data.join("profile"), &base, &target.root)?;
        let destination = Destination {
            token: Uuid::new_v4(),
            path: target.root.join(&path),
        };
        *app.state::<PendingWrite>()
            .0
            .lock()
            .map_err(|e| e.to_string())? = Some(WriteRequest {
            token: destination.token,
            base,
            card: target,
            path,
        });
        Ok(destination)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn write_edited_profile(app: AppHandle, token: Uuid) -> Result<Outcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pending = app.state::<PendingWrite>();
        let request = pending
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .take_if(|r| r.token == token)
            .ok_or("This confirmation is no longer current. Review the card again.")?;
        let state = app.state::<AppState>();
        let job = state.begin_copy()?;
        let cards = state
            .ledger
            .lock()
            .map_err(|e| e.to_string())?
            .cards
            .clone();
        let check = || restore::check_target(&request.card, &cards);
        check()?;
        state.check_card_is_itself(&request.card.root)?;
        emulator::write(
            &state.local_data.join("profile"),
            &request.base,
            &request.card.root,
            &request.path,
            &job.cancel,
            check,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
