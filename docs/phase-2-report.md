# Phase 2 – Fundament: Arbeitsbericht

**Beginn:** 06.12.2026
**Branch:** `backup/phase1-approved`, Ausgangsstand `1a2405b`
**Status:** in Arbeit. Schritte 1 bis 4 von 7 erledigt. Schritt 4 ist nicht committet. Schritte 1 bis 3 sind lokal committet, nicht gepusht: Vergleichstests mit `7fa24f8`, Aufteilung und Dokumentation mit `b74b59d`.

## Freigabe

Der Projektverantwortliche hat Phase 2 am 06.12.2026 ausdrücklich freigegeben. K-1 und K-2 gelten durch seine Entscheidung als erledigt, K-3 ist abgeschlossen.

Der technische Stand von K-1 und K-2 hat sich dadurch nicht geändert: Eine Sicherungskopie außerhalb dieses PCs gibt es noch nicht (das NAS ist geplant), die Passphrase liegt nach Angabe nur im Gedächtnis und es gibt keine Vertretung.

## Schritte

| Nr. | Inhalt | Stand |
|---|---|---|
| 1 | Voraussetzungen und Ausgangsmessung | erledigt |
| 2 | Vergleichstests am unveränderten Code | erledigt |
| 3 | `bank_holidays` in Regeln und Datenzugriff teilen | erledigt |
| 4 | Verflechtungen zwischen `repository`, `release`, `vacation_repository`, `settings_repository` auflösen (K4), Datenzugriff hinter Schnittstellen | erledigt |
| 5 | Fachlogik in `domain`, Test gegen SQL- und Tauri-Bezüge | offen |
| 6 | Prüfsumme v1 als eingefrorenes Modul, Vergleichstests zur D4-Funktion und zum v1-Kodierer mit Objekteingrenzung | offen |
| 7 | Abschlussprüfung und Bericht | offen |

## Schritt 1: Ausgangsmessung (Code unverändert)

| Prüfung | Ergebnis |
|---|---|
| Rust (`cargo test --locked --offline`) | 442 bestanden, 0 Fehler, 8 ausgelassen |
| Oberfläche (`npm run test:ui`) | 98 von 98 |
| Release (`npm run test:release`) | 10 von 10 |
| Referenztests mit Datenbankkopie | 12 von 12, Januar-Entwurf gültig |
| Tests mit Echtdaten, auf einer Kopie | 2 bestanden, 1 Fehler |

Der eine Fehler bestand schon vor Phase 2: `migration_of_a_real_copy_keeps_everything` erwartet, dass einige Tabellen leer sind. Der Bestand hat inzwischen vier Einstellungszeilen. Alle acht verglichenen Tabellen sind identisch. Der Test wurde nicht geändert.

## Schritt 2: Vergleichstests

Neu: [baseline_tests.rs](../src-tauri/src/scheduler/baseline_tests.rs) mit 8 Tests, dazu eine Modulzeile in `scheduler/mod.rs`. Die Sollwerte wurden mit dem unveränderten Programmcode berechnet. Nur erfundene Daten.

| Test | Abgedeckt |
|---|---|
| v1-Vergleichswerte | die drei Werte aus [reference-tests](architecture/reference-tests/) (Abnahmekriterium) |
| Prüfsummen | Basis, Positionsmodell, Übergangsmodell |
| Einstellungen | Prüfsumme für Standard- und geänderte Werte |
| Monatsansicht und Urlaub | Monatsansicht, Urlaubsübersicht, genehmigte Tage |
| Positionsgenerator | Plan bei festem Startwert, Prüfbericht, Freigabeprüfung |
| Übergangsgenerator | Plan bei festem Startwert, Prüfbericht |
| Freigabe | Prüfung, Freigabepositionen, `content_hash`, Prüfsumme |
| Gespeicherter Entwurf | Lesen, Prüfen, Übernehmen, entstandene Dienste |

Ergebnis: stabil über getrennte Testläufe; danach 450 bestanden (442 + 8).

Weicht ein Wert ab, schreibt `BASELINE_DUMP=<Ordner>` die verglichenen Inhalte als JSON.

Grenzen:

- `generate_draft` und `generate_position_draft` brechen auch nach Zeit ab. Ihr Speicherweg hat deshalb keinen festen Sollwert; ihn prüfen nur die vorhandenen Verhaltenstests. Die Vergleichstests rufen die Generatoren iterationsbegrenzt auf.
- Die Wiederholbarkeit ist nur auf diesem Rechner belegt.
- Die Vergleichstests zur D4-Funktion folgen in Schritt 6, weil es die Funktion noch nicht gibt.

## Schritt 3: `bank_holidays` geteilt

| Datei | Inhalt |
|---|---|
| `bank_holiday_rules.rs` (neu) | Typen, `rule_date`, `normalize`, `effective_days`; ohne SQL und Tauri |
| `bank_holidays.rs` | nur noch Laden und Speichern; Funktionsnamen unverändert |
| `bank_holiday_commands.rs` (neu) | die beiden Tauri-Kommandos |
| `vacation.rs`, `vacation_repository.rs` | Typ `SpecialDay` in das reine Modul verschoben und von dort weitergereicht |
| `model.rs`, `position_validate.rs` | beziehen die Regeln aus `bank_holiday_rules` |
| `lib.rs` | neuer Pfad der beiden Kommandos; Kommandonamen unverändert |

