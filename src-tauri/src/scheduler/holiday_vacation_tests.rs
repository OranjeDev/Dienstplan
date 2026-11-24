//! Tests der Feiertagsberechnung und der Urlaubsberechnung (Phase 7 /
//! Schritt 3). Die Feiertagstermine sind amtlichen Kalendern entnommen.

use super::holidays::*;
use super::vacation::*;
use chrono::NaiveDate;

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn dates(state: FederalState, options: &HolidayOptions, year: i32) -> Vec<NaiveDate> {
    holidays_for_year(state, options, year)
        .into_iter()
        .map(|h| h.date)
        .collect()
}

fn calendar(state: FederalState) -> HolidayCalendar {
    HolidayCalendar::new(Some(state), HolidayOptions::default())
}

// ---------------------------------------------------------------------------
// Feiertage
// ---------------------------------------------------------------------------

#[test]
fn easter_dates_match_official_values() {
    for (year, month, day) in [
        (2017, 4, 16),
        (2018, 4, 1),
        (2019, 4, 21),
        (2020, 4, 12),
        (2022, 4, 17),
        (2024, 3, 31),
        (2025, 4, 20),
        (2026, 4, 5),
        (2027, 3, 28),
        (2028, 4, 16),
        (2038, 4, 25),
    ] {
        assert_eq!(easter_sunday(year), d(year, month, day), "Ostern {year}");
    }
}

#[test]
fn bavaria_2026_official_list() {
    let expected = vec![
        d(2026, 1, 1),
        d(2026, 1, 6),
        d(2026, 4, 3),
        d(2026, 4, 6),
        d(2026, 5, 1),
        d(2026, 5, 14),
        d(2026, 5, 25),
        d(2026, 6, 4),
        d(2026, 10, 3),
        d(2026, 11, 1),
        d(2026, 12, 25),
        d(2026, 12, 26),
    ];
    assert_eq!(
        dates(FederalState::BY, &HolidayOptions::default(), 2026),
        expected
    );
}

#[test]
fn number_of_statutory_holidays_per_state_2026() {
    // Amtliche Anzahl ohne regionale Zusätze (Brandenburg inkl. Oster- und Pfingstsonntag).
    let expected = [
        (FederalState::BW, 12),
        (FederalState::BY, 12),
        (FederalState::BE, 10),
        (FederalState::BB, 12),
        (FederalState::HB, 10),
        (FederalState::HH, 10),
        (FederalState::HE, 10),
        (FederalState::MV, 11),
        (FederalState::NI, 10),
        (FederalState::NW, 11),
        (FederalState::RP, 11),
        (FederalState::SL, 12),
        (FederalState::SN, 11),
        (FederalState::ST, 11),
        (FederalState::SH, 10),
        (FederalState::TH, 11),
    ];
    for (state, count) in expected {
        assert_eq!(
            dates(state, &HolidayOptions::default(), 2026).len(),
            count,
            "{}",
            state.name()
        );
    }
}

#[test]
fn movable_holidays_2027() {
    let nw = dates(FederalState::NW, &HolidayOptions::default(), 2027);
    for date in [
        d(2027, 3, 26),
        d(2027, 3, 29),
        d(2027, 5, 6),
        d(2027, 5, 17),
        d(2027, 5, 27),
        d(2027, 11, 1),
    ] {
        assert!(nw.contains(&date), "{date}");
    }
    let bb = dates(FederalState::BB, &HolidayOptions::default(), 2027);
    assert!(bb.contains(&d(2027, 3, 28)) && bb.contains(&d(2027, 5, 16)));
}

#[test]
fn repentance_day_is_the_wednesday_before_november_23() {
    let sn = |year| {
        holidays_for_year(FederalState::SN, &HolidayOptions::default(), year)
            .into_iter()
            .find(|h| h.key == "repentance-day")
            .unwrap()
            .date
    };
    assert_eq!(sn(2025), d(2025, 11, 19));
    assert_eq!(sn(2026), d(2026, 11, 18));
    assert_eq!(sn(2027), d(2027, 11, 17));
    assert_eq!(sn(2029), d(2029, 11, 21)); // 22.11. ist ein Donnerstag
    assert!(!dates(FederalState::BY, &HolidayOptions::default(), 2026).contains(&d(2026, 11, 18)));
}

