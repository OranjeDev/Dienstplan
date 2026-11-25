//! Tauri-Kommandos des Generators. Dünne Hülle um `repository.rs`.

use super::feasibility::FeasibilityReport;
use super::model::{Progress, ShiftKind};
use super::repository::{self, ApplyResult, DraftDetail, DraftReport, DraftSummary};
use crate::database::open_connection;
use chrono::NaiveDate;
use tauri::ipc::Channel;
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

fn parse_date(value: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| format!("Ungültiges Datum: {value}"))
}

fn new_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1)
        & 0x7fff_ffff_ffff_ffff
}

#[tauri::command]
pub async fn check_planning_feasibility_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<FeasibilityReport, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::feasibility(&connection, year, month)
    })
    .await
}

/// „Generieren“ / „Neu generieren“: erzeugt immer einen zusätzlichen Entwurf.
/// Der produktive Dienstplan wird nicht verändert.
#[tauri::command]
pub async fn generate_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
    planning_model: Option<i64>,
    on_progress: Channel<Progress>,
) -> Result<DraftDetail, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    super::ensure_generation_allowed()?;
    // Ohne Angabe: Übergangsmodell (bisheriges Verhalten des Kommandos).
    let model = planning_model.unwrap_or(repository::PLANNING_MODEL_TRANSITIONAL);
    if model != repository::PLANNING_MODEL_TRANSITIONAL
        && model != super::catalog::PLANNING_MODEL_POSITIONS
    {
        return Err(format!(
            "Planungsmodell {model} kann nicht generiert werden."
        ));
    }
    blocking(move || {
        let mut connection = open_connection(&app)?;
        let mut progress = |update: Progress| {
            let _ = on_progress.send(update);
        };
        if model == super::catalog::PLANNING_MODEL_POSITIONS {
            repository::generate_position_draft(
                &mut connection,
                year,
                month,
                new_seed(),
                &mut progress,
            )
        } else {
            repository::generate_draft(&mut connection, year, month, new_seed(), &mut progress)
        }
    })
    .await
}

/// Manuelle Bearbeitung positionsbasierter Entwürfe (Modell 2). Mehrere
/// Änderungen werden atomar angewendet und nur gespeichert, wenn dadurch kein
/// neuer harter Fehler entsteht.
#[tauri::command]
pub async fn update_position_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
    changes: Vec<repository::PositionDraftChange>,
) -> Result<DraftDetail, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let mut connection = open_connection(&app)?;
        repository::apply_position_draft_changes(&mut connection, &draft_id, &changes)
    })
    .await
}

#[tauri::command]
pub async fn list_schedule_drafts_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: Option<i32>,
    month: Option<u32>,
) -> Result<Vec<DraftSummary>, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::list_drafts(&connection, year, month)
    })
    .await
}

#[tauri::command]
pub async fn get_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<DraftDetail, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::get_draft(&connection, &draft_id)
    })
    .await
}

/// Manuelle Bearbeitung: `shift_type = null` entfernt den Entwurfsdienst.
#[tauri::command]
pub async fn update_draft_assignment_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
    employee_id: String,
    date: String,
    shift_type: Option<String>,
) -> Result<DraftDetail, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let date = parse_date(&date)?;
        let shift = match shift_type.as_deref() {
            None | Some("") => None,
            Some(label) => Some(
                ShiftKind::from_label(label)
                    .ok_or_else(|| format!("Ungültiger Diensttyp: {label}"))?,
            ),
        };
        let connection = open_connection(&app)?;
        repository::update_draft_assignment(&connection, &draft_id, &employee_id, date, shift)
    })
    .await
}

#[tauri::command]
pub async fn validate_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<DraftReport, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::validate_draft(&connection, &draft_id)
    })
    .await
}

/// „Erneut prüfen“.
#[tauri::command]
pub async fn revalidate_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<DraftDetail, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let mut connection = open_connection(&app)?;
        repository::revalidate_draft(&mut connection, &draft_id)
    })
    .await
}

/// „Übernehmen“. Es gibt keinen Parameter zum Umgehen der Fingerprint-Prüfung.
#[tauri::command]
pub async fn apply_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
    acknowledged_incomplete: bool,
) -> Result<ApplyResult, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let mut connection = open_connection(&app)?;
        repository::apply_draft(&mut connection, &draft_id, acknowledged_incomplete)
    })
    .await
}

/// „Verwerfen“.
#[tauri::command]
pub async fn discard_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<DraftSummary, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::discard_draft(&connection, &draft_id)
    })
    .await
}

/// „Löschen“ (nur Entwurf/Verworfen).
#[tauri::command]
pub async fn delete_schedule_draft_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    draft_id: String,
) -> Result<(), String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || {
        let connection = open_connection(&app)?;
        repository::delete_draft(&connection, &draft_id)
    })
    .await
}

/// Monatsansicht des produktiven Dienstplans (Positionen, Abwesenheiten,
/// Besetzung, Soll/Ist) in einem Aufruf.
#[tauri::command]
pub async fn get_month_schedule_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    year: i32,
    month: u32,
) -> Result<super::schedule_view::MonthView, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    blocking(move || repository::load_month_view(&open_connection(&app)?, year, month)).await
}
