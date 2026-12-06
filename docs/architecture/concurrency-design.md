# Mehrbenutzerbetrieb und Transaktionssicherheit

Status: Konzept aus Phase 1, an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). **Weicht etwas ab, gilt der Bericht.** Nichts ist implementiert oder getestet.

## 1. Heutige Stellen, die im Mehrbenutzerbetrieb versagen würden

| Nr. | Stelle | Problem |
|---|---|---|
| K1 | `src/App.tsx`, `applyAutomaticFreeDays` | Jeder Programmstart wandelt Wünsche „Wichtig“/„Fest“ in „Frei“ um. Bei mehreren Clients entstehen Wettläufe und Änderungen ohne verantwortliche Person. **Ein gelöschter automatischer Eintrag wird beim nächsten Start neu angelegt.** |
| K2 | `database.rs`, `insert_shift`, `save_shift`, `delete_shift` | Monatssperre prüfen und schreiben sind nicht in einer Transaktion |
| K3 | `vacation_repository.rs`, Anlegen/Ändern | ebenso: Freigabeprüfung, dann Schreiben |
| K4 | `repository.rs`, `generate_draft`, `generate_position_draft` | Eingaben laden und Prüfsumme berechnen geschehen nacheinander ohne gemeinsamen Datenstand. Eine Änderung dazwischen ergibt einen Entwurf, der fälschlich als aktuell gilt |
| K5 | Mitarbeiter, Wünsche, Dienste, Einstellungen | keine Versionsprüfung: Die letzte Speicherung überschreibt alles |
| K6 | `update_draft_assignment` | mehrere Schritte ohne Transaktion |
| K7 | `get_draft` | ein Lesezugriff schreibt (`mark_stale`) |
| K8 | Freigabe/Übernahme | **gut gelöst:** `IMMEDIATE`-Transaktion. Dieses Muster wird zum Standard |

## 2. Grundregeln

1. Jede Änderung ist **eine Transaktion**: sperren → prüfen → schreiben → protokollieren.
2. Prüfungen gelten nur, wenn sie innerhalb dieser Transaktion stattfinden.
3. Jede Änderung hat eine verantwortliche Person aus der Sitzung. Systemläufe haben eine eigene, erkennbare Systemidentität.
4. Der Client meldet, welchen Stand er geändert hat.
5. Datenbankbedingungen sind das letzte Netz, nicht das einzige.

## 3. Konflikterkennung (optimistisch)

- Jede änderbare Zeile hat `row_version`; die Antwort enthält sie.
- Ändern und Löschen senden die erwartete Version: `UPDATE … WHERE id = $1 AND row_version = $2`. Null Zeilen → **409** mit aktuellem Stand, wer und wann geändert hat (nur im eigenen Objekt).
- Anlegen eines Dienstes: „Zelle war leer“ wird durch `UNIQUE (employee_id, shift_date)` gesichert.
- Mehrfachänderungen (Entwurfseditor, Berechtigungsmatrix, Krankmeldung) sind atomar: alle erwarteten Versionen passen, sonst nichts.
- Die Krankmeldung hat bereits ein gutes Muster: Der Client bestätigt genau die angezeigten Konflikte; weichen sie ab, wird erneut gefragt. Dieses Muster bleibt.
- Die Oberfläche überschreibt nie still. Sie zeigt den neuen Stand und lässt neu entscheiden.

Keine langlebigen Bearbeitungssperren: Sie bleiben bei geschlossenen Browsern hängen. Ein Hinweis „wird gerade bearbeitet“ ist in der ersten Umsetzung nicht vorgesehen.

## 4. Sperren und Isolation

**Jede datenändernde Transaktion** läuft in **SERIALIZABLE** mit höchstens drei Wiederholungen bei `40001`/`40P01`, danach `CONFLICT_RETRY` (D6 Regel 5; das gilt auch für einzelne Dienständerungen).

