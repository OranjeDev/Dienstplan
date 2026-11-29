//! Versionierte SQLite-Migrationen auf Basis von `PRAGMA user_version`.
//!
//! Ablauf:
//! 1. Das Basisschema (Version 0) wird weiterhin über `create_schema`
//!    (`CREATE TABLE IF NOT EXISTS`) angelegt.
//! 2. Liegt `user_version` unter [`LATEST_VERSION`] und enthält die Datenbank
//!    bereits Daten, wird **vorher** mit `VACUUM INTO` eine konsistente
//!    Sicherung im Ordner `backups` angelegt. Schlägt die Sicherung fehl,
//!    wird keine Migration ausgeführt.
//! 3. Jede Migration läuft in einer eigenen Transaktion und setzt dort auch
//!    `user_version`. Bei einem Fehler wird zurückgerollt.
//! 4. Alle Migrationen sind rein additiv und idempotent.

use rusqlite::{params, Connection, Transaction};
use std::fs;
use std::path::{Path, PathBuf};

/// Höchste von dieser Programmversion unterstützte Schemaversion.
pub const LATEST_VERSION: i64 = 7;

pub fn user_version(connection: &Connection) -> Result<i64, String> {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| format!("Schemaversion konnte nicht gelesen werden: {error}"))
}

/// Prüft, ob in den Basistabellen bereits Daten vorhanden sind.
fn has_user_data(connection: &Connection) -> Result<bool, String> {
    let count: i64 = connection
        .query_row(
            r#"
            SELECT
                (SELECT COUNT(*) FROM employees)
              + (SELECT COUNT(*) FROM free_requests)
              + (SELECT COUNT(*) FROM shifts)
            "#,
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Datenbestand konnte nicht geprüft werden: {error}"))?;

    Ok(count > 0)
}

/// Legt eine konsistente Kopie der Datenbank an und prüft sie.
pub fn backup_database(
    connection: &Connection,
    backup_dir: &Path,
    from_version: i64,
) -> Result<PathBuf, String> {
    fs::create_dir_all(backup_dir).map_err(|error| {
        format!(
            "Sicherungsverzeichnis konnte nicht erstellt werden ({}): {error}",
            backup_dir.display()
        )
    })?;

    let timestamp: String = connection
        .query_row(
            "SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Zeitstempel konnte nicht ermittelt werden: {error}"))?;

    let mut backup_path = backup_dir.join(format!("dienstplan-v{from_version}-{timestamp}.db"));
    let mut suffix = 1;
    while backup_path.exists() {
        backup_path = backup_dir.join(format!(
            "dienstplan-v{from_version}-{timestamp}-{suffix}.db"
        ));
        suffix += 1;
    }

    let target = backup_path.to_string_lossy().to_string();
    connection
        .execute("VACUUM INTO ?1", params![target])
        .map_err(|error| format!("Datenbanksicherung fehlgeschlagen ({target}): {error}"))?;

    let backup = Connection::open(&backup_path)
        .map_err(|error| format!("Sicherung konnte nicht geöffnet werden ({target}): {error}"))?;
    let check: String = backup
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|error| format!("Sicherung konnte nicht geprüft werden ({target}): {error}"))?;
    if check != "ok" {
        return Err(format!("Sicherung ist fehlerhaft ({target}): {check}"));
    }

    Ok(backup_path)
}

/// Führt alle ausstehenden Migrationen aus.
///
/// Gibt den Pfad der angelegten Sicherung zurück, falls eine erstellt wurde.
pub fn run_migrations(
    connection: &mut Connection,
    backup_dir: &Path,
) -> Result<Option<PathBuf>, String> {
    let current = user_version(connection)?;

    if current > LATEST_VERSION {
        return Err(format!(
            "Die Datenbank hat Schemaversion {current}, diese Programmversion unterstützt \
             höchstens Version {LATEST_VERSION}. Bitte eine aktuelle Programmversion verwenden."
        ));
    }

    if current == LATEST_VERSION {
        return Ok(None);
    }

    let backup = if has_user_data(connection)? {
        Some(backup_database(connection, backup_dir, current)?)
    } else {
        None
    };

    for version in (current + 1)..=LATEST_VERSION {
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Migration {version}: Transaktion fehlgeschlagen: {error}"))?;

        apply_migration(&transaction, version)
            .map_err(|error| format!("Migration {version} fehlgeschlagen: {error}"))?;

        transaction
            .pragma_update(None, "user_version", version)
            .map_err(|error| format!("Migration {version}: Version nicht gesetzt: {error}"))?;

        transaction
            .commit()
            .map_err(|error| format!("Migration {version}: Commit fehlgeschlagen: {error}"))?;
    }

    Ok(backup)
}

fn apply_migration(transaction: &Transaction, version: i64) -> rusqlite::Result<()> {
    match version {
        1 => migration_v1(transaction),
        2 => migration_v2(transaction),
        3 => migration_v3(transaction),
        4 => migration_v4(transaction),
        5 => migration_v5(transaction),
        6 => migration_v6(transaction),
        7 => migration_v7(transaction),
        _ => Err(rusqlite::Error::InvalidParameterName(format!(
            "Unbekannte Migration {version}"
        ))),
    }
}

fn column_exists(transaction: &Transaction, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut statement = transaction.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn add_column_if_missing(
    transaction: &Transaction,
    table: &str,
    column: &str,
    definition: &str,
) -> rusqlite::Result<()> {
    if !column_exists(transaction, table, column)? {
        transaction.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {definition};"
        ))?;
    }
    Ok(())
}

