//! Tauri-Kommandos der Dienstplanfreigabe (Phase 7 / Schritt 5).
//! Dünne Hülle um `release.rs`; Schreibzugriffe laufen in eigenen
//! Sofort-Transaktionen auf einer eigenen Verbindung.
//!
//! Freigeben und Zurückziehen sind **nur für den Objektleiter** erlaubt. Die
//! Identität stammt aus der Backend-Sitzung, nicht mehr aus einem frei
//! eingegebenen Namen.

use super::release::{self, MonthReleases, ReleaseCheck, ReleaseOutcome};
use crate::database::open_connection;
use crate::security::access::Capability;
use crate::security::auth::AuthState;
use crate::security::guard;
use crate::security::test_mode::refuse_release_in_test_mode;
use tauri::{AppHandle, State};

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
    auth: State<'_, AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<MonthReleases, String> {
    let _actor = guard(&auth, Capability::Plan)?;
    blocking(move || release::month_releases(&open_connection(&app)?, year, month)).await
}

#[tauri::command]
pub async fn check_draft_release_command(
    auth: State<'_, AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<ReleaseCheck, String> {
    let _actor = guard(&auth, Capability::Plan)?;
    blocking(move || release::check_draft(&open_connection(&app)?, &draft_id)).await
}

#[tauri::command]
pub async fn approve_draft_release_command(
    auth: State<'_, AuthState>,
    app: AppHandle,
    draft_id: String,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    let actor = guard(&auth, Capability::Release)?;
    refuse_release_in_test_mode(&actor)?;
    blocking(move || {
        release::approve_draft(&mut open_connection(&app)?, &draft_id, &actor, confirmed)
    })
    .await
}

#[tauri::command]
pub async fn check_plan_release_command(
    auth: State<'_, AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<ReleaseCheck, String> {
    let _actor = guard(&auth, Capability::Plan)?;
    blocking(move || release::check_current_plan(&open_connection(&app)?, year, month)).await
}

#[tauri::command]
pub async fn approve_plan_release_command(
    auth: State<'_, AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    let actor = guard(&auth, Capability::Release)?;
    refuse_release_in_test_mode(&actor)?;
    blocking(move || {
        release::approve_current_plan(&mut open_connection(&app)?, year, month, &actor, confirmed)
    })
    .await
}

#[tauri::command]
pub async fn withdraw_release_command(
    auth: State<'_, AuthState>,
    app: AppHandle,
    release_id: String,
    reason: String,
    confirmed: bool,
) -> Result<MonthReleases, String> {
    let actor = guard(&auth, Capability::Release)?;
    refuse_release_in_test_mode(&actor)?;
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