Prüfungen nach dem Umbau:

| Prüfung | Ergebnis |
|---|---|
| Rust | 450 bestanden, 0 Fehler, 8 ausgelassen; vorhandene Tests unverändert |
| Vergleichstests | alle Sollwerte unverändert |
| Echtdaten auf einer Kopie | wie vorher (2 bestanden, 1 bekannter Fehler); Kennzahlen gleich |
| Referenztests, Oberfläche, Release | 12, 98, 10 bestanden |
| `cargo fmt --check`, Entwicklungsbuild, Frontend-Build | erfolgreich |

Nicht geprüft: Die Anwendung wurde nicht gestartet. Der Durchgang mit einer Datenbankkopie gehört zu Schritt 7.

## Schritt 4: Verflechtungen aufgelöst

### Vorher

| Abhängigkeit | Grund |
|---|---|
| `repository` ↔ `release` | Entwürfe fragen die Freigabesperre ab, die Freigabe nutzt die Entwürfe |
| `vacation_repository` ↔ `release` | Urlaub prüft die Sperre, die Freigabeprüfung liest den Urlaub |
| `repository` ↔ `settings_repository` | Planung liest Einstellungen, Einstellungsübersicht lädt Mitarbeiter aus `repository` |

Außerdem standen Prüfregeln, Meldungen und Berechnungen zwischen den SQL-Abfragen.

### Auflösung

Zwei Basismodule, die keines der vier Module verwenden:

- `release_lock.rs`: Freigaben lesen und Sperre prüfen
- `employee_repository.rs`: Mitarbeiter für die Planung laden

Vier Regelmodule ohne SQL und Tauri:

- `draft_rules.rs`: Entwurfsbericht, Übernahmebedingungen, Vorrang des genehmigten Urlaubs
- `release_rules.rs`: Einstufung der Befunde, `content_hash`, Vergleich mit dem freigegebenen Stand
- `vacation_overview.rs`: Jahresübersicht, Überschneidungen und Konflikte, Tage für die Planung
- `settings_overview.rs`: Übersicht der Einstellungsseite

Verbleibende Richtungen zwischen diesen Modulen, alle einseitig (daneben wie bisher Katalog und Bankfeiertage): `release` → `repository`, `release_lock`, `vacation_repository`; `repository` → `release_lock`, `employee_repository`, `settings_repository`, `vacation_repository`; `vacation_repository` → `release_lock`; `settings_repository` → `employee_repository`, `vacation_repository`.

Geändert wurden außerdem `repository.rs`, `release.rs`, `vacation_repository.rs`, `settings_repository.rs`, `scheduler/mod.rs` und `database.rs` (Sperrprüfung jetzt aus `release_lock`). Bisherige Namen werden weitergereicht; kein vorhandener Test wurde geändert.

### Neue Tests

[separation_tests.rs](../src-tauri/src/scheduler/separation_tests.rs), 7 Tests: keine SQL- oder Tauri-Bezüge in den Regelmodulen, keine Zyklen im Datenzugriff, die aufgelösten Abhängigkeiten bleiben aufgelöst, herausgelöste Regeln ohne Datenbank.

### Prüfungen

| Prüfung | Ergebnis |
|---|---|
| Rust | 457 bestanden (450 + 7), 0 Fehler, 8 ausgelassen |
| 8 Vergleichstests | unveränderte Sollwerte |
| Meldungstexte und SQL, alt gegen neu | gleich; ein Platzhaltername in einer Meldung umbenannt, Ausgabe gleich |
| Echtdaten auf einer Kopie | wie vor Phase 2 (2 bestanden, 1 bekannter Fehler), Kennzahlen gleich |
| Referenztests mit Datenbankkopie | 12 von 12 |
| Oberfläche, Release | 98 und 10 bestanden |
| `cargo fmt --check`, Entwicklungsbuild ohne Warnung, Frontend-Build | erfolgreich |

### Grenzen

- Es wurden keine Rust-Traits eingeführt. Die „Schnittstelle“ ist hier: Der Datenzugriff lädt, die Regeln erhalten fertige Daten. Austauschbare Datenzugriffe entstehen erst mit PostgreSQL in Phase 3.
- `repository.rs` bleibt groß. Ablaufsteuerung innerhalb von Transaktionen (Erzeugen, Bearbeiten, Übernehmen, Freigeben) und ihre Vorbedingungen blieben dort, damit sich die Reihenfolge der Datenbankzugriffe nicht ändert. Die Prüfsumme folgt in Schritt 6.
- `sickness.rs`, `catalog_repository.rs` und `database.rs` mischen weiterhin Regeln und SQL; sie gehörten nicht zu diesem Schritt.
- Die Anwendung wurde nicht gestartet.

## Unverändert

Datenbankschema und Migrationen, Oberfläche (`src/`), Konfiguration, CI, Release-Skripte, Update-Funktion. Original- und Entwicklungsdatenbank haben dieselbe SHA-256 wie vor Phase 2. Keine Änderung an Servern, Netz oder RoadPilot.
