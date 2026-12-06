# Automatischer Dienstplan-Generator – Spezifikation

Stand: Spezifikation Version 3.1 (freigegeben), Generator-Version 1.0.0.

Dieses Dokument beschreibt die verbindlichen fachlichen Regeln und die technische
Umsetzung des Generators. Abweichungen von den fachlichen Regeln sind nur nach
ausdrücklicher Entscheidung des Auftraggebers zulässig.

---

## 1. Schichtmodell und Personalbedarf

| Schicht | Wert in `shifts.shift_type` | Uhrzeit | Bedarf pro Tag |
|---|---|---|---:|
| Früh | `Früh` | 06:00–14:00 | 3 |
| Tag | `Tag` | 08:00–16:00 | 1 |
| Spät | `Spät` | 14:00–22:00 | 3 |
| Nacht | `Nacht` | 22:00–06:00 (+1 Tag) | 2 |
| **Gesamt** | | | **9** |

- Jeder Dienst umfasst 8 Stunden.
- Der Nachtdienst wird dem Kalendertag seines **Beginns** zugeordnet.
- Ruhezeiten werden auf einer absoluten Minutenachse berechnet
  (`Tag × 1440 + Beginn`); die Nacht über Mitternacht braucht keinen Sonderfall.
- Weitere Einträge in `shifts`: `Frei`, `Urlaub`, `Krank` (keine Arbeitsdienste).

## 2. Schichtprofile

| Profil | Früh | Tag | Spät | Nacht |
|---|:-:|:-:|:-:|:-:|
| Alle Dienste | ✓ | ✓ | ✓ | ✓ |
| Nur Früh | ✓ | ✓ | – | – |
| Nur Spät | – | – | ✓ | – |
| Nur Nacht | – | – | – | ✓ |
| Früh + Spät | ✓ | ✓ | ✓ | – |
| Früh + Nacht | ✓ | ✓ | – | ✓ |
| Spät + Nacht | – | – | ✓ | ✓ |
| Individuell | `individual_early` | `individual_day` | `individual_late` | `individual_night` |

- `individual_day` hat den Standardwert 0 (keine pauschale Tagdienst-Berechtigung).
- Unbekannte Profile erlauben keine Schicht und werden in der Machbarkeitsprüfung
  gemeldet.
- Umsetzung: `domain/model.rs` → `allowed_shifts()`.

## 3. Mitarbeiterausschlüsse

- Gesteuert über `employees.exclude_from_auto_planning` (Checkbox in der
  Mitarbeiterverwaltung) und `employees.auto_planning_note` (Grund).
- Im Code sind **keine** Namen oder IDs hinterlegt.
- Datensätze bleiben vollständig erhalten; es wird weder gelöscht noch deaktiviert.
- **Planbar** ist ein Mitarbeiter nur, wenn `active` **und** nicht ausgeschlossen
  **und** `weekly_hours > 0` (`PlanEmployee::is_plannable()`).
- Doppelte Absicherung:
  1. Generator: nicht planbare Mitarbeiter sind nie Kandidaten.
  2. Validierung: Entwurfsdienst eines ausgeschlossenen Mitarbeiters →
     Fehler `EXCLUDED_EMPLOYEE_ASSIGNED` → Entwurf `Invalid`.
- Ausgeschlossene Mitarbeiter können auch im manuellen Bearbeitungsbereich eines
  Entwurfs nicht eingetragen werden. Die normale manuelle Dienstplanung bleibt
  unberührt; fixierte Dienste dieser Mitarbeiter zählen zur Besetzung.

## 4. Stundenberechnung

```text
Monatssoll  = weekly_hours / 5 × Werktage (Mo–Fr) des Monats   (nur Modell 3; Modell 2: 176 h, siehe Abschnitt 18)
Gutschrift  = 8 h × (Urlaubstage + Krankheitstage im Monat)
Fixiert     = Stunden bestehender Arbeitsdienste im Monat
Restsoll    = max(0, Monatssoll − Gutschrift − Fixiert)
Obergrenze  = Monatssoll + 8 h − Gutschrift − Fixiert    (harte Grenze für neue Dienste)
```

Beispiele (40 h/Woche): Dezember 2026 (23 Werktage) 184 h, Januar 2027 (21) 168 h,
Februar 2027 (20) 160 h. 176 h sind nur ein Orientierungswert (22 Werktage).

- Feiertage werden nicht berücksichtigt (keine Feiertagsverwaltung); der Bericht
  weist darauf hin.
- Liegen fixierte Dienste und Gutschriften bereits über der Obergrenze, erhält der
  Mitarbeiter keine neuen Dienste; das ist eine Warnung, kein `Invalid`.
- Eine Unterschreitung des Solls ist nur ein Hinweis. Der Generator erzeugt keine
  Dienste über den Bedarf hinaus.
- Umsetzung: `domain/targets.rs`.
- **Hinweis (Abschnitt 25):** Diese Wochenstunden-Rechnung gilt unverändert für das Übergangsmodell 3 und das gesperrte Modell 1. Für Modell 2 wird das Stunden-Soll durch Dienst-Zielbereiche ersetzt; Modell 3 und die Wochenstundenfelder sind davon ausgenommen.

## 5. Harte Planungsregeln

| # | Regel | Code (Validierung) |
|---|---|---|
| 1 | Ausschluss, inaktiv, 0 Wochenstunden | `EXCLUDED_EMPLOYEE_ASSIGNED`, `NOT_PLANNABLE_ASSIGNED` |
| 2 | Profil und individuelle Berechtigungen | `PROFILE_VIOLATION` |
| 3 | Kein Dienst an Urlaubs-/Krankheitstagen | `ABSENCE_OVERLAP` |
| 4 | Fixierte Einträge werden nie verändert/überplant | `FIXED_ENTRY_CONFLICT` |
| 5 | Fest-Wünsche und alle bestehenden „Frei“-Einträge | `FEST_WISH_VIOLATED`, `FIXED_ENTRY_CONFLICT` |
| 6 | Mindestens 11 h Ruhezeit | `REST_TIME_VIOLATION` |
| 7 | Max. 6 Arbeitstage am Stück | `MAX_CONSECUTIVE_DAYS` |
| 8 | Max. 3 Nachtdienste am Stück | `MAX_CONSECUTIVE_NIGHTS` |
| 9 | Max. 6 Dienste pro ISO-Kalenderwoche | `MAX_WEEKLY_SHIFTS` |
| 10 | 2 freie Kalendertage nach dem letzten Nachtdienst eines Blocks | `NIGHT_BLOCK_REST_VIOLATION` |
| 11 | Obergrenze Soll + 8 h | `CAP_EXCEEDED` |
| 12 | Höchstens ein Eintrag je Mitarbeiter und Tag | `DOUBLE_ASSIGNMENT` |

### Nachtblock-Regel

Der Tag nach dem letzten Nachtdienst zählt als erster freier Tag:

- Mo 22:00 – Di 06:00: letzter Nachtdienst
- Dienstag: erster freier Tag, Mittwoch: zweiter freier Tag
- Donnerstag: frühester nächster Dienst (≥ 48 h Ruhe)

Ein weiterer Nachtdienst unmittelbar am Folgetag **setzt den Block fort**
(höchstens 3 Nächte) und ist zulässig.

### Monatsgrenzen

Das Ladefenster umfasst die letzten **7 Tage des Vormonats** und die ersten
**7 Tage des Folgemonats**. Das deckt Ruhezeit, Nachtblock-Regel, Arbeitstage am
Stück und ISO-Wochen über die Monatsgrenze vollständig ab. Liegt im Folgemonat
bereits ein fixierter Eintrag, wird am Monatsende kein Dienst vergeben, der dazu
in Konflikt stünde.

### Zuordnung von Verstößen

- Ist an einem Verstoß ein Entwurfsdienst beteiligt (generiert **oder** manuell),
  ist das ein **Fehler** → Entwurf `Invalid`.
- Verstöße ausschließlich zwischen fixierten produktiven Einträgen sind
  **Warnungen** (`PREEXISTING_CONFLICT`) und werden nicht dem Generator zugerechnet.

## 6. Freiwünsche

- **Fest:** harte Regel (Tag wird gesperrt).
- **Wichtig und Fest:** Die bestehende Funktion `applyAutomaticFreeDays` legt für
  diese Wünsche automatisch „Frei“-Einträge an. Diese sind fixiert; damit sind
  Wichtig-Wünsche für den Generator praktisch verbindlich (bewusst beibehalten).
- **Wichtig ohne Frei-Eintrag:** sehr hohes Strafgewicht (5 000).
- **Normal:** weiches Ziel (Gewicht 800).
- Der Bericht listet jeden Wunsch mit Erfüllung und Ursache (fixiert/Entwurf).

### Wunschfrei-Markierung (🌴)

- Jeder eingetragene Freiwunsch (alle Prioritäten) wird im Entwurfsraster der
  Generator-Ansicht mit einer Palme in der betreffenden Mitarbeiter-/Tageszelle
  markiert.
- Die Palme ist **ausschließlich eine visuelle Kennzeichnung**. Sie ist ein
  kleines Eckzeichen und ersetzt nie den Zellinhalt; ein eingetragener
  „Frei“-Dienst wird weiterhin als „Frei“ angezeigt. Sie erzeugt keinen Eintrag
  in `shifts` oder im Entwurf.
- Sie ist unabhängig von der Erfüllung sichtbar. Ist der Wunsch nicht erfüllt,
  erhält die Palme einen roten Ring; der Tooltip nennt Priorität und
  „erfüllt“/„nicht erfüllt“. Die Liste „Freiwünsche“ der Ergebnisübersicht zeigt
  für jeden Wunsch 🌴 mit Erfüllungsstatus.
- Die Wünsche werden bei jedem Laden des Entwurfs live aus `free_requests`
  gelesen (`DraftDetail.wishes`). Die Markierung bleibt dadurch nach manueller
  Bearbeitung, „Erneut prüfen“ und erneutem Öffnen erhalten.
- Fachliche Regeln und Prioritäten der Freiwünsche bleiben unverändert.

## 7. Optimierungsziele und Bewertung

Reihenfolge: Besetzung → faire Erfüllungsquote → Abweichung vom Soll →
Schichtmix → Wochenenden → Normal-Wünsche → ungünstige Folgen.

| Term | Gewicht |
|---|---:|
| Unbesetzte Stelle (je Person) | 100 000 |
| Fairness: Σ ((Quote − Ø Quote) × Soll / 8 h)² | 1 000 |
| Über Soll, je Stunde | 40 |
| Unter Soll, je Stunde | 2 |
| Schichtmix (Abweichung² vom bedarfsanteiligen Erwartungswert) | 30 |
| Nachtanteil (Abweichung² proportional zu Diensten) | 60 |
| Wochenenden (Abweichung² vom Mittel) | 50 |
| Geteiltes Wochenende | 40 |
| Wichtig-Wunsch verletzt | 5 000 |
| Normal-Wunsch verletzt | 800 |
| Rückwärtsrotation (Tag → Früh) | 30 |
| Schichtwechsel zwischen zwei Arbeitstagen | 10 |
| Einzelne Nacht | 120 |
| Dritte Nacht in Folge | 150 |
| Einzelner Arbeitstag | 25 |
| Einzelner freier Tag zwischen Diensten | 15 |
| Sechster Arbeitstag in Folge | 60 |

Umsetzung: `domain/scoring.rs`, Gewichte in `Weights`.

## 8. Algorithmus

1. **Laden:** Mitarbeiter, fixierte Einträge im Ladefenster, Freiwünsche.
2. **Machbarkeitsprüfung** (`feasibility.rs`): planbare Mitarbeiter, Berechtigte je
   Schicht, zu besetzende/offene Stellen, verteilbare Stunden vs. Restsoll und
   Obergrenzen, garantierte Lücken je Tag und Schicht, Tageskapazität, Nachtpool,
   Auswirkungen von Urlaub/Krank, Sperren und fixierten Diensten.
3. **Konstruktion** (deterministisch): Tag für Tag; knappste Schicht zuerst
   (Kandidaten / Restbedarf); Kandidat mit minimalen Grenzkosten; harte Regeln
   inkl. Vorausschau auf fixierte Einträge.
4. **Lokale Suche** (Simulated Annealing): Move, Swap, Block-Swap (2–3 Tage),
   Repair mit Verdrängungskette. Jeder Zug wird nur übernommen, wenn alle harten
   Regeln für die betroffenen Mitarbeiter (±7 Tage) eingehalten sind.
5. **Unabhängige Validierung** (`validate.rs`).

Gleicher Seed + gleiche Daten → identischer Plan. Der Seed wird im Entwurf gespeichert.
Laufzeit (Release, 15 Mitarbeiter × 31 Tage, 30 000 Iterationen): unter 0,2 s.

## 9. Statusdefinitionen

| Status | Bedingung | Übernahme |
|---|---|---|
| `Complete` | alle Stellen besetzt, keine harte Regelverletzung durch Entwurfsdienste, Validierung bestanden | nach ausdrücklicher Benutzeraktion |
| `Incomplete` | mindestens eine Stelle unbesetzt, keine harte Regelverletzung | nur nach Pflicht-Checkbox mit Anzeige der Lücken |
| `Invalid` | harte Regelverletzung durch generierte oder manuell bearbeitete Entwurfsdienste oder fehlgeschlagene fachliche Validierung | **nicht möglich** |

Nur Hinweise (verhindern `Complete` nicht): Unterschreitung des Solls, nicht
erfüllte Normal-Wünsche, ungünstige Verteilung, fehlende Feiertage, Abweichung
vom Orientierungswert, bestehende Verstöße in fixierten Diensten.

### Aktualität (unabhängig vom Status)

Ein Entwurf ist **veraltet**, wenn sich die produktiven Ausgangsdaten im
Ladefenster seit der Generierung bzw. letzten Prüfung geändert haben
(Fingerprint-Konflikt `BASE_CHANGED`). Ein Fingerprint-Konflikt ist **kein**
fachlicher Regelverstoß und führt nicht zu `Invalid`. Ein veralteter Entwurf ist
nicht übernahmefähig, bis „Erneut prüfen“ erfolgreich abgeschlossen wurde.
Bei „Erneut prüfen“ wird der Entwurf nicht automatisch verändert; Kollisionen mit
neuen Einträgen erscheinen als Fehler (`Invalid`).

## 10. Generate- und Apply-Ablauf

**Generieren / Neu generieren** (schreibt nur in die Entwurfstabellen):

1. Monat lesen → 2. Mitarbeiter und Berechtigungen laden → 3. Ausschlüsse und
Inaktive berücksichtigen → 4. fixierte Einträge laden → 5. Freiwünsche
berücksichtigen → 6. Stunden berechnen → 7. Regeln anwenden → 8. Stellen besetzen
→ 9. Lücken kennzeichnen → 10. unabhängig validieren → 11. Entwurf speichern →
12. Ergebnis anzeigen.

