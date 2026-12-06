# Phase 2 – Fundament: Arbeitsbericht

**Beginn:** 06.12.2026
**Branch:** `backup/phase1-approved`, Ausgangsstand `1a2405b`
**Status:** **Phase 2 abgeschlossen** (07.12.2026), siehe „Abschluss von Phase 2“. Alle sieben Schritte sind erledigt und committet; der Stand wird mit dem Abschluss-Push auf `origin/backup/phase1-approved` gesichert. Offene Punkte gehören zu Phase 3 oder zur Freigabe für den Produktivbetrieb.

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
| 5 | Fachlogik in `domain`, Test gegen SQL- und Tauri-Bezüge | erledigt |
| 6 | Prüfsumme v1 als eingefrorenes Modul, committet mit `115059a`. D4-Vergleichstests sind Phase 3 | erledigt |
| 7 | Abschlussprüfung und Bericht | erledigt (Folgedurchgang, Teststabilisierung `2489ef7`, Abschluss) |

## Abschluss von Phase 2

**Ergebnis: Phase 2 ist abgeschlossen** (Stand 07.12.2026). Verbleibende Punkte sind ausdrücklich Phase 3 oder der Freigabe für den Produktivbetrieb zugeordnet. Das ist **keine** Freigabe für Phase 3 und **keine** Freigabe für den Produktivbetrieb.

### 1. Was wurde in Phase 2 implementiert?

| Schritt | Ergebnis | Commit |
|---|---|---|
| 1 | Ausgangsmessung (Code unverändert) | – |
| 2 | 8 Vergleichstests am unveränderten Code (`baseline_tests.rs`) | `7fa24f8` |
| 3 | `bank_holidays` in Regeln (`domain`) und Datenzugriff geteilt | `b74b59d` |
| 4 | Verflechtungen aufgelöst (`release_lock.rs`, `employee_repository.rs`, vier Regelmodule), 7 Tests | `f08dd85` |
| 5 | 26 Fachlogik-Module in `domain`, 2 Grenztests | `790b10e` |
| 6 | Prüfsumme v1 als eingefrorenes Modul `domain/checksum_v1.rs`, 10 Tests | `115059a` |
| 7 | Abschlussprüfung, Datenprüfung mit Kopie, Betriebsprüfung, Stabilisierung der Tests | `2489ef7`, Dokumentation siehe unten |

Das Verhalten der Anwendung ist unverändert. SQL-Texte, Migrationen, Schema, Abhängigkeiten, CI und Oberfläche wurden gegenüber dem Stand `1a2405b` nicht geändert (Textvergleich der SQL-Zeilen; in `src/` nur ein Kommentar).

### 2. Was wurde tatsächlich getestet?

Stand `2489ef7`, Entwicklungsbuild:

| Prüfung | Ergebnis |
|---|---|
| Rust, volle Suite, 8 Threads | 469 bestanden, 0 Fehler, 8 ausgelassen (140 s) |
| Rust, volle Suite, 4 Threads | 469 bestanden, 0 Fehler, 8 ausgelassen (213 s) |
| Die vier zuvor lastabhängigen Tests unter 24 Rechenprozessen | 6 von 6 Läufen bestanden (zuvor etwa jeder zweite Lauf mit Fehler) |
| Vergleichs- und Prüfsummentests (`baseline_tests`, `checksum_v1`) | 18 von 18 |
| Oberfläche | 98 von 98 |
| Release | 10 von 10 |
| Referenztests (Node) mit Datenbankkopie | 12 von 12 (ohne Kopie 11, 1 übersprungen) |
| `cargo fmt --check`, Entwicklungsbuild ohne Warnung, Frontend-Build | erfolgreich |
| Echtdaten auf einer Kopie (Debug-Konfiguration) | `real_data_comparison` und `real_data_free_days` bestanden; `migration_of_a_real_copy_keeps_everything` mit dem bekannten Fehler (siehe 4) |

Bei 2 Threads bestand die volle Suite schon vor der Korrektur (469 von 469, 370 s). Nicht erneut gemessen wurde die Suite nach der Korrektur bei 2 Threads und in der Release-Konfiguration.

### 3. Was ist technisch abgeschlossen?

- Schritte 1–6 im Code, committet und getestet; der Gesamtbestand ist 469 Tests (442 vor Phase 2).
- Die v1-Referenzwerte sind unverändert. Quellen: `baseline_tests.rs` (sechs Werte), `checksum_v1_tests.rs` (Werte eines zweiten Bestands, mit dem Code vor dem Umbau erzeugt) und die Referenztests.
- **Teststabilität** (Diagnose und Korrektur): Die Generatorsuche bricht nach `time_budget_ms` (Standard 10 s) ab, geprüft alle 500 Iterationen. Unter Last entstanden dadurch andere Pläne (nachgewiesen für `fifteen_plannable_employees_fill_december_completely` und `generation_is_deterministic_for_same_seed`, mit einer Diagnoseausgabe in einer Wegwerfkopie). Korrigiert wurde **nur die Testkonfiguration** (Commit `2489ef7`): In `scheduler/tests.rs` (`input()`) und im Test `baseline_profile_reproduces_the_previous_results_exactly` ist das Zeitlimit jetzt 600 000 ms statt 10 000 beziehungsweise 60 000 ms; derselbe Weg wie schon in `baseline_tests.rs`. Assertions, Seeds und Iterationszahlen sind unverändert. Der Generator selbst, sein Zeitlimit und alle Regeln blieben unverändert.
- Datenprüfung (06./07.12.2026): Original- und Entwicklungsdatenbank wurden nur als Datei gelesen (SHA-256 beider `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c`, gleich dem Referenzwert; Änderungsstand 02.12.2026 04:44:45). Die Tests liefen auf einer Kopie im Scratchpad. Die Phase-0-Kopie hat einen anderen Hash, stimmt aber mit ihrer eigenen Prüfsummendatei überein; die Gleichheit ihres Inhalts wurde nicht geprüft.

