use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const DATABASE_FILE: &str = "dienstplan.db";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Employee {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub personnel_number: String,
    pub active: bool,
    pub shift_profile: String,
    pub individual_shifts: IndividualShifts,
    pub weekly_hours: f64,
    pub contract_type: String,
    pub note: String,
    /// Mitarbeiter wird vom automatischen Generator nie eingeplant.
    /// Manuelle Planung im normalen Dienstplan bleibt möglich.
    #[serde(default)]
    pub exclude_from_auto_planning: bool,
    /// Grund für den Ausschluss (z. B. Funktion), nur zur Anzeige.
    #[serde(default)]
    pub auto_planning_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndividualShifts {
    pub early: bool,
    /// Tagdienst (08:00–16:00); nur für das Profil „Individuell“ relevant.
    #[serde(default)]
    pub day: bool,
    pub late: bool,
    pub night: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedEmployee {
    id: String,
    first_name: String,
    last_name: String,
    personnel_number: String,
    active: bool,
    shift_profile: String,
    individual_shifts: IndividualShifts,
    weekly_hours: f64,
    contract_type: String,
    note: String,
}

pub fn initialize_database(app: &AppHandle) -> Result<(), String> {
    let database_path = database_path(app)?;
    // Fehlt oder beschädigt: sicher abbrechen, nichts ersetzen.
    crate::security::startup::check_database(&database_path)?;

    let mut connection = Connection::open(&database_path).map_err(|error| {
        format!(
            "SQLite-Datenbank konnte nicht geöffnet werden ({}): {}",
            database_path.display(),
            error
        )
    })?;

    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| format!("SQLite Foreign Keys konnten nicht aktiviert werden: {error}"))?;

    create_schema(&connection)
        .map_err(|error| format!("SQLite-Datenbankschema konnte nicht erstellt werden: {error}"))?;

    let backup_dir = database_path
        .parent()
        .map(|parent| parent.join("backups"))
        .ok_or_else(|| "Sicherungsverzeichnis konnte nicht ermittelt werden.".to_string())?;

    crate::migrations::run_migrations(&mut connection, &backup_dir)?;

    seed_employees_if_empty(&connection)
        .map_err(|error| format!("Mitarbeiter konnten nicht initial importiert werden: {error}"))?;

    Ok(())
}

pub fn database_path(app: &AppHandle) -> Result<PathBuf, String> {
    // Nur Entwicklungsbuilds: Laufzeittests gegen eine Datenbankkopie, damit
    // `tauri dev` die reale Datenbank nicht berührt. Im Release wirkungslos.
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("DIENSTPLAN_DB_PATH").filter(|path| !path.is_empty()) {
        let path = PathBuf::from(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                format!("Testverzeichnis konnte nicht erstellt werden: {error}")
            })?;
        }
        return Ok(path);
    }

    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("App-Datenverzeichnis konnte nicht ermittelt werden: {error}"))?;

    fs::create_dir_all(&app_data_dir).map_err(|error| {
        format!(
            "App-Datenverzeichnis konnte nicht erstellt werden ({}): {}",
            app_data_dir.display(),
            error
        )
    })?;

    Ok(app_data_dir.join(DATABASE_FILE))
}

pub(crate) fn open_connection(app: &AppHandle) -> Result<Connection, String> {
    let path = database_path(app)?;
    // Ohne `CREATE`: Eine fehlende Datenbank wird nie nebenbei neu angelegt.
    let connection = Connection::open_with_flags(
        &path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("SQLite konnte nicht geöffnet werden: {error}"))?;

    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| format!("SQLite Foreign Keys konnten nicht aktiviert werden: {error}"))?;

    Ok(connection)
}

