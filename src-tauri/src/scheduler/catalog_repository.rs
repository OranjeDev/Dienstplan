//! SQLite-Anbindung des Schicht- und Positionskatalogs sowie der
//! Einsatzberechtigungen (Phase 6).
//!
//! Regeln:
//! - Löschen nur ohne abhängige Daten; sonst Hinweis auf Deaktivierung.
//! - Jede Änderung an Schichten oder Positionen lässt offene Entwürfe
//!   veralten (E11).
//! - Berechtigungen: fehlender Eintrag = „Nein“ (E7); inaktive Positionen
//!   können nicht neu zugewiesen werden; vorhandene Berechtigungen bleiben
//!   bei Deaktivierung erhalten.

use super::catalog::{PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn new_id(connection: &Connection) -> Result<String, String> {
    connection
        .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
        .map_err(|error| format!("ID konnte nicht erzeugt werden: {error}"))
}

fn db_error(context: &str) -> impl Fn(rusqlite::Error) -> String + '_ {
    move |error| format!("{context}: {error}")
}

// ---------------------------------------------------------------------------
// Laden
// ---------------------------------------------------------------------------

pub fn load_shifts(connection: &Connection) -> Result<Vec<ShiftDefinition>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT id, name, color, start_min, end_min, workdays, night_rules, active, sort_order
            FROM shift_definitions
            ORDER BY sort_order, name COLLATE NOCASE
            "#,
        )
        .map_err(db_error("Schichten konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(ShiftDefinition {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get(2)?,
                start_min: row.get(3)?,
                end_min: row.get(4)?,
                workdays: Workdays(row.get::<_, i64>(5)? as u8),
                night_rules: row.get(6)?,
                active: row.get(7)?,
                sort_order: row.get(8)?,
            })
        })
        .map_err(db_error("Schichten konnten nicht geladen werden"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(db_error("Schichten konnten nicht verarbeitet werden"))
}

pub fn load_positions(connection: &Connection) -> Result<Vec<Position>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT id, code, name, shift_id, color, demand, active, sort_order
            FROM positions
            ORDER BY sort_order, code COLLATE NOCASE
            "#,
        )
        .map_err(db_error("Positionen konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(Position {
                id: row.get(0)?,
                code: row.get(1)?,
                name: row.get(2)?,
                shift_id: row.get(3)?,
                color: row.get(4)?,
                demand: row.get::<_, i64>(5)?.max(0) as u32,
                active: row.get(6)?,
                sort_order: row.get(7)?,
            })
        })
        .map_err(db_error("Positionen konnten nicht geladen werden"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(db_error("Positionen konnten nicht verarbeitet werden"))
}

pub fn load_catalog(connection: &Connection) -> Result<PlanningCatalog, String> {
    Ok(PlanningCatalog {
        shifts: load_shifts(connection)?,
        positions: load_positions(connection)?,
    })
}

// ---------------------------------------------------------------------------
// Entwürfe veralten lassen (E11)
// ---------------------------------------------------------------------------

/// Markiert alle offenen Entwürfe als veraltet. Gibt die Anzahl zurück.
pub fn mark_open_drafts_stale(connection: &Connection) -> Result<usize, String> {
    connection
        .execute(
            r#"
            UPDATE schedule_drafts
            SET is_stale = 1,
                stale_since = COALESCE(stale_since, CURRENT_TIMESTAMP),
                updated_at = CURRENT_TIMESTAMP
            WHERE status = 'Entwurf' AND is_stale = 0
            "#,
            [],
        )
        .map_err(db_error(
            "Entwürfe konnten nicht als veraltet markiert werden",
        ))
}

// ---------------------------------------------------------------------------
// Schichten
// ---------------------------------------------------------------------------

/// Legt eine Schicht an (ID wird erzeugt, falls leer).
pub fn create_shift(
    connection: &Connection,
    mut shift: ShiftDefinition,
) -> Result<ShiftDefinition, String> {
    shift.name = shift.name.trim().to_string();
    shift.check()?;
    if shift.id.trim().is_empty() {
        shift.id = new_id(connection)?;
    }
    connection
        .execute(
            r#"
            INSERT INTO shift_definitions (id, name, color, start_min, end_min, workdays, night_rules, active, sort_order)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                shift.id,
                shift.name,
                shift.color.to_lowercase(),
                shift.start_min,
                shift.end_min,
                shift.workdays.0 as i64,
                shift.night_rules,
                shift.active,
                shift.sort_order,
            ],
        )
        .map_err(db_error("Schicht konnte nicht angelegt werden"))?;
    mark_open_drafts_stale(connection)?;
    find_shift(connection, &shift.id)
}