/// Migration v1:
/// - Tagdienst-Berechtigung für individuelle Profile
/// - Ausschluss von der automatischen Dienstplanung (inkl. Grund)
/// - Tabellen für gespeicherte Generator-Entwürfe
fn migration_v1(transaction: &Transaction) -> rusqlite::Result<()> {
    add_column_if_missing(
        transaction,
        "employees",
        "individual_day",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    add_column_if_missing(
        transaction,
        "employees",
        "exclude_from_auto_planning",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    add_column_if_missing(
        transaction,
        "employees",
        "auto_planning_note",
        "TEXT NOT NULL DEFAULT ''",
    )?;

    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schedule_drafts (
            id TEXT PRIMARY KEY NOT NULL,
            plan_year INTEGER NOT NULL,
            plan_month INTEGER NOT NULL CHECK (plan_month BETWEEN 1 AND 12),
            status TEXT NOT NULL DEFAULT 'Entwurf'
                CHECK (status IN ('Entwurf', 'Übernommen', 'Verworfen')),
            title TEXT NOT NULL DEFAULT '',
            generator_version TEXT NOT NULL,
            seed INTEGER NOT NULL,
            config_json TEXT NOT NULL,
            report_json TEXT NOT NULL DEFAULT '{}',
            base_fingerprint TEXT NOT NULL,
            is_stale INTEGER NOT NULL DEFAULT 0,
            stale_since TEXT,
            validated_at TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            applied_at TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_schedule_drafts_month
            ON schedule_drafts(plan_year, plan_month, status);

        CREATE TABLE IF NOT EXISTS schedule_draft_assignments (
            id TEXT PRIMARY KEY NOT NULL,
            draft_id TEXT NOT NULL,
            employee_id TEXT NOT NULL,
            shift_date TEXT NOT NULL,
            shift_type TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'generiert'
                CHECK (source IN ('generiert', 'manuell')),
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (draft_id)
                REFERENCES schedule_drafts(id)
                ON DELETE CASCADE,

            FOREIGN KEY (employee_id)
                REFERENCES employees(id)
                ON DELETE CASCADE,

            UNIQUE (draft_id, employee_id, shift_date)
        );

        CREATE INDEX IF NOT EXISTS idx_draft_assignments_draft
            ON schedule_draft_assignments(draft_id);
        "#,
    )?;

    Ok(())
}

/// Ausgangskonfiguration der Schichten (Phase 6, Abschnitt 3 der Freigabe):
/// (Name, Farbe, Beginn, Ende, Arbeitstage-Bitmaske, Nachtregeln, Sortierung, Positionen).
/// Reine Startdaten der Migration – die Planungslogik kennt keine festen Schichten.
/// (Name, Farbe, Beginn, Ende, Arbeitstage, Nachtregeln, Sortierung, Positionskürzel)
type SeedShift = (
    &'static str,
    &'static str,
    i64,
    i64,
    i64,
    bool,
    i64,
    &'static [&'static str],
);

const V2_SEED_SHIFTS: [SeedShift; 4] = [
    (
        "Früh",
        "#f2c65f",
        6 * 60,
        14 * 60,
        0b111_1111,
        false,
        10,
        &["LF", "IK1F", "IK2F"],
    ),
    (
        "Spät",
        "#df9b55",
        14 * 60,
        22 * 60,
        0b111_1111,
        false,
        20,
        &["LS", "IK1S", "IK2S"],
    ),
    (
        "Nacht",
        "#8fb4e3",
        22 * 60,
        6 * 60,
        0b111_1111,
        true,
        30,
        &["LN", "IK1N"],
    ),
    (
        "IK3",
        "#c4ee8f",
        8 * 60,
        16 * 60,
        0b001_1111,
        false,
        40,
        &["IK3"],
    ),
];

/// Zeiten der bisherigen festen Schichttypen (Planungsmodell 1) für die
/// historische Speicherung von Altdiensten: (Typ, Beginn, Dauer, Nachtregeln).
const V1_LEGACY_TIMES: [(&str, i64, i64, bool); 4] = [
    ("Früh", 6 * 60, 8 * 60, false),
    ("Tag", 8 * 60, 8 * 60, false),
    ("Spät", 14 * 60, 8 * 60, false),
    ("Nacht", 22 * 60, 8 * 60, true),
];

/// Version 4 (Phase 7 / Schritt 5): Dienstplanfreigabe und Freigabehistorie.
///
/// Ausschließlich **neue** Tabellen; Entwürfe, Dienste, Urlaub und Statuswerte
/// bleiben unverändert (die Entwurfsstatus „Entwurf“/„Übernommen“/„Verworfen“
/// werden nicht umgedeutet). Die Historie ist unveränderlich: Löschen ist
/// grundsätzlich gesperrt, bei Freigaben ist nur der Übergang
/// „freigegeben“ → „zurückgezogen“ erlaubt, Positionen und Ereignisse sind
/// schreibgeschützt. Je Monat kann höchstens eine Freigabe aktiv sein.
///
/// - `schedule_releases`: eine Zeile je Planversion eines Monats
/// - `schedule_release_items`: unveränderlicher Stand der Dienste zum Freigabezeitpunkt
/// - `schedule_release_events`: Ereignisprotokoll (freigegeben, zurückgezogen)
fn migration_v4(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schedule_releases (
            id TEXT PRIMARY KEY NOT NULL,
            plan_year INTEGER NOT NULL,
            plan_month INTEGER NOT NULL CHECK (plan_month BETWEEN 1 AND 12),
            version INTEGER NOT NULL CHECK (version >= 1),
            status TEXT NOT NULL CHECK (status IN ('freigegeben', 'zurückgezogen')),
            source TEXT NOT NULL CHECK (source IN ('entwurf', 'dienstplan')),
            draft_id TEXT,
            planning_model INTEGER NOT NULL,
            fingerprint TEXT NOT NULL,
            content_hash TEXT NOT NULL,
            previous_release_id TEXT,
            approved_by TEXT NOT NULL,
            approved_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            withdrawn_by TEXT,
            withdrawn_at TEXT,
            withdraw_reason TEXT,
            check_json TEXT NOT NULL DEFAULT '{}',
            UNIQUE (plan_year, plan_month, version)
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_schedule_releases_active
            ON schedule_releases(plan_year, plan_month) WHERE status = 'freigegeben';

        CREATE TABLE IF NOT EXISTS schedule_release_items (
            release_id TEXT NOT NULL,
            employee_id TEXT NOT NULL,
            employee_name TEXT NOT NULL,
            shift_date TEXT NOT NULL,
            label TEXT NOT NULL,
            position_id TEXT,
            PRIMARY KEY (release_id, employee_id, shift_date),
            FOREIGN KEY (release_id) REFERENCES schedule_releases(id)
        );

        CREATE TABLE IF NOT EXISTS schedule_release_events (
            id TEXT PRIMARY KEY NOT NULL,
            release_id TEXT NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('freigegeben', 'zurückgezogen')),
            actor TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            occurred_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (release_id) REFERENCES schedule_releases(id)
        );

        CREATE TRIGGER IF NOT EXISTS trg_releases_no_delete
        BEFORE DELETE ON schedule_releases
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_releases_only_withdraw
        BEFORE UPDATE ON schedule_releases
        WHEN OLD.status <> 'freigegeben'
          OR NEW.status <> 'zurückgezogen'
          OR NEW.id <> OLD.id OR NEW.plan_year <> OLD.plan_year OR NEW.plan_month <> OLD.plan_month
          OR NEW.version <> OLD.version OR NEW.source <> OLD.source
          OR COALESCE(NEW.draft_id, '') <> COALESCE(OLD.draft_id, '')
          OR NEW.planning_model <> OLD.planning_model OR NEW.fingerprint <> OLD.fingerprint
          OR NEW.content_hash <> OLD.content_hash
          OR COALESCE(NEW.previous_release_id, '') <> COALESCE(OLD.previous_release_id, '')
          OR NEW.approved_by <> OLD.approved_by OR NEW.approved_at <> OLD.approved_at
          OR NEW.check_json <> OLD.check_json
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_release_items_immutable_update
        BEFORE UPDATE ON schedule_release_items
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_release_items_immutable_delete
        BEFORE DELETE ON schedule_release_items
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_release_events_immutable_update
        BEFORE UPDATE ON schedule_release_events
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_release_events_immutable_delete
        BEFORE DELETE ON schedule_release_events
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;
        "#,
    )
}