„Neu generieren“ erzeugt einen **zusätzlichen** Entwurf; bestehende Entwürfe
bleiben erhalten.

**Übernehmen** (eine Transaktion, `BEGIN IMMEDIATE`):

1. Lebenszyklus ≠ Entwurf → Abbruch.
2. Fingerprint ≠ gespeichert → Abbruch, Entwurf als veraltet markieren, `BASE_CHANGED`.
3. Fachliche Validierung serverseitig → bei Fehlern Abbruch.
4. Lücken ohne Bestätigung → Abbruch.
5. `INSERT` aller Entwurfsdienste in `shifts`; existiert bereits ein Eintrag →
   Rollback des gesamten Vorgangs (nie überschreiben).
6. Status „Übernommen“, `applied_at` setzen.
7. Andere offene Entwürfe desselben Monats als veraltet markieren.

In jedem Abbruchfall bleibt `shifts` unverändert. Einen Parameter zum Umgehen der
Fingerprint-Prüfung gibt es nicht.

**Verwerfen:** Status „Verworfen“, Entwurf bleibt einsehbar.
**Löschen:** nur Status „Entwurf“ oder „Verworfen“; übernommene Entwürfe bleiben
als Nachweis erhalten.

## 11. Datenbankstruktur

Migrationen über `PRAGMA user_version` (`src-tauri/src/migrations.rs`):

- Vor jeder Migration einer Datenbank mit Daten: Sicherung per `VACUUM INTO`
  nach `<app_data>/backups/dienstplan-v{n}-{Zeitstempel}.db` inkl. `quick_check`.
  Ohne erfolgreiche Sicherung keine Migration.
- Jede Migration in eigener Transaktion, idempotent, rein additiv.

**Migration v1**

`employees` (neue Spalten): `individual_day INTEGER NOT NULL DEFAULT 0`,
`exclude_from_auto_planning INTEGER NOT NULL DEFAULT 0`,
`auto_planning_note TEXT NOT NULL DEFAULT ''`.

`schedule_drafts`: `id`, `plan_year`, `plan_month`, `status`
(Entwurf | Übernommen | Verworfen), `title`, `generator_version`, `seed`,
`config_json`, `report_json`, `base_fingerprint`, `is_stale`, `stale_since`,
`validated_at`, `created_at`, `updated_at`, `applied_at`.

`schedule_draft_assignments`: `id`, `draft_id` (FK, CASCADE), `employee_id`
(FK, CASCADE), `shift_date`, `shift_type`, `source` (generiert | manuell),
`created_at`, `updated_at`, `UNIQUE(draft_id, employee_id, shift_date)`.

Ein Entwurf enthält nur Arbeitsdienste. Fixierte Einträge werden beim Öffnen live
aus `shifts` gelesen.

## 12. Technische Architektur

```text
src-tauri/src/
  database.rs        Basisschema, CRUD-Kommandos
  migrations.rs      Versionierte Migrationen + Sicherung
  domain/            Fachlogik ohne SQL und Tauri
    model.rs         Typen, Schichtdefinitionen, Profile, Konfiguration
    calendar.rs      Monat, Ladefenster, Werktage, ISO-Wochen, Minutenachse
    targets.rs       Monatssoll, Gutschrift, Restsoll, Obergrenze
    rules.rs         Planungszustand + inkrementelle harte Regeln (Generator)
    scoring.rs       Bewertungsfunktion
    feasibility.rs   Machbarkeitsprüfung
    generator.rs     Konstruktion + lokale Suche, Diagnose offener Stellen
    validate.rs      Unabhängige Validierung (eigener Sequenz-Scan)
  scheduler/         Datenzugriff und Tauri-Kommandos
    repository.rs    SQLite: Planungsdaten, Fingerprint, Entwürfe, Übernahme
    commands.rs      Tauri-Kommandos (dünne Hülle, Ausführung in spawn_blocking)
    tests.rs             Tests Planung/Validierung
    repository_tests.rs  Tests Entwürfe/Übernahme (temporäre SQLite)
```

### Tauri-Kommandos

| Kommando | Parameter | Rückgabe | Schreibt |
|---|---|---|---|
| `check_planning_feasibility_command` | `year`, `month` | `FeasibilityReport` | nein |
| `generate_schedule_draft_command` | `year`, `month`, `onProgress` (Channel) | `DraftDetail` | nur Entwurfstabellen |
| `list_schedule_drafts_command` | `year?`, `month?` | `DraftSummary[]` | nein |
| `get_schedule_draft_command` | `draftId` | `DraftDetail` | markiert ggf. „veraltet“ |
| `update_draft_assignment_command` | `draftId`, `employeeId`, `date`, `shiftType \| null` | `DraftDetail` | nur Entwurf |
| `validate_schedule_draft_command` | `draftId` | `DraftReport` | nur Bericht |
| `revalidate_schedule_draft_command` | `draftId` | `DraftDetail` | Bericht, Fingerprint, `is_stale = 0` |
| `apply_schedule_draft_command` | `draftId`, `acknowledgedIncomplete` | `ApplyResult` | `shifts` (Transaktion) |
| `discard_schedule_draft_command` | `draftId` | `DraftSummary` | Status „Verworfen“ |
| `delete_schedule_draft_command` | `draftId` | – | löscht Entwurf |

`ApplyResult.outcome`: `applied`, `baseChanged`, `stale`, `invalid`,
`incompleteNotAcknowledged`, `collision`, `notDraft`.

`update_draft_assignment_command` lehnt ausgeschlossene Mitarbeiter, fixierte
Zellen, Tage außerhalb des Monats und nicht offene Entwürfe ab. Andere
Regelverstöße werden gespeichert und machen den Entwurf `Invalid`.

Jede Generierung verwendet einen neuen Seed; „Neu generieren“ liefert daher
einen anderen, ebenfalls gespeicherten Entwurf.

Die Validierung nutzt **nicht** die Regelprüfung des Generators (`rules.rs`),
sondern prüft den vollständigen Plan je Mitarbeiter mit eigener Implementierung.
Gemeinsam genutzt werden nur Datendefinitionen (Schichtzeiten, Profile, Kalender,
Sollformel).

### Frontend

```text
src/
  constants/shifts.ts          Diensttypen inkl. „Tag“, Stunden, Farben, Uhrzeiten, Bedarf
  types/planning.ts            Spiegel der Rust-Typen
  api/planning.ts              invoke-Wrapper (Fortschritt über Tauri-Channel)
  components/
    ScheduleGenerator.tsx/.css Generator-Ansicht
    generator/
      DraftList.tsx            gespeicherte Entwürfe des Monats
      ProgressPanel.tsx        Ladezustand mit Fortschritt
      SummaryCards.tsx         Status, benötigte/besetzte/offene Plätze, Mitarbeiter, Prüfbericht
      DraftGrid.tsx            Entwurfsraster, fixierte Zellen gesperrt, Besetzungszeilen je Schicht
      CellEditor.tsx           manuelle Bearbeitung einer Entwurfszelle
      HoursTable.tsx           Soll, Gutschrift, fixiert, Entwurf, Gesamt, Abweichung, Δ 176 h
      ConflictList.tsx         offene Besetzungen mit Begründung, Fehler/Warnungen/Hinweise
      WishList.tsx             Freiwünsche und Erfüllung
      FeasibilityPanel.tsx     Machbarkeitsprüfung
      ApplyDialog.tsx          Übernahme mit Pflicht-Checkbox bei offenen Besetzungen
      ConfirmDialog.tsx        Bestätigungsdialoge
```

Einstieg: Navigationspunkt „Generator“ und Button „Automatisch planen“ in der
Dienstplanansicht (übernimmt den angezeigten Monat).

Schaltflächen: **Generieren** (bzw. **Neu generieren**, wenn bereits ein offener
Entwurf existiert – mit Hinweisdialog, der bisherige Entwurf bleibt erhalten),
**Machbarkeit prüfen**, **Übernehmen**, **Erneut prüfen**, **Verwerfen**,
**Löschen**. Während der Generierung sind alle Aktionen gesperrt (keine
Mehrfachauslösung); Fehler werden verständlich angezeigt, der Dienstplan bleibt
dabei unverändert.

„Übernehmen“ ist nur aktiv, wenn der Entwurf offen, aktuell und nicht `Invalid`
ist; der Grund einer Sperre wird angezeigt. Ausgeschlossene Mitarbeiter und
fixierte Zellen sind im Entwurfsraster nicht bearbeitbar.

### Besetzungszeile im Dienstplan

Unter den Mitarbeiterzeilen der normalen Dienstplanansicht zeigt eine schmale
Zeile je Tag die Besetzung `Ist/9` (live aus `shifts`, alle Mitarbeiter).
Unterbesetzte Tage sind rot, überbesetzte gelb markiert; der Tooltip zeigt die
Werte je Schicht und die offenen Plätze. Offene Besetzungen bleiben dadurch auch
nach der Übernahme eines unvollständigen Entwurfs sichtbar. Monate ohne Planung
zeigen durchgehend offene Besetzung.

## 13. Tests

`cargo test` im Verzeichnis `src-tauri` – ausschließlich erfundene Daten und
temporäre SQLite-Dateien. Jeder Generatortest wird durch die unabhängige
Validierung bestätigt. Abgedeckt sind u. a.: tägliche Besetzung, Profile,
individueller Tagdienst, Ausschlüsse, 11-h-Ruhezeit (inkl. Nacht über
Mitternacht), Nachtblock-Regel (inkl. Monatsgrenzen), Folgetage, Nächte am Stück,
ISO-Woche, Sollstunden, +8-h-Grenze, Urlaub/Krank, Freiwünsche, fixierte Dienste,
bestehende Verstöße, unvollständige und ungültige Entwürfe, Determinismus,
Migrationen.

Stand: 51 Tests (6 Migration, 1 Seed-Import, 33 Planung und
Validierung, 11 Entwürfe, Übernahme und Wunschfrei-Markierung) – alle bestanden.

Frontend: `npm run build` (TypeScript-Prüfung + Vite-Produktionsbuild).
Gesamtanwendung: `npx tauri build --no-bundle`.

Entwicklungshilfe: `cargo test print_sample_plan -- --ignored --nocapture` gibt
einen Beispielplan als Textraster aus.

## 14. Manuelle Prüfliste (Frontend)

1. Mitarbeiterverwaltung: Für die betroffenen Mitarbeiter „Von automatischer
   Dienstplanung ausschließen“ aktivieren und Grund eintragen → Kennzeichen
   „Nicht auto-geplant“ erscheint in der Liste.
2. Profil „Individuell“: Häkchen „Tagdienst“ setzen/entfernen, speichern,
   erneut öffnen → Wert bleibt erhalten.
3. Dienstplan → „Automatisch planen“ → Generator öffnet mit dem angezeigten Monat.
4. „Machbarkeit prüfen“ → Kennzahlen und ausgeschlossene Mitarbeiter erscheinen.
5. „Generieren“ → Fortschrittsbalken, Buttons gesperrt; danach Status,
   Kennzahlen, Raster, Stunden, Freiwünsche und Prüfbericht.
6. Ausgeschlossene Mitarbeiter haben keine Entwurfsdienste und sind im Raster
   nicht anklickbar.
7. Zelle eines planbaren Mitarbeiters anklicken → Schicht ändern → Bericht
   aktualisiert sich; z. B. Spät gefolgt von Früh → Status `Invalid`,
   „Übernehmen“ gesperrt mit Begründung. Änderung zurücknehmen.
8. App schließen und neu starten → Entwurf ist im Generator weiterhin vorhanden.
9. Im Dienstplan einen Eintrag im Planungsmonat ändern → Generator: Entwurf
   „Veraltet“, „Übernehmen“ gesperrt → „Erneut prüfen“ → wieder aktuell.
10. „Neu generieren“ → Hinweisdialog; zweiter Entwurf erscheint in der Liste.
11. „Übernehmen“ → Bestätigung; bei offenen Besetzungen ist die Checkbox
    Pflicht. Danach Dienstplan: Dienste eingetragen, Besetzungszeile zeigt
    `9/9` bzw. offene Plätze; der andere Entwurf ist „Veraltet“.
12. „Verwerfen“ und „Löschen“ eines nicht übernommenen Entwurfs; übernommene
    Entwürfe lassen sich nicht löschen.
13. Bestehende Funktionen: Mitarbeiter anlegen/bearbeiten/löschen, Freiwünsche,
    manuelle Dienste (inkl. neuem Typ „Tag“), Wochenstunden-Leiste.
14. Wunschfrei-Markierung: Freiwünsche mit Normal, Wichtig und Fest anlegen →
    Generieren → jede betroffene Zelle zeigt 🌴 in der linken oberen Ecke; der
    Zellinhalt („Frei“, Dienst oder leer) bleibt unverändert lesbar.
15. Einen Dienst manuell auf einen Normal-Wunsch legen → 🌴 bleibt, erhält einen
    roten Ring; Tooltip und Liste „Freiwünsche“ zeigen „nicht erfüllt“.
    Dienst wieder entfernen → „erfüllt“.
16. „Erneut prüfen“ sowie App neu starten und Entwurf erneut öffnen → alle 🌴
    sind weiterhin vorhanden.

## 15. Bekannte Grenzen

- Feiertage werden nicht berücksichtigt (keine Feiertagsverwaltung).
- Die Gewichte der Bewertung sind Startwerte; sie sind zentral in `Weights`
  hinterlegt und können nach Praxiserfahrung angepasst werden.
- Das bestehende Dienst-Auswahlfenster der normalen Dienstplanansicht
  (`shift-modal`) hat keine eigenen CSS-Regeln; das ist unabhängig vom
  Generator und wurde nicht verändert.

---

## 16. Phase 6 – Positionsbasierte Planung (in Umsetzung)

Verbindliche Entscheidungen E1–E15 (Freigabe Phase 6):

| Nr. | Entscheidung |
|---|---|
| E1 | IK3 ist eine eigenständige Schicht mit genau einer Position. |
| E2 | Personalbedarf nur auf Positionsebene; Schichtbedarf = Summe der Positionen. |
| E3 | Arbeitstage werden an der Schicht konfiguriert. |
| E4 | Nachtregeln sind eine Eigenschaft der Schicht (`night_rules`), nicht an einen Namen gebunden. |
| E5 | Positionsfarbe hat Vorrang, sonst Schichtfarbe; IK3 in deutlich anderem Hellgrün als Urlaub. |
| E6 | Nur die Positionsberechtigung entscheidet; das alte Schichtprofil bleibt gespeichert und sichtbar, ohne Planungswirkung. |
| E7 | Alle Positionsberechtigungen starten auf „Nein“; Vergabe manuell (Berechtigungsmatrix). |
| E8 | Der Entwurf 12/2026 (altes Modell) wird gekennzeichnet und für Übernahme und erneute Prüfung gesperrt. |
| E9 | Altdienste ohne Position bleiben sichtbar (Warnung), zählen nicht zur Positionsbesetzung. |
| E10 | Positionskürzel und Schichtzeiten werden je Dienst historisch gespeichert. |
| E11 | Änderungen an Schicht-/Positionsdefinitionen lassen offene Entwürfe veralten. |
| E12 | Ausgewogene Verteilung über berechtigte Positionen als weiches Ziel. |
| E13 | Palme größer, mittig, zweizeilig über Kürzel bzw. „Frei“; roter Ring bei Nichterfüllung. |
| E14 | Kürzel IK1N vorläufig; jederzeit über die Verwaltung änderbar. |
| E15 | Frei, Urlaub, Krank bleiben feste Abwesenheitsarten. |

