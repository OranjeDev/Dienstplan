//! Mitarbeiter für die Planung laden. Gemeinsame Grundlage von
//! [`super::repository`] und [`super::settings_repository`].

use super::model::{shift_kind_for_name, PlanEmployee, ShiftSet};
use rusqlite::Connection;
use std::collections::BTreeMap;

/// Erlaubte Schichttypen je Mitarbeiter: mindestens eine Positionsfreigabe auf
/// einer aktiven Position einer aktiven Katalogschicht gleichen Namens.
pub(super) fn load_allowed_shifts(
    connection: &Connection,
) -> Result<BTreeMap<String, ShiftSet>, String> {
    let error = |error| format!("Positionsfreigaben konnten nicht geladen werden: {error}");
    let mut statement = connection
        .prepare(
            r#"
            SELECT p.employee_id, s.name
            FROM employee_position_permissions p
            JOIN positions o ON o.id = p.position_id
            JOIN shift_definitions s ON s.id = o.shift_id
            WHERE p.allowed = 1 AND o.active = 1 AND s.active = 1
            "#,
        )
        .map_err(error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(error)?;
    let mut allowed: BTreeMap<String, ShiftSet> = BTreeMap::new();
    for row in rows {
        let (employee_id, shift_name) = row.map_err(error)?;
        if let Some(kind) = shift_kind_for_name(&shift_name) {
            allowed.entry(employee_id).or_default().insert(kind);
        }
    }
    Ok(allowed)
}

pub fn load_employees(connection: &Connection) -> Result<Vec<PlanEmployee>, String> {
    let allowed = load_allowed_shifts(connection)?;
    let mut statement = connection
        .prepare(
            r#"
            SELECT id, first_name, last_name, active,
                   contract_type, exclude_from_auto_planning, auto_planning_note
            FROM employees
            ORDER BY id
            "#,
        )
        .map_err(|error| format!("Mitarbeiter konnten nicht geladen werden: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let first: String = row.get(1)?;
            let last: String = row.get(2)?;
            Ok(PlanEmployee {
                allowed: allowed.get(&id).copied().unwrap_or_default(),
                id,
                display_name: format!("{first} {last}").trim().to_string(),
                active: row.get(3)?,
                contract_type: row.get(4)?,
                excluded: row.get(5)?,
                exclusion_note: row.get(6)?,
            })
        })
        .map_err(|error| format!("Mitarbeiter konnten nicht geladen werden: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Mitarbeiter konnten nicht verarbeitet werden: {error}"))
}
