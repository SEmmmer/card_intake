use crate::AppState;
use card_intake_core::profiles::library::{self, Cached, Confirmation, View};
use std::path::PathBuf;
use tauri::State;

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
    state: State<'_, AppState>,
    key: PathBuf,
    section: usize,
) -> Result<View, String> {
    let root = state.local_data.join("profile");
    tauri::async_runtime::spawn_blocking(move || library::read(&root, &key, section))
        .await
        .map_err(|e| e.to_string())?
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