Ausgangskonfiguration (wird als Daten angelegt, nicht im Code):

| Schicht | Zeit | Arbeitstage | Farbe | Positionen (Bedarf je 1) |
|---|---|---|---|---|
| Früh | 06:00–14:00 | Mo–So | `#f2c65f` | LF, IK1F, IK2F |
| Spät | 14:00–22:00 | Mo–So | `#df9b55` | LS, IK1S, IK2S |
| Nacht | 22:00–06:00 | Mo–So, Nachtregeln | `#8fb4e3` | LN, IK1N |
| IK3 | 08:00–16:00 | Mo–Fr | Hellgrün | IK3 |

Tagesbedarf: Mo–Fr 9, Sa/So 8. Planungseinheit: Kalendertag × Position.

### Umsetzungsstand

| Schritt | Inhalt | Stand |
|---|---|---|
| 1 | Datenmodell und Typen (`domain/catalog.rs`, `src/types/catalog.ts`), Sperre der Generierung während der Umstellung | erledigt |
| 2 | Migration v2 und Repository | erledigt |
| 3 | Schicht- und Positionsverwaltung | erledigt |
| 4 | Mitarbeiterberechtigungen und Berechtigungsmatrix | erledigt |
| 5 | Positionsbasierte unabhängige Validierung | erledigt |
| 6 | Positionsbasierter Generator | erledigt |
| 7 | Positionsbasierte Dienstplanansicht (Monatsansicht) | erledigt |
| 8 | Laufzeittest, Berechtigungsschutz bei manuellen Eintragungen, Monatsziel 176 h | erledigt |
| 9 | Berechtigungsmatrix zeigt neue Schichten, Wunschanzeige, Dashboard-Sortierung | erledigt |
| P7-1 | Ausgewogene Optimierung der Dienstverteilung (Phase 7, Schritt 1) | erledigt |
| P7-2 | Qualitäts- und Belastungsanalyse (Phase 7, Schritt 2) | erledigt |
| – | Produktionsbuild und Abnahme | offen |

### Datenmodell (Schritt 1)

- `ShiftDefinition`: Name, Farbe, Beginn/Ende in Minuten (Ende ≤ Beginn = endet
  am Folgetag), Arbeitstage als Bitmaske (Bit 0 = Montag), `night_rules`,
  aktiv, Sortierung. Dauer wird berechnet und unterstützt beliebige Längen.
- `Position`: Kürzel (eindeutig, ohne Leerzeichen), Name, Schicht, optionale
  Farbe, Bedarf, aktiv, Sortierung.
- `PositionPermission`: Mitarbeiter × Position × erlaubt; fehlender Eintrag = Nein.
- `PositionSnapshot`: historische Angaben eines Dienstes (Kürzel, Beginn,
  Dauer, Nachtregeln).
- `PlanningCatalog`: Bedarf je Position und Tag (0 außerhalb der Arbeitstage
  oder bei Inaktivität), Tagesbedarf als Summe, Schichtbedarf als Summe der
  aktiven Positionen, Strukturprüfung (eindeutige Kürzel, gültige Schicht).
- Planungsmodell eines Entwurfs: 1 = alt (Schichttypen), 2 = positionsbasiert.
- Sperre: `ensure_generation_allowed()` lehnt die Generierung ab, bis der
  positionsbasierte Generator fertig ist; bestehende Entwürfe und der
  Dienstplan bleiben unverändert.

### Migration v2 und Repository (Schritt 2)

Migration v2 (`migrations.rs`, eine Transaktion, wiederholbar, nur ergänzend;
vorher Sicherung per `VACUUM INTO` mit `quick_check`):

- Neue Tabellen `shift_definitions`, `positions` (Kürzel eindeutig ohne
  Groß-/Kleinschreibung, Schicht per FK `ON DELETE RESTRICT`) und
  `employee_position_permissions` (FK mit CASCADE; fehlender Eintrag = Nein).
- Ausgangskonfiguration nur bei leerem Katalog: Früh, Spät, Nacht (Nachtregeln),
  IK3 (Mo–Fr, `#c4ee8f`) mit LF, IK1F, IK2F, LS, IK1S, IK2S, LN, IK1N, IK3,
  Bedarf je 1, Positionsfarbe leer (= Schichtfarbe). Keine Berechtigungen.
- `shifts`: `position_id`, `snapshot_code`, `snapshot_start_min`,
  `snapshot_duration_min`, `snapshot_night_rules` (historische Angaben, E10).
  Altdienste erhalten die Zeiten des alten Modells; „Tag“ an Mo–Fr wird IK3
  zugeordnet, alle übrigen bleiben ohne Position (E9).
- `schedule_draft_assignments.position_id`; `schedule_drafts.planning_model`
  (bestehende Entwürfe = 1, altes Modell).
- Bei einem Fehler wird die gesamte Migration zurückgerollt; die
  Schemaversion bleibt unverändert (getestet).

Repository (`scheduler/catalog_repository.rs`):

- Schichten und Positionen anlegen, bearbeiten, umbenennen, aktivieren,
  deaktivieren; Löschen nur ohne abhängige Daten (Schicht: keine Positionen;
  Position: keine Dienste und keine Entwurfsdienste), sonst Hinweis auf
  Deaktivierung. Jede Änderung markiert offene Entwürfe als veraltet (E11).
- Einsatzberechtigungen einzeln oder als Matrix (ganz oder gar nicht).
  Inaktive Positionen können nicht neu zugewiesen werden; gespeicherte
  Berechtigungen bleiben bei Deaktivierung und Änderungen an anderen
  Positionen erhalten.
- Der Fingerprint umfasst zusätzlich Positionsbezug der Dienste sowie alle
  Schicht- und Positionsdefinitionen.
- Entwürfe im alten Planungsmodell (E8): Ansehen, Verwerfen und Löschen
  möglich; Bearbeiten, Prüfen, „Erneut prüfen“ und Übernehmen gesperrt
  (Übernahme-Ergebnis `legacyModel`).

### Übergangsbetrieb: bisheriger Generator auf Schema v2 (Entscheidungen T1–T5)

Bis die positionsbasierte Planung fertig ist, ist der bisherige Generator
(Schichttypen Früh/Tag/Spät/Nacht) wieder freigegeben – ausschließlich im
**Übergangsmodell**.

| Planungsmodell | Bedeutung | Bearbeiten / Prüfen / Übernehmen |
|---|---|---|
| 1 | Entwürfe aus der Zeit vor Schema v2 | gesperrt (E8); nur Ansehen, Verwerfen, Löschen |
| 2 | positionsbasierte Planung (reserviert, Phase 6 Schritt 6) | erlaubt |
| 3 | Übergangsmodell: Schichttypen nach Schema v2 (T1) | erlaubt |

- Der Generator erzeugt nur Modell 3 und verwendet weiterhin die alten
  Schichtprofile und individuellen Berechtigungen. Positionen,
  Positionsberechtigungen und der Katalog werden weder gelesen noch
  verändert; IK3 wird nicht eingeplant (keine `position_id`).
- **Tagdienst nur Montag bis Freitag (T3).** Tagesbedarf Mo–Fr 9, Sa/So 8
  (Dezember 2026: 271 Plätze). Ein manuell eingetragener Tagdienst am
  Wochenende ist ein Fehler (`SHIFT_NOT_ON_WORKDAY`) und macht den Entwurf
  `Invalid`. Die Besetzungszeile im Dienstplan zeigt Soll 9 bzw. 8.
- Bei der Übernahme speichert jeder Dienst Kürzel und Zeiten des
  Schichttyps (`snapshot_*`), `position_id` bleibt NULL (T2).
- Übernommene Übergangsdienste bleiben nach der späteren Umstellung
  Altdienste ohne Position und werden nicht automatisch umgedeutet (T4).
- Keine automatischen Ausschlüsse; alle aktiven Mitarbeiter sind verfügbar (T5).
- Gespeicherte Konfigurationen ohne Arbeitstage-Angabe bleiben lesbar
  (Standard: jeder Tag).
- Ein gezielter Suchzug verlagert Dienste von Wunschtagen (Normal/Wichtig)
  auf freie Mitarbeiter; Regeln und Gewichte sind unverändert.

### Schicht- und Positionsverwaltung (Schritt 3)

Menüpunkt **„Schichten & Positionen“** (`ShiftPositionManagement.tsx`, Dialoge in
`components/catalog/`). Die Oberfläche nutzt ausschließlich die
Repository-Funktionen aus Schritt 2 über die Kommandos in
`scheduler/catalog_commands.rs`; jede Änderung liefert die aktuelle Übersicht
(`catalog_overview`) mit berechneten Werten zurück.

- Je Schicht eine Karte: Farbfeld, Hex-Wert, Zeiten (`22:00–06:00 (+1)`), Dauer,
  Arbeitstage, Nachtregeln, Aktiv-Status, Bedarfssumme der aktiven Positionen.
- Darunter die Positionen: Kürzel in wirksamer Farbe, Name, Farbe (eigene oder
  „Schichtfarbe“), Bedarf, Status, Verwendung (Dienste, Entwurfsdienste,
  Berechtigungen).
- Schichtdialog: Name, Farbwähler und Hex-Feld mit Vorschau, Beginn/Ende mit
  Dauer und Hinweis „endet am Folgetag“, Arbeitstage Mo–So, Nachtregeln
  (bei neuen Schichten über Mitternacht vorbelegt), Aktiv, Sortierung.
  Änderungen an Zeiten, Arbeitstagen oder Nachtregeln erfordern eine
  Bestätigung (offene Entwürfe veralten, Dienste behalten ihre Zeiten).
- Positionsdialog: Kürzel (eindeutig, max. 12 Zeichen, ohne Leerzeichen),
  Name, Schicht, Schichtfarbe übernehmen oder eigene Farbe, Bedarf (ganze
  Zahl ≥ 0; negative Werte lehnt auch das Backend ab), Aktiv, Sortierung.
- Aktivieren/Deaktivieren und Löschen jeweils mit Bestätigung. Ist Löschen
  wegen abhängiger Daten nicht möglich, wird die Deaktivierung angeboten.
- Keine fest hinterlegten Schicht- oder Positionsfarben; alle Farben kommen
  aus der Datenbank. Keine Begrenzung der Anzahl von Schichten/Positionen.
- Der Übergangsgenerator (Modell 3) ist von Katalogänderungen unabhängig.

### Einsatzberechtigungen und Berechtigungsmatrix (Schritt 4)

Grundlage sind die Tabelle `employee_position_permissions` und die
Berechtigungsfunktionen aus Schritt 2 (`set_permission`, `set_permissions`,
`load_permissions`). Neu ist nur die Lesefunktion `permission_matrix` und
die Kommandos in `scheduler/permission_commands.rs`.

- **Mitarbeiterprofil:** Abschnitt „Einsatzberechtigungen“ im Formular
  bestehender Mitarbeiter. Positionen dynamisch aus der Datenbank, nach
  Schicht gruppiert, je Position Ja/Nein. Jede Änderung wird sofort in SQLite
  gespeichert; der Speicherstatus wird angezeigt. Für neu anzulegende
  Mitarbeiter erscheint ein Hinweis (zunächst alle „Nein“).
- **Mitarbeiterliste:** Spalte „Positionen“ mit der Anzahl gültiger
  Berechtigungen (nur aktive Positionen); Tooltip mit den Kürzeln.
- **Berechtigungsmatrix** (eigener Menüpunkt und Button in der
  Mitarbeiterverwaltung): Zeilen = Mitarbeiter, Spalten = Positionen, nach
  Schicht gruppiert und dezent in der Schichtfarbe hinterlegt. Fixierte
  Mitarbeiterspalte und Kopfzeilen, horizontales Scrollen bei vielen
  Positionen, Klick auf eine Zelle schaltet Ja/Nein und speichert sofort,
  Spalte „Freigaben“ je Mitarbeiter, Speicherstatus, Filter für inaktive
  Mitarbeiter. Inaktive Mitarbeiter und Positionen werden gekennzeichnet.
- **Keine** Sammelfreigabe (ganze Zeile/Spalte/alle) – jede Berechtigung wird
  einzeln gesetzt.
- Inaktive Positionen erscheinen nur, solange für sie noch Berechtigungen
  gespeichert sind; sie können nicht neu freigegeben, aber auf „Nein“ gesetzt
  werden.
- Keine Ableitung aus alten Profilen; nicht gespeicherte Kombinationen gelten
  als „Nein“. Die alten Profile bleiben gespeichert und sichtbar, ohne Einfluss
  auf die Positionsberechtigung (E6).
- Der Übergangsgenerator (Modell 3) ignoriert Positionsberechtigungen und plant
  weiterhin nach den alten Profilen.

### Positionsbasierte Validierung (Schritt 5)

Modul `domain/position_validate.rs` prüft Entwürfe im Planungsmodell 2
vollständig und unabhängig vom Generator. Jede Zuweisung wird neu gegen den
aktuellen Datenbankstand aufgelöst (Katalog, Berechtigungen, Mitarbeiter,
fixierte Dienste, Freiwünsche); manuell veränderte oder manipulierte Entwürfe
werden genauso geprüft.

Gemeinsam mit der Validierung des Übergangsmodells (Modell 3) genutzt – keine
doppelte Logik:
- `domain/sequence_rules.rs`: Ruhezeit, Nachtblöcke (max. Nächte, freie
  Tage danach), Arbeitstage am Stück, Dienste je ISO-Woche – auf einer
  absoluten Minutenachse mit beliebigen Schichtlängen; Nachtregeln über die
  Eigenschaft der Schicht.
- `validate::wish_conflict` (Freiwünsche nach Priorität) und
  `validate::assess_hours` (Soll, +8-h-Obergrenze, Hinweise).

**Neue Fehlercodes (Entwurf → `Invalid`):**