#[test]
fn state_rules_with_introduction_years() {
    let has = |state, year, date: NaiveDate| {
        dates(state, &HolidayOptions::default(), year).contains(&date)
    };
    // Frauentag: Berlin ab 2019, Mecklenburg-Vorpommern ab 2023.
    assert!(!has(FederalState::BE, 2018, d(2018, 3, 8)));
    assert!(has(FederalState::BE, 2019, d(2019, 3, 8)));
    assert!(!has(FederalState::MV, 2022, d(2022, 3, 8)));
    assert!(has(FederalState::MV, 2023, d(2023, 3, 8)));
    // Weltkindertag: Thüringen ab 2019.
    assert!(!has(FederalState::TH, 2018, d(2018, 9, 20)));
    assert!(has(FederalState::TH, 2019, d(2019, 9, 20)));
    // Reformationstag: Norden ab 2018, einmalig 2017 bundesweit.
    assert!(
        has(FederalState::HH, 2017, d(2017, 10, 31)),
        "2017 bundesweit"
    );
    assert!(
        has(FederalState::BY, 2017, d(2017, 10, 31)),
        "2017 bundesweit"
    );
    assert!(!has(FederalState::BY, 2018, d(2018, 10, 31)));
    assert!(has(FederalState::HH, 2018, d(2018, 10, 31)));
    assert!(has(FederalState::NI, 2019, d(2019, 10, 31)));
    assert!(has(FederalState::SN, 2026, d(2026, 10, 31)));
    // Mariä Himmelfahrt nur im Saarland gesetzlich.
    assert!(has(FederalState::SL, 2026, d(2026, 8, 15)));
    assert!(!has(FederalState::BY, 2026, d(2026, 8, 15)));
}

#[test]
fn regional_holidays_are_opt_in_and_state_bound() {
    let all = HolidayOptions {
        augsburg_peace_festival: true,
        bavaria_assumption: true,
        corpus_christi_regional: true,
    };
    let by = holidays_for_year(FederalState::BY, &all, 2026);
    assert_eq!(by.len(), 14);
    assert!(by.iter().filter(|h| h.regional).count() == 2);
    assert!(by
        .iter()
        .any(|h| h.key == "augsburg-peace-festival" && h.date == d(2026, 8, 8)));
    assert!(by
        .iter()
        .any(|h| h.key == "assumption-bavaria" && h.date == d(2026, 8, 15)));
    // Sachsen: Fronleichnam nur mit Schalter.
    assert_eq!(holidays_for_year(FederalState::SN, &all, 2026).len(), 12);
    assert_eq!(
        dates(FederalState::SN, &HolidayOptions::default(), 2026).len(),
        11
    );
    // Schalter wirken nicht in anderen Ländern.
    assert_eq!(dates(FederalState::NW, &all, 2026).len(), 11);
    assert_eq!(dates(FederalState::HH, &all, 2026).len(), 10);
}

#[test]
fn weekend_holidays_remain_holidays() {
    let nw = calendar(FederalState::NW);
    // 3.10.2026 ist ein Samstag, 1.11.2026 ein Sonntag.
    assert_eq!(
        nw.on(d(2026, 10, 3)).unwrap().name,
        "Tag der Deutschen Einheit"
    );
    assert_eq!(nw.on(d(2026, 11, 1)).unwrap().name, "Allerheiligen");
    assert!(nw.on(d(2026, 11, 2)).is_none());
}

#[test]
fn without_a_state_there_are_no_holidays() {
    let none = HolidayCalendar::default();
    assert!(none.between(d(2026, 1, 1), d(2026, 12, 31)).is_empty());
    assert!(!none.is_holiday(d(2026, 12, 25)));
}

#[test]
fn calendar_spans_years_and_ignores_unsupported_years() {
    let nw = calendar(FederalState::NW);
    let list = nw.between(d(2026, 12, 24), d(2027, 1, 2));
    let names: Vec<(NaiveDate, &str)> = list.iter().map(|h| (h.date, h.name.as_str())).collect();
    assert_eq!(
        names,
        vec![
            (d(2026, 12, 25), "1. Weihnachtstag"),
            (d(2026, 12, 26), "2. Weihnachtstag"),
            (d(2027, 1, 1), "Neujahr"),
        ]
    );
    assert!(nw.between(d(2010, 1, 1), d(2010, 12, 31)).is_empty());
    assert!(HolidayCalendar::default().on(d(2026, 1, 1)).is_none());
    assert_eq!(FederalState::from_code(" by "), Some(FederalState::BY));
    assert_eq!(FederalState::from_code("XX"), None);
}