**Reihenfolge in protokollierenden Transaktionen** (Bericht B.5 KA2):
1. `BEGIN` (SERIALIZABLE), nur `SET LOCAL` für Zeitlimits: `lock_timeout` 5 s, `idle_in_transaction_session_timeout` 10 s, `transaction_timeout` 30 s
2. als erste Anweisung `LOCK TABLE audit_write_lock IN EXCLUSIVE MODE`
3. Monatszeilen nach (Objekt, Jahr, Monat), je anlegen und `FOR UPDATE`
4. Mitarbeiterzeilen nach ID, dann Zuordnungs- und Zeitraumzeilen, dann alle übrigen nach Primärschlüssel
5. Rechte, Archivstatus, Freigabesperre und Fachregeln prüfen, schreiben, `version + 1`
6. Protokolleinträge schreiben, Kettenköpfe fortschreiben, Commit

Protokollierte Schreibvorgänge laufen damit nacheinander. Wird das Sperr-Zeitlimit erreicht, ist nichts geschrieben und die Antwort ist `CONFLICT_RETRY`. Import, Migration und Wiederherstellung sind von `transaction_timeout` ausgenommen.

**Ohne Schreibsperre** (kein Eintrag in `audit_log`): Sitzungen, Anmelde- und Sicherheitsereignisse, Drosselung, Aufräumen der Idempotenzschlüssel, Fortschritt eines Generatorauftrags, `users.last_login_at`.

| Vorgang | Besonderheit |
|---|---|
| Übernahme, Freigabe, Rücknahme, „Erneut prüfen“ | Monatszeilen des Ladefensters |
| Generator lesen | eine Transaktion **REPEATABLE READ, READ ONLY** für alle Eingaben **und** die Prüfsumme, ohne Schreibsperre |
| Generator speichern | kurze Schreibtransaktion; keine Sperre während der Rechnung |
| Krankmeldung, Bestätigung eines Hinweises | auch Monatszeilen betroffener anderer Objekte |
| Wiederöffnung eines Archivmonats | Monatszeile; Rücknahme, Statuswechsel und Protokoll in einer Transaktion (Bericht B.5 KA13) |
| Importkorrektur eines Zeitraums | Stornierung und Ersatz in einer Transaktion (Bericht B.5 KA11) |
| Löschlauf | Schreibsperre und Monatszeilen; je Objekt und Monat, Urlaubseintrag oder Person eine Transaktion (Bericht B.5 KA15) |

Das Verhalten der Sperre ist **noch nicht getestet**. Technische Prüfung und Lasttest (T3-01, T3-09, T3-10) sind vor der Implementierung Pflicht; bestehen sie nicht, wird vorher eine alternative Sperrstrategie beschlossen. Bewertung, Umsetzungshinweise und Rangfolge für den Fehlerfall: Bericht B.5 KA2.

Fachliche Bedingungen, die über eine Zeile hinausgehen (Höchststunden, Ruhezeit über Objekte hinweg), werden unter der Mitarbeitersperre geprüft.

## 5. Idempotenz

- Ändernde Anfragen tragen einen `Idempotency-Key` (vom Client je Benutzeraktion erzeugt).
- Der Server speichert Schlüssel, Anfrage-Hash und Antwort in derselben Transaktion. Wiederholung → gleiche Antwort. Gleicher Schlüssel mit anderem Inhalt → Fehler.
- Pflicht für Anlegen, Übernehmen, Freigeben, Zurückziehen, Generatorstart, Entscheidungen über Anträge, Krankmeldung, Zuordnungsänderungen, Wiederöffnung eines Monats und die Sammelaktion für Wünsche. Aufbewahrung 24 Stunden. Rechte werden vor jeder Wiedergabe geprüft; gespeichert werden nur Status und Kennungen (Bericht B.4).
- Zusätzlich fachlich abgesichert: eine aktive Freigabe je Objekt und Monat, ein laufender Generatorauftrag, ein Dienst je Mitarbeiter und Tag, ein Eintrag je Wunsch (`source_request_id`).

## 6. Freiwünsche kontrolliert verarbeiten

Das Übernehmen beim Programmstart **entfällt**.