| Code | Bedeutung |
|---|---|
| `POSITION_NOT_PERMITTED` | keine ausdrückliche Berechtigung (fehlend oder „Nein“); alte Profile ersetzen sie nicht |
| `POSITION_INACTIVE` | Position oder ihre Schicht ist inaktiv |
| `POSITION_NOT_ON_WORKDAY` | Tag außerhalb der Arbeitstage der Schicht (z. B. IK3 am Wochenende) |
| `UNKNOWN_POSITION` | Positions-ID unbekannt oder Entwurfsdienst ohne Position |
| `UNKNOWN_SHIFT_REFERENCE` | Position verweist auf eine nicht vorhandene Schicht |

Weiterhin gelten u. a. `UNKNOWN_EMPLOYEE`, `OUTSIDE_PLANNING_MONTH`,
`EXCLUDED_EMPLOYEE_ASSIGNED`, `NOT_PLANNABLE_ASSIGNED`,
`FIXED_ENTRY_CONFLICT`, `ABSENCE_OVERLAP`, `DOUBLE_ASSIGNMENT`,
`FEST_WISH_VIOLATED`, `CAP_EXCEEDED` sowie die zeitlichen Regeln.

**Neue Warnungen:**

| Code | Bedeutung |
|---|---|
| `UNFILLED_POSITION` | Position an einem Tag unter ihrem Bedarf (→ `Incomplete`) |
| `POSITION_OVERSTAFFED` | Position über ihrem Bedarf |
| `LEGACY_ENTRY_WITHOUT_POSITION` | produktiver Arbeitsdienst ohne Position (Altdienst); bleibt lesbar mit historischen Zeiten, zählt nicht zur Positionsbesetzung |

Bedarf: je Position und Tag (`demand_on`); inaktive Positionen und Tage
außerhalb der Arbeitstage haben keinen Bedarf. Stunden aus der tatsächlichen
Schichtdauer (Katalog bzw. historische Angaben; Altdienste ohne Angaben mit
den Zeiten des alten Schichttyps). Statuslogik unverändert: `Complete` /
`Incomplete` / `Invalid`; Unterschreitung des Solls und nicht erfüllte
Normal-Wünsche sind nur Hinweise.

Einbindung (`repository.rs`): Für Modell 2 verwenden Laden, Prüfen,
„Erneut prüfen“ und Übernehmen die positionsbasierte Validierung. Der Bericht
steht vollständig in `DraftReport.position`, die Zusammenfassung zusätzlich im
bisherigen Format (`plan`). Die Übernahme speichert Position, Kürzel und
historische Zeiten. Der Fingerprint von Modell 2 umfasst zusätzlich
Einsatzberechtigungen und planungsrelevante Mitarbeiterdaten; Modell 3 (und 1)
behalten ihren bisherigen Fingerprint. Manuelle Bearbeitung von
Modell-2-Entwürfen folgt mit der neuen Oberfläche (Schritt 7).

### Positionsbasierter Generator (Schritt 6)

Modul `domain/position_generator.rs` erzeugt Entwürfe im Planungsmodell 2
vollständig dynamisch aus Katalog und Berechtigungen (keine fest hinterlegten
Schichten, Positionen, IDs oder Mitarbeiter). Planungseinheit: Kalendertag ×
Position, je Position so viele Personen wie ihr Bedarf.

- **Harte Regeln:** ausdrückliche Berechtigung, aktive Position und Schicht,
  Arbeitstage der Schicht, planbare Mitarbeiter, ein Dienst je Tag, fixierte
  Einträge, Urlaub/Krank/Frei, Fest-Wünsche, Obergrenze Soll + 8 h. Die
  zeitlichen Regeln (Ruhezeit, Nachtblöcke, Nächte und Arbeitstage am Stück,
  ISO-Woche, Mitternacht) prüft der Generator mit **demselben** Modul wie die
  Validierung (`sequence_rules`). Lässt sich eine Position nicht regelkonform
  besetzen, bleibt sie offen.
- **Weiche Ziele:** gleichmäßige Dienste je Mitarbeiter (Erfüllungsquote des
  Solls), gleichmäßige Verteilung über die berechtigten Positionen, wenige
  Schicht- und Positionswechsel, Normal-/Wichtig-Wünsche, ausgewogene Nacht-
  und Wochenenddienste, keine Rückwärtsrotation, keine einzelnen Nächte.
- **Verfahren:** deterministische Konstruktion (knappste Position zuerst) und
  lokale Suche (Verschieben, Tauschen, Blocktausch, Reparatur, Wunschzug);
  gleicher Seed → gleicher Plan. Anschließend unabhängige Validierung.
- **Offene Positionen** werden mit Begründung ausgewiesen
  (`DraftReport.positionUnfilled`, z. B. „3× keine Berechtigung, 2×
  Ruhezeit/Folgeregeln“).
- **Laufzeit:** ca. 0,3 s für einen vollständigen Monat (16 Mitarbeiter,
  9 Positionen, Release-Build).

**Manuelle Bearbeitung** (`apply_position_draft_changes`, Kommando
`update_position_draft_command`): Position ändern, Dienst entfernen, offene
Position besetzen, Position an anderen Mitarbeiter übergeben (mehrere
Änderungen atomar). Jede Änderung wird vor dem Speichern unabhängig
validiert; erzeugt sie einen **neuen harten Fehler**, wird sie vollständig
zurückgerollt und mit Begründung abgewiesen. Fixierte Einträge und
ausgeschlossene Mitarbeiter sind gesperrt.

**Oberfläche:** Im Generator wählt man das Planungsmodell
(„Positionsbasiert“ als Standard oder „Übergang (Schichttypen)“).
Positionsentwürfe zeigen je Zelle das Positionskürzel in der Positionsfarbe
(Palme 🌴 oben, Kürzel darunter), je Position eine Besetzungszeile
(`Ist/Soll`; offene Plätze anklickbar zum Besetzen) und im Prüfbericht die
offenen Positionen mit Begründung. Der Bearbeitungsdialog trennt Mitarbeiter,
Tag, Position, Schicht und Dienstzeit.

Die Modelle bleiben getrennt: Modell 3 (Übergang) unverändert, Modell 1
gesperrt.

## 17. Verbindliche Designvorgabe für den positionsbasierten Dienstplan (Schritt 7)

Visuelle Referenz ist die vom Auftraggeber bereitgestellte Kalenderansicht.
Diese Vorgabe ist mit Schritt 7 umgesetzt (siehe Abschnitt „Umsetzung“ am
Ende dieses Kapitels).

### Kalenderkopf

- Kalendertage horizontal.
- Wochentag oberhalb der Datumsangabe.
- Datumsangaben vertikal gedreht (wie in der Referenz).
- Farbliche Hervorhebung des Kopfes: **Sonntag rot**, **Samstag gelb**,
  **Werktage grün**.

### Mitarbeiterbereich

- Mitarbeiternamen links in einer fixierten Spalte.
- Kalendertage horizontal rechts daneben; eine Zelle je Mitarbeiter und Tag.
- In der Zelle steht das konkrete Positionskürzel (z. B. LF, IK1F, IK2F, LS,
  IK1S, IK2S, LN, IK1N, IK3).
- Hintergrundfarbe der Zelle = Positionsfarbe, sonst Schichtfarbe (aus dem
  Datenbankkatalog).

### Abwesenheiten

- Frei, Urlaub und Krank bleiben eigene Eintragungsarten und müssen eindeutig
  erkennbar bleiben.

### Besetzungsanzeige

- Tägliche Besetzung im Verhältnis zum Soll-Bedarf.
- Zusätzlich die einzelnen Positionen mit ihrer jeweiligen Besetzung
  (z. B. `LF 1/1`, `IK1F 0/1`), aufklappbar.

### Ausdrücklich ausgeschlossen

- Die beiden unteren Zeilen der Referenz mit den Bezeichnungen **„aufgeteilt“**
  und **„Zählung“** werden vollständig ignoriert. Sie werden nicht implementiert
  und gehören nicht zum zukünftigen Dienstplan.

### Umsetzung (Schritt 7)

- **Backend:** Modul `domain/schedule_view.rs` liefert mit **einem** Aufruf
  (`get_month_schedule_command(year, month)`) alle Daten eines Monats:
  Kalendertage mit Wochentagsart, Zellen je Mitarbeiter und Tag (Position,
  Altdienst, Frei/Urlaub/Krank), Wunschfrei-Markierungen, Besetzung je
  Position und Tag, Tagessummen, Soll/Ist je Mitarbeiter und Wochenstunden.
  Besetzung und Soll/Ist stammen unverändert aus der positionsbasierten
  Validierung (`validate_positions` ohne Entwurf) – keine zweite Berechnung.
- **Farben:** Positionsfarbe → Schichtfarbe → neutraler Fallback (ungültige
  Farbwerte werden ignoriert). Kopfzeilen- und Zellfarben sind zentrale
  CSS-Tokens (`--sched-*` in `components/schedule/MonthSchedule.css`) mit
  Varianten für dunkles Farbschema.
- **Altdienste** ohne Position erscheinen neutral (gestrichelt, kursiv) und
  zählen nicht zur Besetzung, wohl aber zu den Stunden.
- **Inaktive Positionen/Schichten** erzeugen keinen Bedarf; bestehende Dienste
  darauf bleiben sichtbar und werden in der Übersicht als „inaktiv – zählt
  nicht“ gekennzeichnet, ohne in die Tagessumme einzugehen.
- **Zelldialog:** Positionen gruppiert nach aktiver Schicht; Positionen an
  Nicht-Arbeitstagen oder inaktive Positionen sind gesperrt, fehlende
  Berechtigungen werden markiert. Dazu Frei, Urlaub, Krank und „Eintrag
  entfernen“. Beim Speichern setzt das Backend Kürzel und historische Zeiten
  aus dem Katalog (`insert_shift`/`save_shift`); ein Wechsel zu einer
  Abwesenheit löscht Position und Zeiten.
- **Navigation:** Vor/Zurück und „Aktueller Monat“; Monatslängen, Schaltjahre
  und Jahreswechsel über `MonthContext`.

## 18. Phase 6 / Schritt 8 – Monatsziel 176 h und Berechtigungsschutz

> **Hinweis (Phase 0, Abschnitt 25):** Das einheitliche Monatsziel von 176 h, die Obergrenze von 184 h und die Stundenstatus „Unterdeckung/Soll erreicht/Überschreitung“ gelten für Modell 2 **nur bis zur Umsetzung von Abschnitt 25** und werden dort durch Dienst-Zielbereiche ersetzt (Februar 20–21, übrige Monate 25–26; keine harte Obergrenze). Der Stand des Codes entspricht bis dahin diesem Abschnitt.

### Einheitliches Monatsziel (nur positionsbasiertes Modell 2)

- **Monatsziel = 176 h je aktivem Mitarbeiter**, unabhängig von Monatslänge
  (28–31 Tage) und Wochenstunden. Inaktive Mitarbeiter haben kein
  Planungsziel (0 h, Status „kein Planungsziel“).
- Einzige Berechnungsstelle: `targets::position_monthly_target`; genutzt von
  Generator (`position_generator`), Validierung/Prüfbericht
  (`position_validate`) und Monatsansicht (`schedule_view`, über die
  Validierung). Dadurch zeigen Prüfbericht und Monatsansicht identische Werte.
- Gearbeitet = tatsächliche Dauer der Arbeitsdienste; Gutschrift = 8 h je
  Urlaubs-/Krankheitstag (ein Eintrag je Tag, keine Doppelanrechnung);
  Gesamt = Gearbeitet + Gutschrift; Differenz = Gesamt − 176 h.
- **Status:** unter 176 h „Unterdeckung“, genau 176 h „Soll erreicht“, darüber
  „Überschreitung“ (`targets::position_target_status`). Nur Hinweise (Info);
  `Complete`/`Incomplete`/`Invalid` hängen weiterhin ausschließlich an
  Positionsbesetzung und harten Regeln.
- **Obergrenze** (harte Regel, unverändert Soll + 8 h): 184 h; seit Abschnitt 26 über die Einstellungsseite änderbar (Standard 184 h).
- **Generator:** Die bestehende Kostenfunktion (Erfüllungsquote Gesamt/Ziel,
  Abweichung vom Ziel) arbeitet jetzt mit dem einheitlichen Ziel; Gutschriften
  und fixierte Dienste zählen zu den Gesamtstunden. Bei vergleichbaren
  Bedingungen erhält daher, wer weniger Stunden hat, den Dienst. Es werden nur
  konfigurierte, benötigte Positionen besetzt; fehlende Stunden bis 176 h
  werden als Unterdeckung ausgewiesen, nicht durch zusätzliche Dienste.
- **Veralten:** Die Regelkennung `POSITION_TARGET_RULE` ist Teil des
  Modell-2-Fingerprints; Modell-2-Entwürfe aus der Zeit vor Schritt 8 gelten
  als veraltet und müssen erneut geprüft bzw. neu generiert werden.
- **Wochenstunden** bleiben als Mitarbeiterinformation erhalten. Die
  Wochenleiste der Monatsansicht zeigt die tatsächlichen Wochenstunden mit den
  Wochenstunden laut Profil als reinen Orientierungswert (ausdrücklich nicht
  das Planungsziel). „Planbar“ setzt weiterhin Wochenstunden > 0 voraus
  (`PlanEmployee::is_plannable`, gemeinsam mit Modell 3).
- **Modell 3** (Übergang) bleibt unverändert: Soll aus Wochenstunden,
  bisheriger Fingerprint und Prüfbericht. Modell 1 bleibt gesperrt.

### Berechtigungen bei manuellen Eintragungen

- Backend (`catalog_repository::check_manual_assignment`, aufgerufen beim
  Anlegen und Ändern produktiver Dienste): Mitarbeiter vorhanden und aktiv,
  Position und Schicht aktiv, Arbeitstag der Schicht, **ausdrückliche
  Berechtigung**. Ohne Position sind nur Frei, Urlaub und Krank zulässig.
  Abweisungen mit verständlicher Meldung; bestehende Einträge bleiben
  unverändert.
- Zelldialog: gesperrte Positionen bleiben sichtbar, sind deaktiviert und
  nennen den Grund als Text („gesperrt: keine Berechtigung“, „kein
  Arbeitstag“, „Position inaktiv“, „Mitarbeiter inaktiv“).

### Laufzeittest

Entwicklungsbuilds lesen optional `DIENSTPLAN_DB_PATH` (im Release ohne
Wirkung), damit `tauri dev` gegen eine Datenbankkopie getestet werden kann.

## 19. Phase 6 / Schritt 9 – Matrix, Wunschanzeige, Dashboard-Sortierung

- **Berechtigungsmatrix:** Die Matrix liest bei jedem Öffnen den aktuellen
  Katalog (kein Cache). Spalten sind Positionen; neu ist, dass die Matrix auch
  die Schichten selbst liefert (`PermissionMatrix.shifts`). Eine aktive Schicht
  ohne (aktive) Position erscheint als eigene Gruppe mit dem Hinweis „keine
  Position“, statt stillschweigend zu fehlen. Inaktive Schichten erscheinen nur,
  solange für ihre Positionen noch Berechtigungen gespeichert sind
  (gekennzeichnet). Neue Positionen erzeugen keine Berechtigungszeilen – alle
  stehen auf „Nein“. Bestehende Berechtigungen werden nie angefasst.
