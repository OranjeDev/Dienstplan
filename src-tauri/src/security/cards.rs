//! Registrierte Ausweise (Tabelle `card_credentials`, Migration v6).
//!
//! Gespeichert wird nie die Kartennummer, nur ihr HMAC-Prüfwert. Zeilen werden
//! nie gelöscht; eine gesperrte Karte bleibt gesperrt und kann nicht erneut
//! angelernt werden. Je Konto höchstens zwei aktive Karten; die letzte aktive
//! Karte des Objektleiters kann nicht gesperrt werden (Datenbank-Trigger).

use super::access::{Actor, Role};
use super::crypto;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const MAX_ACTIVE_CARDS: i64 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardRecord {
    pub id: String,
    pub active: bool,
    pub created_at: String,
    pub revoked_at: Option<String>,
    pub revoke_reason: String,
}

fn db(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

/// Hat irgendein aktiver Objektleiter eine aktive Karte?
pub fn leader_card_exists(connection: &Connection) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM card_credentials c JOIN users u ON u.id = c.user_id \
             WHERE c.status = 'aktiv' AND u.active = 1 AND u.role = 'objektleiter')",
            [],
            |row| row.get(0),
        )
        .map_err(db("Ausweise konnten nicht geprüft werden"))
}

/// Konto und Kartendatensatz zu einem Prüfwert – nur aktive Karte und aktives Konto.
pub fn find_active(
    connection: &Connection,
    mac: &str,
    key_id: &str,
) -> Result<Option<(Actor, String)>, String> {
    let row: Option<(String, String, String, String)> = connection
        .query_row(
            "SELECT u.id, u.username, u.role, c.id FROM card_credentials c JOIN users u ON u.id = c.user_id \
             WHERE c.card_hmac = ?1 AND c.key_id = ?2 AND c.status = 'aktiv' AND u.active = 1",
            params![mac, key_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(db("Ausweis konnte nicht geprüft werden"))?;
    Ok(row.and_then(|(user_id, username, role, card_id)| {
        Role::from_db(&role).map(|role| {
            (
                Actor {
                    user_id,
                    username,
                    role,
                },
                card_id,
            )
        })
    }))
}

/// Wurde diese Karte schon einmal registriert (auch gesperrt)?
pub fn known(connection: &Connection, mac: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM card_credentials WHERE card_hmac = ?1)",
            params![mac],
            |row| row.get(0),
        )
        .map_err(db("Ausweis konnte nicht geprüft werden"))
}

pub fn active_count(connection: &Connection, user_id: &str) -> Result<i64, String> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM card_credentials WHERE user_id = ?1 AND status = 'aktiv'",
            params![user_id],
            |row| row.get(0),
        )
        .map_err(db("Ausweise konnten nicht gezählt werden"))
}

pub fn insert(
    connection: &Connection,
    user_id: &str,
    mac: &str,
    key_id: &str,
    created_by: &str,
) -> Result<String, String> {
    let id = crypto::to_hex(&crypto::random_bytes::<16>()?);
    connection
        .execute(
            "INSERT INTO card_credentials (id, user_id, card_hmac, key_id, status, created_by_user_id) \
             VALUES (?1, ?2, ?3, ?4, 'aktiv', ?5)",
            params![id, user_id, mac, key_id, created_by],
        )
        .map_err(|error| {
            let text = error.to_string();
            if text.contains("UNIQUE") {
                "Diese Karte ist bereits registriert (auch gesperrte Karten bleiben gesperrt).".to_string()
            } else {
                format!("Ausweis konnte nicht gespeichert werden: {text}")
            }
        })?;
    Ok(id)
}

pub fn revoke(
    connection: &Connection,
    card_record_id: &str,
    user_id: &str,
    revoked_by: &str,
    reason: &str,
) -> Result<(), String> {
    let changed = connection
        .execute(
            "UPDATE card_credentials SET status = 'gesperrt', revoked_at = strftime('%Y-%m-%dT%H:%M:%SZ','now'), \
             revoked_by_user_id = ?3, revoke_reason = ?4 WHERE id = ?1 AND user_id = ?2 AND status = 'aktiv'",
            params![card_record_id, user_id, revoked_by, reason],
        )
        .map_err(|error| format!("Ausweis konnte nicht gesperrt werden: {error}"))?;
    if changed != 1 {
        return Err("Diese Karte ist nicht (mehr) aktiv.".to_string());
    }
    Ok(())
}

pub fn list(connection: &Connection, user_id: &str) -> Result<Vec<CardRecord>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, status, created_at, revoked_at, revoke_reason FROM card_credentials \
             WHERE user_id = ?1 ORDER BY created_at, rowid",
        )
        .map_err(db("Ausweise konnten nicht gelesen werden"))?;
    let rows = statement
        .query_map(params![user_id], |row| {
            Ok(CardRecord {
                id: row.get(0)?,
                active: row.get::<_, String>(1)? == "aktiv",
                created_at: row.get(2)?,
                revoked_at: row.get(3)?,
                revoke_reason: row.get(4)?,
            })
        })
        .map_err(db("Ausweise konnten nicht gelesen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Ausweise konnten nicht gelesen werden"))
}