// ---------------------------------------------------------------------------
// Urlaubsberechnung
// ---------------------------------------------------------------------------

fn count(start: NaiveDate, end: NaiveDate, week: WorkWeek, cal: &HolidayCalendar) -> u32 {
    calculate(start, end, week, cal).unwrap().counted
}

fn no_holidays() -> HolidayCalendar {
    HolidayCalendar::default()
}

const TUE_TO_SUN: WorkWeek = WorkWeek(0b111_1110);
const WED_TO_SUN: WorkWeek = WorkWeek(0b111_1100);

#[test]
fn five_day_week_counts_only_monday_to_friday() {
    // 7.12.2026 (Mo) – 13.12.2026 (So)
    let c = calculate(
        d(2026, 12, 7),
        d(2026, 12, 13),
        WorkWeek::MONDAY_TO_FRIDAY,
        &no_holidays(),
    )
    .unwrap();
    assert_eq!((c.counted, c.calendar_days), (5, 7));
    assert!(c.days[5].explanation.contains("Samstag") && !c.days[5].counted);
    assert_eq!(c.days[6].reason, DayReason::NotWorkday);
}

#[test]
fn six_day_week_counts_saturday_but_not_sunday() {
    let c = calculate(
        d(2026, 12, 7),
        d(2026, 12, 13),
        WorkWeek::MONDAY_TO_SATURDAY,
        &no_holidays(),
    )
    .unwrap();
    assert_eq!(c.counted, 6);
    assert!(c.days[5].counted, "Samstag ist regulärer Arbeitstag");
    assert!(!c.days[6].counted);
}

#[test]
fn individual_work_days_follow_the_contract_not_the_calendar() {
    // Di–So, Montag frei.
    let c = calculate(d(2026, 12, 7), d(2026, 12, 13), TUE_TO_SUN, &no_holidays()).unwrap();
    assert_eq!(c.counted, 6);
    assert_eq!(c.days[0].reason, DayReason::NotWorkday);
    assert!(c.days[6].counted, "Sonntag ist hier ein Arbeitstag");
    // Einzelne Tage: Mo, Mi, Fr.
    let odd = WorkWeek(0b001_0101);
    assert_eq!(
        count(d(2026, 12, 7), d(2026, 12, 13), odd, &no_holidays()),
        3
    );
    assert_eq!(odd.days_per_week(), 3);
    assert_eq!(odd.label(), "Mo, Mi, Fr");
    assert_eq!(WorkWeek::MONDAY_TO_FRIDAY.label(), "Mo–Fr");
    assert_eq!(TUE_TO_SUN.label(), "Di–So");
}

#[test]
fn sunday_counts_only_if_it_is_a_contract_day() {
    let wed_sun = count(d(2026, 12, 9), d(2026, 12, 13), WED_TO_SUN, &no_holidays());
    assert_eq!(wed_sun, 5, "Mi–So");
    assert_eq!(
        count(
            d(2026, 12, 13),
            d(2026, 12, 13),
            WorkWeek::MONDAY_TO_SATURDAY,
            &no_holidays()
        ),
        0
    );
}

#[test]
fn holiday_on_a_regular_workday_is_not_deducted() {
    // 25.12.2026 (Freitag) in NRW.
    let nw = calendar(FederalState::NW);
    let c = calculate(
        d(2026, 12, 21),
        d(2026, 12, 25),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw,
    )
    .unwrap();
    assert_eq!(c.counted, 4);
    assert_eq!(
        c.days[4].reason,
        DayReason::HolidayOnWorkday {
            name: "1. Weihnachtstag".into()
        }
    );
    // Ohne Feiertagskalender (Bundesland nicht gesetzt) zählt der Tag.
    assert_eq!(
        count(
            d(2026, 12, 21),
            d(2026, 12, 25),
            WorkWeek::MONDAY_TO_FRIDAY,
            &no_holidays()
        ),
        5
    );
}

#[test]
fn holiday_on_a_free_day_is_not_deducted_either() {
    // 30.10. (Fr) – 2.11.2026 (Mo); 1.11. ist Sonntag und Feiertag in NRW.
    let nw = calendar(FederalState::NW);
    let c = calculate(
        d(2026, 10, 30),
        d(2026, 11, 2),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw,
    )
    .unwrap();
    assert_eq!(c.counted, 2);
    assert_eq!(
        c.days[2].reason,
        DayReason::HolidayOnFreeDay {
            name: "Allerheiligen".into()
        }
    );
    assert!(c.days[2].explanation.contains("arbeitsfreien"));
}

