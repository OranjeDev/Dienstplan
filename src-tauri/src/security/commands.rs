//! Tauri-Commands für Anmeldung, Einrichtung und Kontenverwaltung.
//!
//! Die Rolle wird **nie** aus einem Parameter gelesen, sondern aus der
//! Backend-Sitzung (`AuthState`). Rechenintensive Schritte (Argon2id) laufen
//! in einem Hintergrund-Thread.

use super::access::Capability;
use super::auth::{AuthConfig, AuthState, AuthStatus, Clock, SessionView, SetupChallenge};
use super::guard;
use super::users::UserRecord;
use crate::database::{database_path, open_connection};
use std::path::PathBuf;
use tauri::{AppHandle, State};

async fn blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|_| "Hintergrundaufgabe fehlgeschlagen.".to_string())?
}

/// Ort der Schlüsseldatei: neben der Datenbank (`dienstplan.keystore`).
pub fn keystore_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(database_path(app)?.with_extension("keystore"))
}

#[tauri::command]
pub async fn auth_status_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
) -> Result<AuthStatus, String> {
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.status(&path, &open_connection(&app)?, &Clock::now())
    })
    .await
}

#[tauri::command]
pub async fn auth_begin_setup_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    username: String,
    password: String,
    confirm: String,
) -> Result<SetupChallenge, String> {
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.begin_setup(
            &path,
            &open_connection(&app)?,
            &username,
            &password,
            &confirm,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_complete_setup_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    answers: Vec<String>,
) -> Result<SessionView, String> {
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.complete_setup(
            &path,
            &mut open_connection(&app)?,
            &answers,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_login_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    username: String,
    password: String,
) -> Result<SessionView, String> {
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.login(
            &path,
            &open_connection(&app)?,
            &username,
            &password,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_recover_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    recovery_key: String,
    new_password: String,
    confirm: String,
) -> Result<(), String> {
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.recover_with_key(
            &path,
            &mut open_connection(&app)?,
            &recovery_key,
            &new_password,
            &confirm,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_logout_command(app: AppHandle, auth: State<'_, AuthState>) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    let state = auth.inner().clone();
    blocking(move || state.logout(&open_connection(&app)?)).await
}

#[tauri::command]
pub async fn auth_touch_command(auth: State<'_, AuthState>) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    Ok(())
}

#[tauri::command]
pub async fn auth_change_password_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    old_password: String,
    new_password: String,
    confirm: String,
) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.change_own_password(
            &path,
            &mut open_connection(&app)?,
            &old_password,
            &new_password,
            &confirm,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_list_users_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
) -> Result<Vec<UserRecord>, String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    let state = auth.inner().clone();
    blocking(move || state.list_users(&open_connection(&app)?, &Clock::now())).await
}

#[tauri::command]
pub async fn auth_create_user_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    username: String,
    password: String,
    confirm: String,
) -> Result<UserRecord, String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.create_user(
            &path,
            &mut open_connection(&app)?,
            &username,
            &password,
            &confirm,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_deactivate_user_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    user_id: String,
) -> Result<(), String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.deactivate_user(&path, &mut open_connection(&app)?, &user_id, &Clock::now())
    })
    .await
}

#[tauri::command]
pub async fn auth_reset_password_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    user_id: String,
    new_password: String,
    confirm: String,
) -> Result<(), String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    let state = auth.inner().clone();
    blocking(move || {
        let path = keystore_path(&app)?;
        state.reset_password(
            &path,
            &mut open_connection(&app)?,
            &user_id,
            &new_password,
            &confirm,
            &AuthConfig::production(),
            &Clock::now(),
        )
    })
    .await
}