### 4. Bekannte Einschränkungen

- **Wanduhrabhängigkeit im Programm:** Das Zeitlimit bleibt im Programm als Schutz gegen sehr lange Läufe bestehen (10 s). Es greift in der Praxis nur bei langsamen oder stark ausgelasteten Rechnern; dann kann derselbe Startwert einen anderen Plan liefern. In den Tests ist das Limit jetzt nicht wirksam. Eine Änderung am Programm (Limit entfernen oder iterationsbasiert machen) wurde bewusst nicht vorgenommen, weil sie das Verhalten der Anwendung ändert. Das gehört in eine eigene Entscheidung (Phase 3).
- **Tests, die das Limit nicht ausschalten:** Mehrere weitere Tests nutzen ein Limit von 60 000 ms. Sie sind in keinem Lauf aufgefallen, lassen sich aber bei extremer Last nicht ausschließen.
- `migration_of_a_real_copy_keeps_everything` scheitert weiter an der abschließenden Prüfung, dass `app_settings` leer sei (Ist 4 Zeilen). Der Bestand enthält inzwischen Einstellungen; die acht verglichenen Tabellen sind identisch. Der Test wurde nicht geändert, weil keine eindeutig notwendige und sichere Korrektur innerhalb von Phase 2 vorlag. Er ist ein ignorierter Test mit manuellem Aufruf und läuft nicht in der Suite.
- „Datenzugriff hinter Schnittstellen“ (Roadmap) wurde nicht mit Rust-Traits umgesetzt; die Trennung besteht über Module (Schritt 4). Austauschbare Datenzugriffe entstehen mit PostgreSQL in Phase 3.
- `repository.rs` bleibt groß; `sickness.rs`, `catalog_repository.rs` und `database.rs` mischen weiterhin Regeln und SQL.
- Die Anwendung wurde in Phase 2 nicht gestartet; ein Release-Build wurde nicht erzeugt.
- Der Dokumentationsstand der Sicherungen war falsch: Auf D: liegen **fünf** verschlüsselte Archive (nicht drei), siehe Bereich C.

### 5. Arbeiten für Phase 3 (nicht Teil von Phase 2)

- Vergleichstests zur D4-Funktion (zählende Zuordnung); die Funktion existiert noch nicht.
- Pflichtnachweise T3-01, T3-09 und T3-10 der Schreibsperre auf einem Versuchsaufbau, vor Schema und Schreibwegen.
- Prüfsumme v2 als eigenes Modul (`checksum_v2`); `checksum_v1.rs` bleibt eingefroren.
- PostgreSQL, Migrationen, Datenzugriff je Objekt, eigene Bibliothek für `domain`.
- Entscheidung über das Zeitlimit des Generators im Programm (siehe 4).

### 6. Voraussetzungen vor einem Produktivbetrieb

Einordnung der Betriebsvoraussetzungen aus der Eingangskontrolle. Keine davon ist erledigt; keine hindert den Abschluss der Entwicklungsphase 2.

| Punkt | Stand | Einordnung |
|---|---|---|
| K-1 externe Sicherung | Nur lokal auf D: (eigene Festplatte im selben PC); kein getrenntes Ziel | Eigentümerentscheidung; Voraussetzung für den Produktivbetrieb |
| K-2 Passphrase und Vertretung | Nur im Gedächtnis, keine Vertretung (Angabe des Projektverantwortlichen) | Eigentümerentscheidung; Voraussetzung für den Produktivbetrieb |
| Laufwerksverschlüsselung | C: und D: melden laut Shell „aus“; ohne Administratorrechte nicht bestätigt | Eigentümerentscheidung, Administratorprüfung nötig |
| Phase-2-Stand ohne Sicherung | Das neueste Archiv enthält den Stand `1a2405b`; die Phase-2-Commits sind mit dem Abschluss-Push auf dem Remote, aber in keinem Archiv | Eigentümerentscheidung (neue Sicherung) |
| Phase-0-Kopien, Exporte, Temp-Reste (3 298 Ordner, 1 182 MB), Release-EXE und Installer | Unverschlüsselte Personendaten bzw. Risiko eines versehentlichen Starts gegen die Originaldatenbank | Eigentümerentscheidung; nichts wurde gelöscht |
| App-Start 05.12.2026 gegen 21:32 und Profilschreibzugriff 06.12.2026 gegen 04:19 (WebView-Profil der Produktivkennung) | Nicht rekonstruierbar; beide Datenbanken sind hashgleich zum Referenzwert | Technisch blockiert (ohne Administratorrechte keine weiteren Belege); Eigentümer kann den Vorgang klären |
| Seed-Datei `src/data/employees.seed.json` | Namen im Stand und in der Historie des privaten Repositorys; Echtheit nicht bestätigt | Eigentümerentscheidung; vor Phase 8 |
| Datenschutz allgemein | Offene Punkte der Übergabe, Abschnitt 7 | Eigentümerentscheidung |

Verbleibendes Risiko in einem Satz: Ohne externe Sicherung, Passphrase-Vertretung und Verschlüsselung sind die Daten bei Verlust oder Diebstahl des PCs gefährdet; das gilt vor jedem Echtbetrieb, nicht für die Fertigstellung der Entwicklungsphase.

### Git-Stand

Branch `backup/phase1-approved`. Neue Commits dieses Abschlusses: `2489ef7` (Testkonfiguration) und der Dokumentations-Commit mit diesem Bericht und der Roadmap (Hash über `git log -1 -- docs/phase-2-report.md`). Der Abschluss-Push geht ausschließlich auf `origin/backup/phase1-approved`; Stand prüfbar mit `git rev-parse origin/backup/phase1-approved`. `main`, `origin/main` und `origin/wip/phase3-generator` blieben unverändert.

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
- Die Vergleichstests zur D4-Funktion fehlen, weil es die zählende Zuordnungsfunktion noch nicht gibt. Sie sind **auf Phase 3 verschoben** (Schritt 6 enthält sie nicht, siehe dort).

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

