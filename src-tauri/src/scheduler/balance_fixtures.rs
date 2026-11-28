//! Gemeinsame Testdaten und Kennzahlen für die Tests der ausgewogenen
//! Dienstverteilung (Phase 7 / Schritt 1). Nur erfundene Daten.

use super::catalog::{PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays};
use super::distribution::{build_distribution, DistributionReport};
use super::model::{allowed_shifts, IndividualPermissions, PlanEmployee, Wish, WishPriority};
use super::position_generator::PositionGeneratedPlan;
use super::position_validate::*;
use super::validate::PlanStatus;
use chrono::NaiveDate;

pub fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

pub fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn shift(id: &str, start: i64, end: i64, workdays: Workdays, night: bool) -> ShiftDefinition {
    ShiftDefinition {
        id: id.into(),
        name: id.into(),
        color: "#aabbcc".into(),
        start_min: start,
        end_min: end,
        workdays,
        night_rules: night,
        active: true,
        sort_order: 0,
    }
}

fn position(id: &str, shift_id: &str, sort: i64) -> Position {
    Position {
        id: id.into(),
        code: id.to_uppercase(),
        name: String::new(),
        shift_id: shift_id.into(),
        color: None,
        demand: 1,
        active: true,
        sort_order: sort,
    }
}

pub fn employee(id: &str) -> PlanEmployee {
    PlanEmployee {
        id: id.into(),
        display_name: format!("Test {id}"),
        active: true,
        weekly_hours: 40.0,
        contract_type: "Vollzeit".into(),
        shift_profile: "Alle Dienste".into(),
        allowed: allowed_shifts("Alle Dienste", IndividualPermissions::default()),
        excluded: false,
        exclusion_note: String::new(),
    }
}

/// Früh (3), Spät (3), Nacht (2), Tagdienst Mo–Fr (1); optional zusätzlich
/// eine Mo–Fr-Position „a1“ in eigener Schicht (wie eine neu angelegte).
pub fn catalog(with_extra: bool) -> PlanningCatalog {
    let mut shifts = vec![
        shift("sf", 360, 840, Workdays::ALL, false),
        shift("ss", 840, 1320, Workdays::ALL, false),
        shift("sn", 1320, 360, Workdays::ALL, true),
        shift("sd", 480, 960, Workdays::MONDAY_TO_FRIDAY, false),
    ];
    let mut positions = vec![
        position("f1", "sf", 1),
        position("f2", "sf", 2),
        position("f3", "sf", 3),
        position("s1", "ss", 1),
        position("s2", "ss", 2),
        position("s3", "ss", 3),
        position("n1", "sn", 1),
        position("n2", "sn", 2),
        position("d1", "sd", 1),
    ];
    if with_extra {
        let mut extra = shift("sa", 360, 840, Workdays::MONDAY_TO_FRIDAY, false);
        extra.sort_order = 50;
        shifts.push(extra);
        positions.push(position("a1", "sa", 1));
    }
    PlanningCatalog { shifts, positions }
}

fn permit(input: &mut PositionPlanningInput, employee: &str, positions: &[&str]) {
    input
        .permissions
        .retain(|permission| permission.employee_id != employee);
    for id in positions {
        input.permissions.push(PositionPermission {
            employee_id: employee.into(),
            position_id: (*id).into(),
            allowed: true,
        });
    }
}

fn empty_input(catalog: PlanningCatalog, employees: Vec<PlanEmployee>) -> PositionPlanningInput {
    PositionPlanningInput {
        year: 2026,
        month: 12,
        employees,
        catalog,
        permissions: Vec::new(),
        fixed: Vec::new(),
        wishes: Vec::new(),
        rules: PositionRules::default(),
        holidays: Vec::new(),
        settings: Default::default(),
    }
}