/// Ändert Name, Farbe, Zeiten, Arbeitstage, Nachtregeln, Aktiv-Status, Sortierung.
/// Bestehende Dienste behalten ihre gespeicherten Zeiten (E10/E11).
pub fn update_shift(
    connection: &Connection,
    mut shift: ShiftDefinition,
) -> Result<ShiftDefinition, String> {
    shift.name = shift.name.trim().to_string();
    shift.check()?;
    let affected = connection
        .execute(
            r#"
            UPDATE shift_definitions
            SET name = ?2, color = ?3, start_min = ?4, end_min = ?5, workdays = ?6,
                night_rules = ?7, active = ?8, sort_order = ?9, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1
            "#,
            params![
                shift.id,
                shift.name,
                shift.color.to_lowercase(),
                shift.start_min,
                shift.end_min,
                shift.workdays.0 as i64,
                shift.night_rules,
                shift.active,
                shift.sort_order,
            ],
        )
        .map_err(db_error("Schicht konnte nicht gespeichert werden"))?;
    if affected == 0 {
        return Err(format!("Schicht '{}' wurde nicht gefunden.", shift.id));
    }
    mark_open_drafts_stale(connection)?;
    find_shift(connection, &shift.id)
}

pub fn set_shift_active(
    connection: &Connection,
    shift_id: &str,
    active: bool,
) -> Result<ShiftDefinition, String> {
    let mut shift = find_shift(connection, shift_id)?;
    shift.active = active;
    update_shift(connection, shift)
}

/// Löscht eine Schicht nur, wenn ihr keine Positionen mehr zugeordnet sind.
pub fn delete_shift(connection: &Connection, shift_id: &str) -> Result<(), String> {
    let shift = find_shift(connection, shift_id)?;
    let positions: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM positions WHERE shift_id = ?1",
            params![shift_id],
            |row| row.get(0),
        )
        .map_err(db_error("Abhängigkeiten konnten nicht geprüft werden"))?;
    if positions > 0 {
        return Err(format!(
            "Die Schicht „{}“ hat noch {positions} Position(en) und kann nicht gelöscht werden. \
             Bitte stattdessen deaktivieren.",
            shift.name
        ));
    }
    connection
        .execute(
            "DELETE FROM shift_definitions WHERE id = ?1",
            params![shift_id],
        )
        .map_err(db_error("Schicht konnte nicht gelöscht werden"))?;
    mark_open_drafts_stale(connection)?;
    Ok(())
}

pub fn find_shift(connection: &Connection, shift_id: &str) -> Result<ShiftDefinition, String> {
    load_shifts(connection)?
        .into_iter()
        .find(|shift| shift.id == shift_id)
        .ok_or_else(|| format!("Schicht '{shift_id}' wurde nicht gefunden."))
}

// ---------------------------------------------------------------------------
// Positionen
// ---------------------------------------------------------------------------