## Schritt 5: Fachlogik in `domain`

### Umbau

26 Module ohne SQL, Tauri und Dateizugriff liegen jetzt in [src-tauri/src/domain/](../src-tauri/src/domain/) statt in `scheduler/`: `bank_holiday_rules`, `calendar`, `catalog`, `distribution`, `draft_rules`, `fairness_history`, `feasibility`, `free_days`, `generator`, `holidays`, `model`, `planning_settings`, `position_balance`, `position_generator`, `position_validate`, `quality`, `release_rules`, `rules`, `schedule_view`, `scoring`, `sequence_rules`, `settings_overview`, `targets`, `vacation`, `vacation_overview`, `validate`.

In `scheduler/` bleiben Datenzugriff und Tauri-Kommandos. Eine eigene Bibliothek entsteht erst in Phase 3 (KA11).

Der Inhalt der verschobenen Dateien ist unverändert bis auf:

- `pub(super)` wurde zu `pub(crate)`, weil die Aufrufer jetzt in einem anderen Bereich liegen.
- Doku-Verweise auf Module in `scheduler` wurden angepasst.
- In `planning_settings.rs` wurde ein Import im eingebauten Test angepasst.

`scheduler/mod.rs` reicht die verschobenen Module weiter, damit die bisherigen Pfade `scheduler::…` gültig bleiben. `lib.rs` bindet `domain` ein.

### Anpassungen an vorhandenen Tests

Zwei Dateien lesen Quelltext über den Dateipfad. Geändert wurden nur die Pfade, keine Prüfung:

- `tests/ui/planningFairness.test.ts`: Pfad zu `free_days.rs` (eine Zeile)
- `scheduler/separation_tests.rs`: Pfade der fünf Regelmodule

Die Vergleichstests (`baseline_tests.rs`) sind unverändert.

### Neue Tests

[domain_tests.rs](../src-tauri/src/domain_tests.rs), 2 Tests: Keine Datei in `domain` enthält SQL, Tauri-, Datei-, Netz- oder Prozesszugriffe oder Verweise auf den übrigen Code; neue Dateien werden mitgeprüft. Der zweite Test belegt, dass die Prüfung Verstöße erkennt. Es ist eine Textprüfung, keine Prüfung durch den Compiler.

### Prüfungen

| Prüfung | Ergebnis |
|---|---|
| Rust, volle Suite mit `--test-threads=4` | 459 bestanden (457 + 2), 0 Fehler, 8 ausgelassen |
| 8 Vergleichstests | unveränderte Sollwerte |
| Echtdaten auf einer Kopie | wie vor Phase 2 (2 bestanden, 1 bekannter Fehler), Ausgabe gleich |
| Referenztests | 12 von 12 mit Datenbankkopie; ohne Kopie 11 und 1 übersprungen |
| Oberfläche, Release | 98 und 10 bestanden |
| `cargo fmt --check`, Entwicklungsbuild ohne Warnung, Frontend-Build | erfolgreich |

### Zeitabhängige Tests

Volle Suite mit 8 Threads, abwechselnd am Stand `f08dd85` (separate Kopie) und am Arbeitsstand, je drei Läufe:

| Lauf | `f08dd85` | Arbeitsstand |
|---|---|---|
| 1 | 457 bestanden | 459 bestanden |
| 2 | 1 Fehler: Wiederholbarkeit | 459 bestanden |
| 3 | 457 bestanden | 2 Fehler: Wiederholbarkeit, Nachtverteilung |

„Wiederholbarkeit“ ist `generation_is_deterministic_for_same_seed`, „Nachtverteilung“ ist `fifteen_plannable_employees_fill_december_completely` („Nächte je Mitarbeiter 3..6“). Einzeln bestand der Wiederholbarkeitstest an beiden Ständen dreimal von drei. Unter künstlicher CPU-Last (12 Prozesse) scheiterten beide Tests auch am Stand `f08dd85`, mit denselben Meldungen.

(Behoben im Abschluss von Phase 2, Commit `2489ef7`; die Ursache ist dort belegt.) Schritt 5 verursacht die Fehler also nicht. Wahrscheinliche Ursache ist das Zeitbudget des Generators von 10 Sekunden; das ist nicht eigens nachgewiesen. Generator, Zeitlimit und Tests wurden nicht geändert.

### Grenzen

- Die Anwendung wurde nicht gestartet, der Release-Build der Anwendung nicht erstellt (Schritt 7).

Die Modulpfade in `docs/generator-spezifikation.md` und der Kommentar in `src/types/catalog.ts` sind nachgezogen; sonst ist an der Oberfläche nichts geändert.

## Schritt 6: Prüfsumme v1 eingefroren

### Wo v1 liegt

[src-tauri/src/domain/checksum_v1.rs](../src-tauri/src/domain/checksum_v1.rs). Der Modulkopf nennt es als eingefroren und verbietet Änderungen. Das Modul enthält kein SQL; `domain_tests` prüft das weiter.

Vorher stand der Aufbau der Byte-Folge in `scheduler/repository.rs`, vermischt mit den Abfragen.

### Schnittstelle

| Funktion | Modell | Eingabe |
|---|---|---|
| `checksum_v1::base(&BaseInput)` | Basis (Modell 1, Grundlage der anderen) | Fenster, Dienste, Zeilen `P`/`S`/`O`, genehmigter Urlaub, Bank-/Versicherungsfeiertage |
| `checksum_v1::transitional(base, max_monthly_hours, allowed_kinds)` | Modell 3 | Basis, Stundenobergrenze, erlaubte Schichttypen je Mitarbeiter |
| `checksum_v1::positions(&PositionsInput)` | Modell 2 | Basis, Sollregel-Kennung, Einstellungs-Hash (oder `None`), Zeilen `B`/`M`, Feiertage |
| `checksum_v1::ALGORITHM_VERSION` | – | `1` (Wert für `fingerprint_algorithm`, ab Phase 3) |

