//! Benutzerkonten und Sicherheitsprotokoll in der Datenbank (Migration v5).
//!
//! In der Datenbank liegen nur Lebenslauf-Daten der Konten (Name, Rolle,
//! aktiv, Zeitstempel). **Passwörter, Hashes und Schlüssel liegen nicht in
//! der Datenbank**, die Passwortprüfung ist das Entschlüsseln der Schlüsselhülle
//! im Keystore (Entscheidung D1, Variante B).

use super::access::{Actor, Role};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const MAX_USERNAME_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub role: Role,
    pub active: bool,
    pub must_change_password: bool,
    pub created_at: String,
    pub last_login_at: Option<String>,
    pub password_changed_at: Option<String>,
}

fn db(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

/// Prüft und bereinigt einen Benutzernamen (sichtbar, ohne Steuerzeichen).
pub fn clean_username(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Bitte einen Benutzernamen eingeben.".to_string());
    }
    if name.chars().count() > MAX_USERNAME_CHARS {
        return Err(format!(
            "Der Benutzername darf höchstens {MAX_USERNAME_CHARS} Zeichen lang sein."
        ));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err("Der Benutzername enthält ungültige Zeichen.".to_string());
    }
    Ok(name.to_string())
}

const COLUMNS: &str =
    "id, username, role, active, must_change_password, created_at, last_login_at, password_changed_at";

fn map_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserRecord> {
    let role: String = row.get(2)?;
    Ok(UserRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        role: Role::from_db(&role).unwrap_or(Role::Dienstplanverantwortlicher),
        active: row.get::<_, i64>(3)? != 0,
        must_change_password: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
        last_login_at: row.get(6)?,
        password_changed_at: row.get(7)?,
    })
}

pub fn get_user(connection: &Connection, id: &str) -> Result<Option<UserRecord>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM users WHERE id = ?1"),
            params![id],
            map_user,
        )
        .optional()
        .map_err(db("Benutzer konnte nicht gelesen werden"))
}

pub fn list_users(connection: &Connection) -> Result<Vec<UserRecord>, String> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT {COLUMNS} FROM users ORDER BY active DESC, role, created_at, id"
        ))
        .map_err(db("Benutzer konnten nicht gelesen werden"))?;
    let rows = statement
        .query_map([], map_user)
        .map_err(db("Benutzer konnten nicht gelesen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Benutzer konnten nicht gelesen werden"))
}

pub fn active_user_with_role(
    connection: &Connection,
    role: Role,
) -> Result<Option<UserRecord>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM users WHERE role = ?1 AND active = 1"),
            params![role.as_db()],
            map_user,
        )
        .optional()
        .map_err(db("Benutzer konnte nicht gelesen werden"))
}

pub fn insert_user(
    connection: &Connection,
    id: &str,
    username: &str,
    role: Role,
    must_change_password: bool,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO users (id, username, role, active, must_change_password) \
             VALUES (?1, ?2, ?3, 1, ?4)",
            params![id, username, role.as_db(), must_change_password],
        )
        .map(|_| ())
        .map_err(|error| {
            let text = error.to_string();
            if text.contains("UNIQUE") {
                "Dieser Benutzername ist bereits vergeben, oder die Rolle ist bereits mit einem aktiven Konto besetzt."
                    .to_string()
            } else {
                format!("Benutzer konnte nicht angelegt werden: {text}")
            }
        })
}

pub fn deactivate_user(connection: &Connection, id: &str) -> Result<(), String> {
    connection
        .execute("UPDATE users SET active = 0 WHERE id = ?1", params![id])
        .map(|_| ())
        .map_err(db("Benutzer konnte nicht deaktiviert werden"))
}

pub fn mark_login(connection: &Connection, id: &str) -> Result<(), String> {
    connection
        .execute(
            "UPDATE users SET last_login_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?1",
            params![id],
        )
        .map(|_| ())
        .map_err(db("Anmeldezeit konnte nicht gespeichert werden"))
}

pub fn mark_password_changed(
    connection: &Connection,
    id: &str,
    must_change_password: bool,
) -> Result<(), String> {
    connection
        .execute(
            "UPDATE users SET password_changed_at = strftime('%Y-%m-%dT%H:%M:%SZ','now'), \
             must_change_password = ?2 WHERE id = ?1",
            params![id, must_change_password],
        )
        .map(|_| ())
        .map_err(db("Passwortänderung konnte nicht gespeichert werden"))
}

/// Stellt in der **laufenden Transaktion** fest, ob die Identität noch ein
/// aktives Konto mit der behaupteten Rolle ist. Das schützt vor einer
/// zwischenzeitlichen Deaktivierung zwischen Anmeldung und Freigabe.
pub fn verify_actor_is(
    connection: &Connection,
    actor: &Actor,
    required: Role,
) -> Result<(), String> {
    let row: Option<(String, i64)> = connection
        .query_row(
            "SELECT role, active FROM users WHERE id = ?1",
            params![actor.user_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(db("Benutzer konnte nicht geprüft werden"))?;
    match row {
        Some((role, 1)) if role == required.as_db() && actor.role == required => Ok(()),
        _ => Err(format!(
            "Diese Aktion ist nur für den {} mit aktivem Konto erlaubt.",
            required.label()
        )),
    }
}

/// Hängt ein Ereignis an das unveränderliche Sicherheitsprotokoll an.
/// `detail` darf **nie** Passwörter, Schlüssel oder Hüllen enthalten.
pub fn record_event(
    connection: &Connection,
    kind: &str,
    actor: Option<&Actor>,
    subject_user_id: Option<&str>,
    detail: &str,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO security_events (kind, actor_user_id, actor_username, actor_role, subject_user_id, detail) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                kind,
                actor.map(|a| a.user_id.as_str()),
                actor.map(|a| a.username.as_str()),
                actor.map(|a| a.role.as_db()),
                subject_user_id,
                detail
            ],
        )
        .map(|_| ())
        .map_err(db("Sicherheitsprotokoll konnte nicht geschrieben werden"))
}
