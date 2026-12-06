# Implementierungsfahrplan

Status: an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). **Jede Phase beginnt erst nach ausdrücklicher Freigabe.** Aufwände sind bewusst nicht geschätzt.

```
0 ─► 1 ─► 2 ─► 3 ─► 4 ─► 5 ─► 6 ─► 7 ─► 8 ─► 9
                          └────► 6 kann nach 3 beginnen
```

| Phase | Inhalt | braucht |
|---|---|---|
| 0 | Sicherung und Bestandsaufnahme | **erledigt** |
| 1 | Architekturkonzept | **abgeschlossen** |
| 2 | Fundament und Absicherung des Verhaltens | **abgeschlossen am 07.12.2026** (Voraussetzung war 1, ausdrückliche Freigabe, keine Fachentscheidung, K5) |
| 3 | PostgreSQL und Mehrstandort-Datenzugriff | 2; Fachentscheidungen liegen vor (F, B, D1–D6, B.5); vollständiges SQL und v2-Spezifikation zur Prüfung |
| 4 | API, Anmeldung, Rechte, Audit, Gleichzeitigkeit | 3; Entscheidungen liegen vor |
| 5 | Weboberfläche für die Planung | 4 |
| 6 | Importwerkzeug und Probemigration (lokal) | 3; Objektname (Blockade 4, für Probeläufe Platzhalter) |
| 7 | Interner Testbetrieb auf dem Server | 5, 6; Blockaden 1, 2, 5; Bestandsaufnahme mit eigener Freigabe |
| 8 | Umstellung auf PostgreSQL | 7; Blockaden 3 und 4; Seed-Datei (F14 Nr. 11); Wiederherstellung (F18) |
| 9 | Mitarbeiterzugang, Offline-Lesen, Tauri-Client | 8 (F12 entschieden) |

## Phase 2 – Fundament

**Freigegeben am 06.12.2026, abgeschlossen am 07.12.2026.** Ergebnis und offene Punkte: [Arbeitsbericht Phase 2](../phase-2-report.md), Abschnitt „Abschluss von Phase 2“. Das ist keine Freigabe für Phase 3 oder den Produktivbetrieb.

**Vorher:** ausdrückliche Freigabe und die kritischen Voraussetzungen K-1 bis K-3 ([Bericht](phase-2-decision-record.md) F.1).

**Inhalt:** zuerst Vergleichstests am unveränderten Code mit erfundenen Daten (Prüfsummen, Prüfberichte, Monatsansicht, Generator bei festem Startwert); dann `bank_holidays` teilen, die Verflechtungen zwischen `repository`, `release`, `vacation_repository` und `settings_repository` auflösen (K4), Datenzugriff hinter Schnittstellen legen, Fachlogik in einem Bereich `domain` zusammenführen, Prüfsummen v1 als eingefrorenes Modul.

`domain` bleibt in Phase 2 **innerhalb** von `src-tauri` (Bericht B.5 KA11); eine eigene Bibliothek folgt in Phase 3. Ein Cargo-Arbeitsbereich würde `Cargo.lock` und `target` verschieben und die Pfade in `release.yml` und `check-release.mjs` brechen. Einzelheiten: [Abschlussprüfung](../phase-1-final-review.md) Abschnitt 5.

Der frühere erste Arbeitsschritt „Stand der Update-Funktion committen“ ist erledigt (Branch `backup/phase1-approved`).

**Abnahme**
- Alle bisherigen Tests (442 Rust, 98 Oberfläche, 10 Release) bestehen unverändert. *Ergebnis: 469 Rust (442 plus 27 neue), 98 Oberfläche, 10 Release; die zwei lastabhängigen Generatortests wurden durch eine Anpassung der Testkonfiguration (Zeitlimit nicht wirksam) stabilisiert.*
- Die lokale Anwendung verhält sich wie vorher; Update-Funktion unverändert
- v1-Vergleichswerte aus [reference-tests/](reference-tests/) bestehen als Rust-Tests
- Januar-Entwurf einer Datenbankkopie bleibt gültig
- Kein SQL mehr in `domain`