`repository::fingerprint` und `repository::fingerprint_for_model` behalten Signatur und Verhalten. Sie laden mit den **unveränderten** SQL-Abfragen und rufen das Modul auf. Eingegrenzt wird weiterhin im Datenzugriff; das Modul rechnet nur mit den übergebenen Daten.

### Was eingefroren ist

- Reihenfolge der Abschnitte, Trennzeichen `0x1F` und `0x1E`, Abschnittsbuchstaben `V`, `K`, `S`, `H`, Formate der Zeilen, `176h|…` in Modell 3
- Weglassen leerer Abschnitte `V`, `K`, `H` und `S` (bei Standardeinstellungen)
- Binäre Sortierung der Zeilen nach Art und Text (jetzt zusätzlich im Modul, vorher nur in SQL; bei UTF-8 gleich)
- Schreibweise `true`/`false` in `V`, kleingeschriebenes Hex, SHA-256
- Die bekannten Befunde P1–P8, also auch das nicht maskierte `|` (P4). Fehlerbehebungen gehören in v2.

Nicht Teil des Moduls: `content_hash` (`release_rules.rs`) und `PlanningSettings::hash` (`planning_settings.rs`). Beide liegen schon in `domain` und sind durch die Vergleichstests festgehalten. Die Sollregel-Kennung `POSITION_TARGET_RULE` bleibt in `targets.rs` und wird als Wert übergeben.

### Geprüfte Referenzwerte

Alle Werte stimmen mit dem Stand vor dem Umbau überein; die Vergleichstests in `baseline_tests.rs` sind unverändert.

| Quelle | Werte |
|---|---|
| `baseline_tests.rs` Vergleichsbestand | `base` 931e4e09…0755, `positions` b4b4a690…dc79, `transitional` 49a702dc…3222 |
| `baseline_tests.rs` Architekturdaten (auch in `checksum-reference.test.mjs`) | `plain` 6546d7af…5b22, `full` 4bb38ea7…da7a, `fullPlusSiteB` 9926098c…fc5f |
| `checksum_v1_tests.rs`, zweiter Bestand, Standardeinstellungen | 51c9bedb…5816, b3ee9ddf…8e19, 334a7610…dfcd |
| `checksum_v1_tests.rs`, zweiter Bestand, Stundenobergrenze 190,5 | 51c9bedb…5816, 4a5f4b99…1ff6, 89a822d5…0a36 |

Die Werte des zweiten Bestands wurden mit `repository.rs` aus Commit 790b10e erzeugt (vorübergehend zurückgesetzt) und mit dem neuen Code reproduziert. Danach wurde die neue Fassung wiederhergestellt.

### Neue Tests

[checksum_v1_tests.rs](../src-tauri/src/scheduler/checksum_v1_tests.rs), 10 Tests:

1. Byte-Folge einer importierten Zeilenmenge gegen eine Byte-für-Byte-Umsetzung der Spezifikation im Test und einen festen Wert
2. Abschnitte `V`/`K` entfallen vollständig, wenn leer
3. Modelle 2 und 3 gegen die Spezifikation
4. Reproduzierbarkeit; jede relevante Eingabe und das Fenster ändern den Wert
5. Zeilen `P`/`S`/`O` werden unabhängig von der Eingabereihenfolge sortiert
6. Befund P4 bleibt Teil von v1
7. `ALGORITHM_VERSION == 1`
8. Referenzwerte auf der Datenbank (Standard und abweichende Einstellungen, alle drei Modelle)
9. Gleiche Eingabe, gleiche Prüfsumme (zwei getrennte Datenbanken)
10. Eingrenzung: neue Dienste und Berechtigungen wirken wie bisher (Berechtigungen nur in Modell 2); Namen und Dienste vor dem Ladefenster bleiben ohne Wirkung (P3)

Vorhandene Tests wurden nicht geändert.

### Grenzen für v2 (Phase 3)

- v2 entsteht als **neues Modul** (`checksum_v2`). `checksum_v1.rs` wird weder erweitert noch korrigiert noch auf gemeinsame Hilfen umgebaut, die v2 braucht.
- Gespeicherte Werte mit `fingerprint_algorithm = 1` werden nur mit v1 geprüft. Es gibt keine stille Umstellung; die Wahl des Verfahrens richtet sich nach der gespeicherten Version.
- Ändert sich ein Quelltext, den v1 aufruft (`POSITION_TARGET_RULE`, `PlanningSettings::hash`, Schichttyp-Bezeichnungen), ändern sich auch v1-Werte. Auch diese Eingaben sind faktisch eingefroren. Für den Einstellungs-Hash gilt Befund P6.
- Die Eingrenzung nach Objekt und Zuordnungszeitraum (D1–D5) geschieht beim Laden, nicht im Modul. Der Test dazu ist `fullPlusSiteB`; für die Eingrenzung nach Zeiträumen gibt es keinen Test, weil die Funktion noch nicht existiert.

### Grenzen

- Die D4-Funktion (zählende Zuordnung) gibt es noch nicht; sie gehört nach Anweisung nicht zu diesem Schritt. Ihre Vergleichstests aus der Roadmap-Zeile folgen mit ihr in Phase 3.
- Die Sortierung im Modul ersetzt nicht das SQL-`ORDER BY`; beide bleiben bestehen.
- Die Anwendung wurde nicht gestartet; Datenbanken wurden nicht angefasst.

### Prüfungen

| Prüfung | Ergebnis | Schritt 5 |
|---|---|---|
| Rust, volle Suite mit `--test-threads=4` | 469 bestanden, 0 Fehler, 8 ausgelassen | 459 |
| 8 Vergleichstests (`baseline_tests.rs`) | bestanden, Sollwerte unverändert | 8 |
| Referenztests (Node) | 11 bestanden, 1 übersprungen (keine Datenbankkopie), 0 Fehler | 11 und 1 übersprungen ohne Kopie |
| Oberfläche, Release | 98 und 10 bestanden | 98 und 10 |
| `cargo fmt --check`, Entwicklungsbuild ohne Warnung, Frontend-Build | erfolgreich | erfolgreich |

