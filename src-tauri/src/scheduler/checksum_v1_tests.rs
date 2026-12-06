//! Tests zum eingefrorenen Modul `domain::checksum_v1` (Phase 2 / Schritt 6).
//!
//! Zwei Ebenen:
//! - **Modul**: Die Byte-Folge wird hier unabhängig von Hand aufgebaut
//!   (`spec_*`) und mit dem Modul verglichen. Die `spec_*`-Funktionen setzen
//!   `checksum-design.md`, Abschnitt 2, wörtlich um und dürfen nicht an das
//!   Modul „angeglichen“ werden.
//! - **Datenbank**: erfundener Bestand; die Sollwerte stammen vom Programmcode
//!   **vor** dem Umbau (Commit 790b10e). Nie nachziehen, ohne die Ursache zu klären.
//!
//! Die Referenzwerte der Architekturdaten und des Vergleichsbestands stehen
//! zusätzlich in `baseline_tests.rs` (unverändert).

use super::calendar::MonthContext;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::planning_settings::PlanningSettings;
use super::repository::*;
use super::settings_repository::save_planning_settings;
use crate::database::{create_schema, insert_shift, Shift};
use crate::domain::checksum_v1::{self, BaseInput, PositionsInput};
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn s(text: &str) -> String {
    text.to_string()
}

// ---------------------------------------------------------------------------
// Modulebene: Byte-Folge nach Spezifikation
// ---------------------------------------------------------------------------

const US: u8 = 0x1f;
const RS: u8 = 0x1e;

/// Fester „importierter“ Bestand: Fenster 2026-12-25..2027-02-07.
struct Imported {
    shifts: Vec<(String, String, String)>,
    rows: Vec<(String, String)>,
    vacation: Vec<(String, NaiveDate, bool)>,
    bank: Vec<NaiveDate>,
}

fn imported() -> Imported {
    Imported {
        shifts: vec![
            (s("e01"), s("2026-12-25"), s("x")),
            (s("e01"), s("2027-01-04"), s("x")),
            (s("e06"), s("2027-01-06"), s("Frei")),
        ],
        // absichtlich unsortiert, mit Umlaut (binäre Sortierung)
        rows: vec![
            (s("S"), s("sd-1|Früh|#fff|360|840|31|0|1")),
            (s("P"), s("e06|2027-01-06|")),
            (s("O"), s("pos-LF|LF|sd-1||2|1")),
            (s("P"), s("e01|2026-12-25|pos-LF")),
        ],
        vacation: vec![
            (s("e02"), d(2027, 1, 11), true),
            (s("e02"), d(2027, 1, 16), false),
        ],
        bank: vec![d(2026, 12, 31)],
    }
}

fn base_of(i: &Imported) -> String {
    checksum_v1::base(&BaseInput {
        window_start: d(2026, 12, 25),
        window_end: d(2027, 2, 7),
        shifts: &i.shifts,
        catalog_rows: &i.rows,
        vacation: &i.vacation,
        bank_holidays: &i.bank,
    })
}

/// Spezifikation Abschnitt 2, Basis: Byte für Byte.
fn spec_base(i: &Imported) -> String {
    let mut b: Vec<u8> = Vec::new();
    b.extend(b"2026-12-25..2027-02-07\n");
    for (e, date, label) in &i.shifts {
        b.extend(e.as_bytes());
        b.push(US);
        b.extend(date.as_bytes());
        b.push(US);
        b.extend(label.as_bytes());
        b.push(RS);
    }
    let mut rows = i.rows.clone();
    rows.sort(); // Art, dann Text, binär
    for (kind, value) in rows {
        b.extend(kind.as_bytes());
        b.extend(value.as_bytes());
        b.push(RS);
    }
    if !i.vacation.is_empty() {
        b.push(b'V');
        for (e, date, counted) in &i.vacation {
            b.extend(format!("{e}|{date}|{counted}").as_bytes());
            b.push(RS);
        }
    }
    if !i.bank.is_empty() {
        b.push(b'K');
        for date in &i.bank {
            b.extend(date.to_string().as_bytes());
            b.push(RS);
        }
    }
    sha_hex(&b)
}

#[test]
fn imported_v1_data_keeps_its_byte_sequence() {
    let i = imported();
    assert_eq!(base_of(&i), spec_base(&i));
    // Fester Wert: Änderung an Trennzeichen, Reihenfolge oder Format fällt auf.
    assert_eq!(
        base_of(&i),
        "347ec6a85e1a94de096434604afca524ce3294673d2cf7fc721ca3a79cf0d763"
    );
}

