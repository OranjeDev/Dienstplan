//! Tauri-Kommandos für Einsatzberechtigungen (Phase 6, Schritt 4).
//! Dünne Hülle um die Berechtigungsfunktionen in `catalog_repository.rs`;
//! jede Änderung liefert die aktualisierte Matrix zurück.

use super::catalog::PositionPermission;
use super::catalog_repository::{self as repo, PermissionMatrix};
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
pub async fn get_permission_matrix_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
) -> Result<PermissionMatrix, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || repo::permission_matrix(&open_connection(&app)?)).await
}

/// Eine Berechtigung setzen (Ja/Nein).
#[tauri::command]
pub async fn set_position_permission_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    permission: PositionPermission,
) -> Result<PermissionMatrix, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repo::set_permission(&connection, &permission)?;
        repo::permission_matrix(&connection)
    })
    .await
}

/// Mehrere Berechtigungen setzen – ganz oder gar nicht.
#[tauri::command]
pub async fn set_position_permissions_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    permissions: Vec<PositionPermission>,
) -> Result<PermissionMatrix, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let mut connection = open_connection(&app)?;
        repo::set_permissions(&mut connection, &permissions)?;
        repo::permission_matrix(&connection)
    })
    .await
}
