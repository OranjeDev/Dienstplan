//! Gemeinsame Testhilfen: feste Testkonten mit erfundenen Namen. Nur für Tests.

use super::access::{Actor, Role};
use rusqlite::{params, Connection};

pub const LEADER_ID: &str = "test-leader";
pub const PLANNER_ID: &str = "test-planner";

pub fn leader() -> Actor {
    Actor {
        user_id: LEADER_ID.into(),
        username: "Anna Beispiel".into(),
        role: Role::Objektleiter,
    }
}

pub fn planner() -> Actor {
    Actor {
        user_id: PLANNER_ID.into(),
        username: "Berta Planung".into(),
        role: Role::Dienstplanverantwortlicher,
    }
}

/// Legt die beiden Testkonten in der Datenbank an (Migration v5 muss gelaufen sein).
pub fn seed_accounts(connection: &Connection) {
    for actor in [leader(), planner()] {
        connection
            .execute(
                "INSERT OR IGNORE INTO users (id, username, role) VALUES (?1, ?2, ?3)",
                params![actor.user_id, actor.username, actor.role.as_db()],
            )
            .unwrap();
    }
}