#[test]
fn optional_sections_are_omitted_when_empty() {
    let mut i = imported();
    i.vacation.clear();
    i.bank.clear();
    assert_eq!(base_of(&i), spec_base(&i));
    // Abschnitt V/K fehlt vollständig – nicht „leer vorhanden“.
    let with = base_of(&imported());
    assert_ne!(base_of(&i), with);
}

#[test]
fn positions_and_transitional_follow_the_specification() {
    let base = base_of(&imported());
    let rows = vec![
        (s("M"), s("e01|1|0")),
        (s("B"), s("e01|pos-LF|1")),
        (s("B"), s("e01|pos-IK1F|0")),
    ];
    let holidays = vec![(d(2027, 1, 1), s("new-year"))];
    let got = checksum_v1::positions(&PositionsInput {
        base: &base,
        target_rule: "RULE",
        settings_hash: Some("abc"),
        rows: &rows,
        holidays: &holidays,
    });
    let mut b: Vec<u8> = Vec::new();
    b.extend(base.as_bytes());
    b.extend(b"RULE");
    b.push(RS);
    b.extend(b"Sabc");
    b.push(RS);
    for text in ["Be01|pos-IK1F|0", "Be01|pos-LF|1", "Me01|1|0"] {
        b.extend(text.as_bytes());
        b.push(RS);
    }
    b.push(b'H');
    b.extend(b"2027-01-01|new-year");
    b.push(RS);
    assert_eq!(got, sha_hex(&b));

    let got = checksum_v1::transitional(&base, 176.0, &[(s("e01"), vec![s("Früh"), s("Nacht")])]);
    let mut b: Vec<u8> = Vec::new();
    b.extend(base.as_bytes());
    b.extend(b"176h|176");
    b.push(RS);
    b.extend("e01|Früh,Nacht".as_bytes());
    b.push(RS);
    assert_eq!(got, sha_hex(&b));
}

#[test]
fn module_is_reproducible_and_reacts_to_every_input() {
    let i = imported();
    let base = base_of(&i);
    assert_eq!(base, base_of(&imported()));
    assert_eq!(base.len(), 64);

    let changes: Vec<(&str, Imported)> = vec![
        ("shift", {
            let mut c = imported();
            c.shifts[0].2 = s("y");
            c
        }),
        ("shift removed", {
            let mut c = imported();
            c.shifts.pop();
            c
        }),
        ("catalog", {
            let mut c = imported();
            c.rows[0].1.push('x');
            c
        }),
        ("vacation counted", {
            let mut c = imported();
            c.vacation[1].2 = true;
            c
        }),
        ("vacation removed", {
            let mut c = imported();
            c.vacation.clear();
            c
        }),
        ("bank holiday", {
            let mut c = imported();
            c.bank.push(d(2027, 1, 1));
            c
        }),
    ];
    for (name, changed) in changes {
        assert_ne!(base_of(&changed), base, "{name}");
    }
    // Das Fenster gehört zur Prüfsumme.
    let i = imported();
    let other_window = checksum_v1::base(&BaseInput {
        window_start: d(2026, 12, 26),
        window_end: d(2027, 2, 7),
        shifts: &i.shifts,
        catalog_rows: &i.rows,
        vacation: &i.vacation,
        bank_holidays: &i.bank,
    });
    assert_ne!(other_window, base);
}

#[test]
fn catalog_rows_are_sorted_by_kind_then_text() {
    let mut i = imported();
    let sorted = base_of(&i);
    i.rows.reverse();
    assert_eq!(base_of(&i), sorted);
}

#[test]
fn separator_collision_p4_is_part_of_v1() {
    // Befund P4: `|` wird nicht maskiert. Das bleibt in v1 so (Fehlerbehebung
    // gehört in v2); sonst änderten sich gespeicherte Werte.
    let mut a = imported();
    let mut b = imported();
    a.rows = vec![(s("P"), s("a|b|c"))];
    b.rows = vec![(s("P"), s("a|b|c"))];
    assert_eq!(base_of(&a), base_of(&b));
    a.rows = vec![(s("O"), s("x|y"))];
    b.rows = vec![(s("O"), s("x|y"))];
    assert_eq!(base_of(&a), base_of(&b));
}

#[test]
fn algorithm_version_is_one() {
    assert_eq!(checksum_v1::ALGORITHM_VERSION, 1);
}