fn check_position(connection: &Connection, position: &Position) -> Result<(), String> {
    position.check()?;
    find_shift(connection, &position.shift_id)
        .map_err(|_| "Die zugeordnete Schicht existiert nicht.".to_string())?;
    let duplicate: Option<String> = connection
        .query_row(
            "SELECT id FROM positions WHERE code = ?1 COLLATE NOCASE AND id <> ?2",
            params![position.code.trim(), position.id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error("Kürzel konnte nicht geprüft werden"))?;
    if duplicate.is_some() {
        return Err(format!(
            "Das Kürzel „{}“ ist bereits vergeben.",
            position.code.trim()
        ));
    }
    Ok(())
}

fn normalized_color(color: &Option<String>) -> Option<String> {
    color
        .as_ref()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
}

/// Legt eine Position an. Für bestehende Mitarbeiter wird **keine**
/// Berechtigung angelegt – sie gilt damit als „Nein“ (E7).
pub fn create_position(
    connection: &Connection,
    mut position: Position,
) -> Result<Position, String> {
    position.code = position.code.trim().to_string();
    position.name = position.name.trim().to_string();
    if position.id.trim().is_empty() {
        position.id = new_id(connection)?;
    }
    check_position(connection, &position)?;
    connection
        .execute(
            r#"
            INSERT INTO positions (id, code, name, shift_id, color, demand, active, sort_order)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                position.id,
                position.code,
                position.name,
                position.shift_id,
                normalized_color(&position.color),
                position.demand as i64,
                position.active,
                position.sort_order,
            ],
        )
        .map_err(db_error("Position konnte nicht angelegt werden"))?;
    mark_open_drafts_stale(connection)?;
    find_position(connection, &position.id)
}

/// Ändert Kürzel, Name, Schicht, Farbe, Bedarf, Aktiv-Status, Sortierung.
/// Gespeicherte Berechtigungen bleiben erhalten.
pub fn update_position(
    connection: &Connection,
    mut position: Position,
) -> Result<Position, String> {
    position.code = position.code.trim().to_string();
    position.name = position.name.trim().to_string();
    find_position(connection, &position.id)?;
    check_position(connection, &position)?;
    connection
        .execute(
            r#"
            UPDATE positions
            SET code = ?2, name = ?3, shift_id = ?4, color = ?5, demand = ?6, active = ?7,
                sort_order = ?8, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1
            "#,
            params![
                position.id,
                position.code,
                position.name,
                position.shift_id,
                normalized_color(&position.color),
                position.demand as i64,
                position.active,
                position.sort_order,
            ],
        )
        .map_err(db_error("Position konnte nicht gespeichert werden"))?;
    mark_open_drafts_stale(connection)?;
    find_position(connection, &position.id)
}

pub fn set_position_active(
    connection: &Connection,
    position_id: &str,
    active: bool,
) -> Result<Position, String> {
    let mut position = find_position(connection, position_id)?;
    position.active = active;
    update_position(connection, position)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionDependencies {
    pub shifts: u32,
    pub draft_assignments: u32,
    pub permissions: u32,
}

impl PositionDependencies {
    pub fn blocks_deletion(&self) -> bool {
        self.shifts > 0 || self.draft_assignments > 0
    }
}

pub fn position_dependencies(
    connection: &Connection,
    position_id: &str,
) -> Result<PositionDependencies, String> {
    let count = |sql: &str| -> Result<u32, String> {
        connection
            .query_row(sql, params![position_id], |row| row.get::<_, i64>(0))
            .map(|value| value as u32)
            .map_err(db_error("Abhängigkeiten konnten nicht geprüft werden"))
    };
    Ok(PositionDependencies {
        shifts: count("SELECT COUNT(*) FROM shifts WHERE position_id = ?1")?,
        draft_assignments: count(
            "SELECT COUNT(*) FROM schedule_draft_assignments WHERE position_id = ?1",
        )?,
        permissions: count(
            "SELECT COUNT(*) FROM employee_position_permissions WHERE position_id = ?1",
        )?,
    })
}

/// Löscht eine Position nur ohne abhängige Dienste und Entwurfsdienste.
/// Gespeicherte Berechtigungen der Position werden dabei mit entfernt.
pub fn delete_position(connection: &Connection, position_id: &str) -> Result<(), String> {
    let position = find_position(connection, position_id)?;
    let dependencies = position_dependencies(connection, position_id)?;
    if dependencies.blocks_deletion() {
        return Err(format!(
            "Die Position „{}“ wird in {} Dienst(en) und {} Entwurfsdienst(en) verwendet und kann nicht \
             gelöscht werden. Bitte stattdessen deaktivieren.",
            position.code, dependencies.shifts, dependencies.draft_assignments
        ));
    }
    connection
        .execute("DELETE FROM positions WHERE id = ?1", params![position_id])
        .map_err(db_error("Position konnte nicht gelöscht werden"))?;
    mark_open_drafts_stale(connection)?;
    Ok(())
}

pub fn find_position(connection: &Connection, position_id: &str) -> Result<Position, String> {
    load_positions(connection)?
        .into_iter()
        .find(|position| position.id == position_id)
        .ok_or_else(|| format!("Position '{position_id}' wurde nicht gefunden."))
}

// ---------------------------------------------------------------------------
// Übersicht für die Verwaltungsoberfläche (Schritt 3)
// ---------------------------------------------------------------------------

/// Schicht mit berechneten Werten (Dauer, Bedarfssumme der Positionen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftOverview {
    #[serde(flatten)]
    pub shift: ShiftDefinition,
    pub duration_min: i64,
    pub crosses_midnight: bool,
    /// Summe der Bedarfe der **aktiven** Positionen (E2).
    pub demand: u32,
    pub position_count: u32,
    pub workdays_label: String,
}

