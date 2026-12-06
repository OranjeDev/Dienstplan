//! Vergleichstests zum Stand **vor** Phase 2 (Commit 1a2405b).
//!
//! Die Sollwerte wurden mit dem unveränderten Programmcode berechnet. Weicht
//! nach einem Umbau ein Wert ab, hat sich das Verhalten geändert. Sollwerte
//! deshalb nie „nachziehen“, ohne die Ursache zu klären.
//!
//! Nur erfundene Daten und temporäre Datenbanken – nie die echte Datenbank.
//! Kataloge erhalten feste Kennungen, weil die Migration zufällige vergibt.
//! Die Generatoren laufen nur iterationsbegrenzt (ohne Zeitbudget-Abbruch).
//!
//! Abweichung untersuchen: `BASELINE_DUMP=<Ordner>` schreibt die verglichenen
//! Inhalte als JSON.

use super::calendar::MonthContext;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::generator::generate;
use super::model::PlannerConfig;
use super::planning_settings::PlanningSettings;
use super::position_generator::{generate_positions, PositionGeneratedPlan, PositionSearchConfig};
use super::release::{approve_current_plan, check_current_plan, month_releases};
use super::repository::*;
use super::settings_repository::save_planning_settings;
use super::targets::DutyTargetRange;
use super::vacation::VacationStatus;
use super::vacation_planning_tests::{dd, entry, set_nrw};
use super::vacation_repository as vr;
use crate::database::{create_schema, insert_shift, Shift};
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const YEAR: i32 = 2027;
const MONTH: u32 = 1;

// ---------------------------------------------------------------------------
// Hilfen
// ---------------------------------------------------------------------------

fn empty_database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-baseline-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Connection::open(dir.join("test.db")).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    create_schema(&c).unwrap();
    run_migrations(&mut c, &dir.join("backups")).unwrap();
    c
}

/// Standardkatalog mit festen Kennungen.
fn fix_catalog_ids(c: &Connection) {
    c.pragma_update(None, "foreign_keys", "OFF").unwrap();
    c.execute_batch(
        "UPDATE positions SET shift_id = (SELECT 'sd-' || s.sort_order FROM shift_definitions s \
                                          WHERE s.id = positions.shift_id), \
                              id = 'pos-' || code; \
         UPDATE shift_definitions SET id = 'sd-' || sort_order;",
    )
    .unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
}

fn run(c: &Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) {
    c.execute(sql, args).unwrap();
}

fn add_employee(c: &Connection, id: &str, active: bool, excluded: bool) {
    run(
        c,
        "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours, \
         exclude_from_auto_planning) VALUES (?1, 'Test', ?1, ?2, 'Alle Dienste', 40, ?3)",
        &[&id, &active, &excluded],
    );
}

fn add_shift(c: &Connection, id: &str, employee: &str, date: NaiveDate, position: &str) {
    insert_shift(
        c,
        Shift {
            id: id.into(),
            employee_id: employee.into(),
            date: date.to_string(),
            shift_type: "x".into(),
            note: String::new(),
            position_id: Some(position.into()),
        },
    )
    .unwrap();
}

fn add_free(c: &Connection, id: &str, employee: &str, date: NaiveDate) {
    insert_shift(
        c,
        Shift {
            id: id.into(),
            employee_id: employee.into(),
            date: date.to_string(),
            shift_type: "Frei".into(),
            note: String::new(),
            position_id: None,
        },
    )
    .unwrap();
}

