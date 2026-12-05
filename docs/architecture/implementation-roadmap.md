# Implementierungsfahrplan

Status: Vorschlag aus Phase 1. **Jede Phase beginnt erst nach ausdrücklicher Freigabe.** Aufwände sind bewusst nicht geschätzt.

```
0 ─► 1 ─► 2 ─► 3 ─► 4 ─► 5 ─► 6 ─► 7 ─► 8 ─► 9
                          └────► 6 kann nach 3 beginnen
```

| Phase | Inhalt | braucht |
|---|---|---|
| 0 | Sicherung und Bestandsaufnahme | **erledigt** |
| 1 | Architekturkonzept | **liegt zur Prüfung vor** |
| 2 | Fundament und Absicherung des Verhaltens | 1, ausdrückliche Freigabe (keine Fachentscheidung nötig, K5) |
| 3 | PostgreSQL und Mehrstandort-Datenzugriff | 2, Entscheidungen F1–F5, F15, F17, B16; Klärung der Detailfragen zu K3 ([K3-D1 bis D6](checksum-design.md)); vollständiges SQL zur Prüfung |
| 4 | API, Anmeldung, Rechte, Audit, Gleichzeitigkeit | 3, Entscheidungen F6–F9, F13, B1–B15 |
| 5 | Weboberfläche für die Planung | 4 |
| 6 | Importwerkzeug und Probemigration (lokal) | 3 |
| 7 | Interner Testbetrieb auf dem Server | 5, 6, Entscheidungen F10, F11, F14, F18 |
| 8 | Umstellung auf PostgreSQL | 7, Entscheidung F16 |
| 9 | Mitarbeiterzugang, Offline-Lesen, Tauri-Client | 8, Entscheidung F12 |

## Phase 2 – Fundament

**Nicht freigegeben und nicht begonnen.**

**Inhalt:** zuerst Vergleichstests am unveränderten Code mit erfundenen Daten (Prüfsummen, Prüfberichte, Monatsansicht, Generator bei festem Startwert); dann `bank_holidays` teilen, die Verflechtungen zwischen `repository`, `release`, `vacation_repository` und `settings_repository` auflösen (K4), Datenzugriff hinter Schnittstellen legen, Fachlogik in einem Bereich `domain` zusammenführen, Prüfsummen v1 als eingefrorenes Modul.

**[Vorschlag – zu bestätigen]** `domain` bleibt in Phase 2 **innerhalb** von `src-tauri`; eine eigene Bibliothek folgt in Phase 3. Ein Cargo-Arbeitsbereich würde `Cargo.lock` und `target` verschieben und die Pfade in `release.yml` und `check-release.mjs` brechen. Einzelheiten: [Abschlussprüfung](../phase-1-final-review.md) Abschnitt 5.

Der frühere erste Arbeitsschritt „Stand der Update-Funktion committen“ ist erledigt (Branch `backup/phase1-approved`).

**Abnahme**
- Alle bisherigen Tests (442 Rust, 98 Oberfläche, 10 Release) bestehen unverändert
- Die lokale Anwendung verhält sich wie vorher; Update-Funktion unverändert
- v1-Vergleichswerte aus [reference-tests/](reference-tests/) bestehen als Rust-Tests
- Januar-Entwurf einer Datenbankkopie bleibt gültig
- Kein SQL mehr in `domain`

## Phase 3 – PostgreSQL

**Vorher:** vollständiges SQL zur Prüfung vorlegen (K11).

**Inhalt:** Schema und Migrationen nach [database-schema.md](database-schema.md); Datenzugriff je Objekt; Datenbankrollen; PostgreSQL 17 **lokal** für Entwicklung und CI.

**Abnahme**
- Vergleichstests liefern aus PostgreSQL dieselben Ergebnisse wie aus SQLite
- Prüfsummen-Fälle 1–7 als Tests gegen PostgreSQL, inklusive echter `pg_dump`-Rückspielung
- Objektfremde Verweise werden von der Datenbank abgewiesen
- Freigabeabbilder sind für die Anwendungsrolle unveränderlich

## Phase 4 – API und Sicherheit

**Inhalt:** HTTP-API; Argon2id, Sitzungen, CSRF; Rechtematrix; Audit; Versionsprüfung, Idempotenz, Sperren; kontrollierte Wunschverarbeitung; Generator als Auftrag.

**Abnahme**
- Jeder Endpunkt hat eine Befugnis (Vollständigkeitstest)
- Jede Zelle der Matrix mit erlaubtem und verbotenem Fall getestet; Zugriffe auf fremde Objekte scheitern
- Pflichttests aus [concurrency-design.md](concurrency-design.md) Abschnitt 9 bestehen
- Dienstplanverantwortliche können nicht freigeben
- Jede Freigabe ist vollständig protokolliert und versiegelt

## Phase 5 – Weboberfläche

**Inhalt:** HTTP-Transport statt `invoke`; Anmeldung, Objektwechsel, Konfliktanzeige; Downloads; Benutzer- und Objektverwaltung.

**Abnahme**
- Alle heutigen Planungsfunktionen im Browser nutzbar (Prüfliste je bestehendem Befehl)
- Keine automatische Änderung beim Öffnen einer Seite
- Nach Objektwechsel keine Daten des vorherigen Objekts sichtbar
- CSP aktiv ohne Konsolenfehler

## Phase 6 – Import

**Inhalt:** Werkzeug nach [migration-strategy.md](migration-strategy.md); Tests mit synthetischen und fehlerhaften Quellen; Probeläufe lokal mit Kopie.

**Abnahme**
- Alle zehn Schritte bestehen, Bericht ohne Abweichungen
- Referenzwerte der Kopie erreicht, Januar-Entwurf gültig
- Abbruch an jeder Stelle hinterlässt ein leeres Ziel
- Originaldatei nachweislich unverändert

## Phase 7 – Interner Testbetrieb

**Inhalt:** Compose-Projekt, Netze, Datenbankrollen, Caddy-Eintrag, interner Zugang, Sicherung und Überwachung. **Erstmals Änderungen am Server – eigene Freigabe.** Zunächst nur erfundene Daten.

**Abnahme**
- Von außerhalb des internen Zugangs nicht erreichbar
- Rückspielung einer Sicherung erfolgreich erprobt
- RoadPilot nachweislich unbeeinflusst
- Checkliste aus [security-concept.md](security-concept.md) Abschnitt 11 erfüllt

## Phase 8 – Umstellung

**Inhalt:** Änderungssperre, Sicherung, Import, Prüfung, Freigabe zur Nutzung. **Eigene Freigabe.**

**Abnahme:** Prüfbericht des Imports abgenommen; Rückfallzeitpunkt festgelegt; lokale Datenbank archiviert.

## Phase 9 – Erweiterungen

Mitarbeiterkonten mit eigenen Plänen, Urlaubsanträgen und Wünschen; Offline-Lesen; Tauri-Client; Verteilweg für Updates.

**Abnahme:** Mitarbeiter sehen ausschließlich eigene Daten; Offline-Ablauf und Löschung getestet; Updates ohne öffentliche Ablage oder nach ausdrücklicher Entscheidung.

## Durchgehend

Keine öffentliche Freigabe. Kein Commit, Push, Tag oder Release ohne Auftrag. Entwicklung nie auf der echten Datenbank (`DIENSTPLAN_DB_PATH` auf eine Kopie setzen; **wirkt nur in Entwicklungsbuilds**, Release-Builds nutzen immer die echte Datenbank). Änderungen an der Regelkennung oder der Einstellungsstruktur nicht, solange v1-Entwürfe offen sind.