/// Basisschema (Version 0). Spätere Erweiterungen erfolgen ausschließlich
/// über `migrations.rs`.
pub(crate) fn create_schema(connection: &Connection) -> Result<()> {
    connection.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS employees (
            id TEXT PRIMARY KEY NOT NULL,
            first_name TEXT NOT NULL,
            last_name TEXT NOT NULL,
            personnel_number TEXT NOT NULL DEFAULT '',
            active INTEGER NOT NULL DEFAULT 1,
            shift_profile TEXT NOT NULL DEFAULT 'Alle Dienste',
            individual_early INTEGER NOT NULL DEFAULT 1,
            individual_late INTEGER NOT NULL DEFAULT 1,
            individual_night INTEGER NOT NULL DEFAULT 1,
            weekly_hours REAL NOT NULL DEFAULT 40.0,
            contract_type TEXT NOT NULL DEFAULT 'Vollzeit',
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS free_requests (
            id TEXT PRIMARY KEY NOT NULL,
            employee_id TEXT NOT NULL,
            request_date TEXT NOT NULL,
            request_type TEXT NOT NULL DEFAULT 'Frei',
            priority TEXT NOT NULL DEFAULT 'Normal',
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (employee_id)
                REFERENCES employees(id)
                ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_employees_active
            ON employees(active);

        CREATE INDEX IF NOT EXISTS idx_free_requests_employee
            ON free_requests(employee_id);

        CREATE INDEX IF NOT EXISTS idx_free_requests_date
            ON free_requests(request_date);

        CREATE TABLE IF NOT EXISTS shifts (
            id TEXT PRIMARY KEY NOT NULL,
            employee_id TEXT NOT NULL,
            shift_date TEXT NOT NULL,
            shift_type TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (employee_id)
                REFERENCES employees(id)
                ON DELETE CASCADE,

            UNIQUE (employee_id, shift_date)
        );

        CREATE INDEX IF NOT EXISTS idx_shifts_employee
            ON shifts(employee_id);

        CREATE INDEX IF NOT EXISTS idx_shifts_date
            ON shifts(shift_date);
        "#,
    )
}

fn seed_employees_if_empty(connection: &Connection) -> Result<()> {
    let count: i64 =
        connection.query_row("SELECT COUNT(*) FROM employees", [], |row| row.get(0))?;

    if count > 0 {
        return Ok(());
    }

    let seed_json = include_str!("../../src/data/employees.seed.json");
    let employees: Vec<SeedEmployee> = serde_json::from_str(seed_json)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;

    let transaction = connection.unchecked_transaction()?;

    for employee in employees {
        transaction.execute(
            r#"
            INSERT INTO employees (
                id,
                first_name,
                last_name,
                personnel_number,
                active,
                shift_profile,
                individual_early,
                individual_late,
                individual_night,
                weekly_hours,
                contract_type,
                note
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            "#,
            params![
                employee.id,
                employee.first_name,
                employee.last_name,
                employee.personnel_number,
                employee.active,
                employee.shift_profile,
                employee.individual_shifts.early,
                employee.individual_shifts.late,
                employee.individual_shifts.night,
                employee.weekly_hours,
                employee.contract_type,
                employee.note,
            ],
        )?;
    }

    transaction.commit()?;

    Ok(())
}

pub fn get_employees(app: &AppHandle) -> Result<Vec<Employee>, String> {
    let connection = open_connection(app)?;

    let mut statement = connection
        .prepare(
            r#"
            SELECT
                id,
                first_name,
                last_name,
                personnel_number,
                active,
                shift_profile,
                individual_early,
                individual_late,
                individual_night,
                weekly_hours,
                contract_type,
                note,
                individual_day,
                exclude_from_auto_planning,
                auto_planning_note
            FROM employees
            ORDER BY last_name COLLATE NOCASE, first_name COLLATE NOCASE
            "#,
        )
        .map_err(|error| format!("Mitarbeiterabfrage konnte nicht vorbereitet werden: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            Ok(Employee {
                id: row.get(0)?,
                first_name: row.get(1)?,
                last_name: row.get(2)?,
                personnel_number: row.get(3)?,
                active: row.get(4)?,
                shift_profile: row.get(5)?,
                individual_shifts: IndividualShifts {
                    early: row.get(6)?,
                    day: row.get(12)?,
                    late: row.get(7)?,
                    night: row.get(8)?,
                },
                weekly_hours: row.get(9)?,
                contract_type: row.get(10)?,
                note: row.get(11)?,
                exclude_from_auto_planning: row.get(13)?,
                auto_planning_note: row.get(14)?,
            })
        })
        .map_err(|error| format!("Mitarbeiter konnten nicht geladen werden: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Mitarbeiter konnten nicht verarbeitet werden: {error}"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shift {
    pub id: String,
    pub employee_id: String,
    pub date: String,
    pub shift_type: String,
    pub note: String,
    /// Position eines Arbeitsdienstes (Phase 6). Ist sie gesetzt, werden
    /// Kürzel und historische Zeiten aus dem Katalog übernommen.
    #[serde(default)]
    pub position_id: Option<String>,
}

#[tauri::command]
pub fn get_employees_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
) -> Result<Vec<Employee>, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    get_employees(&app)
}

#[tauri::command]
pub fn create_employee_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    employee: Employee,
) -> Result<Employee, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;
    connection
        .execute(
            r#"
            INSERT INTO employees (
                id, first_name, last_name, personnel_number, active,
                shift_profile, individual_early, individual_late, individual_night,
                weekly_hours, contract_type, note,
                individual_day, exclude_from_auto_planning, auto_planning_note
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            "#,
            params![
                employee.id,
                employee.first_name,
                employee.last_name,
                employee.personnel_number,
                employee.active,
                employee.shift_profile,
                employee.individual_shifts.early,
                employee.individual_shifts.late,
                employee.individual_shifts.night,
                employee.weekly_hours,
                employee.contract_type,
                employee.note,
                employee.individual_shifts.day,
                employee.exclude_from_auto_planning,
                employee.auto_planning_note,
            ],
        )
        .map_err(|error| format!("Mitarbeiter konnte nicht angelegt werden: {error}"))?;
    Ok(employee)
}