Zeitabhängige Tests: In diesem Durchgang bestand die volle Suite beim ersten Lauf. Generator und Zeitlimits wurden nicht geändert; die Instabilität aus Schritt 5 ist damit nicht behoben, nur nicht aufgetreten. Im späteren Lauf der Abschlussprüfung trat sie erneut auf (siehe Schritt 7).

## Schritt 7: Abschlussprüfung

> Dieser Abschnitt und der Folgedurchgang halten den Stand vom 06./07.12.2026 fest und bleiben als Verlauf erhalten. Die aktuelle Bewertung steht in „Abschluss von Phase 2“ am Anfang des Berichts; Aussagen wie „nicht committet“ oder „nicht behoben“ sind dort überholt.

Nur lesende Prüfung, ohne Änderungen an Code, Tests oder Datenbanken. Sie ist **keine Freigabe** für Phase 3 oder den Produktionsbetrieb.

**Gesamtstand: Phase 2 ist teilweise abgeschlossen.** 6 von 7 Schritten sind bearbeitet.

### Git-Zustand bei der Prüfung

Branch `backup/phase1-approved`, HEAD `790b10e44d19868cd81a6a8393db0995dd7f30d6`; `main` und `origin/main` stehen unverändert bei `8431873`. Der lokale Branch ist 6 Commits vor `origin/backup/phase1-approved` (`958a8ab`). **Schritt 6 ist nicht committet:** vier geänderte Dateien (`docs/phase-2-report.md`, `domain/mod.rs`, `scheduler/mod.rs`, `scheduler/repository.rs`) und zwei neue (`domain/checksum_v1.rs`, `scheduler/checksum_v1_tests.rs`).

### Ergebnisse der Prüfung

| Prüfung | Ergebnis |
|---|---|
| Rust, volle Suite mit `--test-threads=4` | 467 bestanden, **2 Fehler**, 8 ausgelassen (493 s) |
| Die beiden fehlgeschlagenen Tests | `fifteen_plannable_employees_fill_december_completely`, `generation_is_deterministic_for_same_seed` |
| Beide Tests einzeln, zwei Wiederholungen | bestanden |
| 8 Vergleichstests | 8 von 8 |
| Trennungs-, Grenz- und Prüfsummentests | 19 von 19 |
| Oberfläche, Release | 98 und 10 bestanden |
| Referenztests (Node) | 11 bestanden, 1 übersprungen (keine Datenbankkopie) |
| `cargo fmt --check`, Entwicklungsbuild, Frontend-Build | erfolgreich |

SQL-Texte, Migrationen, Abhängigkeiten und CI sind gegenüber `1a2405b` unverändert (Textvergleich der SQL-Zeilen; eine Konstante wurde nur verschoben).

### Zeitabhängige Tests (Stand 06.12.2026; behoben im Abschluss, siehe „Abschluss von Phase 2“)

Dieselben zwei Tests wie in Schritt 5 sind im vollständigen Testlauf erneut fehlgeschlagen. In Einzelwiederholungen bestanden beide. **Die Ursache ist ungeklärt.** Das Zeitbudget des Generators von 10 Sekunden ist nur eine Vermutung und nicht nachgewiesen. Während des Laufs liefen weitere Prozesse; der Lauf war mit 493 s deutlich langsamer als der frühere (229 s). Der Fehler ist damit nicht sauber isoliert. Generator, Zeitlimit und Tests wurden nicht geändert. Der Fehler galt zu diesem Zeitpunkt als nicht behoben. Die Ursache wurde im Folgedurchgang nachgewiesen und mit Commit `2489ef7` in den Tests beseitigt.

### Offen

- **Schritt 6:** lokal vorhanden, nicht committet und nirgends gesichert.
- **D4-Vergleichstests:** auf Phase 3 verschoben, weil die zählende Zuordnungsfunktion fehlt.
- **Datenbankprüfungen (erledigt im Folgedurchgang, 07.12.2026):** Die Tests mit Datenbankkopie (Januar-Entwurf, 12 von 12 Referenztests, Echtdaten-Tests) und der erneute Vergleich der SHA-256 beider Datenbanken wurden in dieser Prüfung nicht durchgeführt. Die Aussage im Abschnitt „Unverändert“ zur SHA-256 stammte aus früheren Schritten und wurde in Schritt 7 nicht erneut belegt. *Stand 07.12.2026: durch den Folgedurchgang erledigt.*
- **T3-01, T3-09, T3-10:** Nachweise der Schreibsperre in Phase 3, nicht begonnen.
- **Betriebsvoraussetzungen aus der Eingangskontrolle** (siehe [Übergabe](phase-1-handover.md), Abschnitt 9): keine externe Sicherung (K-1), Verwahrung und Vertretung der Passphrase ungeklärt (K-2), Verschlüsselungsstatus der Datenträger ungeklärt, unverschlüsselte Personendaten in Kopien und Exporten, ungeklärter Start der Anwendung am 05.12.2026 gegen 21:32 (welche Datenbank geöffnet wurde, ist nicht belegbar).
- **Commit-Freigaben:** Die Übergabe nennt zwei genehmigte Commits für die Schritte 1 bis 3; für `f08dd85` und `790b10e` ist der Nachweis einer Freigabe in den Dokumenten nicht festgehalten. Das schließt nicht aus, dass sie erteilt wurde.

## Schritt 7, Folgedurchgang (06.–07.12.2026)

Ausgeführt auf Grundlage des Gesamtauftrags „Phase 2 selbstständig abschließen“ mit den Bereichen A (Code, Git, Teststabilität), B (Datenprüfung mit Kopie) und C (Betriebsvoraussetzungen). Keine Freigabe für Phase 3 oder den Produktivbetrieb.