/// Position mit wirksamer Farbe und Abhängigkeiten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionOverview {
    #[serde(flatten)]
    pub position: Position,
    /// Positionsfarbe, sonst Schichtfarbe (E5).
    pub effective_color: String,
    pub inherits_color: bool,
    /// Position und Schicht aktiv.
    pub plannable: bool,
    pub dependencies: PositionDependencies,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogOverview {
    pub shifts: Vec<ShiftOverview>,
    pub positions: Vec<PositionOverview>,
}

pub fn catalog_overview(connection: &Connection) -> Result<CatalogOverview, String> {
    let catalog = load_catalog(connection)?;
    let shifts = catalog
        .shifts
        .iter()
        .map(|shift| ShiftOverview {
            duration_min: shift.duration_min(),
            crosses_midnight: shift.crosses_midnight(),
            demand: catalog.shift_demand(&shift.id),
            position_count: catalog
                .positions
                .iter()
                .filter(|p| p.shift_id == shift.id)
                .count() as u32,
            workdays_label: shift.workdays.label(),
            shift: shift.clone(),
        })
        .collect();
    let mut positions = Vec::new();
    for position in catalog.ordered_positions() {
        let shift = catalog.shift_of(position);
        positions.push(PositionOverview {
            effective_color: shift
                .map(|shift| position.effective_color(shift).to_string())
                .unwrap_or_else(|| position.color.clone().unwrap_or_default()),
            inherits_color: position.color.as_deref().is_none_or(str::is_empty),
            plannable: catalog.is_plannable(position),
            dependencies: position_dependencies(connection, &position.id)?,
            position: position.clone(),
        });
    }
    Ok(CatalogOverview { shifts, positions })
}

/// Eingabe einer Position aus der Oberfläche. Der Bedarf wird als Ganzzahl
/// mit Vorzeichen entgegengenommen, damit negative Werte mit einer klaren
/// Meldung abgelehnt werden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionInput {
    #[serde(default)]
    pub id: String,
    pub code: String,
    #[serde(default)]
    pub name: String,
    pub shift_id: String,
    #[serde(default)]
    pub color: Option<String>,
    pub demand: i64,
    pub active: bool,
    #[serde(default)]
    pub sort_order: i64,
}

impl PositionInput {
    pub fn into_position(self) -> Result<Position, String> {
        if self.demand < 0 {
            return Err("Der Personalbedarf darf nicht negativ sein.".into());
        }
        let demand = u32::try_from(self.demand)
            .map_err(|_| "Der Personalbedarf ist zu groß.".to_string())?;
        Ok(Position {
            id: self.id,
            code: self.code,
            name: self.name,
            shift_id: self.shift_id,
            color: self.color,
            demand,
            active: self.active,
            sort_order: self.sort_order,
        })
    }
}

