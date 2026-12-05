# Migration SQLite → PostgreSQL

Status: Konzept aus Phase 1, an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). **Weicht etwas ab, gilt der Bericht.** **Es wurde nichts migriert. Jede Ausführung mit echten Daten braucht eine ausdrückliche Freigabe.**

## 1. Grundsätze

- Quelle ist immer eine **geprüfte Kopie**, nie die Originaldatei.
- Ziel ist ein leeres Schema. Es wird nicht in vorhandene Daten gemischt.
- Import in **einer** Transaktion: alles oder nichts.
- IDs, Werte und Texte werden übernommen, nicht verbessert. Auffälligkeiten werden gemeldet, nicht repariert.
- Keine Verifizierung, keine Anträge, keine Konten werden erfunden.
- Erwartete Zahlen kommen **aus der Quelle des jeweiligen Laufs**, nie aus fest eingebauten Werten.

## 2. Werkzeug

Ein eigenes Rust-Programm `dienstplan-import` (neu), das die Fachlogik und die Prüfsummen aus `domain` verwendet. Es läuft einmalig als `dienstplan_owner`.

| Modus | Wirkung |
|---|---|
| `analyze` | liest nur die SQLite-Kopie, meldet Probleme |
| `dry-run` | vollständiger Import und alle Prüfungen, danach Rollback |
| `import` | wie `dry-run`, mit Commit nur wenn alle Pflichtprüfungen bestehen |
| `verify` | vergleicht Quelle und Ziel erneut, nur lesend |

## 3. Ablauf

### Schritt 1: Vorprüfung
- `integrity_check`, `foreign_key_check` ohne Befund
- `user_version` ist die erwartete Version (heute 7); andere Versionen brechen ab
- Datumswerte sind gültige `JJJJ-MM-TT`, Zahlen in den erlaubten Bereichen, Ja/Nein-Werte nur 0 oder 1
- keine Doppeleinträge, die neue Eindeutigkeiten verletzen (Wünsche, Urlaubszeiträume, Personalnummern, Positionscodes)
- keine Krankeinträge mit Notiz, Position oder Dienstzeit-Angaben (F14 Nr. 4); sonst Abbruch mit Eintrags-IDs
- keine Texte über den Höchstlängen ([database-schema.md](database-schema.md) 1); sonst Abbruch mit IDs
- genau **eine** Quelldatenbank, Ziel ohne vorhandenes Objekt (F15)
- unbekannte Tabellen oder Spalten brechen ab (Schutz vor stillem Datenverlust)
- Anwendung geschlossen; auf allen Rechnern geklärt, **welche** Datenbank die führende ist

### Schritt 2: Sicherung
SQLite-Backup-API (wie in Phase 0), `integrity_check`, Inhaltsvergleich, SHA-256. Kopie zusätzlich auf einem getrennten, verschlüsselten Datenträger.

**Ab hier Änderungssperre:** In der lokalen Anwendung darf nicht mehr gearbeitet werden. Schon ihr Start kann Einträge erzeugen (Freiwunsch-Übernahme). Am Ende wird geprüft, dass die Original-Prüfsumme unverändert ist.

### Schritt 3: Zielstruktur
Schema-Migrationen als `dienstplan_owner` in eine leere Datenbank. Vorher `pg_dump` des Ziels, falls es nicht leer ist, und Abbruch.

### Schritt 4: Übertragung
Reihenfolge: `sites` (mit Protokollkette) → `employees` → Zuordnungen → Zuordnungszeiträume → `shift_definitions` → `positions` → Berechtigungen → Einstellungen und Sondertage → Arbeitstage, Ansprüche, Urlaub → Wünsche → `shifts` → Entwürfe und Entwurfsdienste → Freigaben, Positionen, Ereignisse.

Der Import nimmt die Schreibsperre, legt die Protokollketten an und schreibt je Lauf zusammenfassende Protokolleinträge ([Bericht](phase-2-decision-record.md) B.5 KA2).

Der gesamte Bestand wird **einem** neuen Objekt mit neuer UUID zugeordnet (F15). Name und Kürzel sind Pflichtparameter (Blockade 4; für Probeläufe Platzhalter).

| SQLite | PostgreSQL | Regel |
|---|---|---|
| `employees` | `employees` | alle Spalten außer den beiden Ausschlussfeldern |
| `employees.exclude_from_auto_planning`, `auto_planning_note` | Zuordnung | Wert unverändert |
| (neu) | `employee_site_assignments` | **für alle Mitarbeiter, auch inaktive**; `is_home = true` |
| (neu) | `employee_site_assignment_periods` | je Zuordnung genau ein Zeitraum; `valid_from`, `valid_to`, `ended_at`, `revoked_at`, `created_by` leer (D1, D2, [Prüfsummen](checksum-design.md) 4.1.2). Sonst ändern sich Prüfsummen. Spätere Korrektur eines solchen Zeitraums nur als dokumentierte Importkorrektur (`corrects_period_id`, Bericht B.5 KA11). |
| `shift_definitions`, `positions`, Berechtigungen | gleichnamig | `site_id` ergänzt |
| `app_settings.holiday_state` | `sites.federal_state` | |
| `app_settings` übrige drei Schlüssel | `site_settings` | JSON-Inhalt unverändert |
| unbekannte `app_settings`-Schlüssel | – | Abbruch |
| `company_special_days` | `special_days` | immer mit `site_id` (F15) |
| `shifts` | `shifts` | `site_id` ergänzt; `created_by` leer; `origin`: `freiwunsch`, wenn Art „Frei“ und Notiz bytegenau mit `Automatisch aus Freiwunsch` beginnt, sonst `import`; Auffälligkeiten im Bericht (F17) |
| `free_requests` | `free_requests` | `status = 'bestand'` |
| `vacation_*`, `employee_work_week` | gleichnamig | global |
| `schedule_drafts` | `schedule_drafts` | `fingerprint_algorithm = 1`, `base_fingerprint` unverändert, JSON als Text unverändert |
| `schedule_releases` u. a. | gleichnamig | `identity_verified` bleibt wie in der Quelle; keine Zuordnung zu neuen Konten; **Importsiegel** (`seal_kind = 'import'`), kein nachträgliches Freigabesiegel |
| `users`, `card_credentials`, `security_events` | Schema `legacy` | nur falls Zeilen vorhanden |

