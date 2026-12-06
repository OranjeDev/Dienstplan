//! Tests zur Trennung von Regeln und Datenzugriff (Phase 2 / Schritt 4):
//! Abhängigkeitsregeln zwischen den Modulen und die herausgelösten Regeln,
//! die ohne Datenbank prüfbar sind. Nur erfundene Daten.

use super::draft_rules::{add_approved_vacation_transitional, add_vacation_cells, FixedCell};
use super::model::{EntryKind, FixedEntry};
use super::release_rules::{
    closed_draft_check, compare_with_release, content_hash, Item, ItemFacts, ReleaseCheck,
    ReleaseSource,
};
use super::vacation::{VacationEntry, VacationStatus};
use super::vacation_overview::{blocks_vacation, overlapping_active, planned_days_of, ApprovedDay};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// Abhängigkeitsregeln
// ---------------------------------------------------------------------------

/// Regelmodule: kein SQL, kein Tauri, kein Datenzugriff.
const RULE_MODULES: [(&str, &str); 5] = [
    (
        "bank_holiday_rules",
        include_str!("../domain/bank_holiday_rules.rs"),
    ),
    ("draft_rules", include_str!("../domain/draft_rules.rs")),
    ("release_rules", include_str!("../domain/release_rules.rs")),
    (
        "settings_overview",
        include_str!("../domain/settings_overview.rs"),
    ),
    (
        "vacation_overview",
        include_str!("../domain/vacation_overview.rs"),
    ),
];

/// Module mit Datenzugriff; zwischen ihnen darf es keinen Zyklus geben.
const DATA_MODULES: [(&str, &str); 8] = [
    ("bank_holidays", include_str!("bank_holidays.rs")),
    ("catalog_repository", include_str!("catalog_repository.rs")),
    (
        "employee_repository",
        include_str!("employee_repository.rs"),
    ),
    ("release", include_str!("release.rs")),
    ("release_lock", include_str!("release_lock.rs")),
    ("repository", include_str!("repository.rs")),
    (
        "settings_repository",
        include_str!("settings_repository.rs"),
    ),
    (
        "vacation_repository",
        include_str!("vacation_repository.rs"),
    ),
];

/// Quelltext ohne Kommentarzeilen.
fn code(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Namen aller Module, auf die der Quelltext über `super::` verweist.
fn referenced(source: &str) -> BTreeSet<String> {
    code(source)
        .split("super::")
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .collect()
        })
        .collect()
}

#[test]
fn rule_modules_have_no_database_or_tauri_references() {
    let data: BTreeSet<&str> = DATA_MODULES.iter().map(|(name, _)| *name).collect();
    for (name, source) in RULE_MODULES {
        let text = code(source);
        for forbidden in ["rusqlite", "Connection", "tauri", "crate::database"] {
            assert!(!text.contains(forbidden), "{name} enthält „{forbidden}“");
        }
        for module in referenced(source) {
            assert!(
                !data.contains(module.as_str()),
                "{name} verwendet den Datenzugriff {module}"
            );
        }
    }
}

#[test]
fn data_modules_have_no_dependency_cycles() {
    let names: BTreeSet<&str> = DATA_MODULES.iter().map(|(name, _)| *name).collect();
    let mut open: BTreeMap<&str, BTreeSet<String>> = DATA_MODULES
        .iter()
        .map(|(name, source)| {
            let mut uses = referenced(source);
            uses.retain(|module| names.contains(module.as_str()) && module != name);
            (*name, uses)
        })
        .collect();
    // Schrittweise alle Module entfernen, deren Abhängigkeiten schon entfernt sind.
    while !open.is_empty() {
        let ready: Vec<&str> = open
            .iter()
            .filter(|(_, uses)| uses.iter().all(|u| !open.contains_key(u.as_str())))
            .map(|(name, _)| *name)
            .collect();
        assert!(!ready.is_empty(), "Zyklus zwischen: {open:?}");
        for name in ready {
            open.remove(name);
        }
    }
}

#[test]
fn the_resolved_dependencies_stay_resolved() {
    let uses = |module: &str| {
        let (_, source) = DATA_MODULES
            .iter()
            .find(|(name, _)| *name == module)
            .unwrap();
        referenced(source)
    };
    assert!(!uses("repository").contains("release"));
    assert!(!uses("vacation_repository").contains("release"));
    assert!(!uses("vacation_repository").contains("repository"));
    assert!(!uses("settings_repository").contains("repository"));
    for base in ["release_lock", "employee_repository"] {
        let used = uses(base);
        for upper in [
            "repository",
            "release",
            "vacation_repository",
            "settings_repository",
        ] {
            assert!(!used.contains(upper), "{base} verwendet {upper}");
        }
    }
}

// ---------------------------------------------------------------------------
// Regeln ohne Datenbank
// ---------------------------------------------------------------------------

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
}

fn approved(employee: &str, d: u32, counted: bool) -> ApprovedDay {
    ApprovedDay {
        employee_id: employee.into(),
        date: day(d),
        counted,
    }
}

