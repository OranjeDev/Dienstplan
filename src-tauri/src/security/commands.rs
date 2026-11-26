//! Tauri-Commands der Ausweis-Anmeldung, des Erstzugangs und der Kartenverwaltung.
//!
//! Identität und Rolle bestimmt ausschließlich das Backend. Ob der Testmodus
//! aktiv ist, entscheidet allein [`super::test_mode::current`]. Bei einem
//! Startfehler (fehlende/beschädigte Datenbank) ist alles gesperrt.

use super::access::{Capability, Role};
use super::auth::{AuthState, AuthStatus, Clock, SessionView};
use super::cards::{self, CardRecord};
use super::enrollment::{CardChange, EnrollmentState, FlowView, Paths};
use super::startup::StartupState;
use super::{guard, test_mode, users};
use crate::database::{database_path, open_connection};
use std::time::Instant;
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

fn paths(app: &AppHandle) -> Result<Paths, String> {
    let database = database_path(app)?;
    Ok(Paths {
        keystore: database.with_extension("keystore"),
        card_key: database.with_extension("cardkey"),
    })
}

#[tauri::command]
pub async fn auth_status_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    startup: State<'_, StartupState>,
) -> Result<AuthStatus, String> {
    let test_mode = test_mode::current();
    let mut status = auth.status(test_mode, &Clock::now());
    if let Some(error) = startup.error() {
        status.startup_error = Some(error.to_string());
        return Ok(status);
    }
    if status.session.is_none() && test_mode.is_none() {
        status.enrollment_required = blocking(move || {
            let connection = open_connection(&app)?;
            Ok(!cards::leader_card_exists(&connection)?
                && users::active_user_with_role(&connection, Role::Objektleiter)?.is_some())
        })
        .await?;
    }
    Ok(status)
}

#[tauri::command]
pub async fn auth_card_login_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    startup: State<'_, StartupState>,
    card_id: String,
) -> Result<SessionView, String> {
    startup.ensure_ok()?;
    let state = auth.inner().clone();
    blocking(move || {
        state.card_login(
            &open_connection(&app)?,
            &paths(&app)?.card_key,
            &card_id,
            test_mode::current(),
            &Clock::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn auth_logout_command(
    auth: State<'_, AuthState>,
    enrollment: State<'_, EnrollmentState>,
) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    enrollment.cancel();
    auth.logout();
    Ok(())
}

#[tauri::command]
pub async fn auth_touch_command(auth: State<'_, AuthState>) -> Result<(), String> {
    let _actor = guard(&auth, Capability::Session)?;
    Ok(())
}

// -- Erstzugang (ohne Sitzung; Bedingungen prüft `enrollment`) ----------------

#[tauri::command]
pub async fn enrollment_begin_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    startup: State<'_, StartupState>,
    enrollment: State<'_, EnrollmentState>,
    password: String,
) -> Result<FlowView, String> {
    startup.ensure_ok()?;
    let (auth, flow) = (auth.inner().clone(), enrollment.inner().clone());
    blocking(move || {
        flow.begin_initial(
            &open_connection(&app)?,
            &paths(&app)?,
            &zeroize::Zeroizing::new(password),
            test_mode::current(),
            &auth,
            Instant::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn enrollment_scan_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    startup: State<'_, StartupState>,
    enrollment: State<'_, EnrollmentState>,
    card_id: String,
) -> Result<FlowView, String> {
    startup.ensure_ok()?;
    let (auth, flow) = (auth.inner().clone(), enrollment.inner().clone());
    blocking(move || {
        flow.scan(
            &mut open_connection(&app)?,
            &paths(&app)?,
            &auth,
            &card_id,
            true,
            Instant::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn enrollment_confirm_command(
    app: AppHandle,
    startup: State<'_, StartupState>,
    enrollment: State<'_, EnrollmentState>,
    answers: Vec<String>,
) -> Result<FlowView, String> {
    startup.ensure_ok()?;
    let flow = enrollment.inner().clone();
    blocking(move || {
        flow.confirm_initial(
            &mut open_connection(&app)?,
            &paths(&app)?,
            &answers,
            Instant::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn enrollment_cancel_command(
    enrollment: State<'_, EnrollmentState>,
) -> Result<(), String> {
    enrollment.cancel();
    Ok(())
}

// -- Kartenverwaltung (angemeldeter Objektleiter) ------------------------------

#[tauri::command]
pub async fn cards_list_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
) -> Result<Vec<CardRecord>, String> {
    let actor = guard(&auth, Capability::ManageUsers)?;
    blocking(move || cards::list(&open_connection(&app)?, &actor.user_id)).await
}

#[tauri::command]
pub async fn card_change_begin_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    enrollment: State<'_, EnrollmentState>,
    change: CardChange,
) -> Result<FlowView, String> {
    let actor = guard(&auth, Capability::ManageUsers)?;
    let flow = enrollment.inner().clone();
    blocking(move || flow.begin_change(&open_connection(&app)?, &actor, change, Instant::now()))
        .await
}

#[tauri::command]
pub async fn card_change_scan_command(
    app: AppHandle,
    auth: State<'_, AuthState>,
    enrollment: State<'_, EnrollmentState>,
    card_id: String,
) -> Result<FlowView, String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    let (auth, flow) = (auth.inner().clone(), enrollment.inner().clone());
    blocking(move || {
        flow.scan(
            &mut open_connection(&app)?,
            &paths(&app)?,
            &auth,
            &card_id,
            false,
            Instant::now(),
        )
    })
    .await
}

#[tauri::command]
pub async fn card_change_cancel_command(
    auth: State<'_, AuthState>,
    enrollment: State<'_, EnrollmentState>,
) -> Result<(), String> {
    let _actor = guard(&auth, Capability::ManageUsers)?;
    enrollment.cancel();
    Ok(())
}
