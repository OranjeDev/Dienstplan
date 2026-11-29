//! Bank-/Versicherungsfeiertage und ihre Abgrenzung zu gesetzlichen
//! Feiertagen. Ausschließlich temporäre Datenbanken.

use super::bank_holidays::{self, rule_date, BankHolidaySettings};
use super::catalog::PositionPermission;
use super::catalog_repository as catalog_repo;
use super::holidays::HolidayOptions;
use super::model::{PlannerConfig, ShiftKind};
use super::repository::{self, PLANNING_MODEL_TRANSITIONAL};
use super::vacation_repository as vr;
use crate::database::{create_schema, insert_shift, Shift};
use crate::migrations::run_migrations;
use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

/// 16 Mitarbeiter mit allen Berechtigungen (genug für alle Positionen).
fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-bank-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    let positions: Vec<String> = connection
        .prepare("SELECT id FROM positions")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for n in 1..=16 {
        let id = format!("e{n}");
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 40)",
                params![id],
            )
            .unwrap();
        for position_id in &positions {
            catalog_repo::set_permission(
                &connection,
                &PositionPermission {
                    employee_id: id.clone(),
                    position_id: position_id.clone(),
                    allowed: true,
                },
            )
            .unwrap();
        }
    }
    connection
}

fn enable(connection: &Connection, christmas_eve: bool, new_years_eve: bool) {
    bank_holidays::set_settings(
        connection,
        BankHolidaySettings {
            christmas_eve,
            new_years_eve,
            special_day_ids: Vec::new(),
        },
    )
    .unwrap();
}

fn bank_dates(connection: &Connection, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    bank_holidays::between(connection, from, to)
        .unwrap()
        .into_iter()
        .map(|day| day.date)
        .collect()
}

