//! Prüfsumme v1 – EINGEFRORENES MODUL.
//!
//! Dieses Modul beschreibt die Byte-Folge der Entwurfs-Prüfsummen (`fingerprint`)
//! des Standes vor Phase 2 (siehe `docs/architecture/checksum-design.md`,
//! Abschnitt 2). Gespeicherte v1-Werte (`fingerprint_algorithm = 1`) müssen
//! für immer mit genau diesen Bytes nachrechenbar bleiben.
//!
//! **Nicht ändern.** Weder Reihenfolge, Trennzeichen, Textformate noch
//! Abschnittsbuchstaben (`P`, `S`, `O`, `V`, `K`, `S`, `B`, `M`, `H`) dürfen
//! angepasst werden, auch nicht für Fehlerbehebungen (die Befunde P1–P8 sind
//! bekannt und bleiben in v1 bestehen). Änderungen gehören in ein neues Modul
//! `checksum_v2`; dieses Modul wird dafür nicht erweitert. Die Tests in
//! `scheduler/checksum_v1_tests.rs` und `baseline_tests.rs` halten die
//! Referenzwerte fest.
//!
//! Das Modul rechnet nur mit übergebenen Daten (kein SQL). Der Datenzugriff
//! liefert die Zeilen, bereits auf das jeweilige Objekt begrenzt, in der hier
//! genannten Sortierung. Die Sortierung der Abschnitte `P`/`S`/`O` und `B`/`M`
//! ist zusätzlich hier festgelegt (binär, nach Art und Text).

use chrono::NaiveDate;
use sha2::{Digest, Sha256};

/// Kennung des Verfahrens (Wert von `fingerprint_algorithm`).
// Noch nicht gelesen: Die Spalte `fingerprint_algorithm` entsteht erst in Phase 3.
#[allow(dead_code)]
pub const ALGORITHM_VERSION: i64 = 1;

const UNIT_SEPARATOR: u8 = 0x1f;
const RECORD_SEPARATOR: u8 = 0x1e;

fn hex(hasher: Sha256) -> String {
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Art und Text einer Zeile (`P`, `S`, `O`, `B`, `M`) wie in der Datenbank.
pub type KindRow = (String, String);

/// Dienstzeile im Ladefenster: Mitarbeiter, Datum, Schichtart. In der
/// Reihenfolge Mitarbeiter, Datum, Art (binär).
pub type ShiftRow = (String, String, String);

/// Eingaben der Basis-Prüfsumme (alle Modelle).
pub struct BaseInput<'a> {
    pub window_start: NaiveDate,
    pub window_end: NaiveDate,
    /// Dienste im Fenster (Abschnitt 2).
    pub shifts: &'a [ShiftRow],
    /// Zeilen `P` (Positionsbezug), `S` (Schichtdefinition), `O` (Position);
    /// unsortiert erlaubt, wird hier sortiert.
    pub catalog_rows: &'a [KindRow],
    /// Genehmigter Urlaub im Fenster: Mitarbeiter, Datum, gezählt.
    /// Leer: Abschnitt `V` entfällt.
    pub vacation: &'a [(String, NaiveDate, bool)],
    /// Bank-/Versicherungsfeiertage im Fenster, nach Datum. Leer: Abschnitt
    /// `K` entfällt.
    pub bank_holidays: &'a [NaiveDate],
}

fn sorted(rows: &[KindRow]) -> Vec<&KindRow> {
    let mut rows: Vec<&KindRow> = rows.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    rows
}

/// Basis-Prüfsumme (Modell 1; Grundlage der Modelle 2 und 3).
pub fn base(input: &BaseInput) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{}..{}\n", input.window_start, input.window_end));
    for (employee_id, date, label) in input.shifts {
        hasher.update(employee_id.as_bytes());
        hasher.update([UNIT_SEPARATOR]);
        hasher.update(date.as_bytes());
        hasher.update([UNIT_SEPARATOR]);
        hasher.update(label.as_bytes());
        hasher.update([RECORD_SEPARATOR]);
    }
    for (kind, value) in sorted(input.catalog_rows) {
        hasher.update(kind.as_bytes());
        hasher.update(value.as_bytes());
        hasher.update([RECORD_SEPARATOR]);
    }
    if !input.vacation.is_empty() {
        hasher.update(b"V");
        for (employee_id, date, counted) in input.vacation {
            hasher.update(format!("{employee_id}|{date}|{counted}").as_bytes());
            hasher.update([RECORD_SEPARATOR]);
        }
    }
    if !input.bank_holidays.is_empty() {
        hasher.update(b"K");
        for date in input.bank_holidays {
            hasher.update(date.to_string().as_bytes());
            hasher.update([RECORD_SEPARATOR]);
        }
    }
    hex(hasher)
}

/// Modell 3 (Übergang): Basis, höchste Monatsstunden, erlaubte Schichttypen
/// je Mitarbeiter (in der Reihenfolge des Datenzugriffs).
pub fn transitional(
    base: &str,
    max_monthly_hours: f64,
    allowed_kinds: &[(String, Vec<String>)],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(base.as_bytes());
    hasher.update(format!("176h|{max_monthly_hours}").as_bytes());
    hasher.update([RECORD_SEPARATOR]);
    for (employee_id, kinds) in allowed_kinds {
        hasher.update(format!("{employee_id}|{}", kinds.join(",")).as_bytes());
        hasher.update([RECORD_SEPARATOR]);
    }
    hex(hasher)
}

/// Eingaben der Prüfsumme von Modell 2 (Positionen) über der Basis.
pub struct PositionsInput<'a> {
    pub base: &'a str,
    /// Kennung der Sollregel (`POSITION_TARGET_RULE`), vom Aufrufer geliefert.
    pub target_rule: &'a str,
    /// Hash der Planungseinstellungen; `None`, wenn sie dem Standard
    /// entsprechen (Abschnitt `S` entfällt).
    pub settings_hash: Option<&'a str>,
    /// Zeilen `B` (Berechtigungen) und `M` (Mitarbeiter); wird hier sortiert.
    pub rows: &'a [KindRow],
    /// Feiertage im Fenster: Datum, Schlüssel. Leer: Abschnitt `H` entfällt.
    pub holidays: &'a [(NaiveDate, String)],
}

/// Modell 2 (Positionen).
pub fn positions(input: &PositionsInput) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.base.as_bytes());
    hasher.update(input.target_rule.as_bytes());
    hasher.update([RECORD_SEPARATOR]);
    if let Some(settings_hash) = input.settings_hash {
        hasher.update(b"S");
        hasher.update(settings_hash.as_bytes());
        hasher.update([RECORD_SEPARATOR]);
    }
    for (kind, value) in sorted(input.rows) {
        hasher.update(kind.as_bytes());
        hasher.update(value.as_bytes());
        hasher.update([RECORD_SEPARATOR]);
    }
    if !input.holidays.is_empty() {
        hasher.update(b"H");
        for (date, key) in input.holidays {
            hasher.update(format!("{date}|{key}").as_bytes());
            hasher.update([RECORD_SEPARATOR]);
        }
    }
    hex(hasher)
}
