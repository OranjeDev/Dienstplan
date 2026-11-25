//! Tauri-Kommandos der Urlaubs- und Feiertagsverwaltung (Phase 7 / Schritt 3).
//! Dünne Hülle um `vacation_repository.rs`; Änderungen liefern die aktuelle
//! Jahresübersicht zurück, damit die Oberfläche nie veraltete Daten zeigt.

use super::holidays::HolidayOptions;
use super::vacation_repository::{self as repo, EntryInput, VacationOverview, VacationPreview};
use crate::database::open_connection;
use chrono::NaiveDate;
use rusqlite::Connection;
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

fn parse_today(value: Option<String>) -> Result<NaiveDate, String> {
    match value {
        Some(text) => NaiveDate::parse_from_str(&text, "%Y-%m-%d")
            .map_err(|_| format!("Ungültiges Datum: {text}")),
        None => {
            let seconds = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            NaiveDate::from_num_days_from_ce_opt(719_163 + (seconds / 86_400) as i32)
                .ok_or_else(|| "Heutiges Datum nicht bestimmbar.".to_string())
        }
    }
}

/// Führt eine Änderung aus und liefert danach die Jahresübersicht.
async fn change<F>(
    app: AppHandle,
    year: i32,
    today: Option<String>,
    task: F,
) -> Result<VacationOverview, String>
where
    F: FnOnce(&Connection) -> Result<(), String> + Send + 'static,
{
    blocking(move || {
        let connection = open_connection(&app)?;
        task(&connection)?;
        repo::overview(&connection, year, parse_today(today)?)
    })
    .await
}

#[tauri::command]
pub async fn get_vacation_overview_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || repo::overview(&open_connection(&app)?, year, parse_today(today)?)).await
}

#[tauri::command]
pub async fn set_holiday_settings_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    state: Option<String>,
    options: HolidayOptions,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::set_holiday_settings(connection, state.as_deref(), options).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn set_employee_work_week_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    employee_id: String,
    weekdays: Option<u8>,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::set_work_week(connection, &employee_id, weekdays)
    })
    .await
}

#[tauri::command]
pub async fn set_vacation_entitlement_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    employee_id: String,
    entitlement: Option<f64>,
    carry_over: Option<f64>,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::set_entitlement(connection, &employee_id, year, entitlement, carry_over)
    })
    .await
}

/// Vorschau der berechneten Urlaubstage (schreibt nichts).
#[tauri::command]
pub async fn preview_vacation_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    employee_id: String,
    start: NaiveDate,
    end: NaiveDate,
    exclude_id: Option<String>,
) -> Result<VacationPreview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        repo::preview(
            &open_connection(&app)?,
            &employee_id,
            start,
            end,
            exclude_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub async fn create_vacation_entry_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    entry: EntryInput,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::create_entry(connection, entry).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn update_vacation_entry_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    entry: EntryInput,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::update_entry(connection, entry).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn cancel_vacation_entry_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    entry_id: String,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::cancel_entry(connection, &entry_id).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn add_special_day_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    date: NaiveDate,
    name: String,
    note: String,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::add_special_day(connection, date, &name, &note).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn delete_special_day_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    today: Option<String>,
    special_day_id: String,
) -> Result<VacationOverview, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    change(app, year, today, move |connection| {
        repo::delete_special_day(connection, &special_day_id).map(|_| ())
    })
    .await
}