#[test]
fn holiday_on_saturday_depends_on_the_contract() {
    // 3.10.2026 (Samstag, Tag der Deutschen Einheit).
    let nw = calendar(FederalState::NW);
    let five = calculate(
        d(2026, 10, 3),
        d(2026, 10, 3),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw,
    )
    .unwrap();
    assert_eq!(
        five.days[0].reason,
        DayReason::HolidayOnFreeDay {
            name: "Tag der Deutschen Einheit".into()
        }
    );
    let six = calculate(
        d(2026, 10, 3),
        d(2026, 10, 3),
        WorkWeek::MONDAY_TO_SATURDAY,
        &nw,
    )
    .unwrap();
    assert_eq!(
        six.days[0].reason,
        DayReason::HolidayOnWorkday {
            name: "Tag der Deutschen Einheit".into()
        }
    );
    assert_eq!((five.counted, six.counted), (0, 0), "nie ein Urlaubstag");
}

#[test]
fn holiday_on_sunday_is_not_deducted_even_for_sunday_workers() {
    let nw = calendar(FederalState::NW);
    let c = calculate(d(2026, 11, 1), d(2026, 11, 1), WED_TO_SUN, &nw).unwrap();
    assert_eq!(c.counted, 0);
    assert!(matches!(
        c.days[0].reason,
        DayReason::HolidayOnWorkday { .. }
    ));
}

#[test]
fn vacation_across_the_year_end() {
    // 28.12.2026 (Mo) – 8.1.2027 (Fr), NRW: Neujahr (Fr) zählt nicht.
    let nw = calendar(FederalState::NW);
    let c = calculate(
        d(2026, 12, 28),
        d(2027, 1, 8),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw,
    )
    .unwrap();
    assert_eq!(c.counted, 9);
    assert_eq!((c.counted_in_year(2026), c.counted_in_year(2027)), (4, 5));
    assert_eq!(c.calendar_days, 12);
}

#[test]
fn vacation_across_a_month_boundary() {
    // 30.11. (Mo) – 4.12.2026 (Fr).
    let c = calculate(
        d(2026, 11, 30),
        d(2026, 12, 4),
        WorkWeek::MONDAY_TO_FRIDAY,
        &no_holidays(),
    )
    .unwrap();
    assert_eq!(c.counted, 5);
    let in_december = c
        .days
        .iter()
        .filter(|x| x.counted && x.date.format("%m").to_string() == "12")
        .count();
    assert_eq!(in_december, 4);
}

#[test]
fn invalid_requests_are_rejected_without_guessing() {
    let nw = calendar(FederalState::NW);
    assert!(calculate(
        d(2026, 12, 8),
        d(2026, 12, 7),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw
    )
    .unwrap_err()
    .contains("Enddatum"));
    assert!(
        calculate(d(2026, 12, 7), d(2026, 12, 8), WorkWeek::UNSET, &nw)
            .unwrap_err()
            .contains("nicht festgelegt")
    );
    assert!(calculate(
        d(2026, 1, 1),
        d(2027, 6, 1),
        WorkWeek::MONDAY_TO_FRIDAY,
        &nw
    )
    .unwrap_err()
    .contains("höchstens"));
    assert!(!WorkWeek::UNSET.is_set());
    assert_eq!(WorkWeek::UNSET.label(), "nicht festgelegt");
}

// ---------------------------------------------------------------------------
// Urlaubskonto, mehrere Zeiträume, Überschneidungen
// ---------------------------------------------------------------------------

fn entry(
    id: &str,
    employee: &str,
    start: NaiveDate,
    end: NaiveDate,
    status: VacationStatus,
) -> VacationEntry {
    VacationEntry {
        id: id.into(),
        employee_id: employee.into(),
        start,
        end,
        status,
        note: String::new(),
    }
}

fn with_calc(
    e: VacationEntry,
    week: WorkWeek,
    cal: &HolidayCalendar,
) -> (VacationEntry, VacationCalculation) {
    let calculation = calculate(e.start, e.end, week, cal).unwrap();
    (e, calculation)
}