**Zeitstempel:** SQLite `CURRENT_TIMESTAMP` ist UTC ohne Zonenangabe und wird so gelesen. Freigabezeiten stammen aus eigenem Code; ihr Format ist vor dem Import zu prüfen, sobald Freigaben existieren. Die Originalzeichenkette wird im Importbericht aufbewahrt.

### Schritt 5: IDs und Beziehungen
Für jede Tabelle: Menge der Schlüssel in Quelle und Ziel identisch; keine verwaisten Verweise; jeder Dienst mit Position zeigt auf eine Position desselben Objekts.

### Schritt 6: Zeilenzahlen
Quelle gegen Ziel je Tabelle; zusätzlich Aufschlüsselung der Dienste nach Monat und Art.

### Schritt 7: Inhaltsvergleich
Je Tabelle werden alle Zeilen beider Seiten in dieselbe kanonische Textform gebracht (Datum `JJJJ-MM-TT`, Ja/Nein `1`/`0`, Zahlen normalisiert, binär sortiert) und gehasht. Abweichung = Abbruch, mit Ausgabe der betroffenen IDs ohne Personendaten.

**Fachliche Gleichheit** (der eigentliche Test, dass die Logik erhalten blieb): Monatsansicht, Prüfbericht jedes Entwurfs, Urlaubsübersicht und Freigabeprüfung werden einmal mit dem bisherigen SQLite-Weg und einmal aus PostgreSQL berechnet und als JSON verglichen.

### Schritt 8: Prüfsummen
1. Für **jeden** Entwurf und jede Freigabe wird v1 aus SQLite und aus PostgreSQL neu berechnet. Beide Werte müssen **übereinstimmen**.
2. Zusätzlich wird festgehalten, ob der neu berechnete Wert dem gespeicherten entspricht. Wo er es vorher tat, muss er es nachher tun.
3. Gespeicherte Werte werden nie überschrieben.
4. `content_hash` jeder Freigabe wird aus ihren Positionen nachgerechnet.

Ein nacktes „gespeichert == neu berechnet“ wäre das falsche Kriterium: Übernommene oder verworfene Entwürfe dürfen abweichen.

### Schritt 9: Integrität
Alle Bedingungen sind aktiv (nicht aufgeschoben oder deaktiviert), Unveränderlichkeits-Trigger vorhanden und mit einem Gegenversuch geprüft, `ANALYZE`, Importbericht in `import_runs`.

### Schritt 10: Abbruch und Wiederherstellung

| Zeitpunkt | Vorgehen |
|---|---|
| Fehler während des Imports | Rollback; Ziel bleibt leer; SQLite ist unberührt |
| Nach Commit, vor Nutzung | Zielschema verwerfen und neu aufbauen; lokal weiterarbeiten |
| Nach Nutzungsbeginn | **Rückkehr zu SQLite verliert alle neuen Änderungen.** Daher: Wiederherstellung aus PostgreSQL-Sicherungen und Vorwärtsreparatur |

Vor der Umstellung wird ein spätester Zeitpunkt für die Rückkehr festgelegt. Nach der Umstellung wird die lokale Datenbank aufbewahrt, aber nicht mehr benutzt.

## 4. Referenzstand für Tests

Aus der Sicherung vom 05.12.2026. Nur Testerwartung, **keine** Regel im Programm.

| Wert | Referenz |
|---|---:|
| Mitarbeiter (davon inaktiv) | 15 (2) |
| Schichtdefinitionen / Positionen | 5 / 10 |
| Berechtigungszeilen | 95 |
| Dienstplaneinträge, alle Dezember 2026 | 334 |
| davon Urlaub / Frei | 58 / 27 |
| Entwürfe / Entwurfsdienste | 3 / 773 |
| Freigaben | 0 |
| Freiwünsche, Urlaubseinträge | 0 |
| Einstellungsschlüssel | 4 |
| Offener Entwurf 01/2027 | Prüfsumme gültig |

Da der Bestand keine Freigaben, Wünsche oder Urlaubseinträge enthält, müssen diese Wege mit **erfundenen Testdaten** geprüft werden (inklusive älterer, nicht verifizierter Freigaben).

## 5. Testfolge

1. Importwerkzeug gegen synthetische Datenbanken (auch absichtlich fehlerhafte).
2. Probeläufe gegen eine Kopie des echten Bestands **lokal**, mit Löschung der Zieldaten danach.
3. Generalprobe auf dem Server mit Kopie des echten Bestands – erst nach Auflösung von Blockade 3 (F14 Nr. 16), wenn Zugang, Verschlüsselung und Rechte stehen und das ausdrücklich freigegeben ist.
4. Umstellung nach gesonderter Freigabe.

**Durch Test zu klären:** Ob der Generator bei gleichem Startwert auf Server und Desktop denselben Plan liefert, ist noch zu prüfen. Für die Migration ist es nicht nötig, weil Entwürfe übernommen und nicht neu erzeugt werden.