// ---------------------------------------------------------------------------
// Einsatzberechtigungen
// ---------------------------------------------------------------------------

/// Alle gespeicherten Berechtigungen (fehlender Eintrag = „Nein“).
pub fn load_permissions(connection: &Connection) -> Result<Vec<PositionPermission>, String> {
    let mut statement = connection
        .prepare(
            "SELECT employee_id, position_id, allowed FROM employee_position_permissions ORDER BY employee_id, position_id",
        )
        .map_err(db_error("Berechtigungen konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(PositionPermission {
                employee_id: row.get(0)?,
                position_id: row.get(1)?,
                allowed: row.get(2)?,
            })
        })
        .map_err(db_error("Berechtigungen konnten nicht geladen werden"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(db_error("Berechtigungen konnten nicht verarbeitet werden"))
}

/// IDs der Positionen, für die ein Mitarbeiter berechtigt ist.
pub fn allowed_position_ids(
    connection: &Connection,
    employee_id: &str,
) -> Result<Vec<String>, String> {
    Ok(load_permissions(connection)?
        .into_iter()
        .filter(|permission| permission.employee_id == employee_id && permission.allowed)
        .map(|permission| permission.position_id)
        .collect())
}

fn set_permission_inner(
    connection: &Connection,
    permission: &PositionPermission,
) -> Result<(), String> {
    let employee: Option<String> = connection
        .query_row(
            "SELECT id FROM employees WHERE id = ?1",
            params![permission.employee_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error("Mitarbeiter konnte nicht geprüft werden"))?;
    if employee.is_none() {
        return Err(format!(
            "Mitarbeiter '{}' wurde nicht gefunden.",
            permission.employee_id
        ));
    }
    let position = find_position(connection, &permission.position_id)?;
    if permission.allowed {
        let shift = find_shift(connection, &position.shift_id)?;
        if !position.active || !shift.active {
            return Err(format!(
                "Die Position „{}“ ist inaktiv und kann nicht neu zugewiesen werden.",
                position.code
            ));
        }
    }
    connection
        .execute(
            r#"
            INSERT INTO employee_position_permissions (employee_id, position_id, allowed, updated_at)
            VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
            ON CONFLICT (employee_id, position_id)
            DO UPDATE SET allowed = excluded.allowed, updated_at = CURRENT_TIMESTAMP
            "#,
            params![permission.employee_id, permission.position_id, permission.allowed],
        )
        .map_err(db_error("Berechtigung konnte nicht gespeichert werden"))?;
    Ok(())
}

/// Setzt eine einzelne Berechtigung (Ja/Nein).
pub fn set_permission(
    connection: &Connection,
    permission: &PositionPermission,
) -> Result<(), String> {
    set_permission_inner(connection, permission)
}

/// Setzt mehrere Berechtigungen (Berechtigungsmatrix) – ganz oder gar nicht.
pub fn set_permissions(
    connection: &mut Connection,
    permissions: &[PositionPermission],
) -> Result<usize, String> {
    let transaction = connection
        .transaction()
        .map_err(db_error("Berechtigungen konnten nicht gespeichert werden"))?;
    for permission in permissions {
        set_permission_inner(&transaction, permission)?;
    }
    transaction
        .commit()
        .map_err(db_error("Berechtigungen konnten nicht gespeichert werden"))?;
    Ok(permissions.len())
}

// ---------------------------------------------------------------------------
// Berechtigungsmatrix und Übersicht (Phase 6, Schritt 4)
// ---------------------------------------------------------------------------

/// Mitarbeiter in der Berechtigungsmatrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixEmployee {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub excluded: bool,
}

/// Spalte der Matrix (alle Positionen; die Oberfläche blendet inaktive
/// Positionen nur ein, wenn dafür noch Berechtigungen gespeichert sind).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixPosition {
    pub id: String,
    pub code: String,
    pub name: String,
    pub shift_id: String,
    pub shift_name: String,
    pub shift_color: String,
    pub effective_color: String,
    /// Position und Schicht aktiv – nur dann darf neu freigegeben werden.
    pub assignable: bool,
    /// Schicht der Position aktiv (für die Kennzeichnung der Gruppe).
    pub shift_active: bool,
}