**Gesamtstatus: Phase 2 ist teilweise abgeschlossen.** Alle sechs technischen Schritte sind im Code umgesetzt und committet. Offen bleiben die zeitabhängigen Tests, der Dokumentations-Commit, die D4-Vergleichstests (Phase 3) und die Betriebsvoraussetzungen.

### Git

| | Vorher | Nachher |
|---|---|---|
| HEAD | `790b10e44d19868cd81a6a8393db0995dd7f30d6` | `115059a9514a46ead96bb7a32d8a3c6923206079` (Code), danach Dokumentations-Commit (sein Hash kann nicht in dieser Datei stehen: `git log -1`) |
| Arbeitsverzeichnis | 4 geändert, 2 neu (Schritt 6) | nur `docs/phase-2-report.md` bis zum Dokumentations-Commit |
| `origin/backup/phase1-approved` | `958a8ab` | unverändert |
| `main`, `origin/main` | `8431873` | unverändert |
| `origin/wip/phase3-generator` | `e9895a3` | unverändert |

Code-Commit `115059a`: „refactor: freeze checksum v1 as separate domain module“, 5 Dateien (`domain/checksum_v1.rs`, `scheduler/checksum_v1_tests.rs`, `domain/mod.rs`, `scheduler/mod.rs`, `scheduler/repository.rs`), 631 Zeilen neu, 96 entfernt. Vorher bestanden Formatprüfung, Build und 27 Tests (`checksum_v1`, `baseline_tests`, `separation`, `domain_tests`). Es ist keine Git-Identität konfiguriert; der Commit nutzt für diesen einen Aufruf dieselbe Identität wie die bisherigen Commits, die Konfiguration wurde nicht geändert. Kein Push.

### Bereich A: Teststabilität

Vollständige Rust-Suite, nacheinander ohne Fremdlast (nur Hintergrund-Lesezugriffe), Stand `115059a`:

| Lauf | Threads | Ergebnis | Laufzeit | Fehlgeschlagen |
|---|---|---|---|---|
| 1 | 8 | 465 bestanden, 4 Fehler, 8 ausgelassen | 486 s | `fifteen_plannable_employees_fill_december_completely`, `generation_is_deterministic_for_same_seed`, `soft_wishes_are_fulfilled_when_staff_allows`, `baseline_profile_reproduces_the_previous_results_exactly` |
| 2 | 4 | 467 bestanden, 2 Fehler, 8 ausgelassen | 669 s | die zwei bekannten (`fifteen_…`, `generation_is_…`) |
| 3 | 2 | **469 bestanden, 0 Fehler**, 8 ausgelassen | 370 s | – |

Frühere Läufe: Schritt 6 mit 4 Threads 469 bestanden (229 s); Abschlussprüfung 06.12. mit 4 Threads 467 bestanden, 2 Fehler (493 s). Jeweils eine Messreihe je Thread-Zahl, statistisch nicht belastbar. Die Reihenfolge der Fehler (8 → 4, 4 → 2, 2 → 0) passt zur Lastthese.

**Diagnose** (Generator, Zeitlimits und Tests wurden nicht verändert):

| Einstufung | Befund |
|---|---|
| **Nachgewiesen** | `improve()` in `domain/generator.rs` bricht ab, sobald die Wanduhr `time_budget_ms` (Standard 10 s) überschreitet; geprüft alle 500 Iterationen (Zeile 289). Ergebnis und Iterationszahl hängen dann von der Last ab. In einer Wegwerfkopie im Scratchpad (Quelltext des Repositorys unverändert) mit einer Diagnoseausgabe und 24 Rechenprozessen auf 8 Kernen fiel jeder Fehlschlag von `fifteen_…` und `generation_is_…` mit einem Zeitabbruch bei Iteration 15 000–18 000 von 20 000 zusammen; Läufe ohne Abbruch bestanden. Ohne Last braucht `fifteen_…` 9,4–10,7 s Gesamtlaufzeit, der Abstand zur Grenze ist also klein. |
| **Plausible Hypothese** | `soft_wishes_are_fulfilled_when_staff_allows` (gleiche Standardkonfiguration; im instrumentierten Lauf unter Last gab es einen Zeitabbruch bei Iteration 7 500, der Test bestand aber). Ein Zeitabbruch führt also nicht immer zum Fehlschlag. |
| **Nicht eindeutig erklärbar** | `baseline_profile_reproduces_the_previous_results_exactly` (`balance_tests.rs`, Positionsgenerator, Budget 60 s, Prüfsumme des Plans): fehlgeschlagen im Lauf mit 8 Threads und einmal unter 24 Rechenprozessen (116 s); in einem instrumentierten Wiederholungslauf unter gleicher Last bestanden er ohne Zeitabbruch. Der Mechanismus ist für diesen Test nicht bestätigt. |
| **Nicht reproduziert** | Fehlschläge bei 2 Threads oder ohne Last. |

Folgerungen, keine davon umgesetzt:

- Bis zur Klärung war `--test-threads=2` die belastbare Konfiguration (überholt: nach `2489ef7` bestehen 8 und 4 Threads).
- Die acht Tests in `baseline_tests.rs` sind iterationsbegrenzt und bestanden in allen Läufen.
- Die Abhängigkeit von der Wanduhr betrifft auch das Programm: Auf einem langsamen oder ausgelasteten Rechner kann derselbe Startwert einen anderen Plan liefern.
- Mögliche Korrektur: Zeitbudget in den Testkonfigurationen nicht wirksam machen. Sie wurde im Abschluss umgesetzt (`2489ef7`); die Programmkonfiguration blieb unverändert.

Weitere Prüfungen am Stand `115059a`: `cargo fmt --check` erfolgreich; Entwicklungsbuild ohne Warnung; Frontend-Build erfolgreich; Oberfläche 98 von 98; Release 10 von 10; 27 Tests der Vergleichs-, Trennungs-, Grenz- und Prüfsummentests bestanden.

### Bereich B: Datenprüfung (06./07.12.2026)

