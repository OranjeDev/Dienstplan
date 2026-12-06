# Phase 2 – Fundament: Arbeitsbericht

**Beginn:** 06.12.2026
**Branch:** `backup/phase1-approved`, Ausgangsstand `1a2405b`
**Status:** in Arbeit. Schritte 1 bis 3 von 7 erledigt und lokal committet, nicht gepusht: Vergleichstests mit `7fa24f8`, Aufteilung und Dokumentation mit dem folgenden Commit `refactor: split bank holiday rules from data access`.

## Freigabe

Der Projektverantwortliche hat Phase 2 am 06.12.2026 ausdrücklich freigegeben. K-1 und K-2 gelten durch seine Entscheidung als erledigt, K-3 ist abgeschlossen.

Der technische Stand von K-1 und K-2 hat sich dadurch nicht geändert: Eine Sicherungskopie außerhalb dieses PCs gibt es noch nicht (das NAS ist geplant), die Passphrase liegt nach Angabe nur im Gedächtnis und es gibt keine Vertretung.

## Schritte

| Nr. | Inhalt | Stand |
|---|---|---|
| 1 | Voraussetzungen und Ausgangsmessung | erledigt |
| 2 | Vergleichstests am unveränderten Code | erledigt |
| 3 | `bank_holidays` in Regeln und Datenzugriff teilen | erledigt |
| 4 | Verflechtungen zwischen `repository`, `release`, `vacation_repository`, `settings_repository` auflösen (K4), Datenzugriff hinter Schnittstellen | offen |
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

## Unverändert

Datenbankschema und Migrationen, Oberfläche (`src/`), Konfiguration, CI, Release-Skripte, Update-Funktion. Original- und Entwicklungsdatenbank haben dieselbe SHA-256 wie vor Phase 2. Keine Änderung an Servern, Netz oder RoadPilot.
