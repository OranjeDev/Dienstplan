//! Tauri-Kommandos der Dienstplanfreigabe (Phase 7 / Schritt 5).
//! Dünne Hülle um `release.rs`; Schreibzugriffe laufen in eigenen
//! Sofort-Transaktionen auf einer eigenen Verbindung.

use super::release::{self, MonthReleases, ReleaseCheck, ReleaseOutcome};
use crate::database::open_connection;
use tauri::AppHandle;

async fn blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("Hintergrundaufgabe fehlgeschlagen: {error}"))?
}

#[tauri::command]
pub async fn get_month_releases_command(
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<MonthReleases, String> {
    blocking(move || release::month_releases(&open_connection(&app)?, year, month)).await
}

#[tauri::command]
pub async fn check_draft_release_command(
    app: AppHandle,
    draft_id: String,
) -> Result<ReleaseCheck, String> {
    blocking(move || release::check_draft(&open_connection(&app)?, &draft_id)).await
}

#[tauri::command]
pub async fn approve_draft_release_command(
    app: AppHandle,
    draft_id: String,
    approver: String,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    blocking(move || {
        release::approve_draft(&mut open_connection(&app)?, &draft_id, &approver, confirmed)
    })
    .await
}

#[tauri::command]
pub async fn check_plan_release_command(
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<ReleaseCheck, String> {
    blocking(move || release::check_current_plan(&open_connection(&app)?, year, month)).await
}

#[tauri::command]
pub async fn approve_plan_release_command(
    app: AppHandle,
    year: i32,
    month: u32,
    approver: String,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    blocking(move || {
        release::approve_current_plan(
            &mut open_connection(&app)?,
            year,
            month,
            &approver,
            confirmed,
        )
    })
    .await
}

#[tauri::command]
pub async fn withdraw_release_command(
    app: AppHandle,
    release_id: String,
    actor: String,
    reason: String,
    confirmed: bool,
) -> Result<MonthReleases, String> {
    blocking(move || {
        release::withdraw(
            &mut open_connection(&app)?,
            &release_id,
            &actor,
            &reason,
            confirmed,
        )
    })
    .await
}
