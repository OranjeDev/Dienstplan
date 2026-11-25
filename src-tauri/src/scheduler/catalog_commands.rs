//! Tauri-Kommandos der Schicht- und Positionsverwaltung (Phase 6, Schritt 3).
//! Dünne Hülle um `catalog_repository.rs`; jede Änderung liefert die
//! aktualisierte Übersicht zurück.

use super::catalog::ShiftDefinition;
use super::catalog_repository::{self as repo, CatalogOverview, PositionInput};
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

/// Führt eine Änderung aus und liefert danach die aktuelle Übersicht.
async fn change<F>(app: AppHandle, task: F) -> Result<CatalogOverview, String>
where
    F: FnOnce(&rusqlite::Connection) -> Result<(), String> + Send + 'static,
{
    blocking(move || {
        let connection = open_connection(&app)?;
        task(&connection)?;
        repo::catalog_overview(&connection)
    })
    .await
}

#[tauri::command]
pub async fn get_catalog_overview_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || repo::catalog_overview(&open_connection(&app)?)).await
}

#[tauri::command]
pub async fn create_shift_definition_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift: ShiftDefinition,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::create_shift(connection, shift).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn update_shift_definition_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift: ShiftDefinition,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::update_shift(connection, shift).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn set_shift_definition_active_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift_id: String,
    active: bool,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::set_shift_active(connection, &shift_id, active).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn delete_shift_definition_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift_id: String,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::delete_shift(connection, &shift_id)
    })
    .await
}

#[tauri::command]
pub async fn create_position_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    position: PositionInput,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::create_position(connection, position.into_position()?).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn update_position_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    position: PositionInput,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::update_position(connection, position.into_position()?).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn set_position_active_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    position_id: String,
    active: bool,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::set_position_active(connection, &position_id, active).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn delete_position_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    position_id: String,
) -> Result<CatalogOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, move |connection| {
        repo::delete_position(connection, &position_id)
    })
    .await
}