#[tauri::command]
pub fn update_employee_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    employee: Employee,
) -> Result<Employee, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;
    let affected = connection
        .execute(
            r#"
            UPDATE employees
            SET first_name = ?1,
                last_name = ?2,
                personnel_number = ?3,
                active = ?4,
                shift_profile = ?5,
                individual_early = ?6,
                individual_late = ?7,
                individual_night = ?8,
                weekly_hours = ?9,
                contract_type = ?10,
                note = ?11,
                individual_day = ?13,
                exclude_from_auto_planning = ?14,
                auto_planning_note = ?15,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?12
            "#,
            params![
                employee.first_name,
                employee.last_name,
                employee.personnel_number,
                employee.active,
                employee.shift_profile,
                employee.individual_shifts.early,
                employee.individual_shifts.late,
                employee.individual_shifts.night,
                employee.weekly_hours,
                employee.contract_type,
                employee.note,
                employee.id,
                employee.individual_shifts.day,
                employee.exclude_from_auto_planning,
                employee.auto_planning_note,
            ],
        )
        .map_err(|error| format!("Mitarbeiter konnte nicht gespeichert werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Mitarbeiter mit der ID '{}' wurde nicht gefunden.",
            employee.id
        ));
    }

    Ok(employee)
}

#[tauri::command]
pub fn delete_employee_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    employee_id: String,
) -> Result<(), String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;
    crate::scheduler::release::ensure_employee_deletable(&connection, &employee_id)?;
    let affected = connection
        .execute("DELETE FROM employees WHERE id = ?1", params![employee_id])
        .map_err(|error| format!("Mitarbeiter konnte nicht gelöscht werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Mitarbeiter mit der ID '{}' wurde nicht gefunden.",
            employee_id
        ));
    }

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeRequest {
    pub id: String,
    pub employee_id: String,
    pub date: String,
    #[serde(rename = "type")]
    pub request_type: String,
    pub priority: String,
    pub note: String,
}