#[test]
fn balance_with_carry_over_and_multiple_periods() {
    let nw = calendar(FederalState::NW);
    let week = WorkWeek::MONDAY_TO_FRIDAY;
    let entries = vec![
        // genommen (vor „heute“ = 15.9.): 5 Tage
        with_calc(
            entry(
                "a",
                "e1",
                d(2026, 7, 6),
                d(2026, 7, 10),
                VacationStatus::Approved,
            ),
            week,
            &nw,
        ),
        // genehmigt, zukünftig: Weihnachten 21.–31.12.: 4 + 4 (25. Feiertag) = Mo–Do 21–24 = 4, 28–31 = 4
        with_calc(
            entry(
                "b",
                "e1",
                d(2026, 12, 21),
                d(2026, 12, 31),
                VacationStatus::Approved,
            ),
            week,
            &nw,
        ),
        // vorgemerkt: 5 Tage
        with_calc(
            entry(
                "c",
                "e1",
                d(2026, 10, 12),
                d(2026, 10, 16),
                VacationStatus::Planned,
            ),
            week,
            &nw,
        ),
        // storniert: zählt nicht
        with_calc(
            entry(
                "d",
                "e1",
                d(2026, 3, 2),
                d(2026, 3, 6),
                VacationStatus::Cancelled,
            ),
            week,
            &nw,
        ),
    ];
    let b = balance(2026, Some(30.0), Some(4.0), d(2026, 9, 15), &entries);
    assert_eq!((b.taken, b.approved_upcoming, b.planned), (5, 8, 5));
    assert_eq!(b.remaining, Some(30.0 + 4.0 - 5.0 - 8.0));
    assert_eq!((b.entitlement, b.carry_over), (Some(30.0), Some(4.0)));
}

#[test]
fn balance_without_entitlement_has_no_remaining_value() {
    let b = balance(2026, None, None, d(2026, 1, 1), &[]);
    assert_eq!(
        (b.taken, b.approved_upcoming, b.planned, b.remaining),
        (0, 0, 0, None)
    );
    // Übertrag ohne Anspruch ändert daran nichts, ohne Übertrag zählt 0.
    let only = balance(2026, Some(25.0), None, d(2026, 1, 1), &[]);
    assert_eq!(only.remaining, Some(25.0));
}

#[test]
fn year_end_vacation_is_split_between_the_years() {
    let nw = calendar(FederalState::NW);
    let week = WorkWeek::MONDAY_TO_FRIDAY;
    let entries = vec![with_calc(
        entry(
            "x",
            "e1",
            d(2026, 12, 28),
            d(2027, 1, 8),
            VacationStatus::Approved,
        ),
        week,
        &nw,
    )];
    let y2026 = balance(2026, Some(30.0), None, d(2026, 6, 1), &entries);
    let y2027 = balance(2027, Some(30.0), Some(21.0), d(2026, 6, 1), &entries);
    assert_eq!(y2026.approved_upcoming, 4);
    assert_eq!(y2027.approved_upcoming, 5);
    assert_eq!(y2027.remaining, Some(30.0 + 21.0 - 5.0));
}

#[test]
fn overlapping_entries_are_detected_per_employee() {
    let a = entry(
        "a",
        "e1",
        d(2026, 8, 3),
        d(2026, 8, 14),
        VacationStatus::Approved,
    );
    let b = entry(
        "b",
        "e1",
        d(2026, 8, 14),
        d(2026, 8, 21),
        VacationStatus::Planned,
    ); // berührt am 14.
    let c = entry(
        "c",
        "e1",
        d(2026, 8, 24),
        d(2026, 8, 28),
        VacationStatus::Approved,
    ); // frei
    let other = entry(
        "o",
        "e2",
        d(2026, 8, 3),
        d(2026, 8, 14),
        VacationStatus::Approved,
    );
    let cancelled = entry(
        "x",
        "e1",
        d(2026, 8, 5),
        d(2026, 8, 6),
        VacationStatus::Cancelled,
    );
    let pairs = overlapping_pairs(&[a, b, c, other, cancelled]);
    assert_eq!(pairs, vec![("a".to_string(), "b".to_string())]);
}

#[test]
fn status_round_trips_through_the_database_values() {
    for status in [
        VacationStatus::Planned,
        VacationStatus::Approved,
        VacationStatus::Cancelled,
    ] {
        assert_eq!(VacationStatus::from_db(status.as_db()), Some(status));
    }
    assert_eq!(VacationStatus::from_db("offen"), None);
}