- **Wunschanzeige:** `src/lib/wishStatus.ts`. Leere Bestandteile (z. B. die
  fehlende Schichtart im Modell 2) werden nicht mehr angezeigt:
  „nicht erfüllt (fixiert)“ statt „nicht erfüllt (, fixiert)“.
- **Dashboard-Sortierung:** `src/lib/employeeOrder.ts`, einmal zentral für
  Dienstplanmatrix, Wochenleiste und Soll/Ist: Familienname, Vorname, ID mit
  `Intl.Collator("de-DE")`. Keine Speicherung, keine Migration; andere
  Bereiche (Mitarbeiterverwaltung, Berechtigungsmatrix) behalten ihre Reihenfolge.
- **Frontend-Tests:** `npm run test:ui` (`node --test tests/ui/`, ohne zusätzliche
  Abhängigkeit) für die reine Logik.

## 20. Phase 7 / Schritt 1 – Ausgewogene Dienstverteilung

### Bisheriges Verfahren (bis Phase 6)

Deterministische Konstruktion (Tag für Tag, knappste Position zuerst, Kandidat
mit den geringsten Grenzkosten) und Simulated Annealing (Verschieben, Tauschen,
Blocktausch, Reparatur, Wunschzug). Bewertung mit historisch gewachsenen
Gewichten (Stundenfairness 1 000 je Dienst², Nacht 60, Wochenende 50,
Positionen 15 …). Schwächen: Positionen wurden nur über die *eigenen*
Positionen eines Mitarbeiters ausgeglichen (nicht über den Pool der
Berechtigten je Position), Samstag und Sonntag nur zusammen, keine
Verfügbarkeit, Gewichte um den Faktor 16–70 verschieden. Das Verfahren bleibt
als Profil `Baseline` erhalten; es reproduziert die Ergebnisse vor dem Umbau
exakt (Test mit Fingerabdrücken).

### Neue Bewertung (Profil `Balanced`, Standard)

Modul `position_balance.rs` (gemeinsam für Generator und Prüfbericht):

- **Fairer Anteil** (RAS-Anteilsmatrix): aus Bedarf, Berechtigungen,
  Verfügbarkeit, Gutschriften und festen Diensten. Wer nur wenige Positionen
  darf, bekommt dort mehr, wer viele darf, verteilt sich – ohne dass er
  benachteiligt wird. Nacht-, Samstags- und Sonntagsanteil folgen aus derselben
  Matrix; die Bereiche widersprechen sich daher nicht systematisch.
- **Vier gleichwertige Bereiche** als mittlere quadratische Abweichung in
  Diensten²: Stunden (Teammittel inkl. Gutschrift und fester Dienste), Nacht,
  Wochenende (Samstag und Sonntag getrennt, Mittel), Positionen (je Position
  der Pool der Berechtigten). Gleiche Gewichte, Einheit `unit` = 1 000.
- **Vergleichsgruppen:** nur Mitarbeiter, die planbar, berechtigt und
  tatsächlich verfügbar sind. Ohne Berechtigung wird nicht verglichen.
- **Ergonomie** (weich): Schicht-, Nacht↔Tag-, Positionswechsel,
  Rückwärtsrotation, einzelne und dritte Nächte, isolierte Dienste und freie
  Tage, sechster Tag, getrenntes Wochenende; einschließlich des Übergangs vom
  Vormonat. Gleiche Ereignisse und Gewichte im Generator und im Bericht.
- **Wünsche:** Die Gewichte für Normal- und Wichtig-Wünsche skalieren mit `unit`
  (4 bzw. 16 Einheiten). Ohne Skalierung sank die Erfüllung auf den echten
  Daten von 6/18 auf 0/18 (Nur-Nacht-Mitarbeiter mit hohem fairen Nachtanteil);
  mit 4 Einheiten werden alle 18 erfüllt und die Fairness bleibt in jedem
  Bereich besser als zuvor. Fest-Wünsche bleiben hart.
- **Harte Vorgaben:** offene Positionen kosten 10⁹ (immer vorrangig), alle
  Berechtigungen, Zeit- und Obergrenzenregeln gelten unverändert.
- **Suche:** zusätzlich gezielte Fairnesszüge (Dienst vom größten Überlast zum
  größten Unterlast, je Bereich, nur in der Vergleichsgruppe; Tausch statt
  Verschiebung, wo die Stunden gleich bleiben). Temperatur relativ zu `unit`.
  Deterministisch über den Seed; die Konstruktion ist unverändert.
- **Version:** `POSITION_GENERATOR_VERSION` 2.1.0. Fingerprint und Stale-Logik
  unverändert (die Bewertung beeinflusst nur die Erzeugung, nicht die Gültigkeit).

### Begründung der Gewichte (reproduzierbar)

`unit` (Kosten der mittleren Abweichung von einem Dienst) wurde über einen
Sweep bestimmt (12 Seeds, 3 Testteams, 15 000 Iterationen): Ab `unit` ≈ 900 ist
**kein** Fairnessbereich in irgendeinem Testteam schlechter als im bisherigen
Verfahren; darunter verschlechtert sich die Positionsverteilung im
gleichmäßigen Team (0,28–0,33 gegenüber 0,22). Höhere Werte verbessern die
Fairness kaum weiter, kosten aber Ergonomie (`unit` 4 000: Ergonomie +50 %).
Gewählt: 1 000. Die Gleichwertigkeit der Bereiche belegt der Test
„keine Dimension verdrängt die anderen“: Jeder Bereich allein optimiert
verschlechtert die übrigen deutlich (z. B. „nur Nacht“: Stundenabweichung 3,9
statt 0,06), das ausgewogene Ergebnis liegt in jedem Bereich nahe am besten
Einzelwert.

### Vorher-Nachher (Release, 30 000 Iterationen, 12 Seeds, identische Eingaben)

Kosten = mittlere quadratische Abweichung vom fairen Anteil (Dienste²), für
beide Profile mit derselben Definition gemessen; Ergo = Summe der Ereigniskosten.

| Team | Profil | offen | Stunden | Nacht | Samstag | Sonntag | Positionen | Ergo | Laufzeit |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| team14 | vorher | 0,08 | 3,470 | 13,442 | 0,980 | 0,831 | 1,776 | 4 636 | 202 ms |
| team14 | nachher | 0,00 | 0,583 | 1,016 | 0,353 | 0,434 | 0,242 | 5 248 | 173 ms |
| team14_busy | vorher | 0,50 | 2,211 | 10,209 | 0,982 | 0,816 | 1,577 | 5 970 | 552 ms |
| team14_busy | nachher | 0,08 | 1,595 | 1,453 | 0,611 | 0,692 | 0,378 | 5 533 | 209 ms |
| uniform16 | vorher | 0,00 | 0,059 | 0,120 | 0,771 | 0,792 | 0,177 | 4 283 | 237 ms |
| uniform16 | nachher | 0,00 | 0,059 | 0,109 | 0,167 | 0,094 | 0,173 | 2 719 | 213 ms |

`team14` ahmt die echte Berechtigungslage nach (14 Mitarbeiter, Nur-Nacht,
Nur-eine-Position, breite Profile). Auf einer Kopie der echten Datenbank
(Stand 24.11.2026, 16 aktive Mitarbeiter, 6 Seeds, 30 000 Iterationen):

| Monat | Profil | Stunden | Nacht | Samstag | Sonntag | Positionen | Ergo | Laufzeit |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 12/2026 | vorher | 0,422 | 3,116 | 1,079 | 0,694 | 0,678 | 5 365 | 222 ms |
| 12/2026 | nachher | 0,234 | 0,228 | 0,232 | 0,342 | 0,218 | 3 850 | 256 ms |
| 01/2027 | vorher | 0,234 | 2,503 | 0,762 | 1,162 | 0,615 | 5 392 | 236 ms |
| 01/2027 | nachher | 0,109 | 0,196 | 0,251 | 0,170 | 0,184 | 4 188 | 259 ms |
| 02/2027 | vorher | 0,396 | 3,302 | 0,907 | 0,916 | 0,641 | 5 121 | 208 ms |
| 02/2027 | nachher | 0,250 | 0,127 | 0,228 | 0,244 | 0,178 | 3 719 | 213 ms |

Alle Monate vollständig besetzt (0 offen, 0 Regelverletzungen), Laufzeit
unverändert (0,2–0,3 s). Die absoluten Spannweiten (z. B. Nacht 13–14 Dienste)
bleiben groß, weil nur wenige Mitarbeiter für Nachtpositionen berechtigt sind –
die Kosten gegen den fairen Anteil zeigen die tatsächliche Ausgewogenheit.
Einschränkung: Die Ergonomie ist im Team `team14` um etwa 13 % schlechter
(mehr Nachtblöcke, weil Nächte auf mehr Personen verteilt werden), in den
anderen Teams besser.

### Prüfbericht

`DraftReport.distribution` (nur Modell 2, `distribution.rs`, unabhängig aus dem
fertigen Plan berechnet): je Mitarbeiter Stunden, Differenz zum Ziel,
Nacht/Samstag/Sonntag mit fairem Anteil, Dienste je Position, Wechsel; im Team
Spannweiten je Bereich, Gruppengrößen, Positionsverteilung, Dienstfolgen und
Erläuterungen. Mitarbeiter außerhalb einer Vergleichsgruppe sind dort
gekennzeichnet („–“), es wird keine Gleichverteilung vorgetäuscht. Ältere
Entwürfe ohne Übersicht laden unverändert; „Erneut prüfen“ ergänzt sie.

## 21. Phase 7 / Schritt 2 – Qualitäts- und Belastungsanalyse

Reine Auswertung eines fertigen Plans (`quality.rs`, nur Modell 2). Sie ändert
niemals Dienste, Berechtigungen, Wünsche oder Abwesenheiten und führt keine
neue Prüf- oder Fairnesslogik ein:

| Inhalt | Quelle (wiederverwendet) |
|---|---|
| Regelverletzungen, Warnungen, offene Positionen, Stunden, Monatsziel 176 h, Gutschrift, Status | unabhängige Validierung (`position_validate`) |
| Ist-Werte, faire Anteile, Vergleichsgruppen, Streuung | Verteilungsübersicht (`distribution`, Fair-Share aus `position_balance`) |
| Dienstfolgen mit Datum | Ereignisbestimmung von `position_balance` (`sequence_event_list`; die Zähler der Bewertung werden daraus abgeleitet – Balanced-Ergebnisse bitgenau unverändert) |
| Nachtblöcke, Erholungstage | gleiche Zählweise wie `sequence_rules` (freie Kalendertage ab dem Tag nach der letzten Nacht) |

**Klassen (strikt getrennt):** *Regelverletzung* (harter Fehler, Plan ungültig) –
*ergonomische Auffälligkeit* (einzelne oder dritte Nacht, sechster Arbeitstag,
Wechsel Nacht ↔ Tag) – *zulässige, weniger günstige Dienstfolge* (Schicht-,
Positionswechsel, Rückwärtsrotation, einzelne Arbeits-/freie Tage, getrenntes
Wochenende) – *Abweichung* vom fairen Anteil (kein Fehler) – *Hinweis*
(z. B. keine Einsatzberechtigung). Keine neuen harten Regeln.

**Einordnung der Abweichung** (in Diensten): bis 1 ausgewogen, bis 2 leicht
ungleich, darüber deutlich ungleich. Teamweit zeigt die Analyse die typische
Abweichung je Bereich (Wurzel der vorhandenen mittleren quadratischen
Abweichung); Samstag und Sonntag bleiben getrennt. Nicht vergleichbare
Mitarbeiter (keine Berechtigung/Verfügbarkeit, inaktiv) werden als „–“
dargestellt und lösen keine Abweichungswarnung aus.

**Oberfläche** (`QualityAnalysis.tsx`, ersetzt das Panel „Verteilung im Team“):
1 Teamqualität, 2 Stundenverteilung (bestehende Tabelle), 3 Nacht- und
Wochenendbelastung, 4 Positionsverteilung (Details je Mitarbeiter aufklappbar),
5 Ergonomie und Dienstfolgen (Nachtblöcke und Details aufklappbar),
6 Auffälligkeiten und Regelverletzungen (rot bzw. amber getrennt).

**Ältere Entwürfe:** `DraftReport.quality` hat einen Standardwert; beim Laden
eines nicht veralteten Entwurfs ohne Analyse wird sie rein lesend im Speicher
aus dem gespeicherten Validierungsbericht ergänzt (nichts wird geschrieben).
Veraltete Entwürfe zeigen stattdessen einen Hinweis. Keine Migration.

## 22. Phase 7 / Schritt 3 – Urlaubs- und Feiertagsverwaltung

**Datenmodell (Migration v3, `user_version` 2 → 3, nur neue Tabellen, automatische
Sicherung durch das Migrationsframework):**

| Tabelle | Inhalt |
| --- | --- |
| `app_settings` | Betriebseinstellungen: Bundesland (`holiday_state`), regionale Schalter (`holiday_options`) |
| `employee_work_week` | vertragliche Arbeitstage je Mitarbeiter als Bitmaske (Bit 0 = Montag, 1…127) |
| `vacation_entitlements` | Jahresanspruch und Übertrag je Mitarbeiter und Jahr |
| `vacation_entries` | Urlaubszeiträume (Start, Ende, Status `vorgemerkt`/`genehmigt`/`storniert`, gezählte Tage, Notiz) |
| `company_special_days` | betriebliche Sondertage, technisch getrennt von gesetzlichen Feiertagen |

Es werden **keine Werte vorbelegt**: Arbeitstage, Anspruch, Übertrag und Bundesland
sind leer, bis sie eingetragen werden. Ohne Arbeitstage wird kein Urlaub berechnet
(Pflichtangabe, kein Standardwert); ohne Bundesland gibt es keine Feiertage (die
Oberfläche weist darauf hin). Bestehende Tabellen, Dienste, Berechtigungen und
Entwürfe bleiben unverändert.

**Urlaubsberechnung (`vacation.rs`):** Die Berechnung folgt ausschließlich der
vertraglichen Arbeitswoche, nie dem Dienstplan eines Monats. Je Kalendertag der
Spanne:

- Arbeitstag, kein Feiertag → zählt als 1 Urlaubstag;
- kein Arbeitstag (z. B. Samstag/Sonntag bei Mo–Fr) → zählt nicht;
- Feiertag auf einem Arbeitstag → zählt nicht (kein Abzug);
- Feiertag auf einem ohnehin freien Tag → zählt nicht.

