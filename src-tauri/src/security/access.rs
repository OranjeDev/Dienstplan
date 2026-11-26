//! Rollen, Berechtigungen und die Zuordnung **aller** Tauri-Commands.
//!
//! Genau zwei Rollen (Entscheidung der Sicherheitsarchitektur):
//!
//! - **Objektleiter**: alle Berechtigungen.
//! - **Dienstplanverantwortlicher**: alle regulären Planungs- und
//!   Verwaltungsaufgaben, aber **keine** Freigabe, kein Zurückziehen, keine
//!   Benutzerverwaltung und keine Sicherheitseinstellungen.
//!
//! Die Prüfung geschieht im Backend. [`COMMAND_ACCESS`] ist die einzige
//! Tabelle der Zuordnung; ein Test stellt sicher, dass jeder registrierte
//! Command darin steht und seine Berechtigungsprüfung tatsächlich aufruft.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Objektleiter,
    Dienstplanverantwortlicher,
}

impl Role {
    pub fn as_db(self) -> &'static str {
        match self {
            Role::Objektleiter => "objektleiter",
            Role::Dienstplanverantwortlicher => "dienstplanverantwortlicher",
        }
    }

    pub fn from_db(value: &str) -> Option<Role> {
        match value {
            "objektleiter" => Some(Role::Objektleiter),
            "dienstplanverantwortlicher" => Some(Role::Dienstplanverantwortlicher),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Objektleiter => "Objektleiter",
            Role::Dienstplanverantwortlicher => "Dienstplanverantwortlicher",
        }
    }

    pub fn allows(self, capability: Capability) -> bool {
        match capability {
            // Jede angemeldete Person, unabhängig von der Rolle.
            Capability::Session | Capability::Plan => true,
            Capability::Release | Capability::ManageUsers | Capability::Security => {
                self == Role::Objektleiter
            }
        }
    }
}

/// Benötigte Berechtigung eines Commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// Nur eine gültige Anmeldung (eigenes Konto, Abmelden, Sitzung verlängern).
    Session,
    /// Reguläre Planung und Verwaltung (beide Rollen).
    Plan,
    /// Freigeben und Freigaben zurückziehen (nur Objektleiter).
    Release,
    /// Benutzerkonten verwalten, Passwörter anderer zurücksetzen (nur Objektleiter).
    ManageUsers,
    /// Sicherheitseinstellungen und Wiederherstellungsschlüssel (nur Objektleiter).
    Security,
}

impl Capability {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn name(self) -> &'static str {
        match self {
            Capability::Session => "Session",
            Capability::Plan => "Plan",
            Capability::Release => "Release",
            Capability::ManageUsers => "ManageUsers",
            Capability::Security => "Security",
        }
    }
}

/// Die angemeldete Identität, ausschließlich aus der Backend-Sitzung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub user_id: String,
    pub username: String,
    pub role: Role,
}

/// Berechtigungen, die das Frontend zur Anzeige erhält. Maßgeblich bleibt
/// immer die Prüfung im Backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    pub plan: bool,
    pub release: bool,
    pub manage_users: bool,
    pub security: bool,
}

impl Permissions {
    pub fn of(role: Role) -> Permissions {
        Permissions {
            plan: role.allows(Capability::Plan),
            release: role.allows(Capability::Release),
            manage_users: role.allows(Capability::ManageUsers),
            security: role.allows(Capability::Security),
        }
    }
}

// Die Zuordnung ist die Spezifikation; sie wird im Test gegen die registrierten Commands geprüft.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Ohne Sitzung aufrufbar (Anmeldestatus, Einrichtung, Anmeldung, Wiederherstellung).
    Public,
    Requires(Capability),
}

use Access::{Public, Requires};
use Capability::{ManageUsers, Plan, Release, Session};