Entschieden (F9, F17):
1. Ein Wunsch wird eingereicht (`eingereicht`). Er erzeugt noch keinen Dienstplaneintrag.
2. SA, OL oder DV nehmen ihn an oder lehnen ihn ab, nie in eigener Sache.
3. Die Annahme eines Wunsches „Wichtig“ oder „Fest“ erzeugt in **derselben Transaktion** den Eintrag „Frei“ mit `origin = 'freiwunsch'` und `source_request_id`, sofern die Zelle objektübergreifend leer und der Monat nicht freigegeben ist. Andernfalls wird das angezeigt und nichts überschrieben.
4. Die Notiz „Automatisch aus Freiwunsch“ ist reiner Anzeigetext. Generator und Anzeige werten im Server `origin` aus, nicht die Notiz.
5. Wird der Eintrag gelöscht, entsteht er nicht von selbst neu.
6. Importierte Wünsche (`bestand`) werden nur über die ausdrückliche Sammelaktion „Offene Wünsche übernehmen“ mit Vorschau verarbeitet.
7. „Fest“ wählen nur SA, OL und DV, nicht für sich selbst. In den Generator gehen die Status `bestand`, `eingereicht`, `angenommen` ein.

## 7. Weitere Abläufe

- **Veraltete Entwürfe:** Lesen berechnet den Status nur (behebt K7); gespeichert wird er beim nächsten ändernden Vorgang.
- **Katalog, Rechte, Einstellungen:** lassen nur Entwürfe **desselben Objekts** veralten.
- **Freigegebener Monat:** Sperre je Objekt und Monat, serverseitig in jeder betroffenen Transaktion. Auch Urlaub, der in einen freigegebenen Monat irgendeines Objekts des Mitarbeiters fällt, wird geprüft. Die Meldung nennt ein fremdes Objekt nicht.
- **Archivierter Monat:** gesperrt (`MONTH_ARCHIVED`). SA und OL können ihn mit Pflichtgrund wieder öffnen; nach der Korrektur ist eine neue Freigabe nötig, die ihn wieder sperrt (mit offenem Hinweis erst eine spätere). Sind produktive Inhalte gelöscht, ist er endgültig gesperrt. Zustände und Übergänge: Bericht B.5 KA14.
- **Generator:** läuft als Auftrag, ist abbrechbar und überlebt das Schließen des Browsers. Nach einem Neustart des Servers gelten laufende Aufträge als abgebrochen.
- **Aktualisierung der Ansicht:** Server-Ereignisse je Objekt oder regelmäßige Abfrage der Monatsversion. Maßgeblich bleibt die Versionsprüfung beim Speichern.

## 8. Änderungshistorie

Jede fachliche Änderung schreibt in `audit_log`: Person, Rolle, Objekt, Aktion, Gegenstand, betroffene Person, vorher, nachher, Anfrage-ID, Kennzeichen „rückwirkend“ und „eigene Sache“, Begründung. Schlägt das Protokoll fehl, wird die Änderung zurückgerollt. Schreibende Zugriffe gibt es nur über eine zentrale Funktion; Trigger und ein Vollständigkeitstest sichern das ab (Bericht B.5 KA3; Aufbau: [checksum-design.md](checksum-design.md) 4.6).

## 9. Pflichttests

| Test | Erwartung |
|---|---|
| Zwei Personen ändern dieselbe Zelle | genau eine gewinnt, die andere erhält 409 |
| Freigabe parallel zu einer Dienständerung | entweder Änderung vor der Freigabe enthalten oder abgewiesen; nie Änderung in freigegebenem Monat |
| Doppelte Freigabeanfrage | eine Version |
| Änderung während eines Generatorlaufs | Entwurf gilt als veraltet |
| Zwei Objekte planen denselben Mitarbeiter gleichzeitig | ein Eintrag, ein Fehler |
| Wiederholte Anfrage nach Netzabbruch | keine Dopplung |
| Wunsch zweimal annehmen | ein Eintrag |
| Wiederöffnung parallel zu Löschlauf oder zweiter Wiederöffnung | genau eine Wiederöffnung; kein Löschen im geöffneten Monat |
| Fehler beim Protokollschreiben | keine Datenänderung |

Die Tests zu Schreibsperre, Last und Fehlerinjektion stehen im [Testplan](implementation-roadmap.md).