// ---------------------------------------------------------------------------
// Datenbankebene: Werte des Programmcodes vor dem Umbau
// ---------------------------------------------------------------------------

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-checksum-v1-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Connection::open(dir.join("test.db")).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    create_schema(&c).unwrap();
    run_migrations(&mut c, &dir.join("backups")).unwrap();
    c.pragma_update(None, "foreign_keys", "OFF").unwrap();
    c.execute_batch(
        "UPDATE positions SET shift_id = (SELECT 'sd-' || s.sort_order FROM shift_definitions s \
                                          WHERE s.id = positions.shift_id), \
                              id = 'pos-' || code; \
         UPDATE shift_definitions SET id = 'sd-' || sort_order;",
    )
    .unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    for n in 1..=3 {
        c.execute(
            "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours, \
             exclude_from_auto_planning) VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 40, 0)",
            [&format!("e{n:02}")],
        )
        .unwrap();
    }
    c.execute(
        "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
         SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
        [],
    )
    .unwrap();
    c
}

fn add_shift(c: &Connection, id: &str, employee: &str, date: &str, kind: &str, pos: Option<&str>) {
    insert_shift(
        c,
        Shift {
            id: id.into(),
            employee_id: employee.into(),
            date: date.into(),
            shift_type: kind.into(),
            note: String::new(),
            position_id: pos.map(String::from),
        },
    )
    .unwrap();
}

fn context() -> MonthContext {
    MonthContext::new(2027, 1).unwrap()
}

fn sums(c: &Connection) -> [String; 3] {
    let context = context();
    [
        fingerprint(c, &context).unwrap(),
        fingerprint_for_model(c, &context, PLANNING_MODEL_POSITIONS).unwrap(),
        fingerprint_for_model(c, &context, PLANNING_MODEL_TRANSITIONAL).unwrap(),
    ]
}

fn filled(name: &str) -> Connection {
    let c = database(name);
    add_shift(&c, "a", "e01", "2026-12-28", "x", Some("pos-LF"));
    add_shift(&c, "b", "e02", "2027-01-05", "x", Some("pos-IK1F"));
    add_shift(&c, "c", "e03", "2027-01-06", "Frei", None);
    c
}

#[test]
fn reference_values_on_the_database_are_unchanged() {
    let c = filled("reference");
    let got = sums(&c);
    assert_eq!(got, EXPECTED_STANDARD, "Standardeinstellungen");
    let mut settings = PlanningSettings::default();
    settings.max_monthly_hours = 190.5;
    save_planning_settings(&c, &settings).unwrap();
    assert_eq!(sums(&c), EXPECTED_CUSTOM, "abweichende Einstellungen");
}

const EXPECTED_STANDARD: [&str; 3] = [
    "51c9bedb50bb82e13eb9fc5eb2af523bef72c64b2fa9968c031c6b18ae3d5816",
    "b3ee9ddfcfee8f48ac7c19ca181c9b806a6bd53d117f2d5a6b2b9bc447488e19",
    "334a76103a11e6cc2680452ae3c260f6212e84a52e259f7359fb070b4e14dfcd",
];
const EXPECTED_CUSTOM: [&str; 3] = [
    "51c9bedb50bb82e13eb9fc5eb2af523bef72c64b2fa9968c031c6b18ae3d5816",
    "4a5f4b99273b9192a9d57247e187b685f2c702aa635d4b077c64fbfd54d71ff6",
    "89a822d59ec954c76d45ee21ab0e8a99dd1d2d6b7a4aeb68cb1eae2e3db30a36",
];

#[test]
fn same_input_gives_the_same_checksums() {
    assert_eq!(sums(&filled("repro-1")), sums(&filled("repro-2")));
    let c = filled("repro-3");
    assert_eq!(sums(&c), sums(&c));
}

#[test]
fn relevant_changes_alter_the_checksums_and_others_do_not() {
    let before = sums(&filled("scope-a"));

    // Enthalten: Dienst im Fenster, Position eines Dienstes.
    let c = filled("scope-b");
    add_shift(&c, "n", "e01", "2027-01-20", "x", Some("pos-LF"));
    let after = sums(&c);
    for k in 0..3 {
        assert_ne!(before[k], after[k], "neuer Dienst, Wert {k}");
    }

    // Enthalten: Berechtigung nur in Modell 2, Basis und Modell 3 bleiben.
    let c = filled("scope-c");
    c.execute(
        "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = 'e01' \
         AND position_id = 'pos-LF'",
        [],
    )
    .unwrap();
    let after = sums(&c);
    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);

    // Nicht enthalten (Befund P3, unverändert): Name und Dienste außerhalb
    // des Ladefensters.
    let c = filled("scope-d");
    c.execute("UPDATE employees SET first_name = 'Anders'", [])
        .unwrap();
    add_shift(&c, "far", "e01", "2026-06-01", "x", Some("pos-LF"));
    assert_eq!(before, sums(&c));
}