/// Erfundener Bestand mit allem, was in Prüfsummen und Berichte einfließt.
fn dataset(name: &str) -> Connection {
    let c = empty_database(name);
    fix_catalog_ids(&c);
    for n in 1..=16 {
        add_employee(&c, &format!("e{n:02}"), n != 16, n == 15);
    }
    run(
        &c,
        "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
         SELECT e.id, p.id, CASE WHEN e.id IN ('e13', 'e14') AND p.shift_id = 'sd-30' THEN 0 ELSE 1 END \
         FROM employees e CROSS JOIN positions p",
        &[],
    );
    set_nrw(&c);
    super::bank_holidays::set_settings(
        &c,
        super::bank_holidays::BankHolidaySettings {
            christmas_eve: true,
            new_years_eve: true,
            special_day_ids: Vec::new(),
        },
    )
    .unwrap();
    save_planning_settings(&c, &custom_settings()).unwrap();
    for employee in ["e02", "e03", "e04"] {
        vr::set_work_week(&c, employee, Some(0b001_1111)).unwrap();
    }
    vr::set_entitlement(&c, "e02", YEAR, Some(30.0), Some(2.0)).unwrap();
    for (id, employee, start, end, status) in [
        (
            "vac-1",
            "e02",
            dd(2027, 1, 11),
            dd(2027, 1, 15),
            VacationStatus::Approved,
        ),
        (
            "vac-2",
            "e03",
            dd(2027, 1, 18),
            dd(2027, 1, 19),
            VacationStatus::Planned,
        ),
        (
            "vac-3",
            "e04",
            dd(2026, 12, 28),
            dd(2027, 1, 3),
            VacationStatus::Approved,
        ),
    ] {
        let mut input = entry(employee, start, end, status);
        input.id = id.into();
        vr::create_entry(&c, input).unwrap();
    }
    // Vormonat (Rückblick, Ruhezeit) und feste Einträge im Planungsmonat.
    add_shift(&c, "h1", "e01", dd(2026, 12, 25), "pos-LF");
    add_shift(&c, "h2", "e05", dd(2026, 12, 26), "pos-LF");
    add_shift(&c, "h3", "e06", dd(2026, 12, 27), "pos-IK1F");
    add_shift(&c, "h4", "e07", dd(2026, 12, 31), "pos-LF");
    add_shift(&c, "m1", "e01", dd(2027, 1, 4), "pos-LF");
    add_shift(&c, "m2", "e05", dd(2027, 1, 10), "pos-IK1F");
    add_free(&c, "m3", "e06", dd(2027, 1, 6));
    add_free(&c, "m4", "e01", dd(2027, 1, 23));
    c
}

fn custom_settings() -> PlanningSettings {
    PlanningSettings {
        duty_target_other_months: DutyTargetRange { min: 20, max: 22 },
        ..PlanningSettings::default()
    }
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Zeitstempel („…At“) hängen von der Uhr ab und werden nicht verglichen.
fn scrub(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                if key.ends_with("At") {
                    *item = Value::Null;
                } else {
                    scrub(item);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(scrub),
        _ => {}
    }
}

/// Prüfsumme des Inhalts mit sortierten Objektschlüsseln.
fn digest<T: Serialize>(name: &str, value: &T) -> String {
    let mut json = serde_json::to_value(value).unwrap();
    scrub(&mut json);
    let text = serde_json::to_string_pretty(&json).unwrap();
    if let Ok(dir) = std::env::var("BASELINE_DUMP") {
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.json")),
            &text,
        )
        .unwrap();
    }
    sha(&text)
}

/// Vergleicht alle Werte eines Tests auf einmal, damit eine Abweichung das
/// ganze Bild zeigt.
fn expect(actual: &[(&str, String)], expected: &[(&str, &str)]) {
    let actual: Vec<(&str, &str)> = actual.iter().map(|(k, v)| (*k, v.as_str())).collect();
    assert_eq!(
        actual, expected,
        "Verhalten weicht vom Stand vor Phase 2 ab"
    );
}

fn month_context() -> MonthContext {
    MonthContext::new(YEAR, MONTH).unwrap()
}

fn search() -> PositionSearchConfig {
    PositionSearchConfig {
        seed: 4242,
        max_iterations: 3_000,
        time_budget_ms: 600_000,
    }
}

fn position_plan(c: &Connection) -> PositionGeneratedPlan {
    let input = load_position_planning_input(c, YEAR, MONTH).unwrap();
    generate_positions(&input, &search(), &mut |_| {}).unwrap()
}

