//! Tauri-Commands der Ausweis-Anmeldung.
//!
//! Die Kartenkennung kommt vom Frontend als reine Zeichenfolge; Identität und
//! Rolle bestimmt ausschließlich das Backend. Ob der Testmodus aktiv ist,
//! entscheidet allein [`super::test_mode::current`].

use super::access::Capability;
use super::auth::{AuthState, AuthStatus, Clock, SessionView};
use super::{guard, test_mode};
use crate::database::open_connection;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn auth_status_command(auth: State<'_, AuthState>) -> Result<AuthStatus, String> {
    Ok(auth.status(test_mode::current(), &Clock::now()))
}

#[tauri::command]
pub async fn auth_card_login_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    card_id: String,
) -> Result<SessionView, String> {
    let state = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.card_login(
            &open_connection(&app)?,
            &card_id,
            test_mode::current(),
            &Clock::now(),
        )
    })
    .await
    .map_err(|_| "Hintergrundaufgabe fehlgeschlagen.".to_string())?
}

#[tauri::command]
pub async fn auth_logout_command(auth: State<'_, AuthState>) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    auth.logout();
    Ok(())
}

#[tauri::command]
pub async fn auth_touch_command(auth: State<'_, AuthState>) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    Ok(())
}