/// Team nach dem Muster der echten Datenlage (anonymisiert): 14 Mitarbeiter,
/// sehr unterschiedliche Berechtigungsgruppen (nur Nacht, nur eine Position,
/// breit aufgestellt), eine zusätzliche Position mit zwei Berechtigten.
pub fn team14() -> PositionPlanningInput {
    let employees: Vec<PlanEmployee> = (1..=14).map(|n| employee(&format!("e{n:02}"))).collect();
    let mut input = empty_input(catalog(true), employees);
    let all_f = ["f1", "f2", "f3"];
    let all_s = ["s1", "s2", "s3"];
    let cat = |parts: &[&[&'static str]]| -> Vec<&'static str> {
        parts.iter().flat_map(|part| part.iter().copied()).collect()
    };
    permit(&mut input, "e01", &cat(&[&all_s, &["n1", "n2"]]));
    permit(&mut input, "e02", &["n1", "n2"]);
    permit(&mut input, "e03", &cat(&[&all_f, &all_s, &["d1"]]));
    permit(&mut input, "e04", &["f2", "f3", "s2", "s3", "d1"]);
    permit(&mut input, "e05", &cat(&[&all_f, &all_s, &["n1", "n2"]]));
    permit(&mut input, "e06", &cat(&[&all_f, &all_s]));
    permit(&mut input, "e07", &cat(&[&all_f, &all_s]));
    permit(&mut input, "e08", &["a1"]);
    permit(&mut input, "e09", &["f2", "f3", "s2", "s3", "n2"]);
    permit(&mut input, "e10", &cat(&[&all_f, &all_s]));
    permit(&mut input, "e11", &cat(&[&all_f, &all_s, &["d1"]]));
    permit(&mut input, "e12", &["f2", "f3", "s2", "s3", "n2"]);
    permit(&mut input, "e13", &["f2", "f3", "s2", "s3", "n2"]);
    permit(&mut input, "e14", &cat(&[&all_f, &all_s, &["a1"]]));
    input
}

/// 16 Mitarbeiter, alle für alle Positionen berechtigt (reine Fairness).
pub fn uniform16() -> PositionPlanningInput {
    let employees: Vec<PlanEmployee> = (1..=16).map(|n| employee(&format!("e{n:02}"))).collect();
    let mut input = empty_input(catalog(false), employees);
    let ids: Vec<String> = input
        .catalog
        .positions
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    for n in 1..=16 {
        permit(&mut input, &format!("e{n:02}"), &refs);
    }
    input
}

pub fn work(
    position_id: &str,
    code: &str,
    start: i64,
    duration: i64,
    night: bool,
) -> PositionEntryKind {
    PositionEntryKind::Work {
        position_id: Some(position_id.into()),
        code: code.into(),
        start_min: start,
        duration_min: duration,
        night_rules: night,
    }
}

pub fn fixed(employee: &str, date: NaiveDate, kind: PositionEntryKind) -> PositionFixedEntry {
    PositionFixedEntry {
        employee_id: employee.into(),
        date,
        kind,
        auto_from_wish: false,
    }
}

/// `team14` mit Urlaub, Krankheit, festen Diensten (auch Nacht), einem
/// Nachtblock aus dem Vormonat und Wünschen.
pub fn team14_busy() -> PositionPlanningInput {
    let mut input = team14();
    for day in 7..=11 {
        input
            .fixed
            .push(fixed("e03", d(day), PositionEntryKind::Vacation));
    }
    input
        .fixed
        .push(fixed("e05", d(14), PositionEntryKind::Sick));
    input
        .fixed
        .push(fixed("e05", d(15), PositionEntryKind::Sick));
    // Nachtblock aus dem Vormonat (29.–30.11.) → freie Tage am Monatsanfang.
    for day in [29, 30] {
        input.fixed.push(fixed(
            "e01",
            date(2026, 11, day),
            work("n1", "N1", 1320, 480, true),
        ));
    }
    // Feste Dienste im Monat.
    input
        .fixed
        .push(fixed("e02", d(5), work("n1", "N1", 1320, 480, true)));
    input
        .fixed
        .push(fixed("e02", d(6), work("n1", "N1", 1320, 480, true)));
    input
        .fixed
        .push(fixed("e06", d(12), work("f1", "F1", 360, 480, false)));
    input
        .fixed
        .push(fixed("e06", d(13), work("f1", "F1", 360, 480, false)));
    input.wishes = vec![
        Wish {
            id: "w1".into(),
            employee_id: "e07".into(),
            date: d(19),
            priority: WishPriority::Fest,
        },
        Wish {
            id: "w2".into(),
            employee_id: "e10".into(),
            date: d(20),
            priority: WishPriority::Wichtig,
        },
        Wish {
            id: "w3".into(),
            employee_id: "e04".into(),
            date: d(24),
            priority: WishPriority::Normal,
        },
    ];
    input
}

/// Kennzahlen eines Plans (aus der unabhängigen Validierung und der
/// Verteilungsübersicht).
#[derive(Debug, Clone)]
pub struct Metrics {
    pub status: PlanStatus,
    pub open: u32,
    pub errors: u32,
    pub hours_range: f64,
    pub nights_range: f64,
    pub saturdays_range: f64,
    pub sundays_range: f64,
    pub hours_cost: f64,
    pub nights_cost: f64,
    pub saturdays_cost: f64,
    pub sundays_cost: f64,
    pub positions_cost: f64,
    pub ergonomic_cost: f64,
    pub shift_changes: u32,
    pub night_day_changes: u32,
    pub position_changes: u32,
    pub distribution: DistributionReport,
    pub report: PositionPlanReport,
}

pub fn metrics(input: &PositionPlanningInput, plan: &PositionGeneratedPlan) -> Metrics {
    let report = validate_positions(input, &plan.assignments).unwrap();
    let distribution = build_distribution(input, &plan.assignments, &report).unwrap();
    let s = &distribution.summary;
    Metrics {
        status: report.status,
        open: report.summary.open_slots,
        errors: report.summary.errors,
        hours_range: s.hours.range,
        nights_range: s.nights.range,
        saturdays_range: s.saturdays.range,
        sundays_range: s.sundays.range,
        hours_cost: s.costs.hours,
        nights_cost: s.costs.nights,
        saturdays_cost: s.costs.saturdays,
        sundays_cost: s.costs.sundays,
        positions_cost: s.costs.positions,
        ergonomic_cost: s.ergonomic_cost,
        shift_changes: s.events.shift_changes,
        night_day_changes: s.events.night_day_changes,
        position_changes: s.events.position_changes,
        distribution,
        report,
    }
}

/// Stabiler Fingerabdruck (FNV-1a) der Zuweisungen – unabhängig von der
/// Rust-Version.
pub fn fingerprint(plan: &PositionGeneratedPlan) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for a in &plan.assignments {
        for byte in format!("{}|{}|{};", a.employee_id, a.date, a.position_id).bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}