/// Zuordnung **aller** registrierten Commands (siehe `lib.rs`).
#[cfg_attr(not(test), allow(dead_code))]
pub const COMMAND_ACCESS: &[(&str, Access)] = &[
    // Ausweis-Anmeldung
    ("auth_status_command", Public),
    ("auth_card_login_command", Public),
    ("auth_logout_command", Requires(Session)),
    ("auth_touch_command", Requires(Session)),
    // Erstregistrierung: ohne Sitzung, im Backend nur ohne Objektleiter-Karte
    // und nur nach Prüfung des alten Passworts.
    ("enrollment_begin_command", Public),
    ("enrollment_scan_command", Public),
    ("enrollment_confirm_command", Public),
    ("enrollment_cancel_command", Public),
    // Kartenverwaltung (nur Objektleiter)
    ("cards_list_command", Requires(ManageUsers)),
    ("card_change_begin_command", Requires(ManageUsers)),
    ("card_change_scan_command", Requires(ManageUsers)),
    ("card_change_cancel_command", Requires(ManageUsers)),
    // Mitarbeiter, Wünsche, Dienste
    ("get_employees_command", Requires(Plan)),
    ("create_employee_command", Requires(Plan)),
    ("update_employee_command", Requires(Plan)),
    ("delete_employee_command", Requires(Plan)),
    ("get_free_requests_command", Requires(Plan)),
    ("create_free_request_command", Requires(Plan)),
    ("update_free_request_command", Requires(Plan)),
    ("delete_free_request_command", Requires(Plan)),
    ("get_shifts_command", Requires(Plan)),
    ("create_shift_command", Requires(Plan)),
    ("update_shift_command", Requires(Plan)),
    ("delete_shift_command", Requires(Plan)),
    // Generator, Entwürfe, Monatsansicht
    ("check_planning_feasibility_command", Requires(Plan)),
    ("generate_schedule_draft_command", Requires(Plan)),
    ("list_schedule_drafts_command", Requires(Plan)),
    ("get_schedule_draft_command", Requires(Plan)),
    ("update_draft_assignment_command", Requires(Plan)),
    ("validate_schedule_draft_command", Requires(Plan)),
    ("revalidate_schedule_draft_command", Requires(Plan)),
    ("apply_schedule_draft_command", Requires(Plan)),
    ("discard_schedule_draft_command", Requires(Plan)),
    ("delete_schedule_draft_command", Requires(Plan)),
    ("update_position_draft_command", Requires(Plan)),
    ("get_month_schedule_command", Requires(Plan)),
    // Freigabe: Lesen und Prüfen beide Rollen, Freigeben/Zurückziehen nur Objektleiter
    ("get_month_releases_command", Requires(Plan)),
    ("check_draft_release_command", Requires(Plan)),
    ("check_plan_release_command", Requires(Plan)),
    ("approve_draft_release_command", Requires(Release)),
    ("approve_plan_release_command", Requires(Release)),
    ("withdraw_release_command", Requires(Release)),
    // Urlaub und Feiertage
    ("get_vacation_overview_command", Requires(Plan)),
    ("set_holiday_settings_command", Requires(Plan)),
    ("set_employee_work_week_command", Requires(Plan)),
    ("set_vacation_entitlement_command", Requires(Plan)),
    ("preview_vacation_command", Requires(Plan)),
    ("create_vacation_entry_command", Requires(Plan)),
    ("update_vacation_entry_command", Requires(Plan)),
    ("cancel_vacation_entry_command", Requires(Plan)),
    ("add_special_day_command", Requires(Plan)),
    ("delete_special_day_command", Requires(Plan)),
    // Schichten und Positionen
    ("get_catalog_overview_command", Requires(Plan)),
    ("create_shift_definition_command", Requires(Plan)),
    ("update_shift_definition_command", Requires(Plan)),
    ("set_shift_definition_active_command", Requires(Plan)),
    ("delete_shift_definition_command", Requires(Plan)),
    ("create_position_command", Requires(Plan)),
    ("update_position_command", Requires(Plan)),
    ("set_position_active_command", Requires(Plan)),
    ("delete_position_command", Requires(Plan)),
    // Berechtigungen der Mitarbeiter
    ("get_permission_matrix_command", Requires(Plan)),
    ("set_position_permission_command", Requires(Plan)),
    ("set_position_permissions_command", Requires(Plan)),
];

#[cfg_attr(not(test), allow(dead_code))]
pub fn access_of(command: &str) -> Option<Access> {
    COMMAND_ACCESS
        .iter()
        .find(|(name, _)| *name == command)
        .map(|(_, access)| *access)
}