fn position_id(connection: &Connection, code: &str) -> String {
    connection
        .query_row(
            "SELECT id FROM positions WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .unwrap()
}

fn duty(connection: &Connection, id: &str, date: NaiveDate, code: &str) -> Result<Shift, String> {
    insert_shift(
        connection,
        Shift {
            id: id.into(),
            employee_id: "e1".into(),
            date: date.to_string(),
            shift_type: String::new(),
            note: String::new(),
            position_id: Some(position_id(connection, code)),
        },
    )
}

#[test]
fn rule_date_is_a_sunday_only_for_bank_holidays() {
    // Donnerstag, Samstag, Sonntag
    for date in [d(2026, 12, 24), d(2022, 12, 24), d(2023, 12, 31)] {
        assert_eq!(rule_date(date, true).weekday(), Weekday::Sun);
        assert_eq!(rule_date(date, false), date);
    }
}

#[test]
fn legal_holidays_differ_by_state_and_follow_easter_across_years() {
    let connection = database("states");
    let names = |state: &str, from, to| -> Vec<(NaiveDate, String)> {
        vr::set_holiday_settings(&connection, Some(state), HolidayOptions::default()).unwrap();
        vr::load_calendar(&connection)
            .unwrap()
            .between(from, to)
            .into_iter()
            .map(|h| (h.date, h.name))
            .collect()
    };
    let turn = (d(2026, 12, 25), d(2027, 1, 6));
    let by: Vec<_> = names("BY", turn.0, turn.1)
        .into_iter()
        .map(|h| h.0)
        .collect();
    let be: Vec<_> = names("BE", turn.0, turn.1)
        .into_iter()
        .map(|h| h.0)
        .collect();
    assert_eq!(
        by,
        [
            d(2026, 12, 25),
            d(2026, 12, 26),
            d(2027, 1, 1),
            d(2027, 1, 6)
        ]
    );
    assert_eq!(be, [d(2026, 12, 25), d(2026, 12, 26), d(2027, 1, 1)]);
    // Beweglich: Karfreitag 2026 und 2027.
    for date in [d(2026, 4, 3), d(2027, 3, 26)] {
        assert_eq!(names("HH", date, date)[0].1, "Karfreitag");
    }
}

#[test]
fn settings_control_christmas_eve_and_new_years_eve_every_year() {
    let connection = database("settings");
    let range = (d(2026, 12, 1), d(2028, 1, 1));
    assert!(bank_dates(&connection, range.0, range.1).is_empty());
    enable(&connection, true, false);
    assert_eq!(
        bank_dates(&connection, range.0, range.1),
        [d(2026, 12, 24), d(2027, 12, 24)]
    );
    enable(&connection, true, true);
    assert_eq!(
        bank_dates(&connection, d(2026, 12, 25), d(2027, 1, 7)),
        [d(2026, 12, 31)]
    );
    enable(&connection, false, false);
    assert!(bank_dates(&connection, range.0, range.1).is_empty());
}

#[test]
fn bank_holidays_stay_separate_and_legal_holidays_take_precedence() {
    let connection = database("separate");
    vr::set_holiday_settings(&connection, Some("BY"), HolidayOptions::default()).unwrap();
    let days = vr::add_special_day(&connection, d(2026, 12, 7), "Betriebstag", "").unwrap();
    let days = vr::add_special_day(&connection, d(2027, 1, 6), "Auf Feiertag", "")
        .map(|all| [days, all].concat())
        .unwrap();
    // Nicht markierte Sondertage bleiben ohne Wirkung.
    enable(&connection, true, false);
    assert!(bank_dates(&connection, d(2026, 12, 1), d(2026, 12, 23)).is_empty());
    bank_holidays::set_settings(
        &connection,
        BankHolidaySettings {
            christmas_eve: true,
            new_years_eve: false,
            special_day_ids: days
                .iter()
                .map(|day| day.id.clone())
                .chain(["fehlt".into()])
                .collect(),
        },
    )
    .unwrap();
    assert_eq!(
        bank_holidays::get_settings(&connection)
            .unwrap()
            .special_day_ids
            .len(),
        2
    );
    assert_eq!(
        bank_dates(&connection, d(2026, 12, 1), d(2027, 1, 31)),
        [d(2026, 12, 7), d(2026, 12, 24)]
    );
    let calendar = vr::load_calendar(&connection).unwrap();
    assert!(!calendar.is_holiday(d(2026, 12, 7)));
    assert!(!calendar.is_holiday(d(2026, 12, 24)));
    assert!(calendar.is_holiday(d(2027, 1, 6)));
}

#[test]
fn position_demand_follows_the_sunday_rules() {
    let connection = database("demand");
    let load = || repository::load_position_planning_input(&connection, 2026, 12).unwrap();
    let demand = |code: &str, date| {
        let input = load();
        let position = input
            .catalog
            .positions
            .iter()
            .find(|p| p.code == code)
            .unwrap();
        input.demand_on(position, date)
    };
    // IK3 läuft Mo–Fr; Do 24.12. und Do 31.12.
    assert_eq!(demand("IK3", d(2026, 12, 24)), 1);
    enable(&connection, true, true);
    assert_eq!(demand("IK3", d(2026, 12, 24)), 0);
    assert_eq!(demand("IK3", d(2026, 12, 31)), 0);
    assert_eq!(demand("IK3", d(2026, 12, 23)), 1);
    let input = load();
    let total = |date| -> u32 {
        input
            .catalog
            .positions
            .iter()
            .map(|p| input.demand_on(p, date))
            .sum()
    };
    assert_eq!(total(d(2026, 12, 24)), total(d(2026, 12, 20)));
    assert_eq!(total(d(2026, 12, 31)), total(d(2026, 12, 27)));
    // Das Datum bleibt ein Donnerstag, nur gekennzeichnet.
    let view = repository::load_month_view(&connection, 2026, 12).unwrap();
    let day = view
        .days
        .iter()
        .find(|day| day.date == d(2026, 12, 24))
        .unwrap();
    assert_eq!(day.weekday, "Do");
    assert_eq!(day.bank_holiday.as_deref(), Some("Heiligabend"));
    assert_eq!(day.holiday, None);
}

#[test]
fn transitional_model_uses_sunday_demand() {
    let connection = database("model3");
    enable(&connection, true, false);
    let input =
        repository::load_planning_input(&connection, 2026, 12, PlannerConfig::default()).unwrap();
    for kind in ShiftKind::ALL {
        assert_eq!(
            input.config.demand_on(kind, d(2026, 12, 24)),
            input.config.demand_on(kind, d(2026, 12, 20))
        );
    }
    assert!(
        input.config.daily_demand_on(d(2026, 12, 24))
            < input.config.daily_demand_on(d(2026, 12, 17))
    );
}

#[test]
fn manual_weekday_position_is_rejected_on_a_bank_holiday() {
    let connection = database("manual");
    enable(&connection, true, false);
    let error = duty(&connection, "a", d(2026, 12, 24), "IK3").unwrap_err();
    assert!(error.contains("Heiligabend"), "{error}");
    duty(&connection, "b", d(2026, 12, 23), "IK3").unwrap();
}

#[test]
fn duty_counts_as_sunday_not_as_legal_holiday() {
    let connection = database("fairness");
    // Sa 24.12.2022 und Do 24.12.2026
    enable(&connection, true, false);
    for year in [2022, 2026] {
        let code = connection
            .query_row(
                "SELECT p.code FROM positions p JOIN shift_definitions s ON s.id = p.shift_id \
                 WHERE s.workdays = 127 LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap();
        duty(&connection, &format!("y{year}"), d(year, 12, 24), &code).unwrap();
        let input = repository::load_position_planning_input(&connection, year, 12).unwrap();
        let report = repository::build_position_report(&input, &[]).unwrap();
        let rows = report.distribution.unwrap().employees;
        let row = rows.iter().find(|r| r.employee_id == "e1").unwrap();
        assert_eq!(
            (row.sundays, row.saturdays, row.holidays),
            (1, 0, 0),
            "{year}"
        );
    }
}

#[test]
fn generator_plans_no_weekday_positions_on_bank_holidays() {
    let mut connection = database("generate");
    enable(&connection, true, true);
    let ik3 = position_id(&connection, "IK3");
    let draft =
        repository::generate_position_draft(&mut connection, 2026, 12, 7, &mut |_| {}).unwrap();
    assert_eq!(draft.bank_holidays.len(), 2);
    let on = |date| {
        draft
            .position_assignments
            .iter()
            .filter(move |a| a.date == date)
    };
    for date in [d(2026, 12, 24), d(2026, 12, 31)] {
        assert!(on(date).all(|a| a.position_id != ik3));
        assert!(on(date).count() > 0);
    }
    assert!(on(d(2026, 12, 23)).any(|a| a.position_id == ik3));
}

#[test]
fn drafts_become_stale_only_when_effective_days_change() {
    let connection = database("fingerprint");
    let context = super::calendar::MonthContext::new(2026, 12).unwrap();
    let print = || {
        repository::fingerprint_for_model(&connection, &context, PLANNING_MODEL_TRANSITIONAL)
            .unwrap()
    };
    let before = print();
    enable(&connection, true, false);
    assert_ne!(print(), before);
    enable(&connection, false, false);
    assert_eq!(print(), before);
}

#[test]
fn vacation_counting_is_unaffected() {
    let connection = database("vacation");
    vr::set_work_week(&connection, "e1", Some(0b001_1111)).unwrap();
    let count = || {
        vr::preview(&connection, "e1", d(2026, 12, 21), d(2026, 12, 31), None)
            .unwrap()
            .calculation
            .counted
    };
    let before = count();
    enable(&connection, true, true);
    assert_eq!(count(), before);
}
