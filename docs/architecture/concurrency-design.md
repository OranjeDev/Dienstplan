# Mehrbenutzerbetrieb und Transaktionssicherheit

Status: Konzept aus Phase 1.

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

Keine langlebigen Bearbeitungssperren: Sie bleiben bei geschlossenen Browsern hängen. **[Vorschlag]** Ein unverbindlicher Hinweis „wird gerade auch von … bearbeitet“.

## 4. Sperren und Isolation

| Vorgang | Vorgehen |
|---|---|
| Einzelne Dienständerung | Zeile `schedule_months` mit `FOR UPDATE`, dann Freigabesperre prüfen, schreiben, `version + 1` |
| Übernahme, Freigabe, Rücknahme, „Erneut prüfen“ | Isolation **SERIALIZABLE**, Monatszeilen des Ladefensters sperren; bei Serialisierungsfehler begrenzt wiederholen |
| Generator lesen | eine Transaktion **REPEATABLE READ, READ ONLY** für alle Eingaben **und** die Prüfsumme (behebt K4) |
| Generator speichern | kurze Schreibtransaktion; kein Datenbankschloss während der Rechnung |
| Gemeinsamer Mitarbeiter | zusätzlich Mitarbeiterzeile sperren |

**Feste Sperrreihenfolge** gegen Verklemmungen: Monatszeilen nach (Objekt, Jahr, Monat), dann Mitarbeiter nach ID.

Fachliche Bedingungen, die über eine Zeile hinausgehen (Höchststunden, Ruhezeit über Objekte hinweg), werden unter der Mitarbeitersperre geprüft.

## 5. Idempotenz

- Ändernde Anfragen tragen einen `Idempotency-Key` (vom Client je Benutzeraktion erzeugt).
- Der Server speichert Schlüssel, Anfrage-Hash und Antwort in derselben Transaktion. Wiederholung → gleiche Antwort. Gleicher Schlüssel mit anderem Inhalt → Fehler.
- Pflicht für Anlegen, Übernehmen, Freigeben, Zurückziehen, Generatorstart, Entscheidungen über Anträge. Aufbewahrung 24 Stunden.
- Zusätzlich fachlich abgesichert: eine aktive Freigabe je Objekt und Monat, ein laufender Generatorauftrag, ein Dienst je Mitarbeiter und Tag, ein Eintrag je Wunsch (`source_request_id`).

## 6. Freiwünsche kontrolliert verarbeiten

Das Übernehmen beim Programmstart **entfällt**.

**[Vorschlag]**
1. Ein Wunsch wird eingereicht (`eingereicht`). Er erzeugt noch keinen Dienstplaneintrag.
2. Eine berechtigte Person nimmt ihn an oder lehnt ihn ab.
3. Annahme eines Wunsches „Wichtig“ oder „Fest“ erzeugt in **derselben Transaktion** den Eintrag „Frei“ mit `source_request_id`, sofern die Zelle leer und der Monat nicht freigegeben ist. Andernfalls wird das angezeigt und nichts überschrieben.
4. Die Notiz beginnt unverändert mit „Automatisch aus Freiwunsch“; Generator und Anzeige werten diesen Anfang aus.
5. Wird der Eintrag gelöscht, entsteht er nicht von selbst neu.
6. Importierte Wünsche (`bestand`) werden nicht automatisch verarbeitet. Eine ausdrückliche Aktion „Offene Wünsche übernehmen“ zeigt vorher eine Vorschau.

**[offen]** Reicht die Annahme als Auslöser, oder soll es nur die ausdrückliche Sammelaktion geben? Dürfen Mitarbeiter die Priorität „Fest“ selbst wählen?

## 7. Weitere Abläufe

- **Veraltete Entwürfe:** Lesen berechnet den Status nur (behebt K7); gespeichert wird er beim nächsten ändernden Vorgang.
- **Katalog, Rechte, Einstellungen:** lassen nur Entwürfe **desselben Objekts** veralten.
- **Freigegebener Monat:** Sperre je Objekt und Monat, serverseitig in jeder betroffenen Transaktion. Auch Urlaub, der in einen freigegebenen Monat irgendeines Objekts des Mitarbeiters fällt, wird geprüft. Die Meldung nennt ein fremdes Objekt nicht.
- **Generator:** läuft als Auftrag, ist abbrechbar und überlebt das Schließen des Browsers. Nach einem Neustart des Servers gelten laufende Aufträge als abgebrochen.
- **Aktualisierung der Ansicht:** Server-Ereignisse je Objekt oder regelmäßige Abfrage der Monatsversion. Maßgeblich bleibt die Versionsprüfung beim Speichern.

## 8. Änderungshistorie

Jede Transaktion schreibt in `audit_log`: Person, Rolle, Objekt, Aktion, Gegenstand, vorher, nachher, Anfrage-ID. Schlägt das Protokoll fehl, wird die Änderung zurückgerollt.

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
| Fehler beim Protokollschreiben | keine Datenänderung |
