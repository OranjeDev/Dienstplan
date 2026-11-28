//! Tauri-Kommandos der Einstellungsseite (Planungseinstellungen Modell 2).
//! Dünne Hülle um `settings_repository.rs`; jede Änderung liefert die
//! aktualisierte Übersicht zurück.

use super::planning_settings::PlanningSettings;
use super::settings_repository::{
    planning_settings_overview, save_planning_settings, PlanningSettingsOverview,
};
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
pub async fn get_planning_settings_command(
    app: AppHandle,
) -> Result<PlanningSettingsOverview, String> {
    blocking(move || planning_settings_overview(&open_connection(&app)?)).await
}

#[tauri::command]
pub async fn save_planning_settings_command(
    app: AppHandle,
    settings: PlanningSettings,
) -> Result<PlanningSettingsOverview, String> {
    blocking(move || {
        let connection = open_connection(&app)?;
        save_planning_settings(&connection, &settings)?;
        planning_settings_overview(&connection)
    })
    .await
}

/// Setzt alle Planungseinstellungen auf die bisherigen Standardwerte zurück.
#[tauri::command]
pub async fn reset_planning_settings_command(
    app: AppHandle,
) -> Result<PlanningSettingsOverview, String> {
    blocking(move || {
        let connection = open_connection(&app)?;
        save_planning_settings(&connection, &PlanningSettings::default())?;
        planning_settings_overview(&connection)
    })
    .await
}