5-Tage-Woche (Mo–Fr), 6-Tage-Woche (Mo–Sa) und frei wählbare Wochentage (z. B.
Di–So oder Mo/Mi/Fr) nutzen dieselbe Bitmaske. Jeder Tag liefert eine
verständliche Begründung für die Vorschau. Urlaub über den Jahreswechsel wird
je Kalenderjahr gezählt. Rest = Anspruch + Übertrag − genommen − genehmigter
kommender Urlaub; vorgemerkter Urlaub wird nicht abgezogen; ohne Anspruch ist der
Rest „–“.

**Feiertage (`holidays.rs`):** eigene regelbasierte Berechnung ohne externe
Bibliothek: Ostersonntag nach Meeus/Jones/Butcher, bundesweite Feiertage und
die Landestabelle der 16 Bundesländer mit Gültigkeit ab Einführungsjahr
(Frauentag BE ab 2019 und MV ab 2023, Weltkindertag TH ab 2019, Reformationstag
in den norddeutschen Ländern ab 2018 sowie einmalig 2017, Buß- und Bettag SN
= Mittwoch vor dem 23. November). Regionale Feiertage (Augsburger Friedensfest,
Mariä Himmelfahrt in Bayern, Fronleichnam in Sachsen/Thüringen) sind
standardmäßig aus und nur per Betriebseinstellung aktivierbar. Unterstützt
werden die Jahre 2017–2100. Einmalige Feiertage außerhalb dieser Regeln
(z. B. der Reformationstag 2017 in allen Ländern, Sondertage) sind nur über
betriebliche Sondertage abbildbar – diese zählen weder als Feiertag im
Urlaub noch in der Feiertagsfairness.

**Integration in die Planung:**

- Genehmigter Urlaub wird beim Laden des Planungsmonats als feste Abwesenheit
  überlagert (`repository::add_approved_vacation`): gezählte Tage →
  `PositionEntryKind::Vacation` (8 h Gutschrift), übrige Tage der Spanne →
  `VacationUncredited` (blockiert die Planung, ohne Gutschrift; im Validator
  ein `AbsenceOverlap`-Fehler bei Diensten). Bestehende Produktiveinträge haben
  Vorrang (keine Doppelgutschrift), ein „Frei“ weicht dem Urlaub.
- Der Generator plant in der gesamten Spanne keine Dienste; manuelle Einträge
  (Dienst/Krank) im genehmigten Urlaub werden vom Backend abgewiesen.
- Das Monatsziel bleibt 176 h; Urlaubsverbrauch (Tage) und Stundengutschrift
  (8 h je gezähltem Tag) sind getrennte Rechnungen.
  (Hinweis: Das Monatsziel von 176 h wird für Modell 2 durch Abschnitt 25 ersetzt; die
  Urlaubs- und Gutschriftsregeln dieses Abschnitts bleiben davon unberührt.)
- Vorgemerkter Urlaub ist nur Anzeige (gelb) ohne Wirkung auf Planung und
  Stunden. Planungsmodell 3 (Übergang) nutzt ab Schritt 4 dieselbe Überlagerung (Abschnitt 23).
- Konsistenzprüfung: Überschneidungen, Dienste im genehmigten Urlaub,
  Arbeitstage/Anspruch fehlen, gespeicherte und neu berechnete Tage weichen ab.

**Feiertagsfairness:** Eigene Kategorie `PublicHoliday` (Dimension „Feiertage“)
im Profil Balanced, gewichtet wie Sonntage (`ScoreWeights.holidays = 1.0`);
verglichen werden nur berechtigte und verfügbare Mitarbeiter (Pool wie bei
Sonntagen). Ein Feiertag am Sonntag erscheint in beiden Kategorien, zählt aber
als ein Dienst (Schichten/Stunden nur einmal). In Monaten ohne Feiertag ist die
Rechnung bitgleich zu vorher (Baseline und Balanced-Fingerabdrücke unverändert).

**Qualitätsbericht:** Feiertagsdienste je Mitarbeiter, fairer Anteil, Abweichung,
Anzahl der Feiertage im Monat (Liste im Teambereich), Belastung im Team; „–“ für
nicht vergleichbare Mitarbeiter; Sonntag und Feiertag getrennt. Ältere Entwürfe
laden weiter (Felder mit Standardwerten).

**Oberfläche:** Menüpunkt „Urlaubsplanung“ (Jahresübersicht, Bundesland und
Sondertage, Arbeitstage und Anspruch je Mitarbeiter, Urlaubserfassung mit
Tagesvorschau, Genehmigen/Vormerken/Stornieren). Monatsansicht: Feiertag rot im
Kopf (auch am Wochenende), Samstag dezent gelb, Sonntag dezent rot; genehmigter
Urlaub grün schraffiert, nicht gezählte Tage der Spanne mit Rahmen, vorgemerkter
Urlaub gelb; Positionsfarben bleiben unberührt.

**Offene Entscheidungen:** Bundesland des Betriebs, regionale Feiertage,
Arbeitstage und Urlaubsansprüche je Mitarbeiter sind vom Betrieb einzutragen
(nichts wurde geraten); Handhabung halber Urlaubstage ist nicht vorgesehen.

## 23. Phase 7 / Schritt 4 – Urlaubsverwaltung absichern

**Modell 3 (Übergang):** Genehmigter Urlaub wird in `load_planning_input` wie in
Modell 2 als feste Abwesenheit überlagert (`EntryKind::Vacation` für gezählte
Tage mit 8 h Gutschrift, neu `EntryKind::VacationUncredited` für die übrigen Tage
der Spanne ohne Gutschrift). Generator, Validator (`AbsenceOverlap`), manuelle
Entwurfsbearbeitung und Entwurfsansicht nutzen dieselben Daten. Bestehende
Produktiveinträge haben Vorrang (keine Doppelgutschrift), „Frei“ weicht dem Urlaub.
Es werden keine `shifts`-Zeilen für Urlaub geschrieben. Der Modell-3-Algorithmus
selbst ist unverändert.

**Veralten von Entwürfen:** Der Basis-Fingerprint enthält die genehmigten
Urlaubstage des Ladefensters, der Modell-2-Fingerprint zusätzlich die Feiertage.
Beides nur, wenn vorhanden – ohne Urlaub/Feiertage bleibt jeder Fingerprint
bitgleich, bestehende Entwürfe werden nicht unbemerkt veraltet. Vorgemerkter
und stornierter Urlaub ändert den Fingerprint nicht.

**Manuelle Wege (Backend, `database.rs`):** Dienst anlegen, ändern, verschieben,
Position oder Mitarbeiter wechseln sowie Krankmeldung werden im genehmigten
Urlaub (ganze Spanne) abgewiesen; „Urlaub“ und „Frei“ bleiben möglich, Löschen
bleibt möglich. Vorgemerkter Urlaub blockiert nichts.

**Konfliktbehandlung:** Eine Genehmigung (neu oder nachträglich, auch beim
Bearbeiten/Verlängern) wird abgelehnt, solange im Zeitraum Dienste oder
Krankmeldungen eingetragen sind; die Fehlermeldung nennt die Tage, es wird
nichts gelöscht oder verschoben. „Frei“-Einträge sind kein Konflikt. Als
„vorgemerkt“ ist der Eintrag trotzdem speicherbar. Überschneidungen (auch
genehmigt/vorgemerkt) werden abgelehnt. Die Arbeitstage lassen sich nicht
entfernen, solange vorgemerkter/genehmigter Urlaub davon abhängt. Storno
behält den Eintrag als Verlauf; Stornierte sind nicht mehr bearbeitbar.
Vor Schritt 4 eingetragene Kollisionen erscheinen weiterhin in den
Auffälligkeiten.

**Vollständigkeit:** `EmployeeVacation.missing` (nur aktive Mitarbeiter:
`workWeek`, `entitlement`, `carryOver`); die Oberfläche zeigt „Einrichtung“ mit
Anzahl vollständiger Mitarbeiter, Feiertagsregion und je Gruppe die betroffenen
Namen. Nichts wird vorbelegt oder aus Dienstplänen abgeleitet. Ein Übertrag von
0 zählt als Angabe; der Übertrag wird nie automatisch aus dem Vorjahr berechnet.

**Jahreswechsel:** Urlaub über den Jahreswechsel erscheint in beiden
Jahresansichten, gezählt wird je Kalenderjahr (Feiertag 1.1. nicht abgezogen).
Änderungen der Feiertagsregion/Arbeitstage lassen gespeicherte Tageszahlen
unangetastet (Verlauf) und werden als Auffälligkeit gemeldet; Bilanz und
Planung nutzen die aktuelle Berechnung.

## 24. Phase 7 / Schritt 5 – Dienstplanfreigabe und Planabschluss

**Entscheidungen (vom Betrieb bestätigt):** Freigabe = prüfen + in den Dienstplan
übernehmen + Monat sperren (das bisherige „Übernehmen“ ohne Freigabe bleibt als
inoffizieller Arbeitsstand unverändert); „freigebende Person“ = vom Benutzer
eingegebener Name mit ausdrücklicher Bestätigung (die App hat kein Benutzer-
oder Rollenmodell, es werden keine Identitäten erfunden); Zurückziehen löscht
keine Dienste, es entsperrt den Monat.

**Status:** Die gespeicherten Entwurfsstatus („Entwurf“, „Übernommen“,
„Verworfen“) bleiben unverändert. Der Freigabestatus wird abgeleitet:
Entwurf, Prüfbereit (keine blockierenden Fehler), Veraltet, Freigegeben,
Zurückgezogen (Verworfen nur als Anzeige). Veraltete, übernommene, verworfene
und Modell-1-Entwürfe können nicht freigegeben werden.

**Prüfung (`release.rs`, ohne eigene Planungslogik):** Wiederverwendet werden
`validate_positions` bzw. `validate` (Modell 3), `analyze_plan` und die
bestehende Übernahme (`apply_body`). Einstufung:

- *Blockierend:* jeder Validierungsfehler (Berechtigung, Ruhezeit, Folgen,
  Urlaub/Abwesenheit, ungültige Mitarbeiter/Positionen …), offene Pflichtpositionen
  (`UnfilledPosition`/`UnfilledSlot`), veralteter oder geänderter Entwurf, Modell 1,
  bereits freigegebener Monat, leerer Plan.
- *Warnung:* ergonomische Auffälligkeiten, deutliche Abweichungen vom fairen
  Anteil, übrige Validierungswarnungen, vorgemerkter Urlaub im Monat. Warnungen
  verhindern die Freigabe nicht; weiche Bewertungen werden nie zu Fehlern.
- *Information:* Anzahl Dienste/Mitarbeiter, genehmigte Urlaube, Feiertage und
  Feiertagsdienste (ein Feiertag am Sonntag zählt einmal als Dienst), Hinweise.

Die Prüfung ist rein lesend und deterministisch (bis auf den Zeitstempel).

**Freigabe:** `approve_draft` läuft in einer `BEGIN IMMEDIATE`-Transaktion:
Entwurf neu laden, Fingerprint/Stale prüfen, erneut validieren und Qualität
auswerten, bei blockierenden Fehlern abbrechen (nichts geändert; bei geänderter
Basis wird der Entwurf als veraltet markiert), Dienste übernehmen, Version samt
unveränderlichem Stand der Dienste und Prüfergebnis schreiben, Commit. Es gibt
kein Zeitfenster zwischen Prüfung und Freigabe; ein Fehler rollt alles zurück.
Name (1–80 Zeichen) und ausdrückliche Bestätigung sind im Backend Pflicht.

**Schutz:** Ein freigegebener Monat ist gesperrt für Dienste anlegen/ändern/
verschieben/löschen, Neugenerierung, Übernahme anderer Entwürfe, zweite
Freigabe (zusätzlich partieller Unique-Index in der Datenbank), genehmigten
Urlaub (anlegen, ändern, stornieren; Vormerkungen bleiben möglich) und das
Löschen von Mitarbeitern mit Diensten in diesem Monat. Änderungen an Stammdaten,
Berechtigungen und Urlaub nach der Freigabe verändern die Version nicht; sie
erscheinen als „Auswirkungen seit der Freigabe“ (fehlender/geänderter/zusätzlicher
Dienst, fehlende Berechtigung, inaktiver Mitarbeiter, genehmigter Urlaub).

**Korrektur und Versionen:** Zurückziehen (Name, optional Grund, Bestätigung)
archiviert die Version und entsperrt den Monat. Die Korrektur erfolgt am
(entsperrten) Dienstplan oder per neuem Entwurf; die **Korrekturversion** entsteht
über „Aktuellen Dienstplan als Korrekturversion prüfen/freigeben“ (nur
positionsbasierte Pläne): gleiche Prüfung, neue Version mit Verweis auf die
vorherige. Die alte Version bleibt samt Stand der Dienste unverändert. Grenze:
Es gibt keine separate „Änderungskopie“-Datenstruktur; während der Korrektur
ist der Plan der normale, bearbeitbare Dienstplan.

**Historie (Migration v4, nur neue Tabellen):** `schedule_releases` (Version,
Status, Quelle, Entwurf, Modell, Fingerprint, Inhalts-Hash, Vorgänger, Freigabe
und Zurückziehung mit Person/Zeit/Grund, Prüfergebnis), `schedule_release_items`
(Stand der Dienste mit Namen/Positionen), `schedule_release_events`
(Ereignisprotokoll). Trigger machen die Historie unveränderlich (kein Löschen,
keine Änderung außer dem einmaligen Übergang „freigegeben → zurückgezogen“).

**Oberfläche:** Bereich „Freigabe“ im Generator (Status, blockierende Fehler,
Warnungen, Informationen, Besetzungsgrad, Qualität, letzte Prüfung, Bestätigungsdialog,
Historie) und Statuszeile in der Monatsansicht.

**Einschränkungen:** Korrekturversion nur für Modell 2; Freigeben und
Zurückziehen benötigen eine ausdrückliche Bestätigung und werden lokal als
„Lokale Planung“ dokumentiert; eine persönliche Identität wird nicht verifiziert.
Zeitstempel werden in UTC gespeichert und lokal angezeigt.


## 25. Phase 7 – Dienstziel-Logik: Zielbereiche statt 176 h (Phase 0, Spezifikation)

**Status:** Spezifikation freigegeben (Phase 0). **Noch nichts implementiert**; Code, Tests und Datenbank sind unverändert. Die Phasen 1 bis 5 (Abschnitt 25.9) sind nicht freigegeben und beginnen erst nach ausdrücklicher Freigabe.

Dieser Abschnitt ersetzt für das **positionsbasierte Modell 2** das einheitliche Monatsziel von 176 h samt Obergrenze von 184 h (Abschnitt 18). Bis zur Umsetzung gelten die Regeln aus Abschnitt 18 im Code unverändert weiter.

### 25.1 Geltungsbereich

**Betroffen:** ausschließlich das positionsbasierte Modell 2 (Generator, Validierung/Prüfbericht, Monatsansicht, Qualitätsanalyse, Anzeige der Dienstziele).