/// Schicht in der Matrix – auch ohne Positionen, damit eine neu angelegte
/// Schicht sichtbar bleibt und der Hinweis „Keine Position“ erscheinen kann.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixShift {
    pub id: String,
    pub name: String,
    pub color: String,
    pub active: bool,
    pub start_min: i64,
    pub end_min: i64,
    /// Alle Positionen der Schicht (aktiv und inaktiv).
    pub position_count: u32,
    /// Davon aktuell planbar (Position und Schicht aktiv).
    pub plannable_position_count: u32,
}

/// Anzahl und Kürzel der gültigen Berechtigungen eines Mitarbeiters
/// (nur Positionen, die aktiv und damit planbar sind).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeePermissionSummary {
    pub employee_id: String,
    pub count: u32,
    pub codes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionMatrix {
    pub employees: Vec<MatrixEmployee>,
    pub positions: Vec<MatrixPosition>,
    /// Alle Schichten in Anzeigereihenfolge (auch ohne Positionen).
    pub shifts: Vec<MatrixShift>,
    /// Nur Einträge mit „Ja“; fehlende Kombination = „Nein“.
    pub allowed: Vec<PositionPermission>,
    pub summaries: Vec<EmployeePermissionSummary>,
}

/// Liest die vollständige Berechtigungsmatrix (nur lesend).
pub fn permission_matrix(connection: &Connection) -> Result<PermissionMatrix, String> {
    let catalog = load_catalog(connection)?;

    let mut statement = connection
        .prepare(
            r#"
            SELECT id, TRIM(first_name || ' ' || last_name), active, exclude_from_auto_planning
            FROM employees
            ORDER BY active DESC, last_name COLLATE NOCASE, first_name COLLATE NOCASE
            "#,
        )
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?;
    let employees = statement
        .query_map([], |row| {
            Ok(MatrixEmployee {
                id: row.get(0)?,
                name: row.get(1)?,
                active: row.get(2)?,
                excluded: row.get(3)?,
            })
        })
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error("Mitarbeiter konnten nicht verarbeitet werden"))?;

    let positions: Vec<MatrixPosition> = catalog
        .ordered_positions()
        .into_iter()
        .filter_map(|position| {
            let shift = catalog.shift_of(position)?;
            Some(MatrixPosition {
                id: position.id.clone(),
                code: position.code.clone(),
                name: position.name.clone(),
                shift_id: shift.id.clone(),
                shift_name: shift.name.clone(),
                shift_color: shift.color.clone(),
                effective_color: position.effective_color(shift).to_string(),
                assignable: catalog.is_plannable(position),
                shift_active: shift.active,
            })
        })
        .collect();

    let mut ordered_shifts: Vec<&ShiftDefinition> = catalog.shifts.iter().collect();
    ordered_shifts.sort_by_key(|shift| (shift.sort_order, shift.name.to_lowercase()));
    let shifts: Vec<MatrixShift> = ordered_shifts
        .into_iter()
        .map(|shift| {
            let own: Vec<&Position> = catalog.positions_of_shift(&shift.id);
            MatrixShift {
                id: shift.id.clone(),
                name: shift.name.clone(),
                color: shift.color.clone(),
                active: shift.active,
                start_min: shift.start_min,
                end_min: shift.end_min,
                position_count: own.len() as u32,
                plannable_position_count: own
                    .iter()
                    .filter(|position| catalog.is_plannable(position))
                    .count() as u32,
            }
        })
        .collect();

    let allowed: Vec<PositionPermission> = load_permissions(connection)?
        .into_iter()
        .filter(|permission| permission.allowed)
        .collect();

    let summaries = employees
        .iter()
        .map(|employee| {
            let codes: Vec<String> = positions
                .iter()
                .filter(|position| position.assignable)
                .filter(|position| {
                    allowed.iter().any(|permission| {
                        permission.employee_id == employee.id
                            && permission.position_id == position.id
                    })
                })
                .map(|position| position.code.clone())
                .collect();
            EmployeePermissionSummary {
                employee_id: employee.id.clone(),
                count: codes.len() as u32,
                codes,
            }
        })
        .collect();

    Ok(PermissionMatrix {
        employees,
        positions,
        shifts,
        allowed,
        summaries,
    })
}