fn fixed(d: u32, kind: EntryKind) -> FixedEntry {
    FixedEntry {
        employee_id: "e1".into(),
        date: day(d),
        kind,
        auto_from_wish: false,
    }
}

#[test]
fn approved_vacation_replaces_free_but_never_other_entries() {
    let mut entries = vec![fixed(4, EntryKind::Free), fixed(5, EntryKind::Sick)];
    add_approved_vacation_transitional(
        vec![
            approved("e1", 4, true),
            approved("e1", 5, true),
            approved("e1", 6, false),
        ],
        &mut entries,
    );
    let seen: Vec<(NaiveDate, EntryKind)> =
        entries.iter().map(|e| (e.date, e.kind.clone())).collect();
    assert_eq!(
        seen,
        vec![
            (day(5), EntryKind::Sick),
            (day(4), EntryKind::Vacation),
            (day(6), EntryKind::VacationUncredited),
        ]
    );

    let cell = |d: u32, label: &str| FixedCell {
        employee_id: "e1".into(),
        date: day(d),
        label: label.into(),
        auto_from_wish: false,
    };
    let mut cells = vec![cell(4, "Frei"), cell(5, "Krank")];
    add_vacation_cells(
        vec![approved("e1", 4, true), approved("e1", 5, true)],
        &mut cells,
    );
    assert_eq!(cells, vec![cell(5, "Krank"), cell(4, "Urlaub")]);
}

fn vacation(id: &str, employee: &str, from: u32, to: u32, status: VacationStatus) -> VacationEntry {
    VacationEntry {
        id: id.into(),
        employee_id: employee.into(),
        start: day(from),
        end: day(to),
        status,
        note: String::new(),
    }
}

#[test]
fn vacation_rules_work_on_plain_entries() {
    assert!(!blocks_vacation("Urlaub") && !blocks_vacation("Frei"));
    assert!(blocks_vacation("Krank") && blocks_vacation("LF"));

    let entries = || {
        vec![
            (vacation("a", "e1", 4, 8, VacationStatus::Approved), None),
            (vacation("b", "e1", 4, 8, VacationStatus::Cancelled), None),
            (vacation("c", "e2", 4, 8, VacationStatus::Approved), None),
            (vacation("d", "e1", 20, 21, VacationStatus::Planned), None),
        ]
    };
    let probe = vacation("", "e1", 8, 10, VacationStatus::Planned);
    let ids = |exclude| -> Vec<String> {
        overlapping_active(entries(), &probe, exclude)
            .into_iter()
            .map(|e| e.id)
            .collect()
    };
    assert_eq!(ids(None), vec!["a"]);
    assert!(ids(Some("a")).is_empty());
    // Nur vorgemerkte Tage, auf den Zeitraum begrenzt.
    assert_eq!(
        planned_days_of(entries(), day(21), day(31)),
        vec![("e1".to_string(), day(21))]
    );
}

#[test]
fn closed_drafts_report_why_they_cannot_be_released() {
    let check = || ReleaseCheck::new(ReleaseSource::Draft, 2027, 1, Some("d"), 2, String::new());
    for (status, state) in [("Verworfen", "verworfen"), ("Übernommen", "entwurf")] {
        let result = closed_draft_check(check(), status, None);
        assert_eq!(result.state, state);
        assert!(!result.can_release);
        assert_eq!(result.blocking[0].code, "status");
        assert!(result.blocking[0].message.contains(status));
    }
}

fn item(employee: &str, d: &str, label: &str, position: Option<&str>) -> Item {
    Item {
        employee_id: employee.into(),
        employee_name: format!("Test {employee}"),
        date: d.into(),
        label: label.into(),
        position_id: position.map(str::to_string),
    }
}

#[test]
fn release_comparison_and_content_hash_work_without_a_database() {
    let released = [
        item("e1", "2027-01-04", "LF", Some("p")),
        item("e2", "2027-01-05", "LF", Some("p")),
    ];
    let current = [
        item("e1", "2027-01-04", "IK1F", Some("q")),
        item("e3", "2027-01-06", "LF", Some("p")),
    ];
    let impact = compare_with_release(&released, &current, |item, _| {
        Ok(ItemFacts {
            allowed: (item.employee_id == "e1").then_some(1),
            active: Some(1),
            vacation: false,
        })
    })
    .unwrap();
    let kinds: Vec<(&str, &str)> = impact
        .iter()
        .map(|i| (i.employee_id.as_str(), i.kind.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("e1", "changed"),
            ("e2", "missing"),
            ("e2", "permission"),
            ("e3", "extra"),
        ]
    );
    let reversed = [
        item("e2", "2027-01-05", "LF", Some("p")),
        item("e1", "2027-01-04", "LF", Some("p")),
    ];
    assert_eq!(content_hash(&released), content_hash(&reversed));
    assert_ne!(content_hash(&released), content_hash(&current));
}