**Ausdrücklich außerhalb des Umfangs (unverändert):**

- **Modell 3** (Übergangsmodell) einschließlich seiner Berechnung „Soll = Wochenstunden / 5 × Werktage“, seines Generators, seiner Validierung und seiner Stundenanzeige (`HoursTable`) sowie das gesperrte **Modell 1**.
- Die **Wochenstundenfelder**: Datenbankspalte `weekly_hours`, Eingabe im Mitarbeiterprofil, die Planbarkeitsbedingung „Wochenstunden > 0“ und deren Anteil am Fingerprint. Sie dienen weiter als Information und Planbarkeitsmerkmal.
- Die bestehende Behandlung von **Urlaub, Krankheit und Gutschriften** sowie von Feiertagen: Sie ist nicht Gegenstand dieser Änderung und bleibt unverändert.
- Die **Fairnessbewertung**: Die fairen Anteile leiten sich aus Bedarf und Vergleichsgruppe ab, nicht aus dem Ziel; sie bleibt unverändert.
- Die **Freigabe- und Sperrmechanik** (Abschnitt 24); eine Benutzerverwaltung gibt es nicht mehr.

### 25.2 Zielbereiche (bestätigte Vorgabe)

| Monat | Zielbereich Dienste je Person |
| --- | --- |
| **Februar** (28 Tage) | **20–21** |
| **Februar** (29 Tage, Schaltjahr) | **20–21** (derselbe Bereich) |
| alle übrigen Monate (30 und 31 Tage) | **25–26** |

- Der Februar-Sonderfall wird allein an der **Monatsnummer 2** erkannt. Das Schaltjahr ändert den Bereich nicht.
- Die Zielbereiche gelten **einheitlich für alle aktiven Mitarbeitenden**. Es gibt **keine individuellen Ausnahmen**. Inaktive Mitarbeitende haben keinen Zielbereich (Status „kein Planungsziel“, wie bisher).
- Die 40-Stunden-Woche und das daraus abgeleitete Stunden-Soll sind für Modell 2 **nicht** mehr Planungsgrundlage. Es gibt für Modell 2 kein Soll in Stunden mehr.
- Die Zielbereiche haben **eine einzige Berechnungsstelle** (Funktion „Monat → Zielbereich“), die von Generator, Validierung und Anzeige gemeinsam genutzt wird (Umsetzung Phase 1).

### 25.3 Begriffe und abgeleitete Größen

- **Dienst:** ein eingetragener Arbeitsdienst der Person im Kalendermonat. Gezählt wird dieselbe Grundlage wie bei den „gearbeiteten“ Stunden (Konkretisierung, siehe 25.10).
- **Freier Kalendertag:** ein Kalendertag des Monats **ohne Dienst** der Person. **Freie Kalendertage = Kalendertage des Monats − Dienste.**
- Die freien Kalendertage sind **abgeleitet** und kein eigener Zielwert: Die frühere Vorgabe „höchstens 5–6 freie Tage“ besteht nicht als zweite, unabhängige Regel. Sie folgt für 31-Tage-Monate aus dem Zielbereich; für andere Monatslängen ergeben sich die Werte der Tabelle.

| Kalender | Tage | Zielbereich | freie Kalendertage bei Zielbereich |
| --- | --- | --- | --- |
| Februar | 28 | 20–21 | 7–8 |
| Februar (Schaltjahr) | 29 | 20–21 | 8–9 |
| Monate mit 30 Tagen | 30 | 25–26 | 4–5 |
| Monate mit 31 Tagen | 31 | 25–26 | 5–6 |

- **Status je Person:** „unter dem Zielbereich“ (Dienste < untere Grenze), „im Zielbereich“ (untere Grenze ≤ Dienste ≤ obere Grenze), „über dem Zielbereich“ (Dienste > obere Grenze), „kein Planungsziel“ (inaktiv).
- **Abweichung in Diensten:** Abstand zum Zielbereich (unter dem Bereich negativ, über dem Bereich positiv, im Bereich 0) – Konkretisierung, siehe 25.10.

### 25.4 Zielbereiche sind weich: keine harte Obergrenze, keine harte Untergrenze

- Die Zielbereiche sind **keine harten Mindest- oder Höchstgrenzen**. Weder die untere noch die obere Grenze macht einen Plan ungültig oder blockiert die Freigabe.
- Die bisherige **harte Grenze von 23 Diensten** (Monatsziel + 8 h = 184 h) **entfällt für Modell 2**. Das betrifft:
  - den Validierungsfehler `CapExceeded` bei Überschreitung der Obergrenze,
  - die Warnung `PreexistingConflict` für bereits über der Obergrenze liegende Einträge,
  - die harte Schranke `max_total_h` bei der Auswahl von Diensten im Generator (Modell 2).
- Begrenzt wird die Dienstzahl einer Person **nur** durch die unveränderten harten Regeln (Abschnitt 25.6).

**Einordnung der Abweichungen:**

| Lage | Meldung | Stufe |
| --- | --- | --- |
| unter dem Zielbereich | Hinweis | Information (Info) |
| im Zielbereich | keine Abweichungsmeldung | – |
| über dem Zielbereich | Warnung | Warnung (Warning) |

- Hinweis und Warnung **blockieren weder Plan noch Freigabe**. Der Planstatus ist unabhängig von ihnen: `Invalid` entsteht nur durch Fehler, `Incomplete` nur durch offene Positionsplätze (bestätigt im Code der Validierung). In der Freigabeprüfung erscheint die Warnung als Warnung (überstimmbar), der Hinweis als Information.
- Die Meldungen gelten, wie bisher, nur für **planbare** aktive Mitarbeitende.

### 25.5 Unterdeckung des persönlichen Zielbereichs ≠ Unterbesetzung

| | Persönliche Unterdeckung | Tatsächliche Unterbesetzung |
| --- | --- | --- |
| Bedeutung | eine Person hat weniger Dienste als ihr Zielbereich | ein Positionsplatz des Bedarfs bleibt unbesetzt |
| Ursache | meist strukturell: der Positionsbedarf ist kleiner als die Summe der Zielbereiche | fehlende Berechtigung, Regel, Wunsch oder Personal |
| Einstufung | Hinweis (Info) | blockierend für die Freigabe (offener Platz → `Incomplete`) |

- Der Generator erzeugt **keine Dienste über den tatsächlichen Positionsbedarf hinaus** (Option A). Dienste entstehen ausschließlich aus Positionsbedarf.
- Der Generator **priorisiert weiterhin die vollständige Besetzung des Bedarfs** vor dem persönlichen Zielbereich. Ein Zielbereich verdrängt nie eine Besetzung.
- **Strukturelle Unterdeckung:** Reicht der Positionsbedarf des Monats rechnerisch nicht aus, damit jede Person mit Zielbereich die untere Grenze erreicht (Bedarf in Diensten geteilt durch die Zahl der Personen mit Zielbereich < untere Grenze), wird sie **einmal je Plan als zusammengefasster Hinweis** ausgewiesen, z. B. „Bedarf 294 Dienste für 14 Personen, Ø 21,0, Zielbereich 25–26, rechnerisch fehlen 56–70 Dienste“. Sie ist keine Unterbesetzung. Konkretisierung siehe 25.10.
- *Rechenbeispiel (Stand der Datenbankkopie: 14 planbare Personen, 10 Positionen mit je 1 Platz, IK3 und ANL nur Montag bis Freitag):* Dezember 2026 hat 294 Plätze (Ø 21,0 je Person, Zielbereich 25–26, es fehlen 56–70), Februar 2027 hat 264 Plätze (Ø 18,9, Zielbereich 20–21, es fehlen 16–30), Februar 2028 hat 274 Plätze (Ø 19,6, es fehlen 6–20). Die Zielbereiche sind bei diesem Bedarf strukturell nicht erreichbar; das ist keine Unterbesetzung. Eine Bedarfsänderung (mehr Positionen) wäre eine fachliche Katalogentscheidung außerhalb dieser Spezifikation.

### 25.6 Unverändert geltende harte Regeln

Folgende verbindliche Regeln bleiben **unverändert** und gelten in jedem Monat, auch im Februar, unabhängig von den Zielbereichen:

- **Ruhezeit:** mindestens 11 Stunden zwischen zwei Diensten (§ 5 ArbZG).
- **Höchstens 6 aufeinanderfolgende Arbeitstage.**
- **Höchstens 6 Dienste je ISO-Kalenderwoche** (auch über Monatsgrenzen).
- **Nachtregeln:** höchstens 3 Nächte am Stück, danach 2 freie Kalendertage.
- Einsatzberechtigungen (Berechtigungsmatrix), Besetzung der Positionen, bestehende Konsistenzregeln der Urlaubsverwaltung und der Sperre freigegebener Monate.

*Hintergrund (Nachweis, keine neue Regel):* Mit nur den beiden Regeln „6 am Stück“ und „6 je ISO-Woche“ kann eine Person höchstens leisten: Februar 2027 (28 Tage, genau vier ISO-Wochen) 24 Dienste, Februar 2028 (29 Tage) 25 Dienste, Monate mit 30 Tagen 26 und Monate mit 31 Tagen 27 Dienste (exakt berechnet, ohne Übertrag aus dem Vormonat; echte Pläne liegen wegen Ruhezeit, Nachtregeln und Wünschen darunter). Der Februar-Zielbereich 20–21 verletzt diese Regeln daher nicht. Dies ist eine Orientierung; verbindlich bleibt allein die Prüfung durch die Regeln.

### 25.7 Auswirkungen

**Modell 2 (fachlich):**

- Das Ziel ist eine Dienstzahl (Zielbereich je Monat) statt Stunden. Die Einzelstellen: Berechnung des Zielbereichs (`targets.rs`), Auswertung/Status und Wegfall der Obergrenze (`position_validate.rs`), Obergrenze und Zielbewertung im Generator (`position_generator.rs`), Monatsansicht (`schedule_view.rs`) und Qualitätsanalyse (`quality.rs`).
- Der Generator bewertet den Zielbereich **nur weich** (Bewertung, keine Schranke). Die Gewichtung wird in Phase 3 auf Dienste umgestellt; ihre Rangordnung bleibt: Besetzung des Bedarfs vor Zielbereich, die harten Regeln gelten immer.

**Bestehende Entwürfe:**

- Die Regelkennung `POSITION_TARGET_RULE` ist Teil des Modell-2-Fingerprints. Mit der **neuen Regelkennung** gelten **offene Modell-2-Entwürfe (Status „Entwurf“) als veraltet**. Sie lassen sich bis zu einer erneuten Bewertung weder übernehmen noch freigeben.
- Sie können durch **„Neu prüfen“** erneut bewertet (Basisstand wird neu gesetzt, die Dienste bleiben unverändert) oder **neu generiert** werden.
- Entwürfe des Modells 3, übernommene und verworfene Entwürfe sind nicht betroffen.
- **Freigegebene Pläne bleiben unverändert.** Ihre Version und ihr Stand der Dienste sind unveränderlich, der Monat bleibt gesperrt. Sie werden nicht nachträglich verändert.
- Jede spätere Änderung der Zielregel macht offene Modell-2-Entwürfe erneut veraltet; das ist beabsichtigt.

**Anzeige (Modell 2):**

- Die Oberfläche zeigt je Person: **Dienste, monatlicher Zielbereich, Abweichung in Diensten, Status und freie Kalendertage**. Der Monatskopf nennt den Zielbereich des Monats.
- **Zielbezogene Soll-Stunden und Stundenabweichungen entfallen** (Monatsziel in Stunden, Differenz in Stunden, „Soll vs. 176 h“, Texte „Monatsziel 176 h“).
- **Tatsächlich gearbeitete Stunden** dürfen weiterhin als Information angezeigt werden.
- **Modell 3 und dessen Stundenanzeige bleiben unverändert.**

### 25.8 Zusammenfassung der bestätigten Entscheidungen

| Nr. | Entscheidung | Abbildung |
| --- | --- | --- |
| 1 | Dienstbedarf Option A | 25.5 |
| 2 | Keine harte Obergrenze durch das Ziel; Februar 20–21, übrige 25–26; 23-Dienste-Grenze entfällt für Modell 2; harte Regeln unverändert | 25.2, 25.4, 25.6 |
| 3 | Unter: Hinweis; im Ziel: keine Meldung; über: Warnung; blockieren nichts | 25.4 |
| 4 | Anzeige: Dienste, Zielbereich, Abweichung, Status, freie Kalendertage; keine Soll-Stunden; gearbeitete Stunden erlaubt; Modell 3 unverändert | 25.7 |
| 5 | Neue Regelkennung macht offene Modell-2-Entwürfe veraltet; „Neu prüfen“ oder neu generieren; freigegebene Pläne unverändert | 25.7 |
| 6 | Einheitliche Zielbereiche für alle aktiven Mitarbeitenden, keine Ausnahmen | 25.2 |

### 25.9 Vorgesehene Umsetzungsphasen (nicht freigegeben)

| Phase | Inhalt | Wesentliche Dateien |
| --- | --- | --- |
| 1 | Zielbereich als einzige Berechnungsstelle, neue Regelkennung/Fingerprint | `targets.rs`, `repository.rs` (nur Modell 2) |
| 2 | Status, Abweichung, Hinweis/Warnung, Wegfall von `CapExceeded`, zusammengefasste strukturelle Unterdeckung | `position_validate.rs`, `schedule_view.rs`, `quality.rs` |
| 3 | Generator: Wegfall der harten Schranke, weiche Bewertung in Diensten, Besetzung vor Ziel | `position_generator.rs` |
| 4 | Oberfläche und Texte | `HoursSummary.tsx`, `PositionHoursTable.tsx`, `VacationPlanning.tsx`, Typen |
| 5 | Dokumentation, Beispiele, Gesamtregression | Tests, Spezifikation |

Tests (je Phase): Zielbereich für alle Monatslängen und Schaltjahre; Februar 28 und 29 Tage; Status und Abweichung an den Rändern; keine harte Obergrenze mehr, aber unveränderte Regeln (Ruhezeit, 6 am Stück, 6 je ISO-Woche, Nacht); Warnung/Hinweis blockieren Plan und Freigabe nicht; zusammengefasster Hinweis bei struktureller Unterdeckung; Fingerprint macht offene Modell-2-Entwürfe veraltet, „Neu prüfen“ stellt sie wieder her; Modell 3 und freigegebene Pläne unverändert; alle bisherigen Tests.

### 25.10 Konkretisierungen und offene Umsetzungsdetails

Kein Widerspruch zu den bestätigten Entscheidungen; die folgenden Punkte präzisieren sie und sind bei der Umsetzung zu bestätigen:

1. **Zählweise „Dienst“:** Es zählt dieselbe Grundlage wie die gearbeiteten Stunden (alle eingetragenen Arbeitsdienste des Monats, auch ohne Position).
2. **Abweichung in Diensten** wird als Abstand zum Zielbereich verstanden (unter: negativ, über: positiv, im Bereich: 0).
3. **Strukturelle Unterdeckung:** Definition und Zusammenfassung wie in 25.5. In diesem Fall ersetzt der eine zusammengefasste Hinweis die einzelnen Unterdeckungs-Hinweise je Person.
4. **Stundenspalten ohne Zielbezug:** Ob die Modell-2-Anzeige neben den gearbeiteten Stunden weitere bestehende Stundenspalten (Gutschrift, Gesamt) beibehält, entscheidet sich in Phase 4; die zugrunde liegende Berechnung der Gutschrift bleibt außerhalb des Umfangs unverändert.
5. **Generatorgewichte:** Die konkrete Umstellung der Zielbewertung von Stunden auf Dienste ist Umsetzungsdetail der Phase 3 und darf die Rangordnung „Besetzung vor Zielbereich“ und die harten Regeln nicht verändern.

## 26. Phase 7 – Einstellungsseite: Planungseinstellungen für Modell 2

**Geltungsbereich:** nur das positionsbasierte Modell 2. Modell 3 (Übergang)
und das gesperrte Modell 1 lesen die Einstellungen nicht; ihr Fingerprint bleibt
unverändert.

**Einstellungen und Standardwerte** (ohne gespeicherte Einstellungen gelten
die bisherigen festen Werte; neu hinzugekommen ist nur die weiche Regel der
Mindeststunden mit Standard 173 h):

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| Dienst-Zielbereich Februar | 20–21 | weicher Zielbereich (Abschnitt 25): Hinweis darunter, Warnung darüber, blockiert nichts |
| Dienst-Zielbereich übrige Monate | 25–26 | wie oben; einheitlich für alle aktiven Mitarbeitenden, keine individuellen Ziele |
| Stundenobergrenze je Monat | 184 h | **harte** Grenze im Generator (gearbeitete Stunden + Gutschrift); wird im Prüfbericht als Obergrenze angezeigt |
| Mindeststunden je Monat | 173 h | **weiche** Untergrenze je aktivem Mitarbeiter (gearbeitete Stunden + Gutschrift); 0 schaltet sie ab, sie darf die Obergrenze nicht übersteigen |
| Besetzung je Position | Bedarf aus dem Katalog | optional je Tagestyp: Mo–Fr, Samstag, Sonntag, gesetzlicher Feiertag |

- **Einzige Berechnungsstellen:** `PlanningSettings::duty_target` (Zielbereich),
  `targets::position_max_total_h` (Obergrenze), `targets::position_min_total_h`
  (Mindeststunden) und `PlanningSettings::demand_on`
  bzw. `PositionPlanningInput::demand_on` (Bedarf). Generator, Validierung,
  Verteilung/Qualität, Monatsansicht und Freigabeprüfung verwenden dieselben Werte.
- **Mindeststunden:** Der Generator bewertet Fehlstunden unter dem Minimum als
  weiche Kosten und plant **keine Dienste über den Bedarf hinaus**. Reicht der
  Positionsbedarf einschließlich Gutschriften rechnerisch nicht für alle
  (Teammittel unter dem Minimum), entfällt die Mindestvorgabe im Generator und
  die Stundenfairness verteilt die Fehlstunden gleichmäßig. Der Prüfbericht
  zeigt je Person Minimum und Fehlstunden (Spalte „Min.“), je betroffener
  Person einen Hinweis `MinHoursShortfall` und bei rechnerischem Engpass einen
  zusammengefassten Hinweis `StructuralHoursGap`. Beides ist Info, ändert den
  Planstatus nicht und blockiert keine Freigabe.
- **Besetzung:** Ein leerer Wert übernimmt den Katalogbedarf. Ein Feiertag ohne
  eigenen Wert nutzt den Wert seines Wochentags (Samstag, Sonntag oder Mo–Fr).
  Feiertage wirken nur, wenn ein Bundesland festgelegt ist. Die Einstellungen
  gelten nur an Arbeitstagen der Schicht und für aktive Positionen; sie fügen
  keine Arbeitstage hinzu.
- **Einsatzberechtigungen bleiben verbindlich.** Die Einstellungsseite zeigt je
  Position die Zahl berechtigter aktiver (und davon automatisch planbarer)
  Mitarbeiter und einen Hinweis, wenn keine oder zu wenige Berechtigte vorhanden
  sind (weniger als der Tagesbedarf: „nicht erreichbar“; weniger als das
  Doppelte des Tagesbedarfs: „Plätze können offen bleiben“). Der Hinweis ist
  reine Anzeige; offene Plätze bleiben offen.
- **Speicherung:** ein JSON-Wert `planning_settings_model2` in der bestehenden
  Tabelle `app_settings` (seit Migration v3). Standardwerte entfernen den
  Eintrag. **Keine Migration v7** – keine Schemaänderung erforderlich.
- **Entwürfe:** Weichen die Einstellungen vom Standard ab, ist ihr Hash Teil des
  Modell-2-Fingerprints. Jede Änderung lässt offene Modell-2-Entwürfe veralten;
  „Neu prüfen“ oder neu generieren. Mit Standardwerten bleibt der Fingerprint
  unverändert. Ausnahme: Die Einführung der Mindeststunden hat die Regelkennung
  `POSITION_TARGET_RULE` auf `dienstziel-v2-feb20-21-sonst25-26-min173` erhöht;
  offene Modell-2-Entwürfe aus der Zeit davor veralten dadurch einmalig. Jeder
  Modell-2-Entwurf speichert einen Einstellungsschnappschuss (Hash, Standard
  ja/nein, Werte) in `schedule_drafts.config_json` unter `planningSettings`;
  „Neu prüfen“ setzt ihn zusammen mit dem Basisstand neu.
- **Freigegebene Dienstpläne** werden nicht verändert: Dienste, Freigabeversion
  und Sperre bleiben unberührt.
- **Zurückgestellt:** Mindestzahl freier Wochenenden (freie Tage je Woche: Abschnitt 27),
  Mindest-/Höchstbesetzung und Stundenkonto für Über-/Minusstunden.

## Bank-/Versicherungsfeiertage

Eigene Kategorie, getrennt von den gesetzlichen Feiertagen (`bank_holidays.rs`).
Gespeichert als JSON-Wert `bank_holidays` in `app_settings`, keine Migration.
Standard: alles aus. Wählbar sind 24.12., 31.12. (jährlich) und einzelne
betriebliche Sondertage. Das Bundesland bleibt eine betriebsweite Einstellung.

| Bereich | Regel an einem aktiven Tag |
| --- | --- |
| Sollbesetzung | wie Sonntag: nur sonntags laufende Schichten, Sonntagsbedarf |
| Manuelle Eintragung, Validierung | Schichten ohne Sonntag sind nicht zulässig |
| Fairness, Qualitätsbericht | zählt als Sonntagsdienst, nicht als Samstag oder gesetzlicher Feiertag |
| Wochenendpaarung Sa/So | unverändert nach Kalender |
| Urlaubszählung, Stundengutschrift, Monatsziel | unverändert |
| Gleichzeitig gesetzlicher Feiertag | der gesetzliche Feiertag gilt (vorläufig, offen) |

Das Datum selbst wird nicht verändert. Entwürfe veralten nur, wenn sich die
wirksamen Tage im Ladefenster ändern.

## Dienstprofile und Wochenstunden entfallen

Dieser Abschnitt hat Vorrang vor allen früheren Aussagen zu Schichtprofilen,
individuellen Berechtigungen, `weekly_hours` und „Wochenstunden / 5 × Werktage“.

- **Berechtigung:** ausschließlich Positionsfreigaben. Im Übergangsmodell darf
  einen Schichttyp übernehmen, wer eine Freigabe für eine aktive Position einer
  aktiven Katalogschicht gleichen Namens hat (Früh, Tag, Spät, Nacht); die
  Schicht „IK3“ zählt als „Tag“.
- **Planbar:** aktiv und nicht von der automatischen Planung ausgeschlossen.
- **Monatsziel (beide Modelle):** 176 h je aktivem Mitarbeiter.
- **Obergrenze (beide Modelle):** eingestellte Höchststunden (Standard 184 h).
  Mindeststunden und Dienst-Zielbereiche gelten weiter nur für Modell 2.
- **Daten:** Migration v7 setzt Mitarbeiter mit bisher 0 Wochenstunden einmalig
  auf „ausgeschlossen“. Die alten Spalten bleiben erhalten, ohne Verwendung.

## 27. Freie Tage je Woche, Sonntags-/Feiertagsfairness über Monate, Mindeststunden

**Geltungsbereich:** nur Modell 2. Regelkennung `POSITION_TARGET_RULE` =
`dienstziel-v3-feb20-21-sonst25-26-min173-frei1.5-2-rueckblick12`,
Generatorversion 2.2.0: offene Modell-2-Entwürfe veralten einmalig.
Keine Migration (beide Einstellungen liegen im JSON-Wert `planning_settings_model2`).

### 27.1 Freie Tage je Woche

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| Freie Tage je Woche (von–bis) | 1,5–2 | weicher Zielbereich, Durchschnitt über den Monat; einzelne Wochen dürfen abweichen |

**Zählweise** (einzige Stelle: `free_days.rs`, Klassifizierung `PositionEntryKind::day_use`):

| Eintrag am Tag | Wertung |
| --- | --- |
| Arbeitsdienst (fixiert oder Entwurf) | Arbeitstag |
| kein Eintrag, „Frei“, Wunschfrei **ohne** Dienst | freier Tag |
| Urlaub (auch ohne Gutschrift), Krank, unbekannter Eintrag | weder frei noch Bezugszeitraum |

Bezugstage = Kalendertage − Urlaub/Krank/Unbekannt; Zielbereich in Tagen =
Bezugstage / 7 × (von, bis). Urlaub und Krankheit werden damit nie als reguläre
freie Tage gewertet; zehn Tage Urlaub verkleinern den Bezugszeitraum.

- **Generator (Profil Balanced):** quadratische Abweichung in Tagen unter bzw.
  über dem Bereich × `W_FREE_DAYS_FRACTION` (2,0) × `unit` / Größe der
  Stundengruppe (gleiche Skala wie die Mindeststunden). Rangfolge: Besetzung
  (`W_UNFILLED_BALANCED`) und harte Regeln (Ruhezeit, Folgen, Wochenregel,
  Obergrenze) gehen immer vor. „Zu viele freie Tage“ wird nur bewertet, wenn der
  Bedarf rechnerisch für die Mindeststunden reicht; sonst sind sie strukturell.
- **Validierung:** je Person `freeDays`, `freeDaysPerWeek`, `freeDaysStatus`.
  Unter dem Bereich Warnung `FreeDaysBelowRange`; darüber Info
  `FreeDaysAboveRange` (bei strukturellem Stundenengpass ein zusammengefasster
  Hinweis). Keine der Meldungen ändert Planstatus oder Freigabe.
- **Regelkonflikte:** `PlanningSettings::rule_conflicts` (gleiche Rechnung in
  `settingsView.ts`) prüft je Monat Dienst-Zielbereich, Mindeststunden und
  Obergrenze gegen die freien Tage und meldet Widersprüche als Info
  `PlanningRuleConflict`, in der Monatsansicht und live auf der
  Einstellungsseite. Beispiel: 25–26 bzw. 27–28 Dienste in 31 Tagen lassen nur
  0,9–1,1 bzw. 0,7–0,9 freie Tage je Woche zu; 1,5–2 freie Tage entsprechen
  22,1–24,4 Diensten. Die Regeln bleiben bestehen; der Generator gewichtet sie.

### 27.2 Sonntage und Feiertage über Monate

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| Rückblick (Monate) | 12 | übernommene Dienste der Vormonate, höchstens 36; 0 = aus |

- **Historie** (`fairness_history.rs`, geladen in
  `repository::load_fairness_history`): Arbeitsdienste aus `shifts` (nur
  übernommene Dienste, keine Entwürfe) in den ganzen Kalendermonaten vor dem
  Planungsmonat. Sonntag = Kalendersonntag oder wirksamer Bankfeiertag;
  Feiertag = gesetzlicher Feiertag aus dem Kalender des eingestellten
  Bundeslands. **Getrennt gezählt; ein Feiertag an einem Sonntag zählt in
  beiden Kategorien** (im Monat wie in der Historie), aber nur als ein Dienst.
- **Ausgleich** (`Pools::build`): Teamrate = Σ Dienste / Σ Monate mit Diensten
  der Vergleichsgruppe; Rückstand = Teamrate × eigene Monate − eigene Dienste.
  Der faire Anteil des Monats wird um den Rückstand verschoben
  (`clamp(fair + Rückstand + λ, 0, verfügbare Tage)`, λ so, dass die Summe
  gleich bleibt). Es entsteht kein zusätzlicher Bedarf. Neue Mitarbeitende
  (ohne Monate) haben weder Rückstand noch Vorsprung. Generator, Verteilungs-
  übersicht und Monatsansicht nutzen dieselben Anteile.
- **Hinweise** (`FairnessHistoryNote`, Verteilungsübersicht, Monatsansicht):
  kein Bundesland (Feiertage werden nicht erkannt), Rückblick ausgeschaltet,
  keine übernommenen Dienste im Rückblick, Rückblick nur teilweise belegt,
  kein Feiertag im Monat (Ausgleich in einem späteren Monat).
- Die Historie ist **nicht** Teil des Fingerprints: Übernommene Vormonate
  lassen offene Entwürfe nicht veralten.

### 27.3 Mindeststunden (173 h) – Anzeige und Ursache

Monatsziel bleibt 176 h; die Mindeststunden (Standard 173 h) sind eine weiche
Untergrenze. Es werden weiterhin **keine Dienste über den Bedarf hinaus**
geplant. Monatsansicht und Prüfbericht zeigen je Person Mindestens, Fehlt und
eine Ursache (`minShortfallReason`), in dieser Reihenfolge geprüft:

| Ursache | Bedingung |
| --- | --- |
| keine Einsatzberechtigung | keine Berechtigung für eine aktive Position |
| Bedarf reicht nicht für alle | Teammittel (Bedarf + Gutschriften) unter dem Minimum |
| zu wenige verfügbare Tage | auch mit Diensten an allen leeren Tagen (ohne die Untergrenze freier Tage zu unterschreiten) nicht erreichbar |
| offene Plätze mit Berechtigung | an leeren Tagen gibt es offene Plätze, für die die Person berechtigt ist (noch planbar, soweit Ruhezeit/Folgen/Obergrenze es zulassen) |
| offener Bedarf ohne Berechtigung | offene Plätze an leeren Tagen nur auf Positionen ohne Berechtigung |
| Verteilung | Bedarf an den leeren Tagen ist durch andere besetzt |
