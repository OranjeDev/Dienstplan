use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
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

pub fn initialize_database(app: &AppHandle) -> Result<(), String> {
    initialize_database_at(&database_path(app)?)
}

/// Startet die Datenbank: legt sie bei einer Erstinstallation leer an (ohne
/// vorgegebene Mitarbeiter) und bringt eine bestehende auf den aktuellen Stand.
/// Das läuft auch beim ersten Start nach einem Programmupdate.
fn initialize_database_at(database_path: &Path) -> Result<(), String> {
    // Fehlt oder beschädigt: sicher abbrechen, nichts ersetzen.
    crate::database_startup::check_database(database_path)?;

    let mut connection = Connection::open(database_path).map_err(|error| {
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
                contract_type,
                note,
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
                contract_type: row.get(5)?,
                note: row.get(6)?,
                exclude_from_auto_planning: row.get(7)?,
                auto_planning_note: row.get(8)?,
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
pub fn get_employees_command(app: AppHandle) -> Result<Vec<Employee>, String> {
    get_employees(&app)
}

/// Legt einen Mitarbeiter an – ohne Positionsfreigaben.
pub(crate) fn insert_employee(connection: &Connection, employee: &Employee) -> Result<(), String> {
    connection
        .execute(
            r#"
            INSERT INTO employees (
                id, first_name, last_name, personnel_number, active,
                contract_type, note,
                exclude_from_auto_planning, auto_planning_note
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                employee.id,
                employee.first_name,
                employee.last_name,
                employee.personnel_number,
                employee.active,
                employee.contract_type,
                employee.note,
                employee.exclude_from_auto_planning,
                employee.auto_planning_note,
            ],
        )
        .map_err(|error| format!("Mitarbeiter konnte nicht angelegt werden: {error}"))?;
    Ok(())
}

/// Ändert die Stammdaten; Positionsfreigaben bleiben unberührt.
pub(crate) fn save_employee(connection: &Connection, employee: &Employee) -> Result<(), String> {
    let affected = connection
        .execute(
            r#"
            UPDATE employees
            SET first_name = ?1,
                last_name = ?2,
                personnel_number = ?3,
                active = ?4,
                contract_type = ?5,
                note = ?6,
                exclude_from_auto_planning = ?7,
                auto_planning_note = ?8,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?9
            "#,
            params![
                employee.first_name,
                employee.last_name,
                employee.personnel_number,
                employee.active,
                employee.contract_type,
                employee.note,
                employee.exclude_from_auto_planning,
                employee.auto_planning_note,
                employee.id,
            ],
        )
        .map_err(|error| format!("Mitarbeiter konnte nicht gespeichert werden: {error}"))?;

    if affected == 0 {
        return Err(format!(
            "Mitarbeiter mit der ID '{}' wurde nicht gefunden.",
            employee.id
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn create_employee_command(app: AppHandle, employee: Employee) -> Result<Employee, String> {
    insert_employee(&open_connection(&app)?, &employee)?;
    Ok(employee)
}

#[tauri::command]
pub fn update_employee_command(app: AppHandle, employee: Employee) -> Result<Employee, String> {
    save_employee(&open_connection(&app)?, &employee)?;
    Ok(employee)
}

#[tauri::command]
pub fn delete_employee_command(app: AppHandle, employee_id: String) -> Result<(), String> {
    let connection = open_connection(&app)?;
    crate::scheduler::release_lock::ensure_employee_deletable(&connection, &employee_id)?;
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
pub fn get_free_requests_command(app: AppHandle) -> Result<Vec<FreeRequest>, String> {
    get_free_requests(&app)
}

#[tauri::command]
pub fn create_free_request_command(
    app: AppHandle,
    request: FreeRequest,
) -> Result<FreeRequest, String> {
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
    app: AppHandle,
    request: FreeRequest,
) -> Result<FreeRequest, String> {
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
pub fn delete_free_request_command(app: AppHandle, request_id: String) -> Result<(), String> {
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
pub fn get_shifts_command(app: AppHandle) -> Result<Vec<Shift>, String> {
    get_shifts(&app)
}

#[tauri::command]
pub fn create_shift_command(app: AppHandle, shift: Shift) -> Result<Shift, String> {
    insert_shift(&open_connection(&app)?, shift)
}

#[tauri::command]
pub fn update_shift_command(app: AppHandle, shift: Shift) -> Result<Shift, String> {
    save_shift(&open_connection(&app)?, shift)
}

/// Dienste eines freigegebenen Monats sind gesperrt (Phase 7 / Schritt 5).
pub(crate) fn ensure_month_unlocked(connection: &Connection, date: &str) -> Result<(), String> {
    match chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        Ok(date) => crate::scheduler::release_lock::ensure_date_unlocked(connection, date),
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
pub fn delete_shift_command(app: AppHandle, shift_id: String) -> Result<(), String> {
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
    //! Start der Datenbank bei Erstinstallation und nach einem Programmupdate.
    //! Nur temporäre Verzeichnisse und erfundene Personen, nie die echte Datenbank.

    use super::*;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("dienstplan-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn example_employee() -> Employee {
        Employee {
            id: "test-1".into(),
            first_name: "Erika".into(),
            last_name: "Beispiel".into(),
            personnel_number: "0001".into(),
            active: true,
            contract_type: "Vollzeit".into(),
            note: "Notiz".into(),
            exclude_from_auto_planning: false,
            auto_planning_note: String::new(),
        }
    }

    fn employee_count(path: &Path) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM employees", [], |row| row.get(0))
            .unwrap()
    }

    /// Vollständiger Inhalt aller Tabellen als Text, für den Vorher/Nachher-Vergleich.
    fn dump(path: &Path) -> Vec<String> {
        let connection = Connection::open(path).unwrap();
        let tables: Vec<String> = connection
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_>>()
            .unwrap();
        let mut lines = Vec::new();
        for table in tables {
            let mut statement = connection
                .prepare(&format!("SELECT * FROM \"{table}\""))
                .unwrap();
            let columns = statement.column_count();
            let mut rows = statement.query([]).unwrap();
            let mut table_lines = Vec::new();
            while let Some(row) = rows.next().unwrap() {
                let values: Vec<String> = (0..columns)
                    .map(|index| format!("{:?}", row.get_ref(index).unwrap()))
                    .collect();
                table_lines.push(format!("{table}: {}", values.join(" | ")));
            }
            table_lines.sort();
            lines.extend(table_lines);
        }
        lines
    }

    #[test]
    fn new_installation_starts_without_employees() {
        let dir = temp_dir("first-start");
        let path = dir.join(DATABASE_FILE);

        initialize_database_at(&path).unwrap();
        assert_eq!(employee_count(&path), 0);

        // Auch der zweite Start legt niemanden an.
        initialize_database_at(&path).unwrap();
        assert_eq!(employee_count(&path), 0);
    }

    #[test]
    fn employees_can_be_added_to_a_new_installation() {
        let dir = temp_dir("first-employee");
        let path = dir.join(DATABASE_FILE);
        initialize_database_at(&path).unwrap();

        insert_employee(&Connection::open(&path).unwrap(), &example_employee()).unwrap();
        initialize_database_at(&path).unwrap();

        assert_eq!(employee_count(&path), 1);
    }

    #[test]
    fn start_after_an_update_keeps_every_row() {
        let dir = temp_dir("update-same-schema");
        let path = dir.join(DATABASE_FILE);
        initialize_database_at(&path).unwrap();
        let connection = Connection::open(&path).unwrap();
        insert_employee(&connection, &example_employee()).unwrap();
        connection
            .execute(
                "INSERT INTO shifts (id, employee_id, shift_date, shift_type) \
                 VALUES ('s-1', 'test-1', '2026-03-02', 'F')",
                [],
            )
            .unwrap();
        drop(connection);
        let before = dump(&path);

        initialize_database_at(&path).unwrap();

        assert_eq!(dump(&path), before);
    }

    #[test]
    fn update_with_new_schema_keeps_data_and_writes_a_backup() {
        let dir = temp_dir("update-old-schema");
        let path = dir.join(DATABASE_FILE);
        // Stand vor allen Migrationen, mit vorhandenen Daten.
        let connection = Connection::open(&path).unwrap();
        create_schema(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name) \
                 VALUES ('alt-1', 'Erika', 'Beispiel')",
                [],
            )
            .unwrap();
        drop(connection);

        initialize_database_at(&path).unwrap();

        assert_eq!(employee_count(&path), 1);
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            crate::migrations::user_version(&connection).unwrap(),
            crate::migrations::LATEST_VERSION
        );
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
    }

    #[test]
    fn older_program_version_leaves_a_newer_database_unchanged() {
        let dir = temp_dir("downgrade");
        let path = dir.join(DATABASE_FILE);
        initialize_database_at(&path).unwrap();
        let connection = Connection::open(&path).unwrap();
        insert_employee(&connection, &example_employee()).unwrap();
        connection
            .pragma_update(None, "user_version", crate::migrations::LATEST_VERSION + 1)
            .unwrap();
        drop(connection);
        let before = dump(&path);

        assert!(initialize_database_at(&path).is_err());

        assert_eq!(dump(&path), before);
    }
}