// ---------------------------------------------------------------------------
// v1-Vergleichswerte der Architektur-Referenztests
// ---------------------------------------------------------------------------

fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap()
}

fn number(row: &Value, key: &str) -> i64 {
    row[key].as_i64().unwrap()
}

fn insert_site(c: &Connection, site: &Value) {
    let rows = |key: &str| site[key].as_array().cloned().unwrap_or_default();
    for d in rows("shiftDefinitions") {
        run(
            c,
            "INSERT INTO shift_definitions (id, name, color, start_min, end_min, workdays, night_rules, active) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                text(&d, "id"),
                text(&d, "name"),
                text(&d, "color"),
                number(&d, "start_min"),
                number(&d, "end_min"),
                number(&d, "workdays"),
                number(&d, "night_rules"),
                number(&d, "active")
            ],
        );
    }
    for p in rows("positions") {
        run(
            c,
            "INSERT INTO positions (id, code, shift_id, color, demand, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                text(&p, "id"),
                text(&p, "code"),
                text(&p, "shift_id"),
                p["color"].as_str(),
                number(&p, "demand"),
                number(&p, "active")
            ],
        );
    }
    for e in rows("employees") {
        add_employee(
            c,
            text(&e, "id"),
            number(&e, "active") == 1,
            number(&e, "exclude_from_auto_planning") == 1,
        );
    }
    for p in rows("permissions") {
        run(
            c,
            "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) VALUES (?1, ?2, ?3)",
            params![text(&p, "employee_id"), text(&p, "position_id"), number(&p, "allowed")],
        );
    }
    for s in rows("shifts") {
        run(
            c,
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, position_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                text(&s, "id"),
                text(&s, "employee_id"),
                text(&s, "shift_date"),
                text(&s, "shift_type"),
                s["position_id"].as_str()
            ],
        );
    }
}

fn reference_database(name: &str, site: &Value) -> Connection {
    let c = empty_database(name);
    c.execute_batch("DELETE FROM positions; DELETE FROM shift_definitions;")
        .unwrap();
    insert_site(&c, site);
    c
}

/// Urlaub, Feiertage, Bankfeiertage und Einstellungen wie in `fixtures.json`.
fn add_reference_extras(c: &Connection, site: &Value) {
    set_nrw(c);
    super::bank_holidays::set_settings(
        c,
        serde_json::from_value(site["bankHolidaySettings"].clone()).unwrap(),
    )
    .unwrap();
    save_planning_settings(
        c,
        &serde_json::from_value(site["settings"].clone()).unwrap(),
    )
    .unwrap();
    for v in site["vacation"].as_array().unwrap() {
        vr::set_work_week(c, text(v, "employee_id"), Some(0b001_1111)).unwrap();
        let mut input = entry(
            text(v, "employee_id"),
            text(v, "start_date").parse().unwrap(),
            text(v, "end_date").parse().unwrap(),
            VacationStatus::Approved,
        );
        input.id = text(v, "id").into();
        vr::create_entry(c, input).unwrap();
    }
}