**Ergebnis der Abnahme (07.12.2026):** erfüllt. Offen und Phase 3 zugeordnet: Vergleichstests zur D4-Funktion, T3-01, T3-09, T3-10. Betriebsvoraussetzungen (K-1, K-2, Verschlüsselung, Bereinigung) bleiben Voraussetzungen für den Produktivbetrieb.

## Phase 3 – PostgreSQL

**Vorher:** vollständiges SQL und die bytegenaue v2-Spezifikation zur Prüfung vorlegen (K11, F17). **Erste Arbeit:** Versuchsaufbau der Schreibsperre auf einer Wegwerfdatenbank mit T3-01, T3-09 und T3-10. Besteht einer nicht, wird eine alternative Sperrstrategie beschlossen, bevor Schema und Schreibwege implementiert werden.

**Inhalt:** Schema und Migrationen nach [database-schema.md](database-schema.md); Datenzugriff je Objekt; Datenbankrollen; PostgreSQL 17 **lokal** für Entwicklung und CI.

**Abnahme**
- Vergleichstests liefern aus PostgreSQL dieselben Ergebnisse wie aus SQLite
- Prüfsummen-Fälle 1–7 als Tests gegen PostgreSQL, inklusive echter `pg_dump`-Rückspielung
- Objektfremde Verweise werden von der Datenbank abgewiesen
- Freigabeabbilder sind für die Anwendungsrolle unveränderlich
- Tests T3-01 bis T3-13 ([Testplan](#testplan))

## Phase 4 – API und Sicherheit

**Inhalt:** HTTP-API; Argon2id, Sitzungen, CSRF; Rechtematrix; Audit; Versionsprüfung, Idempotenz, Sperren; kontrollierte Wunschverarbeitung; Generator als Auftrag.

**Abnahme**
- Jeder Endpunkt hat eine Befugnis (Vollständigkeitstest)
- Jede Zelle der Matrix mit erlaubtem und verbotenem Fall getestet; Zugriffe auf fremde Objekte scheitern
- Pflichttests aus [concurrency-design.md](concurrency-design.md) Abschnitt 9 bestehen
- Dienstplanverantwortliche können nicht freigeben
- Jede Freigabe ist vollständig protokolliert und versiegelt
- Tests T4-01 bis T4-07 ([Testplan](#testplan))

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

**Inhalt:** eigenes Compose-Projekt, Netze, Datenbankrollen, eigener Caddy, WireGuard, Sicherung, Löschlauf, Anker und Überwachung. **Erstmals Änderungen am Server – eigene Freigabe.** Zunächst nur erfundene Daten.

**Abnahme**
- Von außerhalb des internen Zugangs nicht erreichbar
- Rückspielung einer Sicherung erfolgreich erprobt
- RoadPilot nachweislich unbeeinflusst
- Checkliste aus [security-concept.md](security-concept.md) Abschnitt 11 erfüllt (die Punkte zu Blockade 3 erst vor echten Daten)
- Tests T7-01 bis T7-07 ([Testplan](#testplan))

## Phase 8 – Umstellung

**Inhalt:** Änderungssperre, Sicherung, Import, Prüfung, Freigabe zur Nutzung. **Eigene Freigabe.**

**Abnahme:** Prüfbericht des Imports abgenommen; Rückfallzeitpunkt festgelegt; lokale Datenbank archiviert.

## Phase 9 – Erweiterungen

Mitarbeiterkonten mit eigenen Plänen, Urlaubsanträgen und Wünschen; Offline-Lesen; Tauri-Client; Verteilweg für Updates.

**Abnahme:** Mitarbeiter sehen ausschließlich eigene Daten; Offline-Ablauf und Löschung getestet; Updates ohne öffentliche Ablage oder nach ausdrücklicher Entscheidung.

## Testplan

Alle Zahlen zu Last und Zeiten sind Abnahmekriterien dieses Plans, noch nicht gemessen. Es werden nur erfundene Daten verwendet. Die Tests aus den einzelnen Entscheidungen ([Bericht](phase-2-decision-record.md), Abschnitte B) und aus [concurrency-design.md](concurrency-design.md) 9 gelten zusätzlich. Ein Test ist bestanden, wenn **alle** genannten Ergebnisse eintreten.

### Phase 3 (Datenbank; Schreibvorgänge synthetisch)

**Pflichtprüfung vor der Implementierung:** T3-01, T3-09 und T3-10 laufen zuerst, auf einem Versuchsaufbau. Erst wenn alle bestanden sind, werden Schema und Schreibwege implementiert; sonst wird vorher eine alternative Sperrstrategie beschlossen.

| ID | Test | Bestanden, wenn |
|---|---|---|
| T3-01 | **Zuerst:** zwei SERIALIZABLE-Transaktionen mit `LOCK TABLE audit_write_lock` als erster Anweisung, 1000 Wiederholungen | die zweite sieht den Commit der ersten; kein `40001` zwischen ihnen. Gegenprobe mit vorangestellter Abfrage zeigt den Fehler |
| T3-02 | Testvektoren der Kodierung (4.6), unabhängig zweimal berechnet | byte- und hashgleich; `NULL` und leerer Text verschieden; Verschieben von Zeichen zwischen Feldern ändert den Hash |
| T3-03 | Änderung je eines Inhalts- und Gerüstfelds, Entfernen und Vertauschen von Einträgen | jede Änderung wird gemeldet |
| T3-04 | Löschlauf, danach Kettenprüfung | Kette gültig; Salz und Inhalte leer; Löschvermerk vorhanden; Leeren ohne Vermerk wird gemeldet |
| T3-05 | Versuche der Anwendungsrolle: `UPDATE`/`DELETE` am Protokoll, gelöschter Eintrag, `retention.*`, falscher Kopf, Einfügen ohne Sperre, Zeile in der Sperrtabelle, `DELETE` auf Hinweise und Zeiträume | alle abgewiesen |
| T3-06 | Retention-Rolle außerhalb ihrer Rechte: Hinweis offen löschen, Löschvermerk leeren, laufende Daten ändern | alle abgewiesen |
| T3-07 | Freigabemonat löschen und archivieren | Kopffelder leer, Siegel vorhanden; vorgelegte Kopie mit Schlüssel prüfbar; Änderung im Archivmonat abgewiesen; Monat mit offenem Hinweis wird nicht archiviert |
| T3-08 | Constraints: Zeiträume (Überschneidung, `valid_from`-Regel; Importkorrektur nur mit Verweis auf einen in derselben Transaktion stornierten Zeitraum ohne `valid_from` derselben Zuordnung; zweiter Ersatz, nachträgliches Leeren und Löschen eines ersetzten Zeitraums abgewiesen), Hinweis-Eindeutigkeit und -Trigger, Krank-Spalten, Stamm-Invariante, Längen | zulässige Fälle angenommen, alle anderen abgewiesen; `btree_gist` verfügbar |
| T3-09 | Last: 5 Objekte, 100 Personen, 20 gleichzeitig Schreibende, 30 Minuten | 0 Kettenfehler, 0 verlorene oder doppelte Einträge; `CONFLICT_RETRY` < 0,1 %; Sperrwartezeit 95 % < 500 ms |
| T3-10 | Fehlerinjektion: Rollback, Prozessende, Verbindungsabbruch, Zeitlimits während gehaltener Sperre | keine verbleibende Sperre; nächster Schreibvorgang gelingt spätestens nach 30 s; nichts halb geschrieben |
| T3-11 | Prüfung von 100 000 Protokolleinträgen | vollständig in < 60 s |
| T3-12 | Prüfsummen-Fälle 1–7 und v1/v2 gegen PostgreSQL, `pg_dump`-Rückspielung; zählende Zuordnung über Zeiträume | wie Referenz; v1 bytegleich |
| T3-13 | Wiederöffnung in der Datenbank: Übergänge von `archived_at`/`reopened_at`, Rücknahme einer inhaltsgelöschten Freigabe, Löschrolle bei offener Wiederöffnung | nur die Übergänge aus KA14 möglich; Rücknahme nur mit Grund; Löschrolle ändert bei offener Wiederöffnung nichts; mit `productive_content_deleted_at` keine Wiederöffnung, Feld nicht leerbar |
| T3-14 | Löschlauf mit Testfristen nach Bericht B.5 KA15: Dienste, Wünsche (auch verschobener Wunscheintrag), Urlaub über Monats-, Jahres- und Objektgrenzen, Pseudonymisierung; Versuche außerhalb der Bedingungen; Zeitraum mit leerem `created_by` durch die Anwendungsrolle | nur zulässige Löschungen; betroffene Monate gekennzeichnet und nicht mehr zu öffnen; ohne Frist wird nichts gelöscht; alle Verstöße abgewiesen |

### Phase 4 (API und Rechte)

| ID | Test | Bestanden, wenn |
|---|---|---|
| T4-01 | jeder ändernde Endpunkt | genau die erwarteten Protokolleinträge in der richtigen Kette, je betroffener Person; Fehler beim Protokoll lässt keine Datenänderung zurück |
| T4-02 | T3-09 und T3-10 mit echten Schreibwegen einschließlich Freigabe und Übernahme | dieselben Kriterien; längste Schreibtransaktion < 2 s; sonst alternative Sperrstrategie vor weiterer Umsetzung |
| T4-03 | Matrix vollständig, fremde Objekte, eigene Sache | jede Zelle erlaubt bzw. verboten wie beschrieben |
| T4-04 | Abwesenheitshinweise: R1, R2, spätere, verschobene, gelöschte, ersetzte Dienste, verkürzte Zuordnung, deaktivierte Person und Objekt | Verhalten nach B5 und B.5 KA7; kein Hinweis verschwindet ohne Bestätigung |
| T4-05 | Sichtbarkeit: Hinweis und Protokoll aus Sicht von SA, OL, DV, MA, fremdem Objekt; Exporte | SA und OL erhalten den vollständigen Hinweis, der DV nur offene mit Text, Name, Tag, auch in der Freigabeprüfung, und nach Bestätigung nichts; OL und DV erfahren nichts über den Auslöser (handelnde Person, Rolle, Anfrage-ID, IP); MA und Exporte enthalten keine Hinweise |
| T4-06 | Auskunftsexport | alle Einträge zur Person, Dritte nur mit Rolle |
| T4-07 | `MONTH_ARCHIVED` je Schreibweg | jeder Weg abgewiesen |
| T4-08 | Wiederöffnung: SA, OL, DV, MA; ohne Grund; Korrektur; neue Freigabe mit und ohne offenen Hinweis | nur SA und OL mit Grund; Person, Zeit, Grund protokolliert; nach neuer Freigabe wieder gesperrt (mit offenem Hinweis erst später); frühere Freigaben unverändert vorhanden; unvollständiger Monat auch für den SA abgewiesen (`MONTH_CONTENT_DELETED`) |

### Phase 7 (Server, mit erfundenen Daten)

| ID | Test | Bestanden, wenn |
|---|---|---|
| T7-01 | Netz- und Neustarttests aus F10 | alle Punkte aus F10 |
| T7-02 | Sicherung, Prüfstufen, Server-Zugang gegen Löschen/Überschreiben | alle Punkte aus F18 |
| T7-03 | Wiederherstellung ohne den ursprünglichen Server | F18 erfüllt, höchstens 8 Arbeitsstunden |
| T7-04 | Wiederherstellung mit Löschjournal (Testfristen): alter offener, später bestätigter und gelöschter Hinweis; wiedergeöffneter Monat im Sicherungsstand; zweimal anwenden; fehlende Journaldatei | Hinweis wieder gelöscht, wiedergeöffneter Monat bleibt nicht archiviert, zweiter Lauf ohne Wirkung, Lücke bricht ab; Dienst vorher nicht erreichbar; `restore.performed` geschrieben |
| T7-05 | Löschlauf mit Abbruch zwischen Journal und Löschung | keine Löschung ohne Journal; Wiederholung vollendet sie |
| T7-06 | Anker: Kette als Eigentümer umschreiben | Abweichung wird außerhalb des Servers erkannt |
| T7-07 | Betriebsprotokolle nach Krankmeldung und Datenbankfehler | keine Namen, Arten, Zeileninhalte |

## Durchgehend

Keine öffentliche Freigabe. Kein Commit, Push, Tag oder Release ohne Auftrag. Entwicklung nie auf der echten Datenbank (`DIENSTPLAN_DB_PATH` auf eine Kopie setzen; **wirkt nur in Entwicklungsbuilds**, Release-Builds nutzen immer die echte Datenbank). Änderungen an der Regelkennung oder der Einstellungsstruktur nicht, solange v1-Entwürfe offen sind.