pub fn get_free_requests(app: &AppHandle) -> Result<Vec<FreeRequest>, String> {
    let connection = open_connection(app)?;

    let mut statement = connection
        .prepare(
            r#"
            SELECT id, employee_id, request_date, request_type, priority, note
            FROM free_requests
            ORDER BY request_date ASC, priority DESC, id ASC
            "#,
        )
        .map_err(|error| format!("Freiwünsche konnten nicht vorbereitet werden: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            Ok(FreeRequest {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                date: row.get(2)?,
                request_type: row.get(3)?,
                priority: row.get(4)?,
                note: row.get(5)?,
            })
        })
        .map_err(|error| format!("Freiwünsche konnten nicht geladen werden: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Freiwünsche konnten nicht verarbeitet werden: {error}"))
}

#[tauri::command]
pub fn get_free_requests_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
) -> Result<Vec<FreeRequest>, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    get_free_requests(&app)
}

#[tauri::command]
pub fn create_free_request_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    request: FreeRequest,
) -> Result<FreeRequest, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;

    connection
        .execute(
            r#"
            INSERT INTO free_requests (
                id, employee_id, request_date, request_type, priority, note
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                request.id,
                request.employee_id,
                request.date,
                request.request_type,
                request.priority,
                request.note,
            ],
        )
        .map_err(|error| format!("Freiwunsch konnte nicht angelegt werden: {error}"))?;

    Ok(request)
}

#[tauri::command]
pub fn update_free_request_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    request: FreeRequest,
) -> Result<FreeRequest, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;

    let affected = connection
        .execute(
            r#"
            UPDATE free_requests
            SET employee_id = ?1,
                request_date = ?2,
                request_type = ?3,
                priority = ?4,
                note = ?5,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?6
            "#,
            params![
                request.employee_id,
                request.date,
                request.request_type,
                request.priority,
                request.note,
                request.id,
            ],
        )
        .map_err(|error| format!("Freiwunsch konnte nicht gespeichert werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Freiwunsch mit der ID '{}' wurde nicht gefunden.",
            request.id
        ));
    }

    Ok(request)
}

#[tauri::command]
pub fn delete_free_request_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    request_id: String,
) -> Result<(), String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;

    let affected = connection
        .execute(
            "DELETE FROM free_requests WHERE id = ?1",
            params![request_id],
        )
        .map_err(|error| format!("Freiwunsch konnte nicht gelöscht werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Freiwunsch mit der ID '{}' wurde nicht gefunden.",
            request_id
        ));
    }

    Ok(())
}

pub fn get_shifts(app: &AppHandle) -> Result<Vec<Shift>, String> {
    let connection = open_connection(app)?;

    let mut statement = connection
        .prepare(
            r#"
            SELECT id, employee_id, shift_date, shift_type, note, position_id
            FROM shifts
            ORDER BY shift_date, employee_id
            "#,
        )
        .map_err(|error| format!("Dienste konnten nicht vorbereitet werden: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            Ok(Shift {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                date: row.get(2)?,
                shift_type: row.get(3)?,
                note: row.get(4)?,
                position_id: row.get(5)?,
            })
        })
        .map_err(|error| format!("Dienste konnten nicht geladen werden: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Dienste konnten nicht verarbeitet werden: {error}"))
}

#[tauri::command]
pub fn get_shifts_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
) -> Result<Vec<Shift>, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    get_shifts(&app)
}

#[tauri::command]
pub fn create_shift_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift: Shift,
) -> Result<Shift, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    insert_shift(&open_connection(&app)?, shift)
}

#[tauri::command]
pub fn update_shift_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift: Shift,
) -> Result<Shift, String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    save_shift(&open_connection(&app)?, shift)
}