/// Version 7: Wochenstunden entfallen. Bisher bedeuteten 0 Wochenstunden „nie
/// automatisch einplanen“; dies wird einmalig auf den Ausschluss übertragen.
/// Die Spalte `weekly_hours` bleibt erhalten, wird aber nicht mehr verwendet.
fn migration_v7(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        UPDATE employees
        SET exclude_from_auto_planning = 1,
            auto_planning_note = CASE WHEN TRIM(auto_planning_note) = ''
                THEN 'Bisher 0 Wochenstunden' ELSE auto_planning_note END
        WHERE weekly_hours <= 0 AND exclude_from_auto_planning = 0;
        "#,
    )
}

/// Version 6: registrierte Ausweise. Ausschließlich eine **neue** Tabelle;
/// Benutzer, Rollen, Freigaben und Dienstplandaten bleiben unverändert.
/// Gespeichert wird nur der HMAC-Prüfwert der Kartenkennung.
fn migration_v6(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS card_credentials (
            id TEXT PRIMARY KEY NOT NULL,
            user_id TEXT NOT NULL,
            card_hmac TEXT NOT NULL,
            key_id TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('aktiv', 'gesperrt')),
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
            created_by_user_id TEXT NOT NULL,
            revoked_at TEXT,
            revoked_by_user_id TEXT,
            revoke_reason TEXT NOT NULL DEFAULT '',
            FOREIGN KEY (user_id) REFERENCES users(id)
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_card_credentials_hmac ON card_credentials (card_hmac);

        CREATE TRIGGER IF NOT EXISTS trg_cards_no_delete
        BEFORE DELETE ON card_credentials
        BEGIN SELECT RAISE(ABORT, 'Ausweise werden nie gelöscht, nur gesperrt'); END;

        CREATE TRIGGER IF NOT EXISTS trg_cards_only_revoke
        BEFORE UPDATE ON card_credentials
        WHEN OLD.status <> 'aktiv' OR NEW.status <> 'gesperrt'
          OR NEW.id <> OLD.id OR NEW.user_id <> OLD.user_id OR NEW.card_hmac <> OLD.card_hmac
          OR NEW.key_id <> OLD.key_id OR NEW.created_at <> OLD.created_at
          OR NEW.created_by_user_id <> OLD.created_by_user_id
        BEGIN SELECT RAISE(ABORT, 'Ein Ausweis kann nur einmal gesperrt werden'); END;

        CREATE TRIGGER IF NOT EXISTS trg_cards_max_two
        BEFORE INSERT ON card_credentials
        WHEN NEW.status = 'aktiv'
          AND (SELECT COUNT(*) FROM card_credentials WHERE user_id = NEW.user_id AND status = 'aktiv') >= 2
        BEGIN SELECT RAISE(ABORT, 'Höchstens zwei aktive Ausweise je Konto'); END;

        CREATE TRIGGER IF NOT EXISTS trg_cards_keep_last_leader_card
        BEFORE UPDATE ON card_credentials
        WHEN NEW.status = 'gesperrt'
          AND (SELECT role FROM users WHERE id = OLD.user_id) = 'objektleiter'
          AND (SELECT COUNT(*) FROM card_credentials WHERE user_id = OLD.user_id AND status = 'aktiv') <= 1
        BEGIN SELECT RAISE(ABORT, 'Die letzte Karte des Objektleiters kann nicht gesperrt werden'); END;
        "#,
    )
}