| Prüfung | Ergebnis |
|---|---|
| SHA-256 Originaldatenbank (nur lesender Dateizugriff, Datenbank nicht geöffnet) | `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c`, gleich dem Referenzwert |
| SHA-256 Entwicklungsdatenbank | gleicher Wert; beide 1 261 568 Byte, Änderungsstand 02.12.2026 04:44:45; zweimal gemessen (Beginn und Ende des Durchgangs), unverändert |
| Arbeitskopie | `dienstplan-dev.db` nach `…\scratchpad\dbcopy\dev-copy.db` kopiert (außerhalb des Projekts), Hash gleich; nach allen Tests erneut gleich (die Tests öffnen eine weitere Kopie, nicht die Arbeitskopie) |
| Referenztests (Node) mit `REFERENCE_DB` = Kopie | **12 von 12**, darunter „Fall 6: gespeicherter Januar-Entwurf“ |
| `migration_of_a_real_copy_keeps_everything` (Kopie) | 8 Tabellen IDENTISCH; scheitert an der abschließenden Prüfung `app_settings` = 0 (Ist 4). **Bekannter Fehler**, gleiche Ursache wie in Schritt 1 |
| `real_data_comparison` (Kopie) | bestanden |
| `real_data_free_days_and_min_hours` (Kopie) | bestanden |
| Phase-0-Kopie `backups/phase-0/dienstplan-v7-20261205-004534.db` | Hash `9bc51b98…8b02` stimmt mit der eigenen `SHA256SUMS` überein, weicht aber von der Originaldatenbank ab (gleiche Größe). Die Datei ist demnach eine andere Bytefolge (vermutlich logische Kopie); die Gleichheit des Inhalts wurde hier nicht geprüft |

Ausgeführt in der Debug-Konfiguration statt mit `--release` wie in den Kommentaren der Tests, weil die beiden Tests nur ausgeben und prüfen. Vergleich mit dem Stand vor Phase 2: Ergebnisse stimmen mit den Angaben in Schritt 1 überein (12 von 12, 2 bestanden, 1 bekannter Fehler). Gespeicherte Ausgaben oder Kennzahlen von damals gibt es im Repository nicht, ein Vergleich der Zahlenwerte war deshalb nicht möglich; neue Fehler traten nicht auf.

### Bereich C: Betriebsvoraussetzungen (nur geprüft, nichts verändert)

| Punkt | Befund |
|---|---|
| Laufwerksverschlüsselung | Ohne Administratorrechte nur die Shell-Eigenschaft abfragbar: C: und D: melden Schutzstatus 0 (aus). `manage-bde` und `Get-BitLockerVolume` verweigern den Zugriff. Einstufung: **„nicht aktiv“ laut Shell, nicht administrativ bestätigt** |
| Laufwerke | C: NVMe-SSD (465 GB), D: eigene SATA-Festplatte (932 GB), beide im selben PC |
| Sicherungen | **Fünf** statt der dokumentierten drei Archive auf D: (`…20261205-015910`, `…033141`, `…034758`, `…20261206-011421`, `…012141`). Alle Prüfsummen gleich den `.sha256`-Dateien. Das fünfte (06.12. 01:22) wird in keinem Bericht außer seinem Protokoll erwähnt. Es enthält den Stand `1a2405b`, **keine** Phase-2-Commits. Es gibt Protokolle für drei der fünf |
| Stand der Phase-2-Arbeit | Commits `7fa24f8` bis `115059a` liegen nur lokal auf C: und in keiner Sicherung, nicht auf dem Remote |
| Passphrase | Nicht berührt. Verwahrung und Vertretung weiterhin nur durch die Angabe des Projektverantwortlichen belegt (im Gedächtnis, keine Vertretung) |
| Unverschlüsselte Datenbestände | Original und Entwicklungsdatenbank (je 1,2 MB), Phase-0-Ordner (5,7 MB), zwei Exporte vom 02.12. in den Downloads (Excel und PDF; der PDF-Dateiname enthält einen Personennamen), Release-EXE (`target/release/dienstplan.exe`, 05.12. 01:04), Installer (`target/release/bundle/nsis/…setup.exe`, 03.12.), Seed-Datei `src/data/employees.seed.json` (versioniert, seit `5f52335` in der Historie), Temp-Reste |
| Temp-Reste | Jetzt 3 298 Ordner `dienstplan-*`, 1 182 MB (Eingangskontrolle: rund 2 100 und 755 MB). Der Zuwachs stammt aus Testläufen, auch aus diesem Durchgang. Inhalte nicht geprüft, nichts gelöscht |
| Start am 05.12.2026 gegen 21:32 | Weiterhin **ungeklärt**. Gesichert: Die `GrShaderCache` des WebView-Profils der Produktivkennung (`de.dienstplan.app`) trägt 05.12. 21:32:22; beide Datenbanken sind unverändert. Prefetch und Ereignisprotokoll ohne Administratorrechte nicht lesbar |
| **Neuer Befund** | Das Profil der Produktivkennung wurde auch am **06.12.2026 um 04:19** beschrieben (239 Dateien mit diesem Datum; `Last Version` 04:19:03). Das ist nach dem 21:32-Start und knapp nach dem Commit `790b10e` (04:18). Welche Anwendung und welche Datenbank beteiligt waren, ist nicht ermittelbar; die frühere Aussage „Anwendung wurde nicht gestartet“ in den Schritt-Berichten bezieht sich auf die Arbeit der Schritte, nicht auf diesen Zeitpunkt. Die Datenbanken sind unverändert, ein lesender Start wäre damit möglich. Ungeklärt |

### Entscheidungsvorlage für den Projektverantwortlichen