// ---------------------------------------------------------------------------
// Positionsdienste im produktiven Dienstplan (Phase 6, Schritt 7)
// ---------------------------------------------------------------------------

/// Prüft, ob eine Position an einem Tag neu eingetragen werden darf (Position
/// und Schicht aktiv, Tag innerhalb der Arbeitstage), und liefert Position
/// und Schicht für die historischen Angaben.
pub fn resolve_position_for_date(
    connection: &Connection,
    position_id: &str,
    date: chrono::NaiveDate,
) -> Result<(Position, ShiftDefinition), String> {
    let position = find_position(connection, position_id)?;
    let shift = find_shift(connection, &position.shift_id)?;
    if !position.active || !shift.active {
        return Err(format!(
            "Die Position „{}“ ist inaktiv und kann nicht neu eingetragen werden.",
            position.code
        ));
    }
    let bank_holiday = super::bank_holidays::between(connection, date, date)?.pop();
    let rule_date = super::bank_holidays::rule_date(date, bank_holiday.is_some());
    if !shift.workdays.applies_to(rule_date) {
        let reason = bank_holiday.map_or(String::new(), |day| {
            format!(
                " {} ist Bank-/Versicherungsfeiertag und gilt wie ein Sonntag.",
                day.name
            )
        });
        return Err(format!(
            "Die Position „{}“ findet an diesem Tag nicht statt (Schicht „{}“: {}).{reason}",
            position.code,
            shift.name,
            shift.workdays.label()
        ));
    }
    Ok((position, shift))
}

/// Verbindliche Prüfung einer manuellen Positionszuweisung (Phase 6,
/// Schritt 8): Mitarbeiter vorhanden und aktiv, Position und Schicht aktiv,
/// Arbeitstag der Schicht und **ausdrückliche Berechtigung**. Dieselbe Regel
/// wie im Generator und in der Validierung; das Frontend zeigt sie nur an.
pub fn check_manual_assignment(
    connection: &Connection,
    employee_id: &str,
    position_id: &str,
    date: chrono::NaiveDate,
) -> Result<(Position, ShiftDefinition), String> {
    let employee: Option<(String, bool)> = connection
        .query_row(
            "SELECT TRIM(first_name || ' ' || last_name), active FROM employees WHERE id = ?1",
            params![employee_id],
            |row| Ok((row.get(0)?, row.get::<_, i64>(1)? != 0)),
        )
        .optional()
        .map_err(|error| format!("Mitarbeiter konnte nicht geprüft werden: {error}"))?;
    let Some((name, active)) = employee else {
        return Err(format!("Unbekannter Mitarbeiter „{employee_id}“."));
    };
    if !active {
        return Err(format!(
            "{name} ist inaktiv und kann keine Position übernehmen."
        ));
    }
    let (position, shift) = resolve_position_for_date(connection, position_id, date)?;
    let allowed: bool = connection
        .query_row(
            "SELECT allowed FROM employee_position_permissions WHERE employee_id = ?1 AND position_id = ?2",
            params![employee_id, position.id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .optional()
        .map_err(|error| format!("Berechtigung konnte nicht geprüft werden: {error}"))?
        .unwrap_or(false);
    if !allowed {
        return Err(format!(
            "{name} hat keine Berechtigung für die Position „{}“.",
            position.code
        ));
    }
    Ok((position, shift))
}