/// Version 5 (Phase 7 / Schritt 6, Implementierungsphase 1): lokale
/// Benutzerverwaltung.
///
/// - `users`: Konten (Name, Rolle, aktiv, Zeitstempel). **Keine** Passwörter,
///   Hashes oder Schlüssel – die Passwortprüfung ist das Entschlüsseln der
///   Schlüsselhülle im Keystore.
/// - `security_events`: unveränderliches Sicherheitsprotokoll.
/// - `schedule_releases` / `schedule_release_events`: nur **neue, nullable**
///   Identitätsspalten. Bestehende Zeilen bleiben unverändert und behalten
///   `identity_verified = 0` („Historischer Eintrag – ursprüngliche Identität
///   nicht verifiziert“); sie werden nie einem Konto zugeordnet.
fn migration_v5(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY NOT NULL,
            username TEXT NOT NULL COLLATE NOCASE,
            role TEXT NOT NULL CHECK (role IN ('objektleiter', 'dienstplanverantwortlicher')),
            active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
            must_change_password INTEGER NOT NULL DEFAULT 0 CHECK (must_change_password IN (0, 1)),
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
            last_login_at TEXT,
            password_changed_at TEXT
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_users_username ON users (username COLLATE NOCASE);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_users_one_active_per_role ON users (role) WHERE active = 1;

        CREATE TRIGGER IF NOT EXISTS trg_users_no_delete
        BEFORE DELETE ON users
        BEGIN SELECT RAISE(ABORT, 'Benutzerkonten werden nie gelöscht, nur deaktiviert'); END;

        CREATE TRIGGER IF NOT EXISTS trg_users_immutable_identity
        BEFORE UPDATE ON users
        WHEN NEW.id <> OLD.id OR NEW.username <> OLD.username OR NEW.role <> OLD.role
          OR NEW.created_at <> OLD.created_at
        BEGIN SELECT RAISE(ABORT, 'Name, Rolle und Kennung eines Kontos sind unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_users_no_reactivation
        BEFORE UPDATE ON users
        WHEN OLD.active = 0 AND NEW.active = 1
        BEGIN SELECT RAISE(ABORT, 'Ein deaktiviertes Konto kann nicht reaktiviert werden'); END;

        CREATE TRIGGER IF NOT EXISTS trg_users_leader_stays_active
        BEFORE UPDATE ON users
        WHEN OLD.role = 'objektleiter' AND NEW.active = 0
        BEGIN SELECT RAISE(ABORT, 'Der Objektleiter kann nicht deaktiviert werden'); END;

        CREATE TRIGGER IF NOT EXISTS trg_users_max_two
        BEFORE INSERT ON users
        WHEN (SELECT COUNT(*) FROM users WHERE active = 1) >= 2
        BEGIN SELECT RAISE(ABORT, 'Es sind höchstens zwei aktive Konten zulässig'); END;

        CREATE TABLE IF NOT EXISTS security_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            occurred_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
            kind TEXT NOT NULL,
            actor_user_id TEXT,
            actor_username TEXT,
            actor_role TEXT,
            subject_user_id TEXT,
            detail TEXT NOT NULL DEFAULT ''
        );

        CREATE TRIGGER IF NOT EXISTS trg_security_events_immutable_update
        BEFORE UPDATE ON security_events
        BEGIN SELECT RAISE(ABORT, 'Das Sicherheitsprotokoll ist unveränderlich'); END;

        CREATE TRIGGER IF NOT EXISTS trg_security_events_immutable_delete
        BEFORE DELETE ON security_events
        BEGIN SELECT RAISE(ABORT, 'Das Sicherheitsprotokoll ist unveränderlich'); END;
        "#,
    )?;

    for (table, column, definition) in [
        ("schedule_releases", "approved_by_user_id", "TEXT"),
        ("schedule_releases", "approved_by_username", "TEXT"),
        ("schedule_releases", "approved_by_role", "TEXT"),
        ("schedule_releases", "withdrawn_by_user_id", "TEXT"),
        ("schedule_releases", "withdrawn_by_username", "TEXT"),
        ("schedule_releases", "withdrawn_by_role", "TEXT"),
        (
            "schedule_releases",
            "identity_verified",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        ("schedule_release_events", "actor_user_id", "TEXT"),
        ("schedule_release_events", "actor_role", "TEXT"),
        (
            "schedule_release_events",
            "identity_verified",
            "INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        add_column_if_missing(transaction, table, column, definition)?;
    }

    // Der bisherige Trigger kannte die neuen Spalten nicht. Er wird ersetzt:
    // erlaubt bleibt nur der Übergang freigegeben → zurückgezogen, und die
    // Freigabe-Identität ist ebenfalls unveränderlich.
    transaction.execute_batch(
        r#"
        DROP TRIGGER IF EXISTS trg_releases_only_withdraw;
        CREATE TRIGGER trg_releases_only_withdraw
        BEFORE UPDATE ON schedule_releases
        WHEN OLD.status <> 'freigegeben'
          OR NEW.status <> 'zurückgezogen'
          OR NEW.id <> OLD.id OR NEW.plan_year <> OLD.plan_year OR NEW.plan_month <> OLD.plan_month
          OR NEW.version <> OLD.version OR NEW.source <> OLD.source
          OR COALESCE(NEW.draft_id, '') <> COALESCE(OLD.draft_id, '')
          OR NEW.planning_model <> OLD.planning_model OR NEW.fingerprint <> OLD.fingerprint
          OR NEW.content_hash <> OLD.content_hash
          OR COALESCE(NEW.previous_release_id, '') <> COALESCE(OLD.previous_release_id, '')
          OR NEW.approved_by <> OLD.approved_by OR NEW.approved_at <> OLD.approved_at
          OR NEW.check_json <> OLD.check_json
          OR COALESCE(NEW.approved_by_user_id, '') <> COALESCE(OLD.approved_by_user_id, '')
          OR COALESCE(NEW.approved_by_username, '') <> COALESCE(OLD.approved_by_username, '')
          OR COALESCE(NEW.approved_by_role, '') <> COALESCE(OLD.approved_by_role, '')
          OR NEW.identity_verified <> OLD.identity_verified
        BEGIN SELECT RAISE(ABORT, 'Freigabehistorie ist unveränderlich'); END;
        "#,
    )?;
    Ok(())
}

/// Version 3 (Phase 7 / Schritt 3): Urlaubs- und Feiertagsverwaltung.
///
/// Ausschließlich **neue** Tabellen; bestehende Tabellen, Mitarbeiter, Dienste,
/// Berechtigungen und Entwürfe bleiben unverändert. Es werden keine Werte
/// angenommen oder vorbelegt: Arbeitstage, Urlaubsanspruch, Übertrag und
/// Bundesland sind leer, bis sie eingetragen werden.
///
/// - `app_settings`: Betriebseinstellungen (u. a. Bundesland für Feiertage)
/// - `employee_work_week`: vertragliche Arbeitstage (Bitmaske, Bit 0 = Montag)
/// - `vacation_entitlements`: Jahresanspruch und Übertrag je Mitarbeiter
/// - `vacation_entries`: Urlaubszeiträume mit Status
/// - `company_special_days`: betriebliche Sondertage (getrennt von gesetzlichen
///   Feiertagen, ohne Wirkung auf Urlaub und Fairness)
fn migration_v3(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS employee_work_week (
            employee_id TEXT PRIMARY KEY NOT NULL,
            weekdays INTEGER NOT NULL CHECK (weekdays BETWEEN 1 AND 127),
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (employee_id) REFERENCES employees(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS vacation_entitlements (
            employee_id TEXT NOT NULL,
            year INTEGER NOT NULL,
            entitlement_days REAL CHECK (entitlement_days IS NULL OR entitlement_days >= 0),
            carry_over_days REAL CHECK (carry_over_days IS NULL OR carry_over_days >= 0),
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (employee_id, year),
            FOREIGN KEY (employee_id) REFERENCES employees(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS vacation_entries (
            id TEXT PRIMARY KEY NOT NULL,
            employee_id TEXT NOT NULL,
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('vorgemerkt', 'genehmigt', 'storniert')),
            note TEXT NOT NULL DEFAULT '',
            counted_days INTEGER,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            CHECK (end_date >= start_date),
            FOREIGN KEY (employee_id) REFERENCES employees(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_vacation_entries_employee
            ON vacation_entries(employee_id, start_date);

        CREATE TABLE IF NOT EXISTS company_special_days (
            id TEXT PRIMARY KEY NOT NULL,
            special_date TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
}

/// Migration v2 – positionsbasierte Planung (Phase 6):
/// - Tabellen `shift_definitions`, `positions`, `employee_position_permissions`
/// - Ausgangskonfiguration (4 Schichten, 9 Positionen, Bedarf je 1) – nur wenn
///   noch keine Schichten existieren
/// - keine Berechtigungen: alle Mitarbeiter starten auf „Nein“ (E7)
/// - `shifts`: Positionsbezug und historische Angaben (E10)
/// - `schedule_draft_assignments.position_id`
/// - `schedule_drafts.planning_model`: bestehende Entwürfe = 1 (altes Modell, E8)
/// - Altdienste: „Tag“ an Mo–Fr → IK3; alle übrigen bleiben ohne Position (E9),
///   erhalten aber ihre historischen Zeiten. Es wird nichts gelöscht.
fn migration_v2(transaction: &Transaction) -> rusqlite::Result<()> {
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS shift_definitions (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            color TEXT NOT NULL,
            start_min INTEGER NOT NULL CHECK (start_min BETWEEN 0 AND 1439),
            end_min INTEGER NOT NULL CHECK (end_min BETWEEN 0 AND 1439),
            workdays INTEGER NOT NULL DEFAULT 127 CHECK (workdays BETWEEN 1 AND 127),
            night_rules INTEGER NOT NULL DEFAULT 0,
            active INTEGER NOT NULL DEFAULT 1,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            CHECK (start_min <> end_min)
        );

        CREATE TABLE IF NOT EXISTS positions (
            id TEXT PRIMARY KEY NOT NULL,
            code TEXT NOT NULL,
            name TEXT NOT NULL DEFAULT '',
            shift_id TEXT NOT NULL,
            color TEXT,
            demand INTEGER NOT NULL DEFAULT 1 CHECK (demand >= 0),
            active INTEGER NOT NULL DEFAULT 1,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (shift_id)
                REFERENCES shift_definitions(id)
                ON DELETE RESTRICT
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_positions_code
            ON positions(code COLLATE NOCASE);

        CREATE INDEX IF NOT EXISTS idx_positions_shift
            ON positions(shift_id);

        CREATE TABLE IF NOT EXISTS employee_position_permissions (
            employee_id TEXT NOT NULL,
            position_id TEXT NOT NULL,
            allowed INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            PRIMARY KEY (employee_id, position_id),

            FOREIGN KEY (employee_id)
                REFERENCES employees(id)
                ON DELETE CASCADE,

            FOREIGN KEY (position_id)
                REFERENCES positions(id)
                ON DELETE CASCADE
        );
        "#,
    )?;

    add_column_if_missing(
        transaction,
        "shifts",
        "position_id",
        "TEXT REFERENCES positions(id)",
    )?;
    add_column_if_missing(transaction, "shifts", "snapshot_code", "TEXT")?;
    add_column_if_missing(transaction, "shifts", "snapshot_start_min", "INTEGER")?;
    add_column_if_missing(transaction, "shifts", "snapshot_duration_min", "INTEGER")?;
    add_column_if_missing(transaction, "shifts", "snapshot_night_rules", "INTEGER")?;
    add_column_if_missing(
        transaction,
        "schedule_draft_assignments",
        "position_id",
        "TEXT REFERENCES positions(id)",
    )?;
    add_column_if_missing(
        transaction,
        "schedule_drafts",
        "planning_model",
        "INTEGER NOT NULL DEFAULT 1",
    )?;

    transaction
        .execute_batch("CREATE INDEX IF NOT EXISTS idx_shifts_position ON shifts(position_id);")?;

    // Ausgangskonfiguration nur bei leerem Katalog (wiederholbar ohne Duplikate).
    let existing: i64 =
        transaction.query_row("SELECT COUNT(*) FROM shift_definitions", [], |row| {
            row.get(0)
        })?;
    if existing == 0 {
        for (name, color, start, end, workdays, night, sort, codes) in V2_SEED_SHIFTS {
            let shift_id: String =
                transaction.query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))?;
            transaction.execute(
                r#"
                INSERT INTO shift_definitions (id, name, color, start_min, end_min, workdays, night_rules, active, sort_order)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)
                "#,
                params![shift_id, name, color, start, end, workdays, night, sort],
            )?;
            for (index, code) in codes.iter().enumerate() {
                transaction.execute(
                    r#"
                    INSERT INTO positions (id, code, name, shift_id, color, demand, active, sort_order)
                    VALUES (lower(hex(randomblob(16))), ?1, ?1, ?2, NULL, 1, 1, ?3)
                    "#,
                    params![code, shift_id, (index as i64 + 1) * 10],
                )?;
            }
        }
    }

    // Altdienste: historische Zeiten ergänzen (nur wo noch nicht gesetzt).
    for (label, start, duration, night) in V1_LEGACY_TIMES {
        transaction.execute(
            r#"
            UPDATE shifts
            SET snapshot_code = COALESCE(snapshot_code, shift_type),
                snapshot_start_min = COALESCE(snapshot_start_min, ?2),
                snapshot_duration_min = COALESCE(snapshot_duration_min, ?3),
                snapshot_night_rules = COALESCE(snapshot_night_rules, ?4)
            WHERE shift_type = ?1 AND position_id IS NULL
            "#,
            params![label, start, duration, night],
        )?;
    }

    // „Tag“ an Werktagen eindeutig → IK3 (falls die Position existiert).
    // strftime('%w'): 0 = Sonntag, 6 = Samstag.
    transaction.execute(
        r#"
        UPDATE shifts
        SET position_id = (SELECT id FROM positions WHERE code = 'IK3' COLLATE NOCASE),
            snapshot_code = 'IK3'
        WHERE shift_type = 'Tag'
          AND position_id IS NULL
          AND strftime('%w', shift_date) NOT IN ('0', '6')
          AND EXISTS (SELECT 1 FROM positions WHERE code = 'IK3' COLLATE NOCASE)
        "#,
        [],
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::create_schema;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Eindeutiges temporäres Verzeichnis je Test (keine echten Daten).
    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dienstplan-migration-test-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn v7_turns_zero_weekly_hours_into_an_exclusion() {
        let dir = temp_dir("v7");
        let mut connection = v0_database(&dir);
        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        connection.pragma_update(None, "user_version", 6).unwrap();
        connection
            .execute_batch(
                "INSERT INTO employees (id, first_name, last_name, weekly_hours) VALUES ('a', 'A', 'A', 0), ('b', 'B', 'B', 20);
                 INSERT INTO employees (id, first_name, last_name, weekly_hours, exclude_from_auto_planning, auto_planning_note)
                 VALUES ('c', 'C', 'C', 0, 1, 'Objektleitung');",
            )
            .unwrap();
        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        let rows: Vec<(String, bool, String, f64)> = connection
            .prepare("SELECT id, exclude_from_auto_planning, auto_planning_note, weekly_hours FROM employees ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                ("a".into(), true, "Bisher 0 Wochenstunden".into(), 0.0),
                ("b".into(), false, String::new(), 20.0),
                ("c".into(), true, "Objektleitung".into(), 0.0),
            ]
        );
    }

    fn v0_database(dir: &Path) -> Connection {
        let connection = Connection::open(dir.join("test.db")).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        create_schema(&connection).unwrap();
        connection
    }

    fn insert_test_data(connection: &Connection) {
        connection
            .execute_batch(
                r#"
                INSERT INTO employees (id, first_name, last_name, personnel_number, active,
                    shift_profile, individual_early, individual_late, individual_night,
                    weekly_hours, contract_type, note)
                VALUES ('t1', 'Test', 'Eins', 'P1', 1, 'Individuell', 1, 0, 1, 30.5, 'Teilzeit', 'Notiz'),
                       ('t2', 'Test', 'Zwei', '', 0, 'Nur Spät', 1, 1, 1, 40, 'Vollzeit', '');
                INSERT INTO free_requests (id, employee_id, request_date, request_type, priority, note)
                VALUES ('w1', 't1', '2026-12-24', 'Frei', 'Fest', 'Heiligabend');
                INSERT INTO shifts (id, employee_id, shift_date, shift_type, note)
                VALUES ('s1', 't1', '2026-12-01', 'Früh', ''),
                       ('s2', 't2', '2026-12-01', 'Urlaub', 'x');
                "#,
            )
            .unwrap();
    }

    fn snapshot(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        let column_count = statement.column_count();
        statement
            .query_map([], |row| {
                let mut values = Vec::new();
                for index in 0..column_count {
                    let value: rusqlite::types::Value = row.get(index)?;
                    values.push(format!("{value:?}"));
                }
                Ok(values.join("|"))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    }

    const EMPLOYEE_BASE_COLUMNS: &str = "SELECT id, first_name, last_name, personnel_number, \
        active, shift_profile, individual_early, individual_late, individual_night, \
        weekly_hours, contract_type, note FROM employees ORDER BY id";

    #[test]
    fn migration_preserves_existing_data_and_sets_defaults() {
        let dir = temp_dir("preserve");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);

        let employees_before = snapshot(&connection, EMPLOYEE_BASE_COLUMNS);
        let requests_before = snapshot(&connection, "SELECT * FROM free_requests ORDER BY id");
        let shifts_before = snapshot(&connection, SHIFTS_BASE_COLUMNS);

        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();

        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
        assert_eq!(
            snapshot(&connection, EMPLOYEE_BASE_COLUMNS),
            employees_before
        );
        assert_eq!(
            snapshot(&connection, "SELECT * FROM free_requests ORDER BY id"),
            requests_before
        );
        assert_eq!(snapshot(&connection, SHIFTS_BASE_COLUMNS), shifts_before);

        let defaults = snapshot(
            &connection,
            "SELECT individual_day, exclude_from_auto_planning, auto_planning_note \
             FROM employees ORDER BY id",
        );
        assert_eq!(
            defaults,
            vec![
                "Integer(0)|Integer(0)|Text(\"\")".to_string(),
                "Integer(0)|Integer(0)|Text(\"\")".to_string()
            ]
        );

        // Sicherung existiert und enthält den Stand vor der Migration.
        let backup = backup.expect("Sicherung muss angelegt werden");
        let backup_connection = Connection::open(&backup).unwrap();
        assert_eq!(user_version(&backup_connection).unwrap(), 0);
        assert_eq!(
            snapshot(&backup_connection, EMPLOYEE_BASE_COLUMNS),
            employees_before
        );
        assert_eq!(
            snapshot(&backup_connection, SHIFTS_BASE_COLUMNS),
            shifts_before
        );

        // Neue Tabellen sind vorhanden.
        let tables = snapshot(
            &connection,
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name LIKE 'schedule_draft%' ORDER BY name",
        );
        assert_eq!(
            tables,
            vec![
                "Text(\"schedule_draft_assignments\")".to_string(),
                "Text(\"schedule_drafts\")".to_string()
            ]
        );
    }

    #[test]
    fn migration_is_idempotent() {
        let dir = temp_dir("idempotent");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);

        assert!(run_migrations(&mut connection, &dir.join("backups"))
            .unwrap()
            .is_some());
        // Zweiter Lauf: nichts zu tun, keine weitere Sicherung.
        assert!(run_migrations(&mut connection, &dir.join("backups"))
            .unwrap()
            .is_none());
        assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 1);

        // Auch ein erneutes Anwenden von v1 auf eine bereits migrierte DB schlägt nicht fehl.
        let transaction = connection.transaction().unwrap();
        migration_v1(&transaction).unwrap();
        transaction.commit().unwrap();
    }

    #[test]
    fn empty_database_is_migrated_without_backup() {
        let dir = temp_dir("empty");
        let mut connection = v0_database(&dir);

        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();

        assert!(backup.is_none());
        assert!(!dir.join("backups").exists());
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
    }

    #[test]
    fn partially_present_columns_are_tolerated() {
        let dir = temp_dir("partial");
        let mut connection = v0_database(&dir);
        connection
            .execute_batch(
                "ALTER TABLE employees ADD COLUMN individual_day INTEGER NOT NULL DEFAULT 0;",
            )
            .unwrap();

        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
    }

    #[test]
    fn newer_schema_version_is_rejected() {
        let dir = temp_dir("newer");
        let mut connection = v0_database(&dir);
        connection
            .pragma_update(None, "user_version", LATEST_VERSION + 1)
            .unwrap();

        assert!(run_migrations(&mut connection, &dir.join("backups")).is_err());
    }

    #[test]
    fn deleting_a_draft_cascades_to_assignments() {
        let dir = temp_dir("cascade");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);
        run_migrations(&mut connection, &dir.join("backups")).unwrap();

        connection
            .execute_batch(
                r#"
                INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed,
                    config_json, base_fingerprint)
                VALUES ('d1', 2026, 12, 'test', 1, '{}', 'fp');
                INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type)
                VALUES ('a1', 'd1', 't1', '2026-12-02', 'Spät');
                DELETE FROM schedule_drafts WHERE id = 'd1';
                "#,
            )
            .unwrap();

        let remaining: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM schedule_draft_assignments",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 0);
        // Produktive Dienste bleiben unberührt.
        let shifts: i64 = connection
            .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
            .unwrap();
        assert_eq!(shifts, 2);
    }

    // ------------------------------------------------------------------
    // Migration v2 (Phase 6)
    // ------------------------------------------------------------------

    /// Datenbank im Stand v1 mit erfundenen Testdaten inkl. Entwurf und Altdiensten.
    fn v1_database_with_data(dir: &Path) -> Connection {
        let mut connection = v0_database(dir);
        insert_test_data(&connection);
        let transaction = connection.transaction().unwrap();
        migration_v1(&transaction).unwrap();
        transaction.pragma_update(None, "user_version", 1).unwrap();
        transaction.commit().unwrap();
        connection
            .execute_batch(
                r#"
                UPDATE employees SET exclude_from_auto_planning = 0, individual_day = 1 WHERE id = 't1';
                -- 2026-12-07 = Montag, 2026-12-12 = Samstag
                INSERT INTO shifts (id, employee_id, shift_date, shift_type, note)
                VALUES ('s3', 't1', '2026-12-07', 'Tag', ''),
                       ('s4', 't2', '2026-12-12', 'Tag', ''),
                       ('s5', 't2', '2026-12-08', 'Nacht', '');
                INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed,
                    config_json, base_fingerprint)
                VALUES ('old', 2026, 12, '1.0.0', 1, '{}', 'fp');
                INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type)
                VALUES ('a1', 'old', 't1', '2026-12-02', 'Tag');
                "#,
            )
            .unwrap();
        connection
    }

    const EMPLOYEE_V1_COLUMNS: &str = "SELECT id, first_name, last_name, personnel_number, \
        active, shift_profile, individual_early, individual_day, individual_late, \
        individual_night, weekly_hours, contract_type, note, exclude_from_auto_planning, \
        auto_planning_note FROM employees ORDER BY id";
    const SHIFTS_BASE_COLUMNS: &str =
        "SELECT id, employee_id, shift_date, shift_type, note FROM shifts ORDER BY id";
    const DRAFTS_BASE_COLUMNS: &str = "SELECT id, plan_year, plan_month, status, is_stale, \
        generator_version, seed, config_json, base_fingerprint FROM schedule_drafts ORDER BY id";

    #[test]
    fn v2_preserves_data_seeds_catalog_and_marks_old_drafts() {
        let dir = temp_dir("v2-preserve");
        let mut connection = v1_database_with_data(&dir);

        let employees = snapshot(&connection, EMPLOYEE_V1_COLUMNS);
        let requests = snapshot(&connection, "SELECT * FROM free_requests ORDER BY id");
        let shifts = snapshot(&connection, SHIFTS_BASE_COLUMNS);
        let drafts = snapshot(&connection, DRAFTS_BASE_COLUMNS);
        let assignments = snapshot(&connection, "SELECT id, draft_id, employee_id, shift_date, shift_type, source FROM schedule_draft_assignments");

        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();

        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
        assert_eq!(
            snapshot(&connection, EMPLOYEE_V1_COLUMNS),
            employees,
            "Mitarbeiter unverändert"
        );
        assert_eq!(
            snapshot(&connection, "SELECT * FROM free_requests ORDER BY id"),
            requests
        );
        assert_eq!(
            snapshot(&connection, SHIFTS_BASE_COLUMNS),
            shifts,
            "Dienste unverändert"
        );
        assert_eq!(snapshot(&connection, DRAFTS_BASE_COLUMNS), drafts);
        assert_eq!(
            snapshot(&connection, "SELECT id, draft_id, employee_id, shift_date, shift_type, source FROM schedule_draft_assignments"),
            assignments
        );

        // Sicherung im Stand v1, lesbar und vollständig.
        let backup = backup.expect("Sicherung vor v2");
        assert!(backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("dienstplan-v1-"));
        let backup_connection = Connection::open(&backup).unwrap();
        assert_eq!(user_version(&backup_connection).unwrap(), 1);
        assert_eq!(snapshot(&backup_connection, EMPLOYEE_V1_COLUMNS), employees);

        // Ausgangskonfiguration.
        let shifts_catalog = snapshot(
            &connection,
            "SELECT name, color, start_min, end_min, workdays, night_rules, active FROM shift_definitions ORDER BY sort_order",
        );
        assert_eq!(
            shifts_catalog,
            vec![
                "Text(\"Früh\")|Text(\"#f2c65f\")|Integer(360)|Integer(840)|Integer(127)|Integer(0)|Integer(1)",
                "Text(\"Spät\")|Text(\"#df9b55\")|Integer(840)|Integer(1320)|Integer(127)|Integer(0)|Integer(1)",
                "Text(\"Nacht\")|Text(\"#8fb4e3\")|Integer(1320)|Integer(360)|Integer(127)|Integer(1)|Integer(1)",
                "Text(\"IK3\")|Text(\"#c4ee8f\")|Integer(480)|Integer(960)|Integer(31)|Integer(0)|Integer(1)",
            ]
        );
        let positions = snapshot(
            &connection,
            "SELECT s.name, p.code, p.demand, p.active, p.color IS NULL FROM positions p \
             JOIN shift_definitions s ON s.id = p.shift_id ORDER BY s.sort_order, p.sort_order",
        );
        let expected: Vec<String> = [
            ("Früh", "LF"),
            ("Früh", "IK1F"),
            ("Früh", "IK2F"),
            ("Spät", "LS"),
            ("Spät", "IK1S"),
            ("Spät", "IK2S"),
            ("Nacht", "LN"),
            ("Nacht", "IK1N"),
            ("IK3", "IK3"),
        ]
        .iter()
        .map(|(shift, code)| {
            format!("Text(\"{shift}\")|Text(\"{code}\")|Integer(1)|Integer(1)|Integer(1)")
        })
        .collect();
        assert_eq!(positions, expected);

        // Keine Berechtigungen (alle „Nein“).
        let permissions: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM employee_position_permissions",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(permissions, 0);

        // Bestehender Entwurf = altes Planungsmodell; Entwurfsdienste ohne Position.
        let model: i64 = connection
            .query_row(
                "SELECT planning_model FROM schedule_drafts WHERE id = 'old'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(model, 1);
        let positioned: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM schedule_draft_assignments WHERE position_id IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(positioned, 0);

        // Altdienste: Tag am Montag → IK3; Tag am Samstag und Nacht ohne Position,
        // jeweils mit historischen Zeiten; Urlaub ohne Zeitangaben.
        let legacy = snapshot(
            &connection,
            "SELECT s.id, p.code, s.snapshot_code, s.snapshot_start_min, s.snapshot_duration_min, \
             s.snapshot_night_rules FROM shifts s LEFT JOIN positions p ON p.id = s.position_id ORDER BY s.id",
        );
        assert_eq!(
            legacy,
            vec![
                "Text(\"s1\")|Null|Text(\"Früh\")|Integer(360)|Integer(480)|Integer(0)",
                "Text(\"s2\")|Null|Null|Null|Null|Null",
                "Text(\"s3\")|Text(\"IK3\")|Text(\"IK3\")|Integer(480)|Integer(480)|Integer(0)",
                "Text(\"s4\")|Null|Text(\"Tag\")|Integer(480)|Integer(480)|Integer(0)",
                "Text(\"s5\")|Null|Text(\"Nacht\")|Integer(1320)|Integer(480)|Integer(1)",
            ]
        );
    }

    #[test]
    fn v2_is_repeatable_without_duplicates() {
        let dir = temp_dir("v2-repeat");
        let mut connection = v1_database_with_data(&dir);
        run_migrations(&mut connection, &dir.join("backups")).unwrap();

        let transaction = connection.transaction().unwrap();
        migration_v2(&transaction).unwrap();
        transaction.commit().unwrap();

        let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
        assert_eq!(count("SELECT COUNT(*) FROM shift_definitions"), 4);
        assert_eq!(count("SELECT COUNT(*) FROM positions"), 9);
        assert_eq!(
            count("SELECT COUNT(*) FROM employee_position_permissions"),
            0
        );
        assert_eq!(count("SELECT COUNT(*) FROM shifts"), 5);
        assert!(run_migrations(&mut connection, &dir.join("backups"))
            .unwrap()
            .is_none());
    }

    #[test]
    fn failing_v2_rolls_back_completely() {
        let dir = temp_dir("v2-rollback");
        let mut connection = v1_database_with_data(&dir);
        // Unverträgliche Vorabtabelle erzwingt einen Fehler mitten in v2.
        connection
            .execute_batch("CREATE TABLE positions (id TEXT PRIMARY KEY);")
            .unwrap();
        let shifts_before = snapshot(&connection, SHIFTS_BASE_COLUMNS);

        let result = run_migrations(&mut connection, &dir.join("backups"));

        assert!(result.is_err());
        assert_eq!(user_version(&connection).unwrap(), 1, "Version unverändert");
        let has_table: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'shift_definitions'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(has_table, 0, "keine Teil-Tabellen");
        let transaction = connection.transaction().unwrap();
        assert!(
            !column_exists(&transaction, "shifts", "position_id").unwrap(),
            "keine Teil-Spalten"
        );
        assert!(!column_exists(&transaction, "schedule_drafts", "planning_model").unwrap());
        drop(transaction);
        assert_eq!(snapshot(&connection, SHIFTS_BASE_COLUMNS), shifts_before);
        // Die Sicherung wurde vor dem Versuch angelegt.
        assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 1);
    }

    #[test]
    fn fresh_database_gets_catalog_without_permissions() {
        let dir = temp_dir("v2-fresh");
        let mut connection = v0_database(&dir);
        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        let count = |sql: &str| -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() };
        assert_eq!(count("SELECT COUNT(*) FROM positions WHERE active = 1"), 9);
        assert_eq!(
            count("SELECT COUNT(*) FROM shift_definitions WHERE workdays = 31"),
            1
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM shift_definitions WHERE night_rules = 1"),
            1
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM employee_position_permissions"),
            0
        );
    }

    #[test]
    fn v5_keeps_legacy_release_history_unchanged_and_unverified() {
        let dir = temp_dir("v5-legacy");
        let mut connection = v0_database(&dir);
        for version in 1..=4 {
            let transaction = connection.transaction().unwrap();
            apply_migration(&transaction, version).unwrap();
            transaction
                .pragma_update(None, "user_version", version)
                .unwrap();
            transaction.commit().unwrap();
        }
        connection
            .execute(
                "INSERT INTO schedule_releases (id, plan_year, plan_month, version, status, source, planning_model,                  fingerprint, content_hash, approved_by) VALUES ('alt1', 2026, 11, 1, 'freigegeben', 'entwurf', 2, 'f', 'h', 'Max Altname')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO schedule_release_events (id, release_id, kind, actor, note)                  VALUES ('ev1', 'alt1', 'freigegeben', 'Max Altname', '')",
                [],
            )
            .unwrap();
        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
        let row: (String, i64, Option<String>, Option<String>) = connection
            .query_row(
                "SELECT approved_by, identity_verified, approved_by_user_id, approved_by_role FROM schedule_releases WHERE id = 'alt1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(row, ("Max Altname".to_string(), 0, None, None));
        let event: (String, i64, Option<String>) = connection
            .query_row(
                "SELECT actor, identity_verified, actor_user_id FROM schedule_release_events WHERE id = 'ev1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(event, ("Max Altname".to_string(), 0, None));
        // Auch nach v5 bleibt die Historie unveränderlich, und die Identität kann
        // nachträglich nicht „verifiziert“ oder einem Konto zugeordnet werden.
        for sql in [
            "UPDATE schedule_releases SET identity_verified = 1 WHERE id = 'alt1'",
            "UPDATE schedule_releases SET approved_by_user_id = 'x' WHERE id = 'alt1'",
            "UPDATE schedule_releases SET approved_by = 'Neuer Name' WHERE id = 'alt1'",
            "DELETE FROM schedule_releases WHERE id = 'alt1'",
            "UPDATE schedule_release_events SET actor = 'X' WHERE id = 'ev1'",
        ] {
            assert!(connection.execute(sql, []).is_err(), "{sql}");
        }
        // Zurückziehen bleibt für Altfreigaben möglich (einziger erlaubter Übergang).
        connection
            .execute("UPDATE schedule_releases SET status = 'zurückgezogen', withdrawn_by = 'X' WHERE id = 'alt1'", [])
            .unwrap();
    }

    #[test]
    fn v6_adds_only_the_card_table_and_keeps_users_releases_and_duties() {
        let dir = temp_dir("v6-keep");
        let mut connection = v0_database(&dir);
        for version in 1..=5 {
            let transaction = connection.transaction().unwrap();
            apply_migration(&transaction, version).unwrap();
            transaction
                .pragma_update(None, "user_version", version)
                .unwrap();
            transaction.commit().unwrap();
        }
        connection
            .execute_batch(
                "INSERT INTO employees (id, first_name, last_name) VALUES ('e1', 'Test', 'Person');
                 INSERT INTO users (id, username, role) VALUES ('u1', 'Anna', 'objektleiter');
                 INSERT INTO schedule_releases (id, plan_year, plan_month, version, status, source, planning_model, \
                    fingerprint, content_hash, approved_by) VALUES ('r1', 2026, 11, 1, 'freigegeben', 'entwurf', 2, 'f', 'h', 'Anna');",
            )
            .unwrap();
        let dump = |c: &Connection| -> String {
            c.query_row(
                "SELECT (SELECT group_concat(id || username || role || active) FROM users) \
                 || '|' || (SELECT group_concat(id || status || approved_by) FROM schedule_releases) \
                 || '|' || (SELECT count(*) FROM employees) || '|' || (SELECT count(*) FROM shifts)",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        let before = dump(&connection);
        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();
        assert!(backup.is_some(), "Sicherung vor der Migration");
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
        assert_eq!(dump(&connection), before);
        let cards: i64 = connection
            .query_row("SELECT COUNT(*) FROM card_credentials", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cards, 0, "keine Karte wird automatisch angelegt");
    }
}
