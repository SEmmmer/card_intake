use crate::AppState;
pub mod editor;
use card_intake_core::profiles::{
    self, emulator,
    library::{self, Cached, Confirmation, View},
    restore,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

fn source_for(state: &AppState, key: &Path, digest: &str) -> Result<Option<PathBuf>, String> {
    let ledger = state.ledger.lock().map_err(|e| e.to_string())?;
    restore::recorded_source(
        &state.local_data.join("profile"),
        key,
        digest,
        &ledger.imports,
    )
}

#[tauri::command]
pub async fn compare_current_profiles(
    state: State<'_, AppState>,
    key: PathBuf,
    before: PathBuf,
    digest: String,
    section: usize,
) -> Result<library::Difference, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || {
        library::compare(&root, &key, &before, &digest, section)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn current_profiles(state: State<'_, AppState>) -> Result<Vec<Cached>, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || library::list(&root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn read_current_profile(
    app: AppHandle,
    key: PathBuf,
    section: usize,
) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut view = library::read(&state.local_data.join("profile"), &key, section)?;
        match emulator::matching_saved(&state.local_data.join("profile"), &view.digest) {
            Ok(saved) => view.edited_copy = saved,
            Err(e) => {
                let notice = view.notice.get_or_insert_default();
                if !notice.is_empty() {
                    notice.push(' ');
                }
                notice.push_str(&format!("Couldn't verify the saved edit history. {e}"));
                return Ok(view);
            }
        }
        match source_for(&state, &key, &view.digest) {
            Ok(Some(source)) => {
                view.profile.source.clone_from(&source);
                view.card_source = Some(source);
            }
            Ok(None) => {}
            Err(e) => {
                let notice = view.notice.get_or_insert_default();
                if !notice.is_empty() {
                    notice.push(' ');
                }
                notice.push_str(&format!("Couldn't read the original card path. {e}"));
            }
        }
        Ok(view)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn profile_write_targets(app: AppHandle) -> Result<Vec<restore::Target>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _reading = state.imports.reading_card()?;
        let cards = state
            .ledger
            .lock()
            .map_err(|e| e.to_string())?
            .cards
            .clone();
        Ok(restore::targets(&cards))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_card_profiles(
    app: AppHandle,
    card: restore::CardId,
    camera: Option<String>,
    camera_serial: Option<String>,
) -> Result<profiles::LocalSave, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let job = state.begin_copy()?;
        let cards = state
            .ledger
            .lock()
            .map_err(|e| e.to_string())?
            .cards
            .clone();
        profiles::save_from_card(
            &card.root,
            &state.local_data.join("profile"),
            camera.as_deref(),
            camera_serial.as_deref(),
            &job.cancel,
            || {
                restore::check_target(&card, &cards)?;
                state.check_card_is_itself(&card.root)
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn write_current_profile(
    app: AppHandle,
    selection: restore::Selection,
    target: restore::CardId,
) -> Result<restore::Outcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let job = state.begin_copy()?;
        if emulator::matching_saved(&state.local_data.join("profile"), &selection.digest)?.is_some() {
            return Err("Open this saved copy in Emulator and double-click to confirm its destination.".into());
        }
        let source = source_for(&state, &selection.key, &selection.digest)?
            .ok_or("The import record for this version is missing. Import its original card to record the destination.")?;
        let cards = state.ledger.lock().map_err(|e| e.to_string())?.cards.clone();
        let check = || restore::check_target(&target, &cards);
        check()?;
        state.check_card_is_itself(&target.root)?;
        restore::write(&state.local_data.join("profile"), &selection, &source, &target.root, &job.cancel, check)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn confirm_profile_mapping(
    state: State<'_, AppState>,
    confirmation: Confirmation,
) -> Result<(), String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || library::confirm(&root, confirmation))
        .await
        .map_err(|e| e.to_string())?
}