/// Dienste eines freigegebenen Monats sind gesperrt (Phase 7 / Schritt 5).
pub(crate) fn ensure_month_unlocked(connection: &Connection, date: &str) -> Result<(), String> {
    match chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        Ok(date) => crate::scheduler::release::ensure_date_unlocked(connection, date),
        Err(_) => Ok(()),
    }
}

/// Historische Positionswerte eines Dienstes: (Beginn, Dauer, Nachtregeln).
type PositionSnapshot = (Option<i64>, Option<i64>, Option<bool>);

/// Eintragsarten, die ohne Position gespeichert werden dürfen (E15).
const ABSENCE_SHIFT_TYPES: [&str; 3] = ["Frei", "Urlaub", "Krank"];

/// Löst die Position eines Dienstes auf: Kürzel als Diensttyp und
/// historische Zeiten (E10). Ohne Position bleiben die Positionsfelder leer.
///
/// Verbindlich im Backend (Schritt 8): Arbeitsdienste nur mit Position und
/// nur bei ausdrücklicher Berechtigung (`check_manual_assignment`); ohne
/// Position sind ausschließlich Frei, Urlaub und Krank zulässig. Bestehende
/// Einträge werden dabei nicht verändert – geprüft wird nur, was gespeichert
/// werden soll.
fn shift_position_values(
    connection: &Connection,
    shift: &mut Shift,
) -> Result<PositionSnapshot, String> {
    // Genehmigter Urlaub ist eine feste Abwesenheit: Weder Dienste noch
    // Krankmeldungen dürfen ihn umgehen („Urlaub“ und „Frei“ sind unkritisch).
    if !matches!(shift.shift_type.as_str(), "Urlaub" | "Frei") {
        if let Ok(date) = chrono::NaiveDate::parse_from_str(&shift.date, "%Y-%m-%d") {
            if crate::scheduler::vacation_repository::has_approved_vacation(
                connection,
                &shift.employee_id,
                date,
            )? {
                return Err(format!(
                    "Am {} ist genehmigter Urlaub eingetragen. Dienste und Krankmeldungen können erst nach Änderung oder Stornierung des Urlaubs eingetragen werden.",
                    date.format("%d.%m.%Y")
                ));
            }
        }
    }
    let Some(position_id) = shift.position_id.clone().filter(|id| !id.is_empty()) else {
        if !ABSENCE_SHIFT_TYPES.contains(&shift.shift_type.as_str()) {
            return Err(format!(
                "„{}“ kann nicht ohne Position gespeichert werden. Arbeitsdienste bitte über eine Position eintragen.",
                shift.shift_type
            ));
        }
        shift.position_id = None;
        return Ok((None, None, None));
    };
    let date = chrono::NaiveDate::parse_from_str(&shift.date, "%Y-%m-%d")
        .map_err(|_| format!("Ungültiges Datum: {}", shift.date))?;
    let (position, definition) = crate::scheduler::catalog_repository::check_manual_assignment(
        connection,
        &shift.employee_id,
        &position_id,
        date,
    )?;
    shift.shift_type = position.code.clone();
    shift.position_id = Some(position.id.clone());
    Ok((
        Some(definition.start_min),
        Some(definition.duration_min()),
        Some(definition.night_rules),
    ))
}

/// Legt einen produktiven Dienst an (optional mit Position).
pub(crate) fn insert_shift(connection: &Connection, mut shift: Shift) -> Result<Shift, String> {
    ensure_month_unlocked(connection, &shift.date)?;
    let (start, duration, night) = shift_position_values(connection, &mut shift)?;
    let code = shift.position_id.as_ref().map(|_| shift.shift_type.clone());
    connection
        .execute(
            r#"
            INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id,
                snapshot_code, snapshot_start_min, snapshot_duration_min, snapshot_night_rules)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                shift.id,
                shift.employee_id,
                shift.date,
                shift.shift_type,
                shift.note,
                shift.position_id,
                code,
                start,
                duration,
                night
            ],
        )
        .map_err(|error| format!("Dienst konnte nicht angelegt werden: {error}"))?;
    Ok(shift)
}