| Thema | Empfehlung | Erforderliche Schritte | Risiko bei Nichtstun |
|---|---|---|---|
| K-1 externe Sicherung / NAS | Ein NAS allein genügt nicht. Zielbild: verschlüsseltes Archiv auf NAS mit eigenem Konto, das der PC nicht löschen oder überschreiben kann (Schnappschüsse oder Schreibschutz, falls das NAS es kann), **zusätzlich** ein außer Haus gelagerter Datenträger | NAS-Modell und Schnappschuss-Funktion klären; Konto mit nur Schreibrecht anlegen; Archiv kopieren, `.sha256` vergleichen, einmal Wiederherstellung proben; jede Sicherung künftig dorthin. Die Archive sind bereits verschlüsselt, die Übertragung enthält keine Klartext-Personendaten; sie bleibt trotzdem deine Entscheidung | Verlust oder Diebstahl des PCs, Schadsoftware, Brand: Datenbank, Code und alle fünf Archive wären gemeinsam verloren |
| K-2 Passphrase und Vertretung | Zweiter, getrennter Verwahrort (versiegelter Umschlag im Tresor oder Passwortmanager mit Notfallzugriff) und eine benannte Vertretung mit schriftlicher Wiederherstellungsanleitung | Verantwortliche Person und Vertretung benennen; Verwahrort festlegen; danach Wiederherstellung durch die Vertretung ohne diesen Rechner proben | Ohne Passphrase sind alle Archive wertlos; bei Ausfall der einzigen Person gibt es keinen Zugang |
| Laufwerksverschlüsselung | Nach K-1 und K-2 aktivieren (BitLocker oder Geräteverschlüsselung). Windows-Edition und Ablage des Wiederherstellungsschlüssels vorher klären, denn die Geräteverschlüsselung kann den Schlüssel im Microsoft-Konto ablegen | Als Administrator Status prüfen; Schlüssel getrennt verwahren; erst dann aktivieren | Diebstahl des PCs legt Mitarbeiterdaten offen |
| Phase-0-Kopien | Behalten, bis die neue externe Sicherung geprüft ist; danach verschlüsselt ablegen oder löschen | Gleichheit mit der Originaldatenbank klären (Hash weicht ab); nach K-1 gesonderten Löschauftrag erteilen | Unverschlüsselte Personendaten im Projektordner, der gesichert und versioniert wird |
| Exporte | Nach Prüfung, ob die Daten anderswo vorliegen, verschlüsselt ablegen oder löschen; PDF-Dateiname enthält einen Personennamen | Gesonderter Auftrag | Personendaten im Download-Ordner |
| Temp-Reste | Gezielt nur `dienstplan-*` im Temp-Ordner entfernen, nie den ganzen Ordner; vorher Stichprobe, dass nur Testdaten enthalten sind | Gesonderter Auftrag; die Testsuite erzeugt sie bei jedem Lauf neu | Speicherverbrauch und Reste von Testdatenbanken; bei Kopien von Echtdaten Datenschutzrisiko |
| Release-EXE und Installer | Entfernen oder umbenennen (neu erzeugbar); sie öffnen immer die Originaldatenbank | Gesonderter Auftrag nach K-1 | Versehentlicher Start schreibt in die Originaldatenbank |
| App-Start 05.12.2026, 21:32 und 06.12.2026, 04:19 | Als nicht rekonstruierbar einstufen, solange keine Belege vorliegen; Datenbankstand durch die gleichen Hashes belegt; künftig nur über das Startskript | Wenn du den Start kennst: kurz festhalten, welche Anwendung und welche Datenbank | Unbemerkte Schreibzugriffe auf die Originaldatenbank wären nur über den Hash-Vergleich erkennbar |
| Erste Maßnahme aus diesem Durchgang | Neue verschlüsselte Sicherung mit dem aktuellen Stand `115059a` und Entscheidung über einen Push des Branches | Auftrag und Passphrase-Eingabe durch dich | Die Phase-2-Arbeit existiert nur auf C: |

### Aktualisierte Checkliste Phase 2

| Nr. | Punkt | Einstufung |
|---|---|---|
| 1–5 | Schritte 1–5 | technisch erledigt, committet; technisch geprüft |
| 6 | Prüfsumme v1 eingefroren | technisch erledigt, committet (`115059a`); technisch geprüft |
| – | Dokumentations-Commit dieses Berichts | erledigt (`a487710`) |
| – | Volle Suite stabil | erledigt mit `2489ef7`: 469 von 469 bei 8 und bei 4 Threads |
| – | Datenprüfung mit Kopie | technisch geprüft; ein bekannter Fehler bleibt bestehen |
| – | Commit-Freigaben `f08dd85`, `790b10e`, `115059a` | `115059a` durch den Gesamtauftrag freigegeben; für die beiden anderen ist der Nachweis im Repository nicht dokumentiert (das schließt eine Freigabe nicht aus) |
| – | D4-Vergleichstests | Phase 3 |
| – | T3-01, T3-09, T3-10 | Phase-3-Nachweise |
| K-1 | externe Sicherung | Eigentümerentscheidung, offen |
| K-2 | Passphrase, Vertretung | Eigentümerentscheidung, offen |
| – | Laufwerksverschlüsselung | offen, nicht aktiv laut Shell, Administratorprüfung nötig |
| – | Start 05.12. 21:32 und 06.12. 04:19 | offen, nicht rekonstruierbar |
| – | Dokumentation der Sicherungen | Abweichung: fünf statt drei Archive; Nachtrag nötig |

Bewertung zum Zeitpunkt des Folgedurchgangs: teilweise abgeschlossen. Danach: siehe „Abschluss von Phase 2“ (abgeschlossen).

## Unverändert

Datenbankschema und Migrationen, Oberfläche (`src/`, abgesehen von einem Kommentar), Konfiguration, CI, Release-Skripte, Update-Funktion. Original- und Entwicklungsdatenbank haben dieselbe SHA-256 wie vor Phase 2: am 07.12.2026 gemessen `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c` (gleich dem Referenzwert vom 05.12.2026, 00:45); Änderungsstand beider Dateien 02.12.2026 04:44:45. Keine Änderung an Servern, Netz oder RoadPilot.