#[test]
fn v1_reference_values_from_the_architecture_fixtures_match() {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../docs/architecture/reference-tests/fixtures.json"
    ))
    .unwrap();
    let (a, b) = (&fixtures["siteA"], &fixtures["siteB"]);
    let context = MonthContext::new(
        number(&fixtures, "year") as i32,
        number(&fixtures, "month") as u32,
    )
    .unwrap();
    let sum =
        |c: &Connection| fingerprint_for_model(c, &context, PLANNING_MODEL_POSITIONS).unwrap();

    let c = reference_database("ref", a);
    let plain = sum(&c);
    add_reference_extras(&c, a);
    let full = sum(&c);
    insert_site(&c, b);
    let full_plus_site_b = sum(&c);

    // Dieselben Werte stehen in checksum-reference.test.mjs.
    expect(
        &[
            ("plain", plain),
            ("full", full),
            ("fullPlusSiteB", full_plus_site_b),
        ],
        &[
            (
                "plain",
                "6546d7afbb3f2bfd15d39a532f3fb2658f631b97ea9ce3f97104b298ff6f5b22",
            ),
            (
                "full",
                "4bb38ea78d34c69e7a515fbf038861d833200adf1164f59390a9ff85e238da7a",
            ),
            (
                "fullPlusSiteB",
                "9926098c8d9ae6fce6efc7d3407157b7c73aa3205865b1fbb86c8b69ebc3fc5f",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// Prüfsummen
// ---------------------------------------------------------------------------

#[test]
fn fingerprints_of_all_models_are_unchanged() {
    let c = dataset("fingerprints");
    let context = month_context();
    let sum = |model| fingerprint_for_model(&c, &context, model).unwrap();
    expect(
        &[
            ("base", fingerprint(&c, &context).unwrap()),
            ("positions", sum(PLANNING_MODEL_POSITIONS)),
            ("transitional", sum(PLANNING_MODEL_TRANSITIONAL)),
        ],
        &[
            (
                "base",
                "931e4e09fe27d87ebc7bf02f0c86f3bb080e9c7e7287a0091481dd4e694d0755",
            ),
            (
                "positions",
                "b4b4a69037c597a3f507fa7fc3a3ad3f699549635bc655ac83c2d493b855dc79",
            ),
            (
                "transitional",
                "49a702dc1f7f356124b1c51b5b64632de0aa03e1992d70bb03eee18696253222",
            ),
        ],
    );
}

#[test]
fn settings_hashes_are_unchanged() {
    expect(
        &[
            ("default", PlanningSettings::default().hash()),
            ("custom", custom_settings().hash()),
        ],
        &[
            (
                "default",
                "6bc430488549dc77245137aeb086f7ea325e1514695609688aa0b21a04f105f4",
            ),
            (
                "custom",
                "9e6e12e835b7327731086ff6482b69c3121da634306769bffd58333a7a8a1a01",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// Monatsansicht, Urlaub, Prüfberichte
// ---------------------------------------------------------------------------

#[test]
fn month_view_and_vacation_calculation_are_unchanged() {
    let c = dataset("view");
    let view = load_month_view(&c, YEAR, MONTH).unwrap();
    let overview = vr::overview(&c, YEAR, dd(2027, 1, 1)).unwrap();
    let approved = vr::approved_days(&c, dd(2026, 12, 1), dd(2027, 2, 28))
        .unwrap()
        .iter()
        .map(|d| format!("{}|{}|{}", d.employee_id, d.date, d.counted))
        .collect::<Vec<_>>();
    expect(
        &[
            ("monthView", digest("month-view", &view)),
            ("vacationOverview", digest("vacation-overview", &overview)),
            ("approvedDays", digest("approved-days", &approved)),
        ],
        &[
            (
                "monthView",
                "a388ca8f03a16bfaedda68787af0a10c3f345659c7c6ab1d2a5cd07fe4db6603",
            ),
            (
                "vacationOverview",
                "fe1a20e18583d7a2ca9b2ef456bb47cb9a896954a9d9bf14258e913d8a684765",
            ),
            (
                "approvedDays",
                "bd406e3430dc41b708d9e68fb800356084447ea82058305db2efad674e5249ac",
            ),
        ],
    );
}

#[test]
fn position_generator_report_and_release_check_are_unchanged() {
    let c = dataset("positions");
    let plan = position_plan(&c);
    // Gleicher Startwert, gleiche Daten: gleicher Plan.
    assert_eq!(plan, position_plan(&c));
    assert!(!plan.assignments.is_empty());

    let input = load_position_planning_input(&c, YEAR, MONTH).unwrap();
    let report = build_position_report(&input, &plan.assignments).unwrap();

    // Generierte Dienste übernehmen und den Dienstplan prüfen.
    for (n, a) in plan.assignments.iter().enumerate() {
        let exists: bool = c
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM shifts WHERE employee_id = ?1 AND shift_date = ?2)",
                params![a.employee_id, a.date.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        if !exists {
            add_shift(
                &c,
                &format!("g{n:04}"),
                &a.employee_id,
                a.date,
                &a.position_id,
            );
        }
    }
    let check = check_current_plan(&c, YEAR, MONTH).unwrap();
    expect(
        &[
            ("generator", digest("position-plan", &plan)),
            ("report", digest("position-report", &report)),
            ("releaseCheck", digest("position-release-check", &check)),
        ],
        &[
            (
                "generator",
                "4556a51b8890c30e0e4ca088f1ae25e8bfd90b0d24b4b8918af22fd53302d7c9",
            ),
            (
                "report",
                "f942d0d33103aaad407bf1625afe0d189a25f7d7a08de58d1c0577cda15c5344",
            ),
            (
                "releaseCheck",
                "ba96d89c992ea0c5722f9dd59c901bea8484c5b029a0be6c5ce15059128e2086",
            ),
        ],
    );
}

#[test]
fn transitional_generator_and_validator_are_unchanged() {
    let c = dataset("transitional");
    let config = PlannerConfig {
        seed: 4242,
        max_iterations: 3_000,
        time_budget_ms: 600_000,
        ..PlannerConfig::default()
    };
    let input = load_planning_input(&c, YEAR, MONTH, config).unwrap();
    let plan = generate(&input, &mut |_| {}).unwrap();
    assert!(!plan.stopped_by_time_budget);
    assert_eq!(plan, generate(&input, &mut |_| {}).unwrap());
    assert!(!plan.assignments.is_empty());
    let report = super::validate::validate(&input, &plan.assignments).unwrap();
    expect(
        &[
            ("generator", digest("transitional-plan", &plan)),
            ("report", digest("transitional-report", &report)),
        ],
        &[
            (
                "generator",
                "2102f77ec9a01e698d640a60c986e7f9175e86af362b8b8075728704df9f2569",
            ),
            (
                "report",
                "923023a20735324d37616527c657ecf52233c1ce5952f4d1017dfbdbc21b2087",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// Freigabe
// ---------------------------------------------------------------------------

#[test]
fn release_and_content_hash_are_unchanged() {
    let mut c = empty_database("release");
    fix_catalog_ids(&c);
    // Nur eine Position bleibt aktiv, damit der Plan vollständig von Hand besetzbar ist.
    c.execute("UPDATE positions SET active = 0 WHERE code <> 'LF'", [])
        .unwrap();
    for n in 1..=7 {
        add_employee(&c, &format!("e{n:02}"), true, false);
    }
    run(
        &c,
        "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
         SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
        &[],
    );
    set_nrw(&c);
    for day in 1..=31u32 {
        add_shift(
            &c,
            &format!("r{day:02}"),
            &format!("e{:02}", (day - 1) % 7 + 1),
            dd(YEAR, MONTH, day),
            "pos-LF",
        );
    }
    let check = check_current_plan(&c, YEAR, MONTH).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    let outcome = approve_current_plan(&mut c, YEAR, MONTH, true).unwrap();
    let release = outcome.release.expect(&outcome.message);
    let months = month_releases(&c, YEAR, MONTH).unwrap();
    assert!(months.locked);
    let items: Vec<String> = c
        .prepare(
            "SELECT employee_id || '|' || employee_name || '|' || shift_date || '|' || label \
             FROM schedule_release_items ORDER BY shift_date, employee_id",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let fingerprint: String = c
        .query_row("SELECT fingerprint FROM schedule_releases", [], |r| {
            r.get(0)
        })
        .unwrap();
    expect(
        &[
            ("check", digest("release-check", &check)),
            ("items", digest("release-items", &items)),
            ("contentHash", release.content_hash.clone()),
            ("fingerprint", fingerprint),
        ],
        &[
            (
                "check",
                "b89755d4537396a01bb3dad947309c9f99ec6fbe4da6bec54a9191b889b1d223",
            ),
            (
                "items",
                "a7b9da46137e90e54ccfb6fb92080f4c8902fd9f099658b40ab19ec187bd70bb",
            ),
            (
                "contentHash",
                "814dc22593cbdd33c7623cb13009d9aee4d87dd28b20549bbe4ea2b3192686e2",
            ),
            (
                "fingerprint",
                "25d90b81cbc24cab1a5699066c560b8389264d4ce9d30fb75f88ea8df7b22c79",
            ),
        ],
    );
}

// ---------------------------------------------------------------------------
// Gespeicherte Entwürfe: Lesen, Prüfen, Übernehmen
// ---------------------------------------------------------------------------

/// Legt den iterationsbegrenzt erzeugten Plan als Entwurf mit festen Kennungen
/// an. (`generate_position_draft` selbst bricht nach Zeitbudget ab und ist
/// deshalb für feste Sollwerte ungeeignet.)
fn store_draft(c: &Connection, plan: &PositionGeneratedPlan) -> &'static str {
    let context = month_context();
    run(
        c,
        "INSERT INTO schedule_drafts (id, plan_year, plan_month, status, title, generator_version, \
         seed, config_json, base_fingerprint, planning_model) \
         VALUES ('draft-1', ?1, ?2, 'Entwurf', 'Vergleichsentwurf', 'test', 4242, ?3, ?4, ?5)",
        &[
            &YEAR,
            &MONTH,
            &serde_json::to_string(&PlannerConfig::default()).unwrap(),
            &fingerprint_for_model(c, &context, PLANNING_MODEL_POSITIONS).unwrap(),
            &PLANNING_MODEL_POSITIONS,
        ],
    );
    for (n, a) in plan.assignments.iter().enumerate() {
        run(
            c,
            "INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, \
             source, position_id) SELECT ?1, 'draft-1', ?2, ?3, code, 'generiert', id \
             FROM positions WHERE id = ?4",
            &[
                &format!("a{n:04}"),
                &a.employee_id,
                &a.date.to_string(),
                &a.position_id,
            ],
        );
    }
    "draft-1"
}

#[test]
fn stored_draft_check_and_apply_are_unchanged() {
    let mut c = dataset("draft");
    let plan = position_plan(&c);
    let id = store_draft(&c, &plan);

    let detail = get_draft(&c, id).unwrap();
    assert!(!detail.draft.is_stale);
    assert_eq!(detail.position_assignments.len(), plan.assignments.len());
    let check = super::release::check_draft(&c, id).unwrap();
    let applied = apply_draft(&mut c, id, true).unwrap();
    assert_eq!(applied.outcome, ApplyOutcome::Applied);
    let shifts: Vec<String> = c
        .prepare(
            "SELECT employee_id || '|' || shift_date || '|' || shift_type || '|' || \
             COALESCE(position_id, '') || '|' || COALESCE(snapshot_code, '') || '|' || \
             COALESCE(snapshot_start_min, '') || '|' || COALESCE(snapshot_duration_min, '') || '|' || \
             COALESCE(snapshot_night_rules, '') FROM shifts ORDER BY shift_date, employee_id",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    expect(
        &[
            ("detail", digest("draft-detail", &detail)),
            ("check", digest("draft-check", &check)),
            ("apply", digest("draft-apply", &applied)),
            ("shifts", digest("draft-shifts", &shifts)),
        ],
        &[
            (
                "detail",
                "018b92cb10802e7bd839d1857590b38165fb371659c790829215255a4b0b3077",
            ),
            (
                "check",
                "a59db06506f47d168deaa904a09404e23ea9bea791794072c16681132ada22a0",
            ),
            (
                "apply",
                "a4b8554e79f0dcff1f7c8647e0a24141382860052522b1b85c572f65ae19556c",
            ),
            (
                "shifts",
                "8956724b7505bd77c5bf9c4dbbdfdc190d6eb38306777c0f35bde24367ee2449",
            ),
        ],
    );
}