/// Ändert einen produktiven Dienst (optional mit Position). Wird ein
/// Positionsdienst zu Frei/Urlaub/Krank, entfallen Position und Zeiten.
pub(crate) fn save_shift(connection: &Connection, mut shift: Shift) -> Result<Shift, String> {
    // Freigegebene Monate sind gesperrt – sowohl der neue als auch der bisherige Tag.
    ensure_month_unlocked(connection, &shift.date)?;
    let previous: Option<String> = connection
        .query_row(
            "SELECT shift_date FROM shifts WHERE id = ?1",
            params![shift.id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Dienst konnte nicht geprüft werden: {error}"))?;
    if let Some(previous) = previous {
        ensure_month_unlocked(connection, &previous)?;
    }
    let (start, duration, night) = shift_position_values(connection, &mut shift)?;
    let code = shift.position_id.as_ref().map(|_| shift.shift_type.clone());
    let affected = connection
        .execute(
            r#"
            UPDATE shifts
            SET employee_id = ?1,
                shift_date = ?2,
                shift_type = ?3,
                note = ?4,
                position_id = ?6,
                snapshot_code = ?7,
                snapshot_start_min = ?8,
                snapshot_duration_min = ?9,
                snapshot_night_rules = ?10,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?5
            "#,
            params![
                shift.employee_id,
                shift.date,
                shift.shift_type,
                shift.note,
                shift.id,
                shift.position_id,
                code,
                start,
                duration,
                night
            ],
        )
        .map_err(|error| format!("Dienst konnte nicht gespeichert werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Dienst mit der ID '{}' wurde nicht gefunden.",
            shift.id
        ));
    }

    Ok(shift)
}

#[tauri::command]
pub fn delete_shift_command(
    auth: tauri::State<'_, crate::security::auth::AuthState>,
    app: AppHandle,
    shift_id: String,
) -> Result<(), String> {
    let _actor = crate::security::guard(&auth, crate::security::access::Capability::Plan)?;
    let connection = open_connection(&app)?;
    let previous: Option<String> = connection
        .query_row(
            "SELECT shift_date FROM shifts WHERE id = ?1",
            params![shift_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Dienst konnte nicht geprüft werden: {error}"))?;
    if let Some(previous) = previous {
        ensure_month_unlocked(&connection, &previous)?;
    }

    let affected = connection
        .execute("DELETE FROM shifts WHERE id = ?1", params![shift_id])
        .map_err(|error| format!("Dienst konnte nicht gelöscht werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Dienst mit der ID '{}' wurde nicht gefunden.",
            shift_id
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_import_works_on_migrated_empty_database() {
        let dir = std::env::temp_dir().join(format!(
            "dienstplan-seed-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut connection = Connection::open(dir.join("seed.db")).unwrap();

        create_schema(&connection).unwrap();
        crate::migrations::run_migrations(&mut connection, &dir.join("backups")).unwrap();
        seed_employees_if_empty(&connection).unwrap();

        let (count, day_allowed, excluded): (i64, i64, i64) = connection
            .query_row(
                "SELECT COUNT(*), SUM(individual_day), SUM(exclude_from_auto_planning) FROM employees",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();

        assert!(count > 0);
        // Keine pauschale Tagdienst-Berechtigung und keine automatischen Ausschlüsse.
        assert_eq!(day_allowed, 0);
        assert_eq!(excluded, 0);

        // Zweiter Aufruf importiert nicht erneut.
        seed_employees_if_empty(&connection).unwrap();
        let again: i64 = connection
            .query_row("SELECT COUNT(*) FROM employees", [], |row| row.get(0))
            .unwrap();
        assert_eq!(again, count);
    }
}
