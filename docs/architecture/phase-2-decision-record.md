# Entscheidungsbericht: Architektur- und Fachentscheidungen (D1–D6, F1–F18, B1–B16)

**Stand:** 05.12.2026, **zweite Prüfung** (Ä1–Ä5), **Abschlussprüfung** (Ä6–Ä17) und die Entscheidungen des Projektverantwortlichen zu R1 und R2 (B5) samt fünf bestätigten Festlegungen eingearbeitet (Abschnitte A.4 und A.5); **konsolidierter Abschluss** (Ä18–Ä27, Abschnitte A.6 und B.5); **Eigentümerentscheidungen** zu B11, D1, D6 und B6/B9 (Ä28–Ä32, Abschnitt A.7); **letzte Korrekturrunde** (Ä33–Ä35, Abschnitt A.8); **letzte Abschlussprüfung** vom 06.12.2026 (Ä36–Ä41, Abschnitt A.9)
**Grundlage:** Gesamtauftrag „Verbindliche Architektur- und Fachentscheidungen für Dienstplan“, Auftrag „Zweite Prüfung und Korrektur des Phase-2-Decision-Records“ sowie Auftrag „Abschließende Prüfung und eigenständige Entscheidung des Phase-2-Decision-Records“. Hinzu kommen die gezielte Abschlussklärung und die Entscheidungen zu R1 und R2. Der Projektverantwortliche hat ausdrücklich beauftragt und befugt, die Entscheidungen eigenständig und verbindlich zu treffen.
**Status:** Entscheidungen **verbindlich**. Ausgenommen sind die in Abschnitt F als **blockiert** gekennzeichneten Teile. Die Fassung mit den Eigentümerentscheidungen (A.7) wartet auf die Prüfung und ausdrückliche Freigabe durch den Projektverantwortlichen.
**Umfang:** Dieses Dokument trifft Entscheidungen und hält sie fest. Es setzt nichts um: Es wurde kein Code geändert, keine Migration erstellt und keine Phase begonnen. Stand bei Erstellung: Phase 2 nicht begonnen. **Nachtrag 06.12.2026:** Phase 2 wurde danach ausdrücklich freigegeben ([Arbeitsbericht](../phase-2-report.md)); spätere Hinweise in diesem Bericht auf die Sperre geben den Stand bei Erstellung wieder.

**Unveränderte Vorgaben:**
- **K3** gilt wörtlich: „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Die Regel „Überschneidung mit dem Ladefenster“ ist verworfen. D1–D6 legen nur die technische Umsetzung fest und ändern K3 nicht.
- K1–K11 aus der Abschlussprüfung von Phase 1 gelten weiter.
- Die vier Rollen SA, OL, DV und MA gelten je Objekt und ohne Vererbung. Je Objekt kann es mehrere OL und DV geben. Der DV gibt nicht endgültig frei. Freigaben werden protokolliert. Mitarbeiter ohne Konto bleiben planbar.
- RoadPilot wird nicht verändert. `bosch.bz` und `api.bosch.bz` gehören ausschließlich dem Dienstplan, `roadpilot.cc` ausschließlich RoadPilot.

**Abkürzungen:** SA Systemadministrator · OL Objektleiter · DV Dienstplanverantwortlicher · MA Mitarbeiter · Stammobjekt = Objekt der Zuordnung mit `is_home = true` · Zuordnung = Zeile in `employee_site_assignments`.

---

## A. Zusammenfassung

### A.1 Ergebnis

| Gruppe | Anzahl | entschieden | davon mit blockiertem Teil | vollständig blockiert |
|---|---:|---:|---:|---:|
| D1–D6 (Umsetzung von K3) | 6 | 6 | 0 | 0 |
| F1–F18 (Architektur und Fachlichkeit) | 18 | 18 | 4 (F10, F14, F15, F18) | 0 |
| B1–B16 (Rollen und Berechtigungen) | 16 | 16 | 0 | 0 |
| **Summe** | **40** | **40** | **4** | **0** |

Alle 40 Punkte sind entschieden. Bei vier Punkten fehlen Tatsachen, die nur der Projektverantwortliche liefern kann. Blockiert ist dort jeweils nur der genannte Teil (Abschnitt F). Der Rest der Entscheidung gilt.

### A.2 Die wichtigsten Entscheidungen in Kürze

**Prüfsumme (D1–D6):**
1. Eine Zuordnung (Person–Objekt) hat einen oder mehrere **Zuordnungszeiträume**. Ein Zeitraum ist **aktiv**, wenn er nicht storniert ist (`revoked_at` leer). `ended_at` ist nur ein Abschlussvermerk und bestimmt **nicht**, an welchen Tagen die Zuordnung galt (geändert in der zweiten Prüfung, Ä1). Maßgeblich ist der Datenstand der Transaktion, die die Prüfsumme berechnet.
2. „Aktiv“ bezieht sich auf die **Zuordnung**, nicht auf `employees.active`. Global inaktive Mitarbeiter mit zählender Zuordnung zählen weiter, und zwar mit `aktiv = 0`, wie in v1 heute.
3. Der **Planungszeitraum** ist der Kalendermonat des Plans, nicht das Ladefenster.
4. Eine Zuordnung ist im Planungszeitraum **gültig**, wenn einer ihrer aktiven Zeiträume `[valid_from, valid_to]` mindestens einen Kalendertag des Monats enthält. Beide Grenzen zählen mit. Ein leeres `valid_from` oder `valid_to` bedeutet „unbegrenzt“.
5. Dienste des Objekts (`shifts.site_id`) im Ladefenster bleiben vollständig in der Prüfsumme, auch wenn die Zuordnung der Person nicht zählt.
6. v2 kodiert die Zeiträume. Übernahme und Freigabe prüfen für jeden Eintrag, ob an diesem Tag ein aktiver Zeitraum gilt (blockierender Fehler). Eine spätere Beendigung macht früher rechtmäßig geleistete Dienste nicht ungültig. Jede Änderung einer Zuordnung lässt die offenen Entwürfe dieses Objekts ausdrücklich veralten, auch bei v1-Entwürfen. Der Inhalt einer Freigabe wird durch Zuordnungsänderungen nie berührt: Kein Tag mit einer Position einer gültigen Freigabe kann ungültig werden (Ä7). Alle datenändernden Transaktionen laufen in SERIALIZABLE mit fester Sperrreihenfolge (Ä8).

**Architektur (F):**
- Der Dienstplan läuft als **eigener Stack** auf dem Server: eigener WireGuard-Zugang, eigener Caddy, eigene PostgreSQL-17-Instanz und eigene Docker-Netze. Er tritt keinem RoadPilot-Netz bei und nutzt weder den vorhandenen Caddy noch die vorhandene PostgreSQL-Instanz (F10, F11).
- Erreichbar ist er nur über das VPN. Das Frontend liegt unter `bosch.bz`, die API unter `api.bosch.bz` (F10, F11). Das VPN endet im Netz-Namensraum des WireGuard-Containers **ohne Weiterleitung**: VPN-Geräte erreichen nur Caddy auf 443 (und 80 nur für die Umleitung), nichts sonst, auch einander nicht (F10, Ä2).
- Mit der Umstellung gibt es keinen lokalen Modus mehr. PostgreSQL ist dann die einzige führende Datenbank (F16).
- Schon die Tatsache „krank“ ist ein Gesundheitsdatum. Echte Mitarbeiterdaten bleiben gesperrt, bis alle rechtlichen Voraussetzungen nachgewiesen sind. Dieses Dokument behauptet keine Datenschutzkonformität (F14, Ä3).
- Die Prüfsumme v2 entspricht den Eingaben von v1, ergänzt um Objekt-ID, Längenpräfixe, Zuordnungszeiträume und eine Kennzeichnung, ob ein Eintrag aus einem Wunsch stammt. Maßgeblich dafür ist allein das strukturierte Feld `shifts.origin`, nie die Notiz. Wünsche selbst gehen nicht in v2 ein (F17, Ä4).
- Gesichert wird zweimal täglich; die monatliche Probe hält Klartext ausschließlich im Arbeitsspeicher (F18, Ä14). Sicherungen gelten nur dann als extern, wenn sie bei einem **anderen Anbieter bzw. Konto** unveränderbar (WORM) liegen und ohne den ursprünglichen Server wiederhergestellt werden können (F18, Ä5).

**Rechte (B):** Die Empfehlungen aus Phase 1 werden im Wesentlichen bestätigt und an mehreren Stellen genauer gefasst:
- Der DV erhält **keine** Mitarbeiterverwaltung, **keinen** Automatik-Ausschluss und **keine** Vertragsdaten-Pflege.
- Für den DV gilt eine zeitliche Änderungssperre für ältere Monate (B11).
- Entscheidungen in eigener Sache sind verboten (B12).
- **Protokoll, Hinweise, Löschung** (konsolidierter Abschluss, B.5): verkettetes Protokoll mit Schreibsperre, eigene Löschrolle, Löschjournal vor jeder Löschung, externe Anker, Archivmonate mit kontrollierter Wiederöffnung (B11, KA13), neutrale Abwesenheitshinweise.
- Einen Abwesenheitshinweis (Krankmeldung bei Einsatz in einem anderen Objekt) bestätigen nur SA und OL des betroffenen Objekts, nie in eigener Sache. Nur diese Bestätigung erledigt ihn; bis dahin blockiert er die Freigabe, solange an dem Tag ein Arbeitsdienst steht (B5, R1, R2).

### A.3 Gesamtprüfung auf Konsistenz

Alle Entscheidungen wurden nach dem Entwurf gegeneinander, gegen K1–K11 und gegen die Bestandsdokumente geprüft. Dabei wurden folgende Punkte geklärt oder korrigiert. Die Zeilen G1–G24 geben den Stand der jeweiligen Prüfung wieder; G8, G16 und G18 sind an die Abschlussprüfung angepasst.

| Nr. | Prüfpunkt | Ergebnis |
|---|---|---|
| G1 | D4 (mindestens ein Tag im Monat) gegen die verworfene Ladefenster-Regel | **Verträglich.** Bezugszeitraum ist der Kalendermonat (D3), nicht das Ladefenster. Die verworfene Regel wird nicht wieder eingeführt. Im Text von D4 ausdrücklich abgegrenzt. |
| G2 | D2 und D4 gegen die Bedingung „bestehende v1-Werte bleiben gleich“ | **Verträglich.** Beim Import erhalten alle 15 Mitarbeiter, auch die inaktiven `2` und `11`, eine Zuordnung mit genau einem Zeitraum ohne Grenzen, nicht abgeschlossen und nicht storniert (D1 in der Fassung Ä1). Damit zählen alle für jeden Monat, und die v1-Bytefolge bleibt gleich. |
| G3 | D5 (Dienste bleiben) gegen F1 (Dienste anderer Objekte nicht in der Prüfsumme) | **Verträglich.** D5 betrifft Dienste **desselben** Objekts, F1 Dienste **anderer** Objekte. Maßgeblich ist in beiden Fällen `shifts.site_id`. |
| G4 | F4 (ein Eintrag je Person und Tag, objektübergreifend) gegen F1 (anonyme Belegung) | **Korrigiert:** Ein „Frei“, „Urlaub“ oder „Krank“ aus einem anderen Objekt erscheint dort als „anderweitig belegt“ bzw. „abwesend“ ohne Art, nie mit dem Namen des Objekts. Das ist in F1 und F4 gleich formuliert. |
| G5 | F11 (eigener Stack) gegen K6 (Netztrennung, Möglichkeiten A–C) | **Korrigiert:** Die Möglichkeiten A–C setzten voraus, dass der vorhandene Caddy genutzt wird. Mit F10/F11 entfällt das. Es gilt eine vierte Möglichkeit D „eigener Zugangsweg“ ohne Änderung an RoadPilot. K6 bleibt als Befund gültig. |
| G6 | F11 (eigene PostgreSQL-Instanz) gegen K7 | **Verträglich.** K7 beschreibt die Grenze einer gemeinsamen Instanz. Diese Grenze entfällt. |
| G7 | F18 (Aufbewahrung der Sicherungen) gegen F14 (Löschfristen blockiert) | **Geregelt (in der zweiten Prüfung präzisiert):** Die Aufbewahrung in F18 gilt verbindlich. Ergeben die blockierten Löschfristen aus F14 kürzere Höchstfristen, gehen diese vor. Weil die Sperrfristen der unveränderbaren Ablage (F18) nachträglich nicht verkürzt werden können, wirkt eine kürzere Frist nur für neue Sicherungen. Da echte Daten erst nach Auflösung von Blockade 3 gesichert werden (F14), sind die Fristen vor der ersten Sicherung echter Daten festgelegt. Ein Konflikt mit bereits gesperrten Sicherungen echter Daten kann so nicht entstehen. |
| G8 | B16 (Zuordnung beenden) gegen die Eindeutigkeit des Stammobjekts | **Korrigiert:** Ein Zeitraum der Stammzuordnung darf nur beendet oder befristet werden, wenn keine andere Zuordnung derselben Person nach dem neuen Ende an irgendeinem Tag gültig ist. Sonst muss der SA vorher das Stammobjekt umsetzen (Ä9). |
| G9 | F7 (DV entscheidet Urlaub) gegen F2 (Urlaub entscheidet das Stammobjekt) und B12 | **Verträglich.** Über Urlaub entscheiden OL und DV **des Stammobjekts**, nie über den eigenen Urlaub. |
| G10 | F9 (Annahme erzeugt „Frei“) gegen K1 aus der Gleichzeitigkeitsanalyse (Wettlauf beim Programmstart) | **Verträglich.** Die automatische Umwandlung beim Start entfällt im Server. Die Annahme ist eine Handlung einer verantwortlichen Person in einer Transaktion. |
| G11 | F5 (Höchststunden objektübergreifend) gegen F1 (keine fremden Dienste in der Prüfsumme) | **Verträglich.** Fremde Stunden fließen als anonyme Belegung in Generator und Prüfung ein und werden bei Übernahme und Freigabe erneut geprüft, nicht über die Prüfsumme. |
| G12 | F13 (TOTP für DV) gegen B5 (DV erfasst Krankmeldungen) | **Verträglich und begründend:** Wer Gesundheitsdaten erfasst, braucht einen zweiten Faktor. |
| G13 | B8 (Notiz nicht sichtbar) gegen F14 (Auskunftsrecht) | **Geregelt:** Ausgeblendet ist die Notiz nur in der Oberfläche. Bei einer Auskunftsanfrage wird sie vollständig mitgeteilt. Gesundheitsangaben in Notizen sind unzulässig. |
| G14 | Roadmap-Vorbedingungen der Phasen 3, 4, 7, 8 und 9 | Phase 3 hat **keine** offene Vorbedingung mehr aus D, F oder B; Phase 4 ebenfalls nicht: R1 und R2 zu B5 sind entschieden. Phase 6 braucht die Angaben aus F15, Phase 7 die aus F10 und F18, Phase 8 die aus F14 und F15 sowie eine erfolgreiche vollständige Wiederherstellung ohne den ursprünglichen Server (F18). |

**Zusätzliche Prüfpunkte der zweiten Prüfung (nach Einarbeitung von Ä1–Ä5):**

| Nr. | Prüfpunkt | Ergebnis |
|---|---|---|
| G15 | D1 (aktiv = nicht storniert) gegen den Wortlaut von K3 | **Verträglich.** K3 bleibt wörtlich. „Aktiv“ und „gültig“ bleiben zwei getrennte Bedingungen: Ein stornierter Zeitraum zählt nie, auch wenn sein Intervall den Monat berührt. Ein beendeter Zeitraum zählt in den Monaten, in denen er galt, und in keinem späteren. |
| G16 | D1/D6 gegen das Fallbeispiel „Ende 20.12., Dienst 10.12., Prüfung 22.12.“ | **Gelöst.** Der Zeitraum ist aktiv und berührt den Dezember. Die Person zählt im Dezember, der Dienst vom 10.12. ist gültig. Einträge nach dem 20.12. in diesem Objekt verhindern bereits die Beendigung (D6 Regel 4a). Der Abschluss ist möglich, weil `valid_to` am 20.12. nicht in der Zukunft liegt (Ä6). Im Januar zählt die Person nicht. |
| G17 | D1 (neue Tabelle für Zeiträume) gegen bestehende Fremdschlüssel `(employee_id, site_id)` | **Verträglich.** Die Zuordnungstabelle behält ihren PK. `shifts`, `free_requests` und `employee_position_permissions` verweisen weiter auf sie. Nur die Zeitraumspalten wandern in die neue Tabelle. |
| G18 | D6 Regel 4 (Schutz freigegebener Monate) gegen F8 (Rücknahme) und B11 | **Verträglich.** Wer einen Tag mit Freigabeposition ungültig machen muss, zieht die Freigabe zuerst nach F8 zurück; Ein- und Austritte an Tagen ohne Positionen brauchen das nicht (Ä7). Rückwirkende Grenzen brauchen wie in B11 eine Begründung. Der DV hat keine Befugnis an Zuordnungen. |
| G19 | D6 Regel 2 (jetzt alle Eintragsarten) gegen F4 („Frei“ nur bei zählender Zuordnung) | **Angeglichen.** F4 verlangt jetzt die Gültigkeit am Tag, nicht nur im Monat. Beide Regeln sagen dasselbe. |
| G20 | F17 (`origin`) gegen F9 (Annahme) und den lokalen Generator | **Verträglich.** F9 setzt `origin = 'freiwunsch'`. Die Notiz bleibt nur Anzeige. Die Importregel bildet genau die Erkennung des lokalen Generators nach (`repository.rs`, `label == "Frei"` und Notizpräfix). Damit plant der Server auf importierten Daten wie die lokale App. v1 enthält weder Notiz noch Herkunft und bleibt bytegleich. |
| G21 | F10 (keine Weiterleitung, eigene Uplink-Netze) gegen F11 (Netztrennung) und F18 (Upload nach außen) | **Angeglichen.** F11 nennt jetzt vier Netze. Der Sicherungscontainer hat als einziger Container außer WireGuard/Caddy einen Ausgang nach außen, nur TCP 443 zu öffentlichen Adressen und DNS (Ä11). |
| G22 | F14 (Gesundheitsdaten in Protokoll, Export, Sicherung) gegen B9, B10, F18 und das verkettete Protokoll ([checksum-design.md](checksum-design.md) 4.5) | **Angeglichen.** B10 erhält die Ausgabeform „Aushang“ ohne Abwesenheitsart. Die Kette des Änderungsprotokolls muss das Löschen von Inhalten nach Fristablauf erlauben, ohne die Prüfbarkeit zu verlieren (Anforderung an M7). Sicherungen laufen über Fristen aus. Nach einer Rückspielung werden zwischenzeitliche Löschungen erneut angewandt (F14, F18). |
| G23 | F18 (Wiederherstellung ohne Server) gegen F13 (TOTP-Schlüssel außerhalb der DB) und Siegelschlüssel ([checksum-design.md](checksum-design.md) 4.5) | **Angeglichen.** Ohne diese Schlüssel wären wiederhergestellte TOTP-Geheimnisse und Siegel unbrauchbar. F18 sichert sie deshalb als getrenntes, verschlüsseltes Schlüsselpaket. |
| G24 | Rechte: Zuordnungsänderungen (D6 Regel 4) gegen F3 und B16 | **Verträglich.** Befristen und Beenden (Ende setzen oder vorziehen): SA und OL des Objekts (B16). Anlegen, Verlängern, Beginn ändern, Reaktivieren und Stornieren: nur SA (F3). |

**Prüfpunkte der Abschlussprüfung (nach Einarbeitung von Ä6–Ä17).** Die Aussage der zweiten Prüfung, es sei kein Widerspruch offen, traf nicht zu: Die folgenden Punkte zeigten Widersprüche und nicht ausführbare Vorgaben, auch in den dort geänderten Abschnitten.

| Nr. | Prüfpunkt | Befund und Ergebnis |
|---|---|---|
| G25 | F10 gegen das tatsächliche Verhalten von Docker, nftables und WireGuard | Regelwerk war lückenhaft bzw. hätte den Dienst blockiert. **Korrigiert** (Ä11). Praktisch nachgewiesen wird es erst mit den Phase-7-Tests. |
| G26 | F14/B5 gegen die heutige Krankmeldung (`sickness.rs`: Notiz bleibt erhalten) | Freitext wäre an Krankeinträge gelangt. **Korrigiert** (Ä12). |
| G27 | F17 (`origin` fast unveränderlich) gegen B5 (ersetzt Einträge), F9 und Entwurfstabellen | Widersprüchlich; Entwurfsdienste enthalten nie „Frei“. **Korrigiert** (Ä13). |
| G28 | F18 (Probe, Prüfungen, Aufbewahrung) gegen F10, `age` und S3-Objektsperre | Teile nicht ausführbar. **Korrigiert** (Ä14). |
| G29 | D1 (höchstens ein offener Zeitraum) gegen Befristung und Reaktivierung | Reaktivierung nach abgelaufener Befristung war blockiert, ein abgeschlossenes Ende in der Zukunft unkorrigierbar. **Korrigiert** (Ä6). |
| G30 | D6 Regel 4b gegen den normalen Ablauf (freigeben, dann Austritt) | Zu streng; jede Änderung hätte eine Rücknahme erzwungen. **Korrigiert** (Ä7). |
| G31 | D6 Regel 4 gegen gleichzeitige Dienständerungen (Isolation) | Veraltete Lesestände möglich. **Korrigiert** (Ä8). |
| G32 | B16 gegen B7 und B13 (Deaktivieren von Leitungs- und SA-Konten) | Ein OL hätte ein Leitungs- oder SA-Konto sperren können. **Korrigiert** (Ä10). |
| G33 | B5 gegen F4 (Krankheit bei Einsatz in zwei Objekten) | Fall war nicht entschieden. **Entschieden** (Ä15, ergänzt um R1 und R2). |
| G34 | F9 gegen Wunschstatus im Generator | Nicht entschieden; abgelehnte „Fest“-Wünsche hätten wie in der lokalen Abfrage gewirkt. **Entschieden** (Ä16). |
| G35 | K1–K11 und K3 gegen Ä6–Ä17 | **Unverändert.** K3 gilt wörtlich; die Basisarchitektur (eigener Stack, VPN, PostgreSQL, Rollen, v1/v2) bleibt. |
| G36 | v1-Bytegleichheit gegen Ä6–Ä17 | **Unberührt:** Kein Punkt ändert Eingaben oder Kodierung von v1. Ä6 ändert nur Regeln für Änderungen, nicht den Importbestand. |
| G37 | Roadmap und Vorbedingungen der Phasen | Phase 2: keine neue inhaltliche Vorgabe, bleibt gesperrt. Phase 3: zusätzlich v2-Bytespezifikation mit Testvektoren. Phase 8: zusätzlich Bereinigung der Seed-Datei (F14 Nr. 11). |
| G38 | R1/R2 (B5) gegen B9, B12, F14, D6 Regel 5 und F8 | **Verträglich.** Erledigt wird ein Hinweis nur durch die Bestätigung von SA oder OL des betroffenen Objekts, nie in eigener Sache (B12 ergänzt). Die Sichtbarkeit des Protokolleintrags folgt B9 ohne Erweiterung, Inhalt und Löschung folgen F14. Die Bestätigung ändert weder Eintrag noch Freigabe; sie hebt nur die Sperre auf. Weil der Hinweis an Person, Objekt und Tag hängt und nicht am Dienst, blockiert er auch einen später neu angelegten Arbeitsdienst. Bestätigung, Dienständerung, Krankmeldung und Freigabe sperren dieselbe Monatszeile. |
| G39 | Bestätigte Festlegungen zur Sicherung gegen F18 (zwei Läufe, 24 Stunden, 14/8/12, Sperrfristen) und die Prüfstufen | **Verträglich.** Keine Zahl und keine Frist ändert sich. |
| G40 | F11 „Technik“ gegen F10 Ebene 2 (vertrauenswürdiger Proxy) | **Widerspruch korrigiert** (Schlussdurchsicht): F11 nannte den Proxy-Bereich des Netzes, F10 allein die feste Edge-Adresse von Caddy. Es gilt F10. |
| G41 | F9 Nr. 2 gegen B13 (volle Rechte des SA) | **Angeglichen** (Schlussdurchsicht): Die Sammelaktion nennt jetzt wie die Annahme in F9 Nr. 1 auch den SA. Folgt aus B13; B12 gilt unverändert. |
| G42 | D.9 gegen B5 (Prüfung offener Abwesenheitshinweise) | **Widerspruch korrigiert** (nach der Schlussdurchsicht): D.9 nannte die Hinweise bei Übernahme **und** Freigabe. Es gilt B5: Die Entwurfsübernahme prüft keine Abwesenheitshinweise; offene Hinweise können nur die Freigabe blockieren, an Tagen mit Arbeitsdienst (`ABSENCE_NOTICE_OPEN`). Nur D.9 wurde angepasst, B5 ist unverändert. |

**Prüfpunkte des konsolidierten Abschlusses:**

| Nr. | Prüfpunkt | Befund und Ergebnis |
|---|---|---|
| G43 | F14 Nr. 13 gegen Nr. 14 (Prüfberichte in der Kopfzeile) | **Widerspruch korrigiert** (Ä20) |
| G44 | R2 gegen F14 Nr. 13 (offene Hinweise) | **Gelöst** ohne Änderung von R2: kein Archivieren mit offenem Hinweis (Ä24). Rechtlicher Vorbehalt in Blockade 3 |
| G45 | D1 (neue Zeiträume mit `valid_from`) gegen die Korrektur importierter Zeiträume | **Korrigiert** (Ä25) |
| G46 | D6 Regel 4b gegen gelöschte Freigabepositionen | **Korrigiert** durch Archivmonate (Ä20) |
| G47 | Protokollkette gegen SERIALIZABLE mit drei Wiederholungen | **Korrigiert** (Ä18); Verhalten noch nicht getestet |
| G48 | B5/F1 („ohne Objektnamen“) gegen sichtbare Handelnde im Protokoll des betroffenen Objekts | **Korrigiert** (Ä23) |
| G49 | Bestandsdokumente unter `docs/architecture/` | An diesen Stand angepasst (E.4), einschließlich `docs/phase-1-handover.md` (Ä41) |
| G50 | Wiederöffnung (B11) gegen KA6, KA8, KA9 und die Bedingungen zu geleerten Entwurfsfeldern | **Angeglichen** durch KA13 (Ä28) |
| G51 | CK „Rücknahmegrund gesetzt“ gegen das Leeren von `withdraw_reason` (KA6) | **Widerspruch korrigiert** (Ä32) |
| G52 | F14 Nr. 13 (Löschregeln) gegen KA5 (kein Löschrecht für produktive Einträge, Wünsche, Urlaub) | **Geschlossen** durch das Lösch- und Aufbewahrungskonzept KA15 (Ä36). Offen bleiben nur die Fristdauern und die rechtliche Prüfung (Blockade 3); bis dahin wird nichts gelöscht |
| G53 | B6/B9-Sichtbarkeit gegen KA7 (DV sah bisher dieselbe Liste wie SA und OL) | **Angeglichen** (Ä31) |
| G54 | Archivsperre (KA6) nannte Urlaubsdaten nicht | **Lücke geschlossen** (Ä37) |
| G55 | Zeitraum ohne `valid_from` mit leerem `created_by` auch durch die Anwendungsrolle möglich | **Lücke geschlossen** (Ä38) |

Nach diesem Stand ist mir innerhalb dieses Berichts und der Dokumente unter `docs/architecture/` kein offener Widerspruch bekannt; die frühere Lücke beim Löschweg (G52) ist geschlossen. Bei Abweichungen ist dieser Bericht maßgeblich. Technische Aussagen zu Docker, Firewall, `tmpfs`, Objektsperre und Datenbankverhalten sind am Entwurf geprüft, **nicht** an einem System erprobt.

### A.4 Änderungen der zweiten Prüfung

Geprüft wurden die fünf in der ersten Prüfung benannten Punkte. K1–K11 sind unverändert, K3 gilt wörtlich. Geändert wurde nur, wo es zwingend war.

| Nr. | Punkt | Bisherige Entscheidung | Neue Entscheidung | Begründung | Folgeänderungen |
|---|---|---|---|---|---|
| Ä1 | D1, D4, D6 | aktiv ⇔ `ended_at IS NULL`. Eine Zeile je Person und Objekt. Wiederaufleben setzt dieselbe Zeile zurück. Prüfung je Tag gegen „nicht beendete Zuordnung“, nur Arbeitsdienste. | Zuordnung und **Zuordnungszeitraum** getrennt (neue Tabelle). aktiv ⇔ nicht storniert. `ended_at` ist nur ein Abschlussvermerk. Grenzen gelten einschließlich. Reaktivierung = neuer Zeitraum, alte Zeiträume unveränderlich. Prüfung je Tag gegen die Zeiträume, für alle Eintragsarten. Schutzregeln für künftige Einträge und freigegebene Monate. | Die bisherige Regel machte einen am 10.12. rechtmäßig geleisteten Dienst ungültig, sobald die Zuordnung am 20.12. beendet wurde, und die Person fiel aus der Dezember-Prüfsumme. Das Zurücksetzen der Zeile überschrieb den Verlauf. | D2, F2, F3, F4, B16, G2, G8, C, D.1, D.3, D.4, E.1, E.2 (M2), E.4 |
| Ä2 | F10 (mit F11) | WireGuard-Container, Caddy im selben Netz-Namensraum. Netzregeln nicht festgelegt. | Ausdrückliches Regelwerk auf drei Ebenen: WireGuard-Namensraum (keine Weiterleitung, nur 443/80 eingehend, Ausgang begrenzt), Docker-Netze (vier Netze, feste Namen und Bereiche) und Host (DOCKER-USER und INPUT, nur Dienstplan-Schnittstellen; durch Ä11 ersetzt). Kein Peer-zu-Peer-Verkehr, Split-Tunnel auf den Geräten. | Ohne Festlegung hätten übliche WireGuard-Abbilder Weiterleitung und NAT eingeschaltet. VPN-Geräte hätten dann Host-Dienste, veröffentlichte RoadPilot-Ports und das Edge-Netz erreichen können. | F11, F18, G21, D.2, E.1 (Phase 7) |
| Ä3 | F14 | Krankheit „nur als Tatsache“, Freitext ausgeschlossen. Organisatorisches blockiert. | Die Tatsache „krank“ ist als Gesundheitsdatum eingestuft. Erfasst sind alle Orte: Einträge, Protokolle, Exporte, Sicherungen, Betriebsprotokolle, Testumgebungen. Freitextregel für **alle** Freitextfelder. Sperre echter Daten mit vollständiger Nachweisliste. Ausdrücklich keine Konformitätsbehauptung. | Der Verzicht auf Diagnosen macht die Verarbeitung nicht unbedenklich. Gesundheitsdaten können über Protokolle, Exporte und Sicherungen abfließen. | B9, B10, F18, G7, G22, D.5, E.2 (M7), Blockade 3 |
| Ä4 | F17 (mit F9) | Kennzeichen „aus Wunsch“ = `source_request_id` vorhanden **oder** Notiz beginnt mit „Automatisch aus Freiwunsch“. | Maßgeblich ist allein `shifts.origin`. Die Notiz wird nie technisch ausgewertet. Einmalige, protokollierte Ableitung beim Import mit genau der Regel des lokalen Generators. | Notizen sind frei änderbar. Ein Tippfehler oder ein absichtlich eingetippter Text hätte die Planung und die Prüfsumme verändert. | F9, G20, D.1, D.8, D.9, E.2 (M4), E.4 |
| Ä5 | F18 | Lokales Volume plus ein Ziel außerhalb mit „nur anhängen“. Privater Schlüssel offline. Monatliche automatische und vierteljährliche manuelle Probe. | Mindestkriterien für ein unabhängiges Ziel: anderer Anbieter bzw. anderes Konto, WORM im Compliance-Modus, nur Schreibzugang vom Server. Schutz gegen gegenseitige Kompromittierung. Schlüsselverwahrung und -wechsel. Gesichertes Schlüsselpaket. Wiederherstellung ohne den ursprünglichen Server mit Ablauf und Zielzeit. Drei Prüfstufen mit Voraussetzungen. Das lokale Volume ist ausdrücklich keine Sicherung. | Ein Volume oder Verzeichnis auf demselben Server fällt mit ihm aus. Eine automatische Rückspielprobe mit Entschlüsselung widerspräche dem offline verwahrten Schlüssel. | F10/F11 (Ausgangsnetz), F13 (Schlüsselpaket), G7, G14, G23, Blockade 5 |

---

### A.5 Änderungen der Abschlussprüfung

K1–K11 sind unverändert, K3 gilt wörtlich. Die Begründungen stehen ausführlich an den genannten Stellen.

| Nr. | Punkt | Bisheriger Stand | Neuer Stand | Grund |
|---|---|---|---|---|
| Ä6 | D1 | `ended_at` auch bei künftigem `valid_to`; höchstens ein offener Zeitraum; Stornieren nur ohne jeden Eintrag | Abschluss nur bei Ende bis heute; keine Anzahlgrenze; Korrektur durch Stornieren und Neuanlegen, geprüft am Ergebnis | Reaktivierung blockiert, falsche Enddaten nicht korrigierbar |
| Ä7 | D6 Regel 4b/4d | Jede Gültigkeitsänderung in freigegebenen Monaten abgewiesen | Abgewiesen nur, wenn ein Tag mit gültiger Freigabeposition ungültig würde | Normale Ein- und Austritte hätten Rücknahmen erzwungen |
| Ä8 | D6 Regel 5 (alle Schreibwege) | Isolation nur für Übernahme, Freigabe, Rücknahme festgelegt | Alle Schreibtransaktionen SERIALIZABLE, begrenzte Wiederholung, feste Sperrreihenfolge | Wettlauf zwischen Zuordnungs- und Dienständerung |
| Ä9 | B16, F2, G8 | Stamm-Invariante an „nicht abgeschlossen“ geknüpft | An Gültigkeitstage geknüpft; Umsetzen und Erzwingen festgelegt | Abschluss sagt nichts über Gültigkeit |
| Ä10 | B16 | OL des Stammobjekts deaktiviert jede Person samt Konto | Leitungs- und SA-Personen nur durch den SA; letzter SA geschützt | Umgehung von B7 und B13 |
| Ä11 | F10, F11 | `DOCKER-USER`/`INPUT`; unvollständige Namensraumregeln | Eigene nftables-Tabelle; vollständige Regeln; Neustartverhalten; neue Tests | Unter Docker teils nicht funktionsfähig bzw. lückenhaft |
| Ä12 | F14, B5 | Notizen an Krankeinträgen möglich und importierbar | Leere Notiz erzwungen, Importabbruch, Protokolleinstellungen, weitere Fundorte, Löschverfahren, Seed-Datei, Probeläufe | Gesundheitsdaten hätten abfließen können |
| Ä13 | F17 | `origin` fast unveränderlich; Kennzeichen an Entwurfsdiensten; Hash aus `jsonb` | Herkunft bei Änderung von Art, Person, Datum neu; kein Entwurfskennzeichen; `text` statt `jsonb`; Spezifikation vor Phase 3 | Widersprüche und nicht ausführbare Vorgaben |
| Ä14 | F18 | Ein Lauf 02:30 Ortszeit; Probe „ohne Volume“; Prüfung am `age`-Kopf; Bereiche je Stufe | Zwei Läufe (UTC); Probe nur im `tmpfs`; Prüfung gegen hinterlegten Schlüssel; Buckets je Stufe; Quellstand und Abbilder gesichert | Klartext auf Platte, nicht ausführbare Prüfung, 24-Stunden-Grenze ohne Reserve |
| Ä15 | B5, F1, F4 | Krankheit an Tagen mit Eintrag in anderem Objekt ungeregelt | Fremde Einträge unverändert; Abwesenheitshinweis ohne Art; Freigabe mit Arbeitsdienst blockiert, bis SA oder OL ausdrücklich bestätigen (R1, R2) | Sonst bliebe eine kranke Person unbemerkt eingeplant |
| Ä16 | F9, B12 | Eingehende Wunschstatus nicht festgelegt | `bestand`, `eingereicht`, `angenommen`; nie abgelehnt oder zurückgezogen; kein „Fest“ für sich selbst | Abgelehnte Wünsche dürfen nicht sperren |
| Ä17 | B.4, B13, B6, F12, B12 | Wiederholte Anfragen, Rückweg bei Deployments, Sichtbarkeit von Personen nicht festgelegt; SQL in B13 ungültig; eigene Zuordnungen nicht als eigene Sache genannt | Ergänzt bzw. korrigiert | Fehlende bzw. nicht ausführbare Vorgaben |

---

### A.6 Änderungen des konsolidierten Abschlusses

K1–K11 sind unverändert, K3 gilt wörtlich, R1 und R2 sind unverändert. Die Einzelheiten stehen in Abschnitt B.5.

| Nr. | Punkt | Bisheriger Stand | Neuer Stand | Grund |
|---|---|---|---|---|
| Ä18 | D6 Regel 5 | Sperren beginnen mit den Monatszeilen | Davor die Schreibsperre auf `audit_write_lock`, Zeitlimits (KA2) | Verkettetes Protokoll unter SERIALIZABLE hätte Wiederholungen erschöpft (KF5) |
| Ä19 | F14 Nr. 6, M7 | Aufbau der Kette offen | Ketten, Spalten, Kodierung, Löschvermerke, Schutz (KA1, KA3, KA4) | Vor dem SQL festzulegen |
| Ä20 | F14 Nr. 14, B11, M6 | Kopfzeile, Inhalts-Hash und Siegel bleiben | Auch `check_json`, `content_hash`, `fingerprint`, `withdraw_reason` werden geleert; Siegel immer, auch Importsiegel; Archivmonate (KA6) | Widerspruch Nr. 13/14, Rückschluss auf Krankheit, Schutzlücke nach Löschung |
| Ä21 | F14 Nr. 14, D.2, M8 | Rolle `dienstplan_retention` nur für Freigabepositionen und -ereignisse | Alle Löschungen nach Fristablauf, eng begrenzt (KA5) | Protokoll und Hinweise waren sonst nicht löschbar |
| Ä22 | F14 Nr. 9, F18 | Journal nach jedem Löschlauf | Journal vor der Löschung; Wiederherstellungsprozedur (KA9) | Abbruch hätte Löschungen ohne Journal hinterlassen |
| Ä23 | B5, B6, B9, D.5 | „abwesend – Eintrag prüfen“; Handelnde sichtbar | Neutraler Text; Handelnde beim Anlage-Eintrag nur für SA; Namensanzeige in der Hinweisliste (KA7) | Datensparsamkeit; Quellobjekt war erkennbar |
| Ä24 | B5, D.1 | Schema und Aufbewahrung der Hinweise offen | Schema und Löschweg; offene Hinweise sperren das Archivieren (KA8) | Vereinbarkeit von R2 und F14 Nr. 13 (KF2) |
| Ä25 | D1 | Neue Zeiträume immer mit `valid_from` | Ausnahme für den Ersatz eines stornierten Zeitraums ohne `valid_from` (KA11) | Korrektur importierter Zeiträume war unmöglich (KF3) |
| Ä26 | F18 | keine Anker | Anker der Kettenköpfe in eigenem Bucket (KA10) | Schutz der Historie gegen privilegiertes Umschreiben |
| Ä27 | Schema S5, S7–S12 und weitere Vorschläge | offen | entschieden (KA11) | Vor dem SQL festzulegen |

---

### A.7 Eigentümerentscheidungen vom 05.12.2026

Der Projektverantwortliche hat vier Punkte entschieden. K1–K11, K3, R1 und R2 sind unverändert.

| Nr. | Punkt | Bisheriger Stand | Neuer Stand | Grundlage |
|---|---|---|---|---|
| Ä28 | B11, KA6 | Archivmonate für alle unveränderlich | Gesperrt, aber kontrolliert wieder zu öffnen: Pflichtgrund, Protokoll, neue Freigabe, Freigabehistorie bleibt (KA13) | Eigentümerentscheidung; technische Folgen selbst entschieden |
| Ä29 | D1, KA11 | Ersatz darf leeres `valid_from` übernehmen | Nur als **dokumentierte Importkorrektur** in derselben Transaktion, mit Verweis auf den ersetzten Zeitraum | Eigentümerentscheidung |
| Ä30 | D6 Regel 5, KA2 | Nachweis T3-01 als erste Arbeit | Technische Prüfung **und** Lasttest vor der Implementierung verpflichtend; sonst vorher alternative Sperrstrategie | Eigentümerentscheidung (Sperre selbst unverändert) |
| Ä31 | B6, B9, KA7 | SA, OL, DV sehen dieselbe Liste | SA und OL vollständig; DV neutraler Hinweis mit Name und Tag; Auslöser im Protokoll nur SA | Eigentümerentscheidung |
| Ä32 | F8, Schema | CK verlangt bei Rücknahme immer einen Grund | Gilt nicht für nach Fristablauf geleerte Kopfdaten | Fehler im konsolidierten Abschluss |

---

### A.8 Letzte Korrekturrunde

Die Eigentümerentscheidungen zu B11, D1, D6 und B6/B9 sowie K3, R1 und R2 sind unverändert.

| Nr. | Punkt | Präzisierung |
|---|---|---|
| Ä33 | B11, KA13 | Ein Monat, dessen produktive Inhalte gelöscht wurden, ist dauerhaft gesperrt; es gibt keinen Wiederherstellungsprozess. Eine Zustandsmaschine für Monate (KA14) |
| Ä34 | KA11 (Importkorrektur) | SA folgt aus F3 und D6 Regel 4e; Datenbankbedingungen für `corrects_period_id`, Historie und Löschung |
| Ä35 | KA7 | Sichtbarkeit für den DV je Zustand des Hinweises und je Weg festgelegt |

---

### A.9 Letzte Abschlussprüfung (06.12.2026)

K1–K11, K3, R1, R2 und die Eigentümerentscheidungen zu B11, D1, D6 und B6/B9 sind **unverändert**. Die folgenden Entscheidungen wurden im Auftrag des Projektverantwortlichen eigenständig getroffen.

#### Ä36 – Aufbewahrung und Löschung (schließt G52)
- **Entscheidung:** Vollständiges Löschkonzept in B.5 KA15, einschließlich produktiver Einträge, Wünsche, Urlaubsdaten und der Pseudonymisierung ausgeschiedener Personen. Ohne eingetragene Frist löscht keine Regel.
- **Begründung:** F14 Nr. 13 verlangt Löschregeln. Der Weg ist eine technische Frage und vor dem SQL festzulegen; nur die Dauer ist eine rechtliche.
- **Dokumente:** dieser Bericht (KA5, KA13–KA15, Blockade 3), [database-schema.md](database-schema.md), [security-concept.md](security-concept.md), [concurrency-design.md](concurrency-design.md), [implementation-roadmap.md](implementation-roadmap.md).
- **Umsetzung:** Rechte und Trigger für `dienstplan_retention` im SQL vor Phase 3 (M4, M6, M8), Test T3-14; der Löschlauf selbst erst ab Phase 8.

#### Ä37 – Archivsperre für Urlaubsdaten
- **Entscheidung:** Anlegen, Ändern, Stornieren und Genehmigen von Urlaubseinträgen und -anträgen wird mit `MONTH_ARCHIVED` abgewiesen, wenn der alte oder neue Zeitraum einen Tag eines Monats berührt, der in einem Objekt mit Zuordnung der Person archiviert ist. Dasselbe gilt für neue Generatoraufträge in Archivmonaten.
- **Begründung:** Urlaubsdaten sind global und produktive Inhalte (KA13). Ohne Sperre hätte sich ein archivierter oder unvollständiger Monat nachträglich verändern lassen.
- **Dokumente:** dieser Bericht (KA6), [database-schema.md](database-schema.md), [role-permission-matrix.md](role-permission-matrix.md).
- **Umsetzung:** Phase 4, Prüfung in den Schreibwegen; T4-07 deckt jeden Weg ab. Eine Korrektur verlangt die Wiederöffnung aller betroffenen Monate.

#### Ä38 – Schutz der Importausnahme
- **Entscheidung:** Für `dienstplan_app` weist ein Trigger Zuordnungszeiträume mit leerem `created_by` ab. Leer darf es nur beim Import (Rolle `dienstplan_owner`) sein.
- **Begründung:** Die Bedingung `valid_from IS NOT NULL OR created_by IS NULL OR corrects_period_id IS NOT NULL` wäre sonst durch die Anwendung umgehbar.
- **Dokumente:** dieser Bericht (KA11), [database-schema.md](database-schema.md).
- **Umsetzung:** Trigger in M2; Teil von T3-08.

#### Ä39 – Lebenszyklus in den Begriffen des Auftrags
- **Entscheidung:** Entwurf, Freigegeben, Archiviert, Wiedereröffnet und Erneut freigegeben werden auf die Zustände aus KA14 abgebildet. Es entsteht kein neuer Zustand.
- **Begründung:** KA14 ist vollständig; ein zweites Begriffssystem würde Widersprüche erzeugen.
- **Dokumente:** dieser Bericht (KA14).
- **Umsetzung:** Anzeigetexte in Phase 5; keine Änderung am Schema.

#### Ä40 – Bewertung der Schreibsperre (D6)
- **Entscheidung:** Das Verfahren bleibt. Bewertung, Umsetzungshinweise und eine Rangfolge für den Fehlerfall stehen in KA2. D6 ist nicht geändert.
- **Begründung:** Es entspricht dem dokumentierten Verhalten von PostgreSQL; nachgewiesen ist es erst durch T3-01, T3-09 und T3-10.
- **Dokumente:** dieser Bericht (KA2), [concurrency-design.md](concurrency-design.md).
- **Umsetzung:** unverändert Pflichtprüfung am Beginn von Phase 3.

#### Ä41 – Eingangskontrolle und Einstufung der Voraussetzungen
- **Entscheidung:** Die offenen Voraussetzungen sind in Abschnitt F.1 nach Dringlichkeit eingestuft. Kritisch sind nur drei. Befunde und Maßnahmen stehen im [Übergabedokument](../phase-1-handover.md) Abschnitt 9.
- **Begründung:** Der einzige echte Datenbestand liegt unverschlüsselt auf dem Entwicklungsrechner; seine Sicherung außerhalb dieses Rechners ist nicht nachgewiesen. Alles Übrige lässt sich später sicher erledigen.
- **Dokumente:** dieser Bericht (F.1), [phase-1-handover.md](../phase-1-handover.md), [implementation-roadmap.md](implementation-roadmap.md).
- **Umsetzung:** Jede Maßnahme, die Dateien oder Systemeinstellungen ändert, braucht einen eigenen Auftrag.

---

## B. Einzelentscheidungen

Jeder Punkt hat dieselbe Gliederung: **Frage** (Wortlaut aus den Phase-1-Dokumenten), **Entscheidung**, **Begründung**, **Verworfen**, **Auswirkungen**, **Technik**, **Tests**, **Risiken**.

### B.1 Umsetzung von K3 (D1–D6)

Quelle der Fragen: [checksum-design.md](checksum-design.md) Abschnitt 4.1.2.

#### D1 – Woran ist eine aktive Zuordnung erkennbar?

- **Frage:** Woran ist eine aktive Zuordnung technisch zu erkennen (etwa `ended_at` leer), und auf welchen Zeitpunkt bezieht sich das?
- **Änderung in der zweiten Prüfung (Ä1):**
  - *Bisherige Entscheidung:* Eine Zuordnung ist aktiv, wenn `ended_at IS NULL`. Es gibt eine Zeile je Person und Objekt (PK `(employee_id, site_id)`). Eine erneute Zuordnung setzt dieselbe Zeile zurück (`ended_at := NULL`, neue Gültigkeitsdaten).
  - *Neue Entscheidung:* Zuordnung und Zuordnungszeitraum werden getrennt. Aktiv ist ein Zeitraum, der nicht storniert ist. `ended_at` ist ein Abschlussvermerk ohne Wirkung auf Gültigkeit, Prüfsumme oder Prüfung je Tag. Eine Reaktivierung legt einen neuen Zeitraum an. Frühere Zeiträume bleiben unverändert erhalten.
  - *Begründung:* Fallbeispiel: Die Zuordnung endet am 20.12., die Person hat am 10.12. regulär gearbeitet, am 22.12. wird der Dezember geprüft oder freigegeben. Nach der bisherigen Regel fehlte die Person ab dem Beenden in der Dezember-Prüfsumme (Abschnitte `M`, `B`, `V`), obwohl der Monat ihre Dienste vom 1. bis 20. enthält. Die Prüfung je Tag (D6 Regel 2, „nicht beendete Zuordnung“) hätte den rechtmäßigen Dienst vom 10.12. als Fehler gewertet und die Freigabe blockiert. Das Zurücksetzen der Zeile bei Reaktivierung überschrieb zudem den früheren Zeitraum.
  - *Auswirkungen:* D2, D4, D6, F2, F3, F4, B16, G2, G8, D.1, E.2 (M2). Siehe Abschnitt A.4.
- **Entscheidung:**
  1. **Zwei Tabellen:**
     - `employee_site_assignments` (**Zuordnung**): die dauerhafte Verbindung Person–Objekt. PK `(employee_id, site_id)`. Sie wird nie gelöscht. Sie trägt die aktuellen Eigenschaften `is_home`, `exclude_from_auto_planning` und `auto_planning_note`. Sie bleibt Ziel aller vorhandenen Fremdschlüssel (`shifts`, `free_requests`, `employee_position_permissions`). Diese belegen weiter nur, dass die Zuordnung je bestand.
     - `employee_site_assignment_periods` (**Zuordnungszeitraum**): je Zeile ein Gültigkeitszeitraum. Eine Zuordnung hat einen oder mehrere Zeiträume.
  2. **Bedeutung der Felder** (am Zeitraum):

     | Feld | Typ | Bedeutung |
     |---|---|---|
     | `valid_from` | `date`, leer = seit jeher | erster Kalendertag, an dem die Person für das Objekt eingesetzt werden darf, **einschließlich** |
     | `valid_to` | `date`, leer = unbefristet | letzter Kalendertag, an dem sie eingesetzt werden darf, **einschließlich** |
     | `ended_at` (mit `ended_by`) | `timestamptz` | Zeitpunkt, zu dem der Zeitraum **abgeschlossen** wurde: Das Ende ist festgeschrieben. Setzt nur der Server auf `now()`. Liegt nie in der Zukunft und wird nie vom Client übernommen. Voraussetzung ist ein gesetztes `valid_to`, das höchstens der heutige Tag ist (Ä6). Danach ist der Zeitraum unveränderlich. `ended_at` sagt **nichts** darüber, an welchen Tagen die Zuordnung galt. |
     | `revoked_at` (mit `revoked_by`, `revoke_reason`) | `timestamptz` | **Stornierung:** Der Zeitraum wurde irrtümlich angelegt und gilt als nie wirksam. Nur SA, mit Pflichtgrund, unter den Bedingungen von D6 Regel 4. |

     Kalendertage gelten in der Zeitzone des Objekts (wie B11). Neu angelegte Zeiträume haben immer ein `valid_from`. Ein leeres `valid_from` gibt es nur aus dem Import und bei einer **dokumentierten Importkorrektur** eines solchen Zeitraums (B.5 KA11, Ä25, Ä29).
  3. **Begriffe:**
     - **Aktiv** im Sinne von K3 ⇔ `revoked_at IS NULL`.
     - **Gültig im Planungszeitraum** regelt D4.
     - **Gültig an einem Tag d** ⇔ aktiv und `COALESCE(valid_from, '-infinity') <= d <= COALESCE(valid_to, 'infinity')`.
     - `ended_at` geht in keine dieser Bedingungen ein. Eine Zuordnung ist an einem Tag gültig, wenn mindestens einer ihrer Zeiträume an diesem Tag gültig ist.
  4. **Abgeleitete Zustände** (für Oberfläche und Rechte, nicht gespeichert): *laufend* (`ended_at` und `valid_to` leer), *befristet* (`ended_at` leer, `valid_to` gesetzt, noch änderbar), *beendet* (`ended_at` gesetzt), *storniert* (`revoked_at` gesetzt).
  5. **Befristen und Beenden** (geändert in der Abschlussprüfung, Ä6):
     - **Befristen** setzt `valid_to` auf den letzten Einsatztag, ohne Abschluss. Es ist der Weg für jedes Ende, das **in der Zukunft** liegt. Eine Befristung bleibt änderbar.
     - **Beenden** (Abschluss) ist nur möglich, wenn `valid_to` heute oder in der Vergangenheit liegt. Es setzt in derselben Transaktion `ended_at = now()`.
     - Ein abgelaufener Zeitraum ohne Abschluss ist zulässig und unschädlich. Für die Gültigkeit zählt allein `valid_to`.
     - Für Befristen und Beenden gelten die Schutzregeln aus D6 Regel 4.
  6. **Reaktivierung** legt immer einen **neuen** Zeitraum an. Ein beendeter oder stornierter Zeitraum wird nie wieder geöffnet. Der neue Zeitraum darf sich mit keinem aktiven Zeitraum derselben Zuordnung überschneiden. Er darf unmittelbar anschließen (`valid_from = altes valid_to + 1 Tag`). Eine Anzahlgrenze für offene Zeiträume gibt es nicht: Allein die Ausschlussbedingung gegen Überschneidung gilt. Ein geplanter Folgezeitraum ist damit zulässig (Ä6).
  7. **Schutz der Historie:** `ended_at` und `revoked_at` wechseln nur von leer auf `now()`, nie zurück. Ein beendeter Zeitraum ist in allen Fachspalten unveränderlich, ein stornierter vollständig. Die Anwendungsrolle darf Zeiträume nicht löschen. Jede Änderung wird mit Vorher-Stand protokolliert.
     **Korrektur eines irrtümlichen Abschlusses** (etwa falsches Enddatum): Der SA storniert den Zeitraum und legt **in derselben Transaktion** einen berichtigten an. Die Schutzregeln aus D6 Regel 4 werden dann auf das **Ergebnis** angewandt, also auf den Vergleich der Gültigkeit je Tag vorher und nachher (Ä6). Bei einem importierten Zeitraum ohne `valid_from` ist das die Importkorrektur nach KA11.
  8. **Bezugszeitpunkt:** Maßgeblich ist der Datenstand der Transaktion, in der die Prüfsumme berechnet wird: beim Generieren der Lesestand des Generators, bei „Erneut prüfen“, Übernahme und Freigabe der Stand der jeweiligen Transaktion. Weil weder `ended_at` noch die Uhrzeit ausgewertet werden, ist die Prüfsumme bei gleichem Datenstand immer gleich.
- **Begründung:**
  - Drei Felder, drei Bedeutungen: Die **Gültigkeit** ist eine fachliche Tatsache (an welchen Tagen durfte die Person arbeiten). Der **Abschluss** ist eine Verwaltungshandlung (wann wurde das Ende festgeschrieben). Die **Stornierung** ist eine Fehlerkorrektur.
  - Nur die Stornierung macht eine Zuordnung rückwirkend unwirksam. Deshalb ist sie an strenge Bedingungen gebunden. Eine Beendigung wirkt dagegen nur ab dem Tag nach `valid_to`.
  - Die getrennte Zeitraumtabelle hält mehrere Zeiträume ohne Überschreiben fest und lässt den PK und alle Fremdschlüssel der Zuordnung unverändert.
  - Der Bezug auf den Transaktionsstand passt zum Lesemodell des Generators (REPEATABLE READ, [concurrency-design.md](concurrency-design.md) Abschnitt 4).
- **Verworfen:** (a) Die bisherige Regel (aktiv ⇔ `ended_at IS NULL`), aus den oben genannten Gründen. (b) `ended_at` als Enddatum der Gültigkeit: Das vermischt Handlung und Zeitraum. (c) Zeitraumspalten an der Zuordnung mit neuem Ersatzschlüssel: Alle Fremdschlüssel auf `(employee_id, site_id)` bräuchten ein neues Ziel. (d) Verlauf nur im Änderungsprotokoll: Die Prüfung je Tag müsste dann das Protokoll auswerten. (e) Vergleich mit der Uhrzeit: Die Prüfsumme würde ohne Datenänderung veralten. (f) Ein eigenes Statusfeld: zweite Quelle für dieselbe Information.
- **Auswirkungen:**
  - **Fallbeispiel:** Am 20.12. setzt der OL `valid_to = 2026-12-20` und schließt den Zeitraum ab (`ended_at` = 20.12.). Am 22.12. ist der Zeitraum aktiv und berührt den Dezember. Die Person zählt in der Dezember-Prüfsumme, und der Dienst vom 10.12. besteht die Prüfung je Tag. Einträge nach dem 20.12. in diesem Objekt hätten die Beendigung verhindert (D6 Regel 4). Ab Januar zählt die Person nicht mehr.
  - Frühere Zeiträume bleiben vollständig nachvollziehbar, auch nach mehreren Reaktivierungen.
- **Technik:**
  - Zeitraum: `id uuid` PK, FK `(employee_id, site_id)` → Zuordnung, `valid_from date NULL`, `valid_to date NULL`, `ended_at timestamptz NULL`, `ended_by`, `revoked_at timestamptz NULL`, `revoked_by`, `revoke_reason text`, `corrects_period_id uuid NULL` (nur Importkorrektur, KA11), `created_at`, `created_by`.
  - CK `valid_to >= valid_from`. CK `ended_at IS NULL OR valid_to IS NOT NULL`. CK `revoked_at IS NULL OR length(trim(revoke_reason)) > 0`.
  - **Ausschlussbedingung** (Erweiterung `btree_gist`): `EXCLUDE USING gist (employee_id WITH =, site_id WITH =, daterange(valid_from, valid_to, '[]') WITH &&) WHERE (revoked_at IS NULL)`. Leere Grenzen sind in `daterange` unbegrenzt. Aneinandergrenzende Zeiträume überschneiden sich nicht.
  - Keine UQ für offene Zeiträume (Ä6). Die Ausschlussbedingung genügt.
  - Trigger: `ended_at` ist nur setzbar, wenn `valid_to` höchstens der heutige Tag in der Zeitzone des Objekts ist.
  - Trigger: einseitiger Wechsel von `ended_at` und `revoked_at`, Unveränderlichkeit abgeschlossener und stornierter Zeilen.
  - Die Anwendungsrolle erhält auf die Zeitraumtabelle kein `DELETE`.
  - Abfragen „aktiv“, „gültig im Monat“ und „gültig am Tag“ jeweils als eine Funktion in `domain` und identisch in SQL (D4).
- **Tests:**
  - Fallbeispiel 10.12./20.12./22.12.: Freigabe möglich, Person in der Dezember-Prüfsumme, nicht in der Januar-Prüfsumme.
  - Reaktivierung erzeugt eine neue Zeile. Die alte ist unverändert, und ein Versuch, sie zu ändern, schlägt am Trigger fehl.
  - Überschneidende Zeiträume werden von der Datenbank abgewiesen, aneinandergrenzende angenommen.
  - Nach einem abgelaufenen, nicht abgeschlossenen Zeitraum gelingt die Reaktivierung. Ein geplanter Folgezeitraum ohne Überschneidung wird angenommen.
  - Abschluss mit `valid_to` in der Zukunft: abgewiesen. Eine Befristung in die Zukunft lässt sich später verkürzen.
  - Irrtümliches Enddatum: Stornieren und Neuanlegen in einer Transaktion gelingt auch mit vorhandenen Einträgen, wenn kein Tag mit Eintrag oder gültiger Freigabeposition seine Gültigkeit verliert.
  - Ein vom Client gesendeter Wert für `ended_at` oder `revoked_at` wird ignoriert bzw. abgewiesen.
  - Die Prüfsumme ist bei gleichem Datenstand zu verschiedenen Uhrzeiten gleich.
  - Ein stornierter Zeitraum zählt nie.
- **Risiken:**
  - `btree_gist` muss in der eigenen PostgreSQL-17-Instanz verfügbar sein. Sie ist im offiziellen Abbild enthalten und als „trusted“ installierbar. Ist sie es nicht, ersetzt ein Trigger unter Sperre der Zuordnungszeile die Ausschlussbedingung. Das wird in Phase 3 mit dem vollständigen SQL (K11) vorgelegt.
  - Mehr Zeilen und eine zusätzliche Verknüpfung in den Abfragen. Bei der erwarteten Größe ist das unerheblich.

#### D2 – Global inaktiver Mitarbeiter mit nicht beendeter Zuordnung

- **Frage:** Wie wirkt ein global inaktiver Mitarbeiter mit nicht beendeter Zuordnung? Heute geht er mit `aktiv = 0` in v1 ein. Fiele er weg, änderten sich bestehende v1-Werte.
- **Entscheidung:** Global inaktive Mitarbeiter (`employees.active = false`) mit **zählender** Zuordnung bleiben in der Prüfsumme. Sie gehen mit `aktiv = 0` ein, in v1 genau wie heute und in v2 ebenso. „Aktiv“ in K3 bezieht sich auf die **Objektzuordnung**, nicht auf den Mitarbeiterdatensatz.
- **Begründung:** Im Wortlaut von K3 ist „aktive“ ein Attribut von „Objektzuordnungen“. Der Referenzbestand enthält zwei inaktive Mitarbeiter (`2`, `11`). Würden sie entfallen, änderten sich die v1-Abschnitte `M` und `B` (Modell 2), und der offene Januar-Entwurf 2027 würde fälschlich veralten. Das verletzt die Bedingung aus [checksum-design.md](checksum-design.md) 4.3. Außerdem ist die globale Aktivität eine planungsrelevante Eingabe: Ändert sie sich, muss der Entwurf veralten. Das leistet der Wert `aktiv` in der Prüfsumme.
- **Verworfen:** (a) Inaktive Mitarbeiter ausschließen: Das bricht v1 und deutet K3 um. (b) Beim Deaktivieren alle Zuordnungen automatisch beenden: Das ist ein versteckter Nebeneffekt, verändert die Prüfsumme anderer Objekte ohne Handlung dort und verliert die Information „nur vorübergehend inaktiv“.
- **Auswirkungen:** Deaktivieren (B16) und Zuordnung beenden sind zwei getrennte Handlungen. Der Generator plant inaktive Mitarbeiter wie heute nicht ein.
- **Technik:** Die Eingrenzung der Prüfsumme filtert nur nach der Zuordnung (D1, D4), nie nach `employees.active`. Der Kodierer gibt `active` als `1`/`0` aus.
- **Tests:** Ein Import mit inaktiven Mitarbeitern ergibt dieselbe v1-Bytefolge wie SQLite (Januar 2027 gültig). Deaktivieren lässt offene Entwürfe aller Objekte mit zählender Zuordnung veralten. Ein inaktiver Mitarbeiter wird nicht generiert.
- **Risiken:** Lange inaktive Personen bleiben in der Prüfsumme, bis ihr Zuordnungszeitraum endet (`valid_to`, D1). Das ist gewollt und unschädlich.

#### D3 – Was ist der Planungszeitraum?

- **Frage:** Was ist der jeweilige Planungszeitraum: der Kalendermonat oder das Ladefenster (Monat plus 7 Tage davor und danach)?
- **Entscheidung:** Der Planungszeitraum ist der **Kalendermonat** des Entwurfs bzw. der Freigabe (`plan_year`, `plan_month`), vom ersten bis zum letzten Tag einschließlich. Das Ladefenster bleibt ein reiner **Lesebereich** für Dienste, Urlaub und Feiertage, wie in v1.
- **Begründung:** Geplant wird ein Monat. Das Ladefenster ist ein technisches Hilfsmittel, damit Ruhezeiten und Nachtblöcke an den Monatsgrenzen stimmen ([generator-spezifikation.md](../generator-spezifikation.md) Abschnitt „Monatsgrenzen“). Die Regel „Überschneidung mit dem Ladefenster“ ist ausdrücklich verworfen. Mit dem Ladefenster als Planungszeitraum würde sie über einen Umweg wieder eingeführt.
- **Verworfen:** Das Ladefenster als Planungszeitraum, aus den genannten Gründen.
- **Auswirkungen:** Wer nur in den 7 Randtagen des Nachbarmonats zugeordnet ist, zählt nicht. Seine Dienste dort bleiben über D5 in der Prüfsumme.
- **Technik:** `period_start = make_date(y, m, 1)`, `period_end = (period_start + 1 Monat) − 1 Tag`, berechnet in Rust aus `plan_year` und `plan_month`.
- **Tests:** Eine Zuordnung, die am letzten Tag des Vormonats endet, zählt im Folgemonat nicht, und ihre Dienste im Fenster bleiben enthalten. Eine Zuordnung, die am ersten Tag des Folgemonats beginnt, zählt nicht. Geprüft werden Schaltjahr und Monate mit 28, 30 und 31 Tagen.
- **Risiken:** keine über D5 hinaus.

#### D4 – Wann ist eine Zuordnung im Planungszeitraum gültig?

- **Frage:** Wann ist eine Zuordnung im Zeitraum gültig: wenn sie ihn ganz abdeckt oder schon bei einzelnen Tagen? Wie zählt ein leeres `valid_from` oder `valid_to`?
- **Entscheidung:** Eine Zuordnung ist im Planungszeitraum gültig, wenn mindestens einer ihrer **aktiven Zeiträume** (D1) mit dem Intervall `[valid_from, valid_to]` **mindestens einen Kalendertag** des Planungsmonats enthält. Beide Grenzen zählen mit. Ein leeres `valid_from` bedeutet „seit jeher“, ein leeres `valid_to` „unbefristet“.
  Damit gilt: Eine Zuordnung ist **zählend** ⇔ es gibt einen Zeitraum mit `revoked_at IS NULL` **und** `COALESCE(valid_from, '-infinity') <= period_end` **und** `COALESCE(valid_to, 'infinity') >= period_start`.
  `ended_at` spielt keine Rolle (geändert in der zweiten Prüfung, Ä1; bisher: `ended_at IS NULL` statt `revoked_at IS NULL`). Eine Person geht in die Abschnitte `M`, `B` und `V` genau einmal ein, auch wenn mehrere ihrer Zeiträume den Monat berühren. In `Z` erscheint jeder zählende Zeitraum (D6).
- **Begründung:** Wer am 15. eintritt, muss für diesen Monat planbar sein. Würde nur eine vollständige Abdeckung zählen, wäre die Person für den Generator unsichtbar, obwohl sie ab dem 15. eingeplant werden muss. Änderungen an ihren Daten ließen den Entwurf dann nicht veralten. Ob die Person **an einem bestimmten Tag** eingesetzt werden darf, regelt D6 mit einer Prüfung je Tag. Das ist **keine** Ladefenster-Überlappung: Bezugsgröße ist allein der Kalendermonat (D3, G1).
- **Verworfen:** (a) Vollständige Abdeckung des Monats: Eintritte und Austritte mitten im Monat wären nicht planbar. (b) Bezug auf einen Stichtag, etwa den Monatsersten: Wer ab dem 2. gültig ist, zählte nicht. (c) Leere Grenzen als „ungültig“: Der gesamte Importbestand hätte dann keine zählende Zuordnung, und v1 bräche.
- **Auswirkungen:** Alle importierten Zuordnungen (ohne Grenzen) zählen in jedem Monat. Die v1-Werte bleiben gleich (G2).
- **Technik:** Die Bedingung steht als **eine** Funktion in `domain` und wird auch in SQL-Abfragen identisch verwendet. Ein Test stellt sicher, dass beide Formen übereinstimmen. Die CK `valid_to >= valid_from` bleibt.
- **Tests:** Je ein Fall für leer/leer, nur `valid_from`, nur `valid_to`, beides innerhalb des Monats, Grenze genau am ersten bzw. letzten Tag und Intervall ganz vor bzw. nach dem Monat. Dazu: ein **beendeter** Zeitraum mit Intervall im Monat (zählt; bisher „zählt nicht“, geändert durch Ä1), ein **stornierter** Zeitraum mit Intervall im Monat (zählt nicht) und zwei Zeiträume im selben Monat (Person einmal in `M`, zweimal in `Z`).
- **Risiken:** Ein rückwirkend geändertes `valid_from` oder `valid_to` innerhalb des Monats ändert die Zählung oft nicht. Dagegen helfen D6 (v2-Kodierung und ausdrückliches Veralten) und die Prüfung je Tag.

#### D5 – Bleiben vorhandene Dienste in der Prüfsumme, wenn die Zuordnung nicht zählt?

- **Frage:** Bleiben vorhandene Dienste eines Objekts (`shifts.site_id`) Teil der Prüfsumme, wenn die Zuordnung der Person nicht zählt?
- **Entscheidung:** **Ja.** Alle Dienste mit `shifts.site_id` = Objekt im Ladefenster gehen in die Prüfsumme ein, auch die Positionsbezüge (Abschnitte 2 und 3b), unabhängig davon, ob die Zuordnung der Person zählt. K3 begrenzt die **personenbezogenen Stammdatenabschnitte**: Mitarbeiterzeilen `M`, Berechtigungen `B`, Urlaub `V`, in v2 außerdem Zuordnungen `Z`. Die produktiven Dienste des Objekts begrenzt K3 nicht.
- **Begründung:** Dienste sind Planungsdaten des Objekts, keine Zuordnungsdaten. Sie sind feste Einträge, gegen die der Generator plant: Ruhezeit an der Monatsgrenze, Nachtblöcke und ISO-Wochen. Würden sie herausfallen, bliebe ein Entwurf „aktuell“, obwohl sich feste Einträge geändert haben. Das widerspricht dem Zweck der Prüfsumme. K3 regelt nur, welche **Objektzuordnungen** einfließen, also die Personen-Stammdaten.
- **Verworfen:** Dienste nur für Personen mit zählender Zuordnung: Damit entstünde ein blinder Fleck für Änderungen an festen Einträgen von Ausgeschiedenen im Ladefenster.
- **Auswirkungen:** Ein nachträglich gelöschter oder geänderter Dienst einer ausgeschiedenen Person lässt Entwürfe veralten. Das ist gewollt.
- **Technik:** Für den Abschnitt Dienste gilt nur der Filter `site_id = $site AND shift_date BETWEEN window_start AND window_end`, ohne Join auf die Zuordnungen.
- **Tests:** Person A mit Zuordnung bis zum Ende des Vormonats und einem Dienst am letzten Tag des Vormonats: Der Dienst ist in der Prüfsumme des Folgemonats enthalten, die Zeile `M` von A nicht. Wird der Dienst gelöscht, veraltet der Entwurf.
- **Risiken:** keine.

#### D6 – Gültigkeitsdaten in v2, Prüfung je Diensttag

- **Frage:** Die Gültigkeitsdaten stehen nicht in der v1-Bytefolge. Soll v2 sie zusätzlich kodieren, und sollen Übernahme und Freigabe die Gültigkeit je Diensttag prüfen?
- **Änderung in der zweiten Prüfung (Ä1):** Regel 1 kodiert jetzt Zeiträume statt Zuordnungen. Regel 2 prüft gegen die Gültigkeit am Tag (D1 Nr. 3) statt gegen „nicht beendete Zuordnung“ und gilt für alle Eintragsarten statt nur für Arbeitsdienste. Regel 4 ist neu. Begründung: siehe D1 und A.4.
- **Entscheidung:** Beides gilt, ergänzt um zwei weitere Regeln:
  1. **v2 kodiert** je zählendem Zeitraum (D4) einen Eintrag im Abschnitt `Z`: `employee_id`, `valid_from` und `valid_to` (jeweils mit eigenem Leer-Kennzeichen) sowie `is_home` und `exclude_from_auto_planning` der Zuordnung. `ended_at` wird nicht kodiert, weil es die Planung nicht beeinflusst. Stornierte Zeiträume zählen nicht und erscheinen nicht.
  2. **Übernahme und Freigabe prüfen je Eintrag und Tag**, ob für die Person an diesem Tag ein aktiver Zeitraum dieser Zuordnung gilt (D1 Nr. 3). Geprüft werden alle Einträge des Monats im Entwurf bzw. im Plan dieses Objekts, also Arbeitsdienste, „Frei“, „Urlaub“ und „Krank“. Ein Verstoß ist ein **blockierender Fehler** (`ASSIGNMENT_NOT_VALID_ON_DAY`). `ended_at` spielt dabei keine Rolle: **Eine spätere Beendigung macht einen früher rechtmäßig geleisteten Dienst nie ungültig.** Der Generator plant außerhalb der Gültigkeit nicht ein. Die manuelle Bearbeitung weist solche Einträge sofort ab.
  3. **Jede Änderung** an einer Zuordnung oder einem Zeitraum (Anlegen, Gültigkeit, Befristen, Beenden, Reaktivieren, Stornieren, Ausschluss, Stammobjekt) lässt die offenen Entwürfe **dieses Objekts** in derselben Transaktion ausdrücklich veralten, auch v1-Entwürfe.
  4. **Schutzregeln bei Änderungen der Gültigkeit.** Sie werden in der Schreibtransaktion geprüft, unter Sperre der Zuordnungszeile und der betroffenen Monatszeilen.
     - a) **Künftige und vorhandene Einträge nach dem neuen Ende:** Würde eine Änderung (Ende vorziehen, Beginn verschieben, Beenden) Tage ungültig machen, an denen **produktive Einträge** der Person in diesem Objekt liegen, wird sie abgewiesen (`ASSIGNMENT_CHANGE_CONFLICT`). Die Antwort nennt die betroffenen Tage. Es wird nichts automatisch gelöscht. Die Einträge sind vorher nach den normalen Regeln zu entfernen (B4, B11, Freigabesperre). Entwurfsdienste blockieren nicht: Der Entwurf veraltet (Regel 3), und die Übernahme scheitert an Regel 2.
     - b) **Freigegebene Monate** (geändert in der Abschlussprüfung, Ä7): Abgewiesen wird (`MONTH_RELEASED`) jede Änderung, die einen Tag **ungültig** macht, für den die Person in einer **gültigen Freigabe** dieses Objekts eine Position hat (`schedule_release_items`). Alle anderen Änderungen sind auch in freigegebenen Monaten zulässig, etwa Eintritt oder Austritt mitten im Monat an Tagen ohne Positionen. Der Inhalt einer Freigabe wird dadurch nie verändert. Ist eine Freigabeposition betroffen, wird die Freigabe zuerst nach F8 zurückgezogen.
     - c) **Rückwirkende Grenzen:** Liegt eine neue oder geänderte Grenze vor dem heutigen Tag, ist eine Begründung Pflicht (`REASON_REQUIRED`). Die Änderung wird als „rückwirkend“ protokolliert (wie B11).
     - d) **Stornieren** nur durch den SA, mit Pflichtgrund. Zulässig, wenn **nach der Transaktion** kein produktiver Eintrag und keine Position einer gültigen Freigabe dieses Objekts auf einem Tag ohne gültigen Zeitraum liegt (a und b, auf das Ergebnis angewandt; Ä6). Zurückgezogene oder ersetzte Freigaben sind Geschichte und blockieren nicht.
     - e) **Befugnisse:** Ende setzen oder vorziehen (Befristen, Beenden): SA und OL des Objekts (B16). Anlegen, Verlängern, Beginn ändern, Reaktivieren und Stornieren: nur SA (F3).
     - f) **Wünsche:** Wünsche mit Status `eingereicht` oder `bestand` auf Tagen, die ungültig werden, setzt dieselbe Transaktion auf `abgelehnt` mit dem Entscheidungsvermerk „Zuordnung beendet“.
  5. **Gleichzeitigkeit** (Abschlussprüfung, Ä8): Jede datenändernde Transaktion läuft in **SERIALIZABLE** mit höchstens drei automatischen Wiederholungen bei Serialisierungsfehlern oder Verklemmungen; danach `CONFLICT_RETRY`. Jede protokollierende Transaktion nimmt zuerst die Schreibsperre auf `audit_write_lock` (B.5 KA2, Ä18). Danach wird immer in dieser Reihenfolge gesperrt: Monatszeilen (nach Objekt, Jahr, Monat), dann Mitarbeiterzeilen (nach ID), dann Zuordnungs- und Zeitraumzeilen. Das gilt für alle Schreibwege, auch für einzelne Dienständerungen. Eine Dienständerung und eine gleichzeitige Befristung können so nicht beide auf einem veralteten Stand gelingen. Technische Prüfung und Lasttest der Schreibsperre sind verpflichtend; bestehen sie nicht, wird vor der Implementierung eine andere Sperrstrategie beschlossen (KA2, Ä30). Der Lesestand des Generators bleibt `REPEATABLE READ READ ONLY`.
     **Ausführung in PostgreSQL** (Präzisierung zu Ä8):
     - a) **Schlüssel vorab bestimmen:** Die Transaktion ermittelt zuerst lesend alle betroffenen Monatsschlüssel `(site_id, plan_year, plan_month)` aller Objekte und dedupliziert sie. Sie sortiert sie aufsteigend nach diesen drei Spalten, in jedem Schreibweg gleich.
     - b) **Je Schlüssel anlegen und sperren**, strikt in dieser Reihenfolge und erst danach der nächste Schlüssel: `INSERT INTO schedule_months … ON CONFLICT (site_id, plan_year, plan_month) DO NOTHING`, dann `SELECT … FOR UPDATE` auf genau diese Zeile. Eine noch fehlende Zeile wird so Teil der Sperre. Monatszeilen werden nie gelöscht.
     - c) **Gleichzeitiges Anlegen:** Der Primärschlüssel lässt nur eine Zeile zu. Die zweite Transaktion wartet auf die erste. Wird diese festgeschrieben, endet die zweite unter SERIALIZABLE mit einem Serialisierungsfehler (`40001`) und wird wiederholt; wird sie zurückgerollt, legt die zweite die Zeile an.
     - d) **Betroffene Monate bei Zuordnungsänderungen:** die Monate dieses Objekts, in denen an den Tagen mit geänderter Gültigkeit produktive Einträge oder Freigabepositionen der Person liegen. Für Monate ohne solche Daten (auch bei unbegrenzten Zeiträumen) schützen die Mitarbeiterzeile (Schritt 2) und SERIALIZABLE.
       Bei einer Krankmeldung mit Abwesenheitshinweis (B5) gehört auch die Monatszeile jedes betroffenen anderen Objekts zur Schlüsselmenge aus a); es gilt dieselbe Reihenfolge.
     - e) **Weitere Zeilen:** Danach folgen die Mitarbeiterzeilen aufsteigend nach ID (`FOR UPDATE`), dann Zuordnungs- und Zeitraumzeilen nach Primärschlüssel. Alle sonstigen Zeilensperren (etwa B13) folgen danach, ebenfalls nach Primärschlüssel.
     - f) **Nie nachsperren außer der Reihe:** Zeigt sich nach dem Sperren, dass ein weiterer Monat oder Mitarbeiter betroffen ist, wird die Transaktion zurückgerollt und mit der erweiterten Menge neu begonnen. Das zählt als Wiederholung.
     - g) **Fehlerbehandlung:** Bei `40001` oder `40P01`, in jeder Anweisung einschließlich `COMMIT`, wird die **ganze** Transaktion zurückgerollt und von vorn ausgeführt, mit neu ermittelter Schlüsselmenge, neuen Prüfungen und derselben Reihenfolge. Kein Wiederaufsetzen auf einem Sicherungspunkt, kein `NOWAIT` oder `SKIP LOCKED`, kein Wechsel der Isolationsstufe. Nach drei Wiederholungen: `CONFLICT_RETRY`, nichts ist geschrieben.
- **Begründung:** v1 kann Gültigkeitsdaten nicht abbilden und wird nicht verändert (eingefroren). Ohne Regel 3 bliebe ein v1-Entwurf nach einer Kürzung von `valid_to` innerhalb des Monats „aktuell“. Regel 2 ist das eigentliche fachliche Netz: Sie greift auch, wenn die Prüfsumme gleich bleibt. Regel 4 verhindert verwaiste Einträge nach einem Ende und schützt Freigaben vor einer nachträglichen Änderung ihrer Grundlage.
- **Verworfen:** (a) Gültigkeit nur kodieren, ohne Prüfung je Tag: Manuelle Dienste außerhalb der Gültigkeit fielen nicht auf. (b) Nur prüfen, ohne Kodierung: v2-Entwürfe veralteten bei Änderungen nicht. (c) v1 erweitern: Damit bräche die Bytefolge. (d) Künftige Einträge beim Beenden automatisch löschen: versteckter Nebeneffekt, in freigegebenen Monaten unmöglich und nicht nachvollziehbar.
- **Auswirkungen:** Neue Fehlermeldungen `ASSIGNMENT_NOT_VALID_ON_DAY` und `ASSIGNMENT_CHANGE_CONFLICT`. Für den Importbestand (ein unbegrenzter Zeitraum je Person) gibt es keine Änderung.
- **Technik:**
  - Abschnitt `Z` ist in v2 immer benannt, auch wenn er leer ist. Sortierung binär nach `employee_id`, dann `valid_from` (leer zuerst), dann `valid_to` (leer zuletzt).
  - Die Prüfung je Tag läuft in `validate` mit der Liste der aktiven Zeiträume als Eingabe.
  - Das Veralten geschieht in der Schreibtransaktion der Zuordnung (`UPDATE schedule_drafts SET is_stale … WHERE site_id = $1 AND status = 'Entwurf'`).
  - Die Prüfungen aus Regel 4 laufen in derselben Transaktion (Regel 5), bei Korrekturen nach 4d gegen den Ergebnisstand vor dem Festschreiben.
- **Tests:**
  - Kürzung von `valid_to` auf den 20.: Ein v1-Entwurf veraltet ausdrücklich, ein v2-Entwurf über die Prüfsumme. Die Übernahme mit Dienst am 25. wird abgewiesen. Der Generator plant nach dem 20. nicht mehr ein.
  - Ausschluss ändern lässt Entwürfe veralten.
  - Beenden zum 20. bei vorhandenem Dienst am 23. in diesem Objekt: abgewiesen, Tag genannt. Bei einem Dienst am 23. in einem **anderen** Objekt: erlaubt.
  - Beenden zum 20.12., Freigabe des Dezembers am 22.12. mit Dienst am 10.12.: erfolgreich.
  - Ende vor einen Tag mit Position einer gültigen Freigabe ziehen: abgewiesen. Austritt zum 15. eines freigegebenen Monats ohne Positionen nach dem 15.: erlaubt, Freigabeinhalt und Inhalts-Hash unverändert.
  - Gleichzeitig „Dienst am 25. anlegen“ und „befristen zum 20.“: höchstens eine der beiden Handlungen gelingt.
  - Rückwirkendes Ende ohne Grund: abgewiesen.
  - Stornieren ohne Ersatz bei vorhandenem Eintrag: abgewiesen.
- **Risiken:** Durch Regel 3 veralten Entwürfe häufiger. Das ist gewollt, weil sich die Eingaben geändert haben. Regel 4a verlangt vor einem Beenden das Aufräumen künftiger Einträge. Das ist gewollt, weil jede Löschung eine verantwortliche Person braucht.

### B.2 Architektur und Fachlichkeit (F1–F18)

Quellen der Fragen: F1–F9 im [Architekturbericht](../phase-1-architecture-report.md) Abschnitt 9, F10–F18 in der [Abschlussprüfung](../phase-1-final-review.md) Abschnitt 1.

#### F1 – Dienste anderer Objekte bei gemeinsamen Mitarbeitern

- **Frage:** Wie gehen Dienste eines gemeinsamen Mitarbeiters in anderen Objekten in Prüfsumme, Generator und Prüfung ein?
- **Entscheidung:** Dienste anderer Objekte gehen **nicht** in die Prüfsumme ein. Generator und Prüfung erhalten sie als **anonyme feste Belegung** mit Datum, Beginn, Dauer und Nachtkennzeichen, ohne Objekt, Position, Art oder Notiz. Abwesenheiten anderer Objekte („Urlaub“, „Krank“) erscheinen als „abwesend“ ohne Art, ein „Frei“ als „anderweitig belegt“. Übernahme und Freigabe prüfen diese Belegung erneut in **derselben SERIALIZABLE-Transaktion**, unter Sperre der Mitarbeiterzeile. Ein Konflikt blockiert mit einer Meldung ohne fremden Objektnamen. Er lässt den Entwurf nicht veralten.
- **Begründung:** Die Objekte sollen sich nicht gegenseitig zum Veralten bringen (Befund P1). Ruhezeit, Doppelbelegung und Höchststunden müssen trotzdem objektübergreifend stimmen. Die erneute Prüfung in der schreibenden Transaktion schließt die Lücke, die durch das Fehlen in der Prüfsumme entsteht.
- **Verworfen:** (a) Fremde Dienste in die Prüfsumme: Jede Planung in B ließe Entwürfe in A veralten. (b) Gar keine Berücksichtigung: Doppelbelegungen und Ruhezeitverstöße wären möglich.
- **Auswirkungen:** Ein Entwurf kann „aktuell“ sein und trotzdem bei der Übernahme an einer fremden Belegung scheitern. Die Meldung nennt Tag und Grund („anderweitig eingeplant“).
- **Technik:** Eigene Leseabfrage „Belegung anderer Objekte“ für die Personen mit zählender Zuordnung im Ladefenster, als Teil des REPEATABLE-READ-Lesestands des Generators. Sperrreihenfolge: Monatszeilen, dann Mitarbeiterzeilen nach ID ([concurrency-design.md](concurrency-design.md) 4). Die DB-Bedingung UQ `(employee_id, shift_date)` ist das letzte Netz.
- **Tests:** Zwei Objekte planen dieselbe Person am selben Tag: ein Eintrag, ein Fehler. Ein Ruhezeitverstoß über die Objektgrenze blockiert die Übernahme. Die Prüfsumme von A ändert sich nicht, wenn B plant. Die Meldung enthält keinen Objektnamen.
- **Risiken:** Ein Wettlauf zwischen zwei Übernahmen ist durch SERIALIZABLE und die Zeilensperre abgedeckt. Bei einem Serialisierungsfehler wird begrenzt wiederholt.

#### F2 – Stammdaten und Urlaub bei mehreren Objekten

- **Frage:** Wer pflegt die Stammdaten eines gemeinsamen Mitarbeiters, und wer entscheidet über seinen Urlaub?
- **Entscheidung:** Zuständig ist das **Stammobjekt**. Stammdaten, Vertragsangaben, Arbeitstage und Urlaubsanspruch pflegen SA und OL des Stammobjekts. Über Urlaubsanträge entscheiden SA sowie OL und DV des Stammobjekts. Jeder Mitarbeiter mit mindestens einer Zuordnung hat **genau ein** Stammobjekt (Zuordnung mit `is_home`). Es bleibt auch nach dem Ende aller Zeiträume bestehen, bis der SA es umsetzt.
- **Begründung:** Urlaub und Stammdaten sind global (eine Person, ein Anspruch). Für jede Entscheidung braucht es genau eine zuständige Stelle, sonst entstehen widersprüchliche Entscheidungen.
- **Verworfen:** (a) Jedes Objekt darf entscheiden: widersprüchliche Entscheidungen möglich. (b) Nur der SA: Das wäre ein Engpass, und die Objektleitung kennt die Person.
- **Auswirkungen:** Andere Objekte sehen genehmigten Urlaub nur als „abwesend“. Ein Urlaub, der in einen freigegebenen Monat **irgendeines** Objekts der Person fällt, wird abgewiesen, ohne das fremde Objekt zu nennen ([concurrency-design.md](concurrency-design.md) 7).
- **Technik:** UQ `(employee_id) WHERE is_home` auf der Zuordnung (bisher `… AND ended_at IS NULL`, angepasst durch Ä1, weil `ended_at` an den Zeitraum wandert). Die Rechteprüfung holt das Stammobjekt aus der Zuordnung und vergleicht es mit der Rolle. Ein Wechsel des Stammobjekts setzt beide Kennzeichen in einer Transaktion um. Der Verlauf steht im Änderungsprotokoll.
- **Tests:** Der OL eines Nicht-Stammobjekts darf weder Urlaub entscheiden noch Stammdaten ändern (404 bzw. 403 nach Matrix). Der DV des Stammobjekts darf Urlaub entscheiden.
- **Risiken:** Ein Wechsel des Stammobjekts ist eine SA-Handlung (F3, B16).

#### F3 – Zuordnung zu weiteren Objekten

- **Frage:** Wer ordnet Mitarbeiter weiteren Objekten zu?
- **Entscheidung:** **Nur der SA.** Er legt weitere Zuordnungen an, legt nach einem Beenden einen neuen Zeitraum an (Reaktivierung, D1 Nr. 6), verlängert Zeiträume, storniert irrtümliche Zeiträume (D6 Regel 4d) und wechselt das Stammobjekt. Ein OL, der einen Mitarbeiter anlegt, erzeugt dabei automatisch die Stammzuordnung zu seinem Objekt. Weitere Zuordnungen legt er nicht an.
- **Begründung:** Um jemanden einem weiteren Objekt zuzuordnen, müsste der OL Mitarbeiter anderer Objekte suchen können. Das würde die Objekttrennung durchbrechen.
- **Verworfen:** (a) OL des Zielobjekts mit Suche über alle Mitarbeiter: Datenabfluss. (b) OL des Stammobjekts: Er wäre dann in fremden Objekten wirksam.
- **Auswirkungen:** Die objektübergreifende Personalsuche gibt es nur für den SA.
- **Technik:** Befugnis `assignment.manage`, nur SA. `POST /api/v1/sites/{siteId}/employees` legt mit dem Mitarbeiter die Stammzuordnung an.
- **Tests:** Der OL kann keine Zuordnung für eine fremde Person anlegen, und die Suche liefert ihm keine Fremden.
- **Risiken:** Arbeitslast beim SA, bei der zu erwartenden Größe vertretbar.

#### F4 – Belegt „Frei“ in A den Tag auch für B?

- **Frage:** Soll ein „Frei“ in Objekt A den Tag auch für Objekt B belegen?
- **Entscheidung:** **Ja.** Je Person und Kalendertag gibt es **objektübergreifend genau einen** produktiven Eintrag, einschließlich „Frei“, „Urlaub“ und „Krank“. Ein „Frei“ in A belegt den Tag auch in B. B sieht ihn als „anderweitig belegt“ (F1).
- **Begründung:** Diese Regel gilt heute schon („ein Eintrag je Tag“). Ein „Frei“ ist für die Person ein freier Tag, nicht nur in einem Objekt. Aus angenommenen Wünschen (F9) entsteht ein „Frei“, das die Person schützen soll, gleich wo sie eingeplant würde. Eine einzige Datenbankbedingung sichert Doppelbelegungen ab.
- **Verworfen:** Nur Arbeitsdienste und Abwesenheiten sperren, „Frei“ objektbezogen: Ein bestätigter freier Tag ließe sich in B unterlaufen. Außerdem wären Ruhezeit- und Folgeregeln, die auf „Frei“ aufbauen, nicht mehr eindeutig.
- **Auswirkungen:** Ein „Frei“ darf nur an Tagen gesetzt werden, an denen eine Zuordnung der Person zu diesem Objekt gültig ist (D1 Nr. 3, D6 Regel 2; angeglichen durch Ä1). Das Löschen eines „Frei“ aus A ist nur in A möglich.
- **Technik:** UQ `(employee_id, shift_date)` auf `shifts` (wie im Entwurf). `[offen]` in [database-schema.md](database-schema.md) Abschnitt 8 ist damit erledigt.
- **Tests:** Ein „Frei“ in A, danach ein Dienst in B am selben Tag: abgewiesen, Meldung ohne Objektname. Der Generator in B behandelt den Tag als belegt.
- **Risiken:** Ein OL in A kann durch „Frei“ die Planung in B einschränken. Das wird protokolliert. Weil „Frei“ für Planende eine Arbeitszeitgestaltung ist, ist das gewollt.

#### F5 – Höchststunden, Ruhezeiten und Fairness objektübergreifend

- **Frage:** Gelten Höchststunden, Ruhezeiten und Fairness objektübergreifend?
- **Entscheidung:**
  - **Objektübergreifend:** 11 Stunden Ruhezeit, Nachtblock-Regeln, höchstens 6 Arbeitstage am Stück, höchstens 6 Dienste je ISO-Woche, ein Eintrag je Tag sowie die **Höchststunden im Monat**. Maßgeblich ist der Höchstwert aus den Planungseinstellungen des **Stammobjekts**. Er gilt für die Summe der Stunden aus allen Objekten.
  - **Je Objekt:** Fairness, Zielbereiche, Schichtmix und Wochenendverteilung. Sie werden nur aus den Diensten des planenden Objekts berechnet.
- **Begründung:** Arbeitszeitregeln schützen die Person und gelten deshalb insgesamt. Ein einziger Höchstwert verhindert, dass zwei Objekte mit unterschiedlichen Einstellungen zusammen zu viel planen. Das Stammobjekt verwaltet nach F2 und B15 die vertragsnahen Daten. Fairness ist ein Vergleich innerhalb eines Teams. Über Objekte hinweg verglichen, würden die Ergebnisse eines Objekts durch fremde Pläne verschoben.
- **Verworfen:** (a) Höchstwert des jeweils planenden Objekts: Die Summe hinge davon ab, wer zuletzt plant. (b) Fairness objektübergreifend: Objekte würden sich gegenseitig beeinflussen, und die Verteilung wäre ohne fremde Daten nicht erklärbar.
- **Auswirkungen:** Der Generator in B liest aus dem Stammobjekt **nur** den Höchstwert, keine anderen Einstellungen. Fremde Stunden kommen aus der anonymen Belegung (F1).
- **Technik:** Eingabe `max_monthly_minutes_effective` je Person. Die Prüfungen laufen in `sequence_rules` und `validate` auf der Belegung aus allen Objekten. Die Prüfsumme bleibt objektbezogen (G11). Der Höchstwert des Stammobjekts geht nicht in die Prüfsumme anderer Objekte ein. Bei Übernahme und Freigabe wird er erneut geprüft.
- **Tests:** Ein Ruhezeitverstoß über zwei Objekte wird erkannt. Die Stunden-Summe über zwei Objekte überschreitet den Höchstwert des Stammobjekts: Übernahme blockiert. Die Fairness von A bleibt gleich, wenn B plant.
- **Risiken:** Ändert das Stammobjekt seinen Höchstwert, veralten die Entwürfe anderer Objekte nicht. Abgedeckt ist das durch die erneute Prüfung bei Übernahme und Freigabe.

#### F6 – Was sehen Mitarbeiter?

- **Frage:** Sehen Mitarbeiter nur freigegebene Pläne, und sehen sie Kollegen?
- **Entscheidung:** Mitarbeiter sehen **nur ihre eigenen Dienste aus der jeweils gültigen Freigabe** eines Monats. Nicht freigegebene oder zurückgezogene Monate erscheinen als „noch nicht freigegeben“. Dienste von Kollegen sehen sie **nicht**. Ihre eigenen Wünsche, Anträge, genehmigten Urlaub und eigene Krankmeldungen sehen sie immer.
- **Begründung:** Erst die Freigabe macht den Plan verbindlich. Ein Entwurfsstand würde falsche Erwartungen wecken. Dass MA keine fremden Daten sehen, ist Vorgabe.
- **Verworfen:** (a) Auch Entwürfe zeigen: unverbindlich, ständige Änderungen. (b) Kollegenansicht: Das widerspricht der Vorgabe.
- **Auswirkungen:** Heute ist kein Plan freigegeben (R22). Die Mitarbeiteransicht ist leer, bis Pläne freigegeben werden. Das muss vor Phase 9 organisatorisch bekannt sein.
- **Technik:** `GET /api/v1/me/schedule?month=` liest aus `schedule_release_items` der aktiven Freigabe, gefiltert nach der Mitarbeiter-ID aus der Sitzung, über alle Objekte der Person.
- **Tests:** MA sieht keine Entwurfs- und keine Kollegendaten. Nach einer Rücknahme ist der Monat leer. Eine Mitarbeiter-ID im Request wird ignoriert.
- **Risiken:** keine.

#### F7 – Rechte des DV

- **Frage:** Darf der DV Katalog und Objekteinstellungen ändern, Urlaub genehmigen und Entwürfe übernehmen?
- **Entscheidung:** Katalog (Schichten, Positionen) und Objekteinstellungen: **nur lesen**. Urlaub genehmigen bzw. ablehnen: **ja**, für Mitarbeiter, deren Stammobjekt sein Objekt ist (F2), nie in eigener Sache (B12). Urlaubseinträge pflegen und stornieren: **ja**, im selben Rahmen. Entwürfe übernehmen: **ja**. Endgültig freigeben: **nein** (Vorgabe).
- **Begründung:** Der DV plant, aber er gestaltet nicht die Regeln, nach denen geplant wird. Die Übernahme ist ein Planungsschritt, die verbindliche Freigabe bleibt beim OL. Urlaubsentscheidungen gehören zur Dienstplanung.
- **Verworfen:** (a) DV ändert den Katalog: Er könnte dann Regeln anpassen, um Prüfungen zu umgehen. (b) DV ohne Urlaubsentscheidung: Engpass beim OL.
- **Auswirkungen:** Matrix [role-permission-matrix.md](role-permission-matrix.md) Abschnitte 5 und 7 wie vorgeschlagen.
- **Technik:** Befugnisse `site.settings.read`, `vacation.decide`, `draft.apply` für DV. `catalog.manage` und `site.settings` erhält der DV nicht.
- **Tests:** Der DV ändert eine Schicht: verweigert. Er genehmigt Urlaub eines Stamm-MA: erlaubt. Er genehmigt Urlaub eines Fremd-MA oder den eigenen: verweigert.
- **Risiken:** keine.

#### F8 – Wer zieht eine Freigabe zurück?

- **Frage:** Wer zieht eine Freigabe zurück?
- **Entscheidung:** **SA und OL** des Objekts, mit **Pflichtbegründung**. Die Rücknahme wird unveränderlich protokolliert.
- **Begründung:** Wer freigeben darf, darf auch zurücknehmen. Der DV darf nicht freigeben und könnte sonst den Plan zur Bearbeitung entsperren.
- **Verworfen:** DV darf zurücknehmen: Er umginge damit die Freigabehoheit des OL.
- **Auswirkungen:** Befugnis `release.withdraw` = SA, OL.
- **Technik:** SERIALIZABLE-Transaktion. Übergang `freigegeben → zurückgezogen` nur per Trigger. `withdraw_reason` ist bei der Rücknahme Pflicht (Trigger; CK, solange der Inhalt nicht nach Fristablauf gelöscht ist, Ä32). Eine Wiederöffnung nach B11 zieht die gültige Freigabe mit ihrem Pflichtgrund zurück (KA13). Es werden Benutzer-ID, Benutzername und Rolle gespeichert.
- **Tests:** Der DV zieht zurück: verweigert. Eine Rücknahme ohne Grund wird abgewiesen. Ein zweiter Rücknahmeversuch ist idempotent.
- **Risiken:** keine.

#### F9 – Verarbeitung von Freiwünschen und Priorität „Fest“

- **Frage:** Wie werden Freiwünsche verarbeitet (Annahme oder Sammelaktion), und wer darf „Fest“ wählen?
- **Entscheidung:**
  1. Auslöser ist die **Annahme** eines einzelnen Wunsches durch SA, OL oder DV des Objekts, nie in eigener Sache. Bei „Wichtig“ und „Fest“ entsteht in derselben Transaktion der Eintrag „Frei“ mit `origin = 'freiwunsch'` und `source_request_id` (F17). Die Notiz „Automatisch aus Freiwunsch“ wird weiter als **reiner Anzeigetext** gesetzt und technisch nie ausgewertet. Das gilt, sofern die Zelle objektübergreifend leer ist und der Monat nicht freigegeben ist. Andernfalls wird der Wunsch angenommen, aber kein Eintrag erzeugt, und das wird angezeigt. Es wird nichts überschrieben. „Normal“ erzeugt keinen Eintrag.
  2. **Importierte Wünsche** (`bestand`) werden nur über die ausdrückliche Sammelaktion „Offene Wünsche übernehmen“ mit Vorschau verarbeitet, durch SA, OL oder DV.
  3. Die **automatische Umwandlung beim Programmstart entfällt** im Server vollständig.
  4. **„Fest“** wählen nur SA, OL und DV. MA wählen „Normal“ oder „Wichtig“.
  5. Ein gelöschter Eintrag „Frei“ entsteht nicht von selbst neu.
  6. **Welche Wünsche planungswirksam sind** (Abschlussprüfung, Ä16): In Generator und Prüfung gehen die Wünsche „Frei“ des Objekts mit Status `bestand`, `eingereicht` oder `angenommen` mit ihrer Priorität ein, **nie** `abgelehnt` oder `zurueckgezogen`. „Fest“ bleibt damit eine harte Regel; eingereichte „Fest“-Wünsche können nur von Planenden stammen (Nr. 4, auch beim Ändern der Priorität). Für die **eigene** Person setzt niemand „Fest“ (B12). Planende können einen angenommenen Wunsch ausdrücklich auf `zurueckgezogen` setzen; vorhandene Einträge bleiben dabei unverändert. Das Löschen eines „Frei“ ändert den Wunsch nicht, ein „Fest“-Wunsch sperrt den Tag also weiter, und die Oberfläche weist darauf hin.
- **Begründung:** Jede Änderung braucht eine verantwortliche Person (Grundregel 3 der Gleichzeitigkeitsanalyse). Der Wettlauf beim Programmstart (K1 der Gleichzeitigkeitsanalyse, R18) fällt damit weg. „Fest“ ist eine harte Planungsregel und damit eine Planungsentscheidung.
- **Verworfen:** (a) Nur die Sammelaktion: zusätzlicher Schritt, Wünsche bleiben liegen. (b) MA wählt „Fest“: Mitarbeiter könnten harte Regeln setzen.
- **Auswirkungen:** Die Generatorlogik bleibt unverändert. Das Eingabemerkmal `auto_from_wish` liefert im Server die Datenzugriffsschicht aus `origin = 'freiwunsch'` statt aus dem Notizanfang (F17, Ä4). Die lokale App behält ihr Verhalten bis zur Umstellung. O6 bleibt dort ein bekanntes Risiko.
- **Technik:** UQ auf `shifts.source_request_id` und UQ des Wunsches je Person, Objekt und Tag (bei `eingereicht`/`angenommen`; je Objekt, damit die Abweisung keine fremden Wünsche verrät). Der Annahme-Endpunkt ist idempotent.
- **Tests:** Zweimal annehmen ergibt einen Eintrag. Annahme bei belegter Zelle: angenommen, kein Eintrag, Hinweis. Annahme im freigegebenen Monat: kein Eintrag. Ein MA sendet „Fest“: abgewiesen. Ein abgelehnter oder zurückgezogener „Fest“-Wunsch sperrt den Tag im Generator nicht. Wird der Eintrag gelöscht, entsteht er nicht neu.
- **Risiken:** Bei der Sammelaktion mit Doppeleinträgen im Import (R39) bricht die Vorprüfung des Imports ab.

#### F10 – Interner Zugang

- **Frage:** Wie wird der interne Zugang abgesichert (VPN, IP-Liste, Client-Zertifikate, Passwort)? Offen waren Personen und Geräte sowie die Frage, ob ein VPN-Dienst auf dem Host erlaubt ist.
- **Änderung in der zweiten Prüfung (Ä2):**
  - *Bisherige Entscheidung:* WireGuard-Container, Caddy im selben Netz-Namensraum auf der VPN-Adresse. Weitere Netz- und Firewallregeln waren nicht festgelegt.
  - *Neue Entscheidung:* Die Zugangsart bleibt gleich und ist um ein verbindliches Regelwerk auf drei Ebenen ergänzt (unten, Abschnitte „Sicherheitsgrenzen“ und „Regelwerk“).
  - *Begründung:* Übliche WireGuard-Abbilder schalten Weiterleitung und NAT ein. Ohne ausdrückliche Regeln hätten VPN-Geräte über den Container die Host-Adressen erreicht: SSH, veröffentlichte RoadPilot-Ports, das Edge-Netz mit der API ohne Caddy und andere VPN-Geräte. Docker trennt Bridge-Netze untereinander, aber nicht Container vom Host.
  - *Auswirkungen:* F11 (vier Netze), F18 (Ausgang des Sicherungscontainers), Phase-7-Abnahme.
- **Änderung in der Abschlussprüfung (Ä11):**
  - *Bisherige Entscheidung:* Drei Ebenen; Host-Regeln in den Ketten `INPUT` und `DOCKER-USER`; Ausgang im Namensraum nur zum Docker-Resolver und TCP 443; eingehend außer `wg0` und Uplink nicht geregelt.
  - *Neue Entscheidung:* Eigene nftables-Tabelle auf dem Host statt Einträgen in Docker-Ketten; Namensraumregeln um Loopback, Antwortverkehr, DNS und UDP-Antworten ergänzt; Weiterleitung per `sysctls` ausgeschaltet; Verhalten bei Neustarts festgelegt.
  - *Begründung:* Die bisherige Fassung hätte unter Docker nicht funktioniert oder Lücken gelassen: Ohne Regel für `lo` und Antwortverkehr scheitern der Docker-Resolver (127.0.0.11) und Caddy → API. Eine Weiterleitungssperre ohne Ausnahme für Verkehr innerhalb derselben Bridge kann diesen Verkehr unterbrechen (`br_netfilter`). `DOCKER-USER` erfasst IPv6 nicht mit und hängt vom Firewall-Backend von Docker ab. Container erhalten ohne Vorgabe `ip_forward=1`. Ein neu gestarteter WireGuard-Container lässt Caddy in einem verwaisten Namensraum zurück.
  - *Auswirkungen:* F11, F18, G25, D.2, E.1 (Phase 7).
- **Entscheidung:** Zugriff **ausschließlich über WireGuard**:
  - WireGuard läuft als **eigener Container im Compose-Projekt des Dienstplans**. Auf dem Host wird nur ein UDP-Port veröffentlicht, Vorgabe `51820/udp`. Ist er belegt, wird bei der Einrichtung ein anderer freier UDP-Port gewählt.
  - Ein **eigener Caddy-Container** teilt den Netz-Namensraum des WireGuard-Containers. Er lauscht nur auf der VPN-Adresse: Port 443 (Anwendung) und Port 80 ausschließlich für eine dauerhafte Umleitung auf HTTPS, ohne Inhalt. API und Frontend sind ohne VPN nicht erreichbar.
  - Jedes Gerät erhält einen eigenen Schlüssel und einen eigenen vorab geteilten Schlüssel (PresharedKey). Ein Gerät wird durch Entfernen seines Schlüssels gesperrt.
  - Die Anmeldung in der Anwendung (F13) gilt zusätzlich.
- **Sicherheitsgrenzen (verbindlich):**
  1. VPN-Geräte erreichen **ausschließlich** Caddy auf der VPN-Adresse des Servers, TCP 443 und TCP 80 (nur Umleitung). Sonst nichts: keinen anderen Port, keinen anderen Container, keine Host-Adresse, kein Internet über den Server.
  2. **Keine Weiterleitung:** Das VPN endet im Netz-Namensraum des WireGuard-Containers. Dort ist die IP-Weiterleitung ausgeschaltet, und es gibt keine NAT-Regel. Damit sind auch Edge-Netz, internes Netz, Docker-Netze von RoadPilot und Host-Dienste unerreichbar.
  3. **Keine Kommunikation zwischen VPN-Geräten:** Ohne Weiterleitung kann ein Gerät ein anderes nicht über den Server erreichen. Zusätzlich darf jedes Gerät serverseitig nur seine eigene `/32`-Adresse verwenden (`AllowedIPs`).
  4. **Split-Tunnel auf den Geräten:** Die Gerätekonfiguration leitet nur die VPN-Adresse des Servers (`/32`) durch den Tunnel. Kein Vollvertunneln, keine DNS-Vorgabe über das VPN.
  5. **Kein Zugang zu RoadPilot:** Kein Dienstplan-Container tritt einem RoadPilot-Netz bei. Kein RoadPilot-Container tritt einem Dienstplan-Netz bei. Verkehr zwischen beiden Netzbereichen wird zusätzlich auf dem Host verworfen.
  6. **Ausgang nur, wo nötig:** Nur der WireGuard-/Caddy-Namensraum (ACME und DNS-API für Zertifikate) und der Sicherungscontainer (Upload, F18) dürfen nach außen, und nur über TCP 443 sowie DNS (UDP/TCP 53) zu den unten genannten Zielen. API, Worker und Datenbank haben keinen Ausgang.
- **Regelwerk:**
  - **Ebene 1 – Netz-Namensraum WireGuard/Caddy** (Regeln setzt der WireGuard-Container beim Start, nftables-Familie `inet`, Standard „verwerfen“):
    - Weiterleitung aus und IPv6 aus, gesetzt über die Compose-Angabe `sysctls` (`net.ipv4.ip_forward=0`, `net.ipv6.conf.all.disable_ipv6=1`), nicht erst im Startskript. Das VPN ist nur IPv4.
    - **Immer erlaubt:** Eingang und Ausgang über `lo` (Docker-Resolver 127.0.0.11) und Pakete bestehender bzw. zugehöriger Verbindungen (`ct state established,related`). Ungültige Pakete (`ct state invalid`) werden verworfen.
    - **Eingang über das Edge-Netz:** nur Antwortpakete. Die API kann keine Verbindung in den Namensraum aufbauen.
    - **Fehlersicher:** Zuerst werden die Regeln geladen, erst danach entsteht `wg0`. Schlägt das Laden fehl, beendet sich der Container. Caddy startet nur, wenn der Gesundheitstest von WireGuard (Regeln und `wg0` vorhanden) erfolgreich ist.
    - **Eingang über `wg0`:** erlaubt nur TCP 443 und TCP 80 auf die VPN-Adresse sowie Antwortpakete bestehender Verbindungen. Alles andere wird verworfen, auch ICMP außer den für Verbindungen nötigen Fehlermeldungen.
    - **Eingang über das Uplink-Netz:** erlaubt nur UDP auf den WireGuard-Port sowie Antwortpakete.
    - **Weiterleitung:** Richtlinie „verwerfen“, zusätzlich zur ausgeschalteten Weiterleitung.
    - **Ausgang:** erlaubt nur (a) zur API im Edge-Netz auf ihrem Anwendungsport, (b) DNS (UDP/TCP 53) an öffentliche Adressen und an die in der Bestandsaufnahme erfassten Resolver des Hosts (Weiterleitung des Docker-Resolvers; Prüfung der DNS-01-Verbreitung durch ACME), (c) TCP 443 zu öffentlichen Adressen (ACME, DNS-API), mit Ausschluss privater, Loopback-, Link-Local- und Host-Adressbereiche, (d) UDP vom WireGuard-Port (Tunnelpakete). Alles andere wird verworfen.
    - Caddy bindet ausdrücklich an die VPN-Adresse. Die Admin-Schnittstelle ist abgeschaltet (`admin off`), HTTP/3 (UDP 443) ebenfalls.
    - Die Regeln dürfen die von Docker im Namensraum angelegten DNS-Regeln nicht entfernen.
  - **Ebene 2 – Docker-Netze** (feste Namen, feste Schnittstellennamen über `com.docker.network.bridge.name`, feste Adressbereiche nach der Kollisionsprüfung):

    | Netz | `internal` | Mitglieder | Zweck |
    |---|---|---|---|
    | `dienstplan-wg-uplink` (`br-dp-uplink`) | nein | nur WireGuard (mit Caddy im selben Namensraum) | veröffentlichter UDP-Port, Ausgang für ACME und DNS-API |
    | `dienstplan-edge` (`br-dp-edge`) | **ja** | WireGuard/Caddy, API | Caddy → API |
    | `dienstplan-internal` (`br-dp-int`) | **ja** | API, Worker, Datenbank, Sicherung | Datenbankzugriff |
    | `dienstplan-backup-egress` (`br-dp-bkp`) | nein | nur Sicherung | Upload zum externen Ziel (F18) |

    - Die API hat eine feste Adresse im Edge-Netz und lauscht nur dort. Als vertrauenswürdiger Proxy gilt allein die feste Edge-Adresse von Caddy.
    - Alle vier Netze haben `enable_ipv6: false`.
    - Der Port wird als `0.0.0.0:51820:51820/udp` veröffentlicht, also nur IPv4. Der Endpunktname (`vpn.bosch.bz`) hat nur einen A-Eintrag.
    - Der WireGuard-Container kennt keine Veröffentlichung für 80 oder 443.
    - Kein Container nutzt `network_mode: host`, `privileged` oder den Docker-Socket.
    - `cap_add: NET_ADMIN` erhält nur der WireGuard-Container.
    - Kein anderer Port als der WireGuard-UDP-Port wird auf dem Host veröffentlicht.
  - **Ebene 3 – Host** (Ä11): eine **eigene nftables-Tabelle `inet dienstplan`** mit Ketten an den Haken `input` und `forward`. Jede Regel trifft ausschließlich Pakete mit Ein- oder Ausgang `br-dp-*`. Bestehende Tabellen, die Ketten von Docker und die Regeln von RoadPilot werden weder geändert noch entfernt. Ein `drop` in dieser Tabelle ist endgültig, auch wenn eine andere Tabelle das Paket annimmt. Die Tabelle gilt für IPv4 und IPv6 und ist unabhängig davon, ob Docker iptables oder nftables verwendet.
    - **`input`:** von `br-dp-*` nur Antwortpakete bestehender Verbindungen, sonst verwerfen. Container erreichen damit keine Host-Dienste (SSH, auf Host-Adressen lauschende oder veröffentlichte RoadPilot-Dienste, Docker-API).
    - **`forward`** (nur Pakete, die `br-dp-*` betreffen), in dieser Reihenfolge:
      1. Antwortpakete bestehender Verbindungen: annehmen.
      2. Ein- und Ausgang dieselbe Bridge `br-dp-*`: annehmen (Verkehr innerhalb eines Netzes).
      3. Neue Verbindungen **nach** `br-dp-uplink`: nur die durch Portveröffentlichung umgesetzten (DNAT) UDP-Pakete auf den WireGuard-Port.
      4. Neue Verbindungen **von** `br-dp-uplink` und `br-dp-bkp`: nur mit Ausgang über die externe Netzschnittstelle des Hosts (aus der Bestandsaufnahme), zu öffentlichen Adressen, TCP 443 und UDP/TCP 53. Damit ist auch der Umweg über die öffentliche Adresse des Hosts zu RoadPilot-Ports ausgeschlossen.
      5. Alles übrige, das `br-dp-*` betrifft: verwerfen. Das schließt jeden Verkehr zwischen `br-dp-*` und anderen Bridges in beide Richtungen ein (zweite Linie neben Dockers Netztrennung).
    - **Laden und Bestand:** Eine eigene systemd-Einheit lädt die Tabelle vor dem Docker-Dienst (`Before=docker.service`). Sie bleibt bei einem Neustart von Docker bestehen. Ein regelmäßiger Test prüft, ob sie vorhanden ist (ein fremdes `nft flush ruleset` würde sie entfernen), und warnt.
    - **Neustarts:** Wird der WireGuard-Container neu gestartet, beendet sich Caddy, sobald seine Edge-Schnittstelle fehlt, und tritt durch `restart: always` dem neuen Namensraum bei. Geprüft werden Container-Abbruch, Neustart von Docker und Neustart des Hosts.
    - Der DNS-API-Zugang für Zertifikate erhält nur das nötige Recht. Kann der Anbieter ihn nicht auf einzelne Einträge begrenzen, wird `_acme-challenge` an eine eigene Zone delegiert.
    - Die Bestandsaufnahme vor Phase 7 klärt Firewall-Werkzeug, externe Netzschnittstelle, Resolver und Adressbereiche des Hosts. Eingerichtet wird ohne Änderung bestehender Regeln. Die Einrichtung ist eine Serveränderung mit eigener Freigabe.
  - **Schlüsselverwaltung:** Die Peer-Liste ist Konfiguration (Docker-Secret bzw. Datei mit engen Rechten). Eine Änderung wird protokolliert. Die privaten Geräteschlüssel verlassen das jeweilige Gerät nicht. Wo der Gerätetyp es zulässt, werden sie auf dem Gerät erzeugt.
- **Begründung:**
  - Ein VPN schützt vor dem gesamten Internet, auch vor Fehlern in der Anmeldung.
  - IP-Listen versagen bei wechselnden Mobilfunkadressen.
  - Client-Zertifikate sind auf Mobilgeräten schwer zu verteilen.
  - Ein Passwort allein lässt die Anwendung öffentlich angreifbar.
  - Als eigener Container verändert WireGuard weder RoadPilot noch dessen Caddy.
  - WireGuard ist im Kernel von Debian 13 enthalten. Damit ist die offene Frage nach einem „VPN-Dienst auf dem Host“ als Container-Lösung beantwortet.
- **Verworfen:** IP-Beschränkung im vorhandenen Caddy (Änderung an einem möglicherweise RoadPilot gehörenden Dienst, K6), Client-Zertifikate, nur Passwort, kein Server.
- **Auswirkungen:** Jede nutzende Person braucht ein eingerichtetes Gerät. Für spätere Mitarbeiterzugänge (Phase 9) gilt dasselbe. Zertifikate setzen eine DNS-basierte Prüfung voraus (security-concept 8.1).
- **Technik:**
  - `cap_add: NET_ADMIN` nur für den WireGuard-Container. Das WireGuard-Kernelmodul von Debian 13 muss auf dem Host geladen sein. Ist es das nicht, ist das Laden eine Serveränderung im Rahmen der Phase-7-Freigabe. Der Container selbst erhält kein `SYS_MODULE`.
  - Caddy mit `network_mode: service:wireguard`.
  - Zertifikate über ACME DNS-01; dafür ein Caddy-Abbild mit dem Modul des DNS-Anbieters.
  - Die Geräte verbinden sich über einen DNS-Namen für den Endpunkt, nicht über die IP-Adresse des Servers. Eine Wiederherstellung auf einem anderen Server (F18) braucht dann nur eine DNS-Änderung.
  - Abbilder werden über ihren Digest fest angegeben.
- **Tests (Phase 7):**
  - Der Dienstplan öffnet nach außen ausschließlich den UDP-Port (Portvergleich vorher/nachher, IPv4 und IPv6). Auf der Server-Adresse liefern 443 und 80 ohne VPN keine Antwort des Dienstplans.
  - Nach Container-Abbruch von WireGuard, Neustart von Docker und Neustart des Hosts sind alle folgenden Punkte erneut erfüllt, und die Anmeldung funktioniert ohne Handgriff.
  - Wird die Host-Tabelle entfernt, erscheint die Warnung. Schlägt das Laden der Namensraumregeln fehl, ist der Dienst nicht erreichbar.
  - Mit VPN funktioniert die Anmeldung über 443. Port 80 liefert nur die Umleitung.
  - Mit VPN sind **nicht** erreichbar: die API-Adresse im Edge-Netz, die Datenbank, jede Host-Adresse (auch SSH), jede RoadPilot-Adresse und jeder veröffentlichte RoadPilot-Port, ein anderes VPN-Gerät und das Internet über den Server.
  - Ein Gerät mit fremder Quelladresse im Tunnel wird verworfen.
  - Aus API-, Worker- und Datenbankcontainer ist weder das Internet noch eine Host-Adresse erreichbar.
  - Ein entfernter Schlüssel hat keinen Zugang mehr.
  - RoadPilot ist nachweislich unverändert erreichbar. Seine Konfiguration und Container sind vorher und nachher gleich, und keine bestehende Firewallregel wurde geändert oder entfernt (Docker ergänzt für neue Netze eigene Regeln).
- **Risiken:**
  - Ein verlorenes Gerät mit Schlüssel und angemeldeter Sitzung hat Zugang bis zur Sperre. Abhilfe: Schlüssel sperren, Sitzungen beenden (security-concept 3).
  - Host, Kernel und Docker-Dienst bleiben gemeinsam mit RoadPilot (F11). Wer Root auf dem Host erlangt, überwindet jede dieser Grenzen.
  - Manche Router verwerfen öffentliche DNS-Antworten mit privaten Adressen (Schutz vor DNS-Rebinding). Abhilfe bei betroffenen Geräten: fester Eintrag für `bosch.bz` und `api.bosch.bz` in der Gerätekonfiguration.
- **Blockierter Teil:** Für die Zertifikatsausstellung fehlen der **DNS-Anbieter von `bosch.bz`** und die Angabe, ob ein API-Zugang für DNS-Einträge besteht. Ebenso fehlt die **Liste der Personen und Geräte**, die Zugang erhalten (Abschnitt F, Blockaden 1 und 2).

#### F11 – Domains und Trennung von RoadPilot

- **Frage:** Frontend `bosch.bz`, API `api.bosch.bz`; ob PostgreSQL, Netze und Caddy mit RoadPilot geteilt sind, ist ungeprüft.
- **Entscheidung:**
  - **Domains:** Das Frontend liegt unter `https://bosch.bz`, die API unter `https://api.bosch.bz`. Beide werden vom eigenen Caddy (F10) bedient. Die DNS-Einträge zeigen auf die VPN-Adresse des Servers.
  - **Eigener Stack:** Der Dienstplan nutzt **keine** gemeinsame Infrastruktur mit RoadPilot außer Host und Docker-Dienst:
    - eigene **PostgreSQL-17-Instanz** als Container im Dienstplan-Compose-Projekt
    - eigenes internes Netz `dienstplan-internal` (`internal: true`) zwischen API, Worker, Datenbank und Sicherung
    - eigenes Netz `dienstplan-edge` (`internal: true`, angeglichen durch Ä2) zwischen Caddy/WireGuard und API
    - zwei Netze mit Ausgang, jeweils mit nur einem Mitglied: `dienstplan-wg-uplink` (WireGuard) und `dienstplan-backup-egress` (Sicherung). Regeln nach F10
    - kein Beitritt zu `roadpilot-internal` oder `roadpilot-proxy`
    - Der vorhandene Caddy, die vorhandene PostgreSQL-Instanz sowie die dort vorhandene Datenbank `dienstplan` und ihr Benutzer `dienstplan_app` werden **nicht** verwendet und **nicht** verändert.
  - **Lesende Bestandsaufnahme:** Die in Phase 1 geplante Aufnahme dient nur noch der Kollisionsprüfung: belegte Ports, Namen von Containern, Netzen und Volumes. Die Architektur hängt nicht mehr von ihr ab.
- **Begründung:**
  - K6 zeigt, dass eine gute Netztrennung über den vorhandenen Caddy nur mit einer Änderung an ihm möglich ist. Das ist ohne Ausnahme nicht zulässig.
  - K7 zeigt, dass eine gemeinsame PostgreSQL-Instanz sich nicht sicher abgrenzen lässt.
  - Der Dienstplan verarbeitet Gesundheitsdaten (Krankmeldungen). Ein kompromittierter RoadPilot darf sie nicht erreichen.
  - Ein eigener Stack löst beides, unabhängig davon, wem die vorhandenen Dienste gehören.
  - Ist die vorhandene Instanz doch nur für den Dienstplan bestimmt, geht dabei nur ein bereits vorbereitetes, aber leeres Datenbankobjekt verloren.
- **Verworfen:** K6-Möglichkeiten A, B und C, Nutzung der vorhandenen Instanz, gemeinsamer Ursprung (API unter `/api` auf `bosch.bz`). Die getrennte Host-Aufteilung ist durch die Vorgabe (K10) gesetzt. CSRF-Token und `Origin`-Prüfung sind ohnehin vorgesehen.
- **Auswirkungen:**
  - Die eigenen Sicherungen (F18) und die Datenbankrollen gelten nur für die eigene Instanz.
  - Die Rollen `dienstplan_owner`, `dienstplan_app` und `dienstplan_backup` entstehen in der eigenen Instanz.
  - Die vorhandene Datenbank `dienstplan` auf der anderen Instanz bleibt unberührt. Ein Entfernen wäre eine Serveränderung mit eigener Freigabe und ist nicht Teil dieser Entscheidung.
- **Technik:**
  - Compose-Projekt unter `/opt/dienstplan/app`.
  - Datenbank-Volume mit eigenem Namen.
  - Kein veröffentlichter Port für Datenbank oder API.
  - Client-IP nur aus Kopfzeilen des eigenen Caddy (security-concept 8.1). Als vertrauenswürdiger Proxy ist allein die feste Edge-Adresse von Caddy konfiguriert, nicht der ganze Adressbereich des Netzes (F10, Ebene 2).
- **Tests (Phase 7):** `docker network inspect` zeigt keinen RoadPilot-Container in den Dienstplan-Netzen und keinen Dienstplan-Container in RoadPilot-Netzen. Zusätzlich gelten die Tests aus F10. Die Datenbank ist von außerhalb des internen Netzes nicht erreichbar. Konfigurationen und Container von RoadPilot sind vorher und nachher gleich (Prüfsummen der Compose-Dateien, Container-IDs).
- **Risiken:** Zusätzlicher Ressourcenbedarf (eine weitere PostgreSQL-Instanz). Host, Kernel und Docker-Dienst bleiben gemeinsam. Diese Restgrenze ist dokumentiert.

#### F12 – Updates

- **Frage:** Wie werden Updates verteilt (Browser über Deployment, Tauri über eigenen Server oder Verzicht)? Heute zeigt `tauri.conf.json` auf `OranjeDev/Dienstplan-Releases`, und `pubkey` ist leer.
- **Entscheidung:**
  1. **Browseranwendung:** Ein Update ist ein Deployment in dieser Reihenfolge: Sicherung, additive Migration, API, Frontend. Die Oberfläche vergleicht ihre Version mit der des Servers und bittet um Neuladen. **Fehlschlag und Rückweg** (Abschlussprüfung, Ä17): Jede Migration läuft in einer Transaktion; schlägt sie fehl, bleibt der alte Stand in Betrieb. Fällt nach dem Deployment ein Fehler auf, werden die vorherigen Abbild-Digests gestartet. Deshalb muss jede Migration mit der unmittelbar vorherigen API-Fassung verträglich sein. Eine Rückspielung der Sicherung ist nur der letzte Ausweg, weil sie neuere Eingaben verliert. Anfragen einer veralteten Oberfläche, die der Server nicht mehr versteht, werden mit `CLIENT_OUTDATED` abgewiesen.
  2. **Tauri-Client:** Er bleibt als **optionaler dünner Client ohne eigene Datenbank** für Phase 9 vorgesehen. Verteilt werden Installer und `latest.json` vom **eigenen Server hinter dem VPN**, unter `https://bosch.bz/updates/`. Signiert wird mit einem Update-Schlüssel, dessen privater Teil **nicht auf dem Server** liegt. GitHub dient **nicht** als Verteilweg.
  3. **Lokale Desktop-Anwendung bis zur Umstellung:** Sie erhält **keine** Updates über den Updater. Es gibt keinen Tag und kein Release. Der Updater-Code bleibt unverändert im Repository.
- **Begründung:**
  - Das Repository ist privat. Ein Token in der App wäre in jeder Installation auslesbar.
  - Ein öffentlicher Verteilweg widerspricht dem internen Betrieb.
  - Hinter dem VPN ist der Updatepfad nur für eingerichtete Geräte erreichbar.
  - Die vorhandene Update-Funktion (Signaturprüfung) bleibt nutzbar, ohne dass sie jetzt geändert wird.
- **Verworfen:** Öffentliches Release-Repository, privates Repository mit Token, vollständiger Verzicht auf Tauri. Der Verzicht hätte die vorhandene Arbeit ohne Not aufgegeben, und der dünne Client kostet wenig.
- **Auswirkungen:** Endpunkt und `pubkey` in `tauri.conf.json` werden erst in Phase 9 angepasst, mit eigener Freigabe.
- **Technik:** statischer Pfad im eigenen Caddy. Die Schlüsselerzeugung erfolgt erst in Phase 9.
- **Tests (Phase 9):** Ein Update mit falscher Signatur wird abgewiesen. Ohne VPN ist kein Download möglich.
- **Risiken:** Verlust des Update-Schlüssels. Abhilfe: Ein neuer Schlüssel erfordert eine Neuinstallation des Clients.

#### F13 – Anmeldung, zweiter Faktor, Sitzungen, Zurücksetzen

- **Frage:** TOTP für SA und OL? Sitzungsdauer? Zurücksetzen ohne Mailversand? Erster Administrator?
- **Entscheidung:**
  - **TOTP verpflichtend für SA, OL und DV.** Pflicht ab dem ersten Betrieb mit echten Daten (Phase 8), in Phase 7 bereits technisch aktiv. Für MA ist TOTP freiwillig.
  - Je Konto gibt es **10 Einmal-Wiederherstellungscodes**, gespeichert als Hash.
  - **Sitzungen:** 30 Minuten Leerlauf, höchstens 12 Stunden. Nach Anmeldung und Rechteänderung gibt es eine neue Kennung.
  - **Aktivierung und Zurücksetzen** ohne Mail, über einen **Einmalcode**. Die berechtigte Person zeigt ihn an und übergibt ihn persönlich. Ein Aktivierungscode gilt 72 Stunden, ein Rücksetzcode 24 Stunden.
  - **Zurücksetzen dürfen:** SA für alle, OL im Rahmen von B7. Das Zurücksetzen von TOTP für OL und DV darf nur der SA, für SA nur ein anderer SA oder der Kommandozeilenbefehl.
  - **Erster SA** per Kommandozeilenbefehl auf dem Server. Es gibt keine Standardzugänge.
  - Passwortregeln und Argon2id wie in [security-concept.md](security-concept.md) 2.
- **Begründung:** Der DV erfasst Gesundheitsdaten (B5) und übernimmt Pläne (F7). Ein gestohlenes Passwort darf dafür nicht reichen. Es ist kein Mailversand eingerichtet, und ein Mailversand wäre ein zusätzlicher externer Dienst mit Personendaten.
- **Verworfen:** TOTP nur für SA und OL (Lücke beim DV), Mailversand, WebAuthn als Pflicht (zusätzliche Hardware; als spätere Option möglich, nicht Teil dieser Entscheidung).
- **Auswirkungen:** Neue Tabellen bzw. Spalten für TOTP und Wiederherstellungscodes. Das TOTP-Geheimnis wird mit einem Schlüssel außerhalb der Datenbank verschlüsselt.
- **Technik:** `users.totp_secret_enc bytea NULL`, `users.totp_enabled_at timestamptz NULL`, Tabelle `recovery_codes (user_id, code_hash, used_at)`. RFC 6238, 30 Sekunden, ±1 Schritt. Ein Code wird nicht doppelt angenommen (letzter genutzter Zeitschritt wird gespeichert). Der Schlüssel liegt als Docker-Secret vor.
- **Tests:** OL ohne TOTP kann sich nach dem Stichtag nicht anmelden. Ein abgelaufener Code wird abgewiesen. Eine Wiederverwendung desselben TOTP-Codes wird abgewiesen. Der Leerlauf-Ablauf beendet die Sitzung. Ein Wiederherstellungscode ist einmal nutzbar.
- **Risiken:** Bei Verlust des Telefons ohne Wiederherstellungscodes muss der SA TOTP zurücksetzen.

#### F14 – Datenschutz

- **Frage:** Auftragsverarbeitungsvertrag, Verarbeitungsverzeichnis, Löschfristen, Krankheitsdaten, Betriebsrat. Empfehlung war, bis zur Klärung nur erfundene Daten auf den Server zu bringen.
- **Änderung in der zweiten Prüfung (Ä3):**
  - *Bisherige Entscheidung:* Krankheit wird „nur als Tatsache“ gespeichert, ohne Freitext. Interne Notizen ohne Gesundheitsangaben. Organisatorische Voraussetzungen blockiert.
  - *Neue Entscheidung:* Die bisherigen Regeln bleiben und werden ergänzt: ausdrückliche Einstufung der Tatsache „krank“ als Gesundheitsdatum, Erfassung aller Orte, an denen sie vorkommt, Freitextregel für alle Freitextfelder, eine vollständige Nachweisliste für die Aufhebung der Sperre und das ausdrückliche Verbot einer Konformitätsbehauptung.
  - *Begründung:* Der Verzicht auf Diagnosen macht die Verarbeitung nicht unbedenklich. Gesundheitsdaten können über Protokolle, Exporte, Sicherungen und Freitexte abfließen.
  - *Auswirkungen:* B9, B10, F18, G7, G22, D.5, E.2 (M7), Blockade 3.
- **Änderung in der Abschlussprüfung (Ä12):**
  - *Bisherige Entscheidung:* Bestandsnotizen an Krankeinträgen werden beim Import übernommen und gemeldet. Das Notizfeld wird bei Krankmeldungen nicht angeboten. Betriebsprotokolle ohne Inhalte, ohne Vorgaben für die Datenbank. Löschjournal ohne Ablageort. Seed-Datei nur aus dem Abbild ausgeschlossen.
  - *Neue Entscheidung:* Die Datenbank erzwingt eine leere Notiz bei „Krank“. Konkrete Protokolleinstellungen. Weitere Fundorte, Löschverfahren für Freigaben, Löschjournal außerhalb der Datenbank, Auskunft, Probeläufe auf dem Server und die versionierte Seed-Datei sind geregelt.
  - *Begründung:* Die heutige Krankmeldung ersetzt einen vorhandenen Eintrag und **behält dessen Notiz** (`sickness.rs`). Im Server wäre so Freitext an einen Krankeintrag gelangt. PostgreSQL schreibt bei Fehlern standardmäßig ganze Zeilen ins Protokoll. Ein Löschjournal in der Datenbank ginge mit ihr verloren. `src/data/employees.seed.json` ist versioniert und gelangt damit in jeden CI-Checkout.
  - *Auswirkungen:* B5, F17, F18, G26, D.1, D.2, E.1, E.2 (M4, M6, M7), Blockade 3.
- **Entscheidung (verbindlicher Teil):**
  1. **Einstufung:** Schon die Information, dass eine bestimmte Person krank ist oder war (Eintrag „Krank“, Krankmeldung, jede daraus ableitbare Angabe), wird als **Gesundheitsdatum** und damit als besondere Kategorie personenbezogener Daten behandelt (Art. 4 Nr. 15, Art. 9 DSGVO). Dass keine Diagnose gespeichert wird, ändert an dieser Einstufung nichts. Die Einstufung gilt unabhängig davon, wie der Verantwortliche sie rechtlich abschließend bewertet. Sie ist die strengere Annahme.
  2. **Sperre echter Daten:** Auf dem Server, in CI und in jeder neuen Umgebung werden **ausschließlich erfundene Daten** verarbeitet, bis **alle** Voraussetzungen aus Abschnitt F, Blockade 3, nachgewiesen und dokumentiert sind. Phase 8 (echte Daten) beginnt erst danach. Probeläufe des Imports mit dem echten Bestand (Phase 6) finden nur auf dem Rechner statt, auf dem der Bestand heute schon liegt. Ihre Berichte mit Namen gelangen nicht ins Repository. Die Sperre bleibt bestehen, sie wird durch diese zweite Prüfung nicht gelockert.
  3. **Nachweis zur Aufhebung der Sperre:** Die Sperre endet erst durch eine ausdrückliche, schriftliche Freigabe des Verantwortlichen. Grundlage ist eine Prüfliste mit Datum, zuständiger Person und Fundstelle je Punkt aus Blockade 3. Im Repository steht nur der Status der Prüfliste (erfüllt ja/nein, Datum, Verweis), nicht der Inhalt von Verträgen oder internen Rechtsbewertungen.
  4. **Krankheitsdaten im System:** Gespeichert wird nur der Eintrag „Krank“ mit Tag bzw. Zeitraum. **Keine Diagnose, keine Ursache, keine Arbeitsunfähigkeitsbescheinigung, kein Arzt, kein Freitext.** Eine von einer Anfrage mitgesendete Notiz wird abgewiesen. Wird ein vorhandener Eintrag durch eine Krankmeldung ersetzt oder in „Krank“ geändert, **leert der Server die Notiz** in derselben Transaktion; die Konfliktbestätigung weist darauf hin. Die Datenbank erzwingt das: CK „`shift_type = 'Krank'` ⇒ `note = ''`, ohne Position und Dienstzeiten“ (Ä12; `source_request_id` darf nach F17 bestehen bleiben). Die alte Notiz wird auch nicht ins Änderungsprotokoll des Krankeintrags kopiert. Andere Objekte sehen nur „abwesend“ ohne Art (F1).
  5. **Freitext darf die Einschränkung nicht umgehen:** Das gilt für **jedes** Freitextfeld: Dienstnotiz, interne Mitarbeiternotiz, Ausschlussgrund, Wunsch- und Antragsnotizen, Entscheidungsnotizen, Begründungen (B11, F8, D6 Regel 4) und Stornogründe.
     - In keinem dieser Felder sind Gesundheitsangaben zulässig, auch nicht mittelbar (etwa „wegen Krankheit“, „Arzttermin“, „Reha“).
     - Jedes Freitextfeld zeigt einen Hinweis und hat eine Längenbegrenzung.
     - Ein automatischer Inhaltsfilter wird **nicht** eingesetzt: Er wäre unzuverlässig und täuschte eine Sicherheit vor, die er nicht bietet.
     - Die Regel ist eine organisatorische Anweisung an alle Planenden. Ein Verstoß ist als Datenschutzvorfall zu behandeln (Verfahren aus Blockade 3).
     - Begründungen bei Änderungen von Krankeinträgen nennen nur den formalen Anlass (z. B. „Korrektur Zeitraum“).
  6. **Änderungsprotokoll:** Das Protokoll enthält bei Krankeinträgen Art, Tag und Handelnde. Damit enthält es Gesundheitsdaten und unterliegt denselben Regeln: Zugriff nur nach B9, Löschung nach den Löschfristen. Die Verkettung des Protokolls ([checksum-design.md](checksum-design.md) 4.6; B.5 KA4) muss so gebaut werden, dass Inhalte nach Fristablauf gelöscht werden können, ohne die Prüfbarkeit der Kette zu verlieren: Die Kette sichert einen Hash des Inhalts, nicht den Inhalt selbst. Das ist eine Anforderung an M7 (Phase 3).
  7. **Betriebsprotokolle** (Server-, Proxy- und Datenbanklogs) enthalten weder Namen noch Eintragsarten noch Anfrage- oder Antwortinhalte, nur technische Kennungen. Verbindlich (Ä12): PostgreSQL mit `log_error_verbosity = terse`, `log_min_error_statement = panic`, `log_statement = none` und ohne Parameterprotokollierung; Caddy ohne Anfrage- und Antwortinhalte; die API protokolliert Fehlercodes, keine Datenbankmeldungen mit Zeileninhalt; begrenzte Docker-Protokollrotation; Speicherabbilder (core dumps) für API-, Datenbank- und Sicherungscontainer abgeschaltet.
  8. **Exporte:** Monatsexporte haben zwei Ausgabeformen (B10):
     - **„Aushang“** (Vorgabe, auch für die Ablage nach F16): „Urlaub“ und „Krank“ erscheinen einheitlich als „abwesend“, **ohne** Notizen und ohne Zählwerte, Spalten, Legenden oder Farben je Abwesenheitsart (auch nicht in den persönlichen Kennzahlen). Sonst wäre auf Krankheit zu schließen.
     - **„Intern“**: mit Abwesenheitsart. Die Ausgabe ist als „vertraulich – enthält Gesundheitsdaten“ gekennzeichnet, und jeder Export wird mit Ausgabeform protokolliert.
     - Exporte verlassen das System. Für sie gilt die organisatorische Regel, sie nicht ungeschützt weiterzugeben oder auszuhängen.
  9. **Sicherungen** enthalten Gesundheitsdaten. Sie werden nur verschlüsselt gespeichert (F18). Löschungen in Sicherungen erfolgen durch Ablauf der Aufbewahrung. Wird eine Sicherung zurückgespielt, werden die seit ihrem Stand vorgenommenen Löschungen erneut angewandt. Dafür gibt es ein **Löschjournal**, das nur Kennungen, Regel, Laufkennung und Zeitpunkt enthält (B.5 KA9). Weil es mit der Datenbank nicht verloren gehen darf, wird es **vor** jeder Löschung verschlüsselt in einen eigenen Bereich des externen Ziels abgelegt (F18) und nur so lange aufbewahrt wie die älteste Sicherung. Es wird mit Phase 8 eingeführt, sobald Löschfristen feststehen.
  10. **Datensparsamkeit:** Als Kontaktdaten gibt es nur E-Mail und Telefon. Testdaten sind erfunden, auch bei Krankeinträgen.
  11. Die versionierte Datei `src/data/employees.seed.json` mit Namen (R28) gelangt nie in ein Server-Abbild. Die `.dockerignore` ist eine **Positivliste** (Abnahmekriterium Phase 7). Das genügt für CI nicht: Weil die Datei versioniert ist, enthält jeder Checkout die Namen. Ob es echte Namen sind, weiß nur der Verantwortliche. **Vor Phase 8** ist die Datei im Stand und in der Historie durch erfundene Daten zu ersetzen oder zu entfernen, es sei denn, er bestätigt, dass die Namen erfunden sind. Das ist ein eigener Auftrag mit eigener Freigabe; hier wird nichts geändert. Neue Pipelines lesen die Datei nicht (Ä12).
  12. **Keine Konformitätsbehauptung:** Weder dieses Dokument noch die Anwendung, ihre Oberfläche oder ihre Dokumentation behaupten Datenschutzkonformität, solange Blockade 3 nicht vollständig nachgewiesen ist. Die technischen Regeln dieses Abschnitts sind Schutzmaßnahmen, kein Nachweis der Rechtmäßigkeit. Diese Entscheidung ist keine Rechtsberatung.
  13. **Weitere Fundorte** (Ä12): Auch Entwurfsberichte (`report_json`), Fehlertexte der Generatoraufträge, Prüfberichte und Positionen der Freigaben, gespeicherte Antworten zur Idempotenz, Importberichte, Vorher-/Nachher-Werte des Protokolls und Abwesenheitshinweise (B5) können die Angabe „krank“ enthalten. Für sie gelten dieselben Zugriffs- und Löschregeln. Gespeicherte Idempotenz-Antworten enthalten nur Kennungen und Status (24 Stunden).
  14. **Löschen trotz unveränderlicher Freigaben:** Nach Fristablauf werden Positionen und Ereignisse **ganzer** Freigabemonate gelöscht. Kopfzeile und Siegel bleiben und werden als „Inhalt gelöscht“ gekennzeichnet; `check_json`, `content_hash`, `fingerprint` und `withdraw_reason` werden geleert (B.5 KA6, Ä20). Eine spätere Rücknahme durch Wiederöffnung (KA13) trägt wieder einen Grund ein. Das darf nur eine eigene Datenbankrolle `dienstplan_retention`, die die Anwendung nicht verwendet (Rechte: B.5 KA5); jeder Lauf wird protokolliert. Der Aufbau wird in M6 vorgesehen. Gelöscht wird erst, wenn Fristen vorliegen (Blockade 3).
  15. **Auskunft und Zugriff:** Der Auskunftsexport (B8) enthält alle Daten der Person einschließlich Protokolleinträgen über sie und Krankangaben; handelnde Dritte nur mit ihrer Rolle. Nur der SA erzeugt ihn, jeder Export wird protokolliert, die Übergabe erfolgt persönlich. Zugriff auf Server und Datenbank außerhalb der Anwendung (Administration) wird in den technischen und organisatorischen Maßnahmen mit Personenkreis erfasst.
  16. **Testumgebungen und Probeläufe:** Test-, Entwicklungs- und CI-Umgebungen erhalten nie Kopien echter Daten oder echter Sicherungen. Die in [migration-strategy.md](migration-strategy.md) genannte Generalprobe auf dem Server mit einer **Kopie des echten Bestands** findet erst statt, wenn Blockade 3 aufgelöst ist.
  17. **Datenträger:** Eine Verschlüsselung der Datenträger auf dem gemeinsam genutzten Host wird nicht vorausgesetzt (Änderung am Host, Entsperren bei jedem Start). Das Restrisiko wird in den technischen und organisatorischen Maßnahmen dokumentiert.
- **Begründung:** Die organisatorisch-rechtlichen Fragen kann nur der Verantwortliche beantworten. Die technischen Schutzregeln gelten unabhängig davon und lassen sich jetzt festlegen. Gesundheitsdaten entstehen nicht nur im Eintrag selbst, sondern überall, wo er gespiegelt wird: Protokoll, Export, Sicherung, Freitext. Deshalb müssen alle diese Orte geregelt sein.
- **Verworfen:** Echte Daten in Phase 7 (ohne Rechtsgrundlage nicht verantwortbar). Freitext bei Krankmeldungen. „Krank“ ohne Diagnose als unbedenklich einzustufen. Automatischer Inhaltsfilter für Freitexte (unzuverlässig). Feldweise Verschlüsselung der Krankeinträge in der Datenbank (bricht Abfragen und Prüfungen und schützt nicht gegen die Anwendung selbst; der Schutz liegt bei Zugriffskontrolle und verschlüsselten Sicherungen).
- **Auswirkungen:** Die heutige Krankmeldung (`record_sickness`) wird im Server ohne Freitext abgebildet. Findet der Import einen Krankeintrag mit Notiz, **bricht er in Analyse bzw. Probelauf ab** und nennt die Eintrags-IDs; nichts wird still verändert („melden statt reparieren“, [migration-strategy.md](migration-strategy.md)). Der Verantwortliche bereinigt die Quelle (Ä12). Der Bestand enthält laut Referenzstand keine solchen Einträge. B10 erhält die Ausgabeform „Aushang“ (Nr. 8).
- **Technik:** Prüfung der Eingaben, Längenbegrenzungen, Hinweistexte, Positivliste im Docker-Build (`.dockerignore`), Importprüfung, Protokollfilter für Betriebsprotokolle, Ausgabeform im Export-Endpunkt, löschfähige Verkettung im Änderungsprotokoll.
- **Tests:** Eine Krankmeldung mit Notiz wird abgewiesen. Eine Krankmeldung auf einem Eintrag mit Notiz speichert eine leere Notiz. Ein erzwungener Datenbankfehler auf einer Krankzeile schreibt keinen Zeileninhalt ins Protokoll. Der Import mit einer Krankzeile samt Notiz bricht ab. Das Server-Abbild enthält `employees.seed.json` nicht. Der Export „Aushang“ enthält keine Unterscheidung zwischen „Urlaub“ und „Krank“. Ein Betriebsprotokoll enthält nach einer Krankmeldung weder Namen noch „Krank“. Nach dem Löschen eines Protokollinhalts ist die Kette weiter prüfbar.
- **Risiken:** Ohne Löschfristen wachsen Protokolle und alte Pläne unbegrenzt. Bis zur Klärung wird nichts gelöscht. Weil nur erfundene Daten verarbeitet werden, entsteht daraus vor Phase 8 kein Datenschutzrisiko. Freitextverstöße lassen sich technisch nicht ausschließen, nur organisatorisch.
- **Blockierter Teil:** alle Voraussetzungen aus Abschnitt F, Blockade 3: verantwortliche Stelle, Rechtsgrundlage, Auftragsverarbeitung (Hoster **und** Anbieter des Sicherungsziels, F18), Verarbeitungsverzeichnis, Prüfung der Datenschutz-Folgenabschätzung, technische und organisatorische Maßnahmen, Betriebsrat, Datenschutzbeauftragter, Löschfristen, Informationspflichten und Verfahren bei Datenschutzverletzungen. Diese Entscheidung ist keine Rechtsberatung.

#### F15 – Name und Kürzel des Objekts beim Import, weitere Datenbanken

- **Frage:** Name und Kürzel des Objekts werden beim Import angegeben. Weitere Datenbanken sind unbekannt. Die IDs `1`…`17` würden kollidieren.
- **Entscheidung:**
  - Importiert wird **genau eine** SQLite-Datenbank, und zwar in ein leeres Schema. Sie wird **einem** neuen Objekt zugeordnet.
  - Das Objekt erhält eine **neue UUID als ID**. Name und Kürzel sind Pflichtparameter des Importlaufs. Das Bundesland kommt aus `app_settings.holiday_state`.
  - Eine **zweite SQLite-Datenbank wird nicht importiert**. Weitere Objekte werden in der Webanwendung neu angelegt.
  - Unternehmensweite Sondertage gibt es im Import nicht: `company_special_days` werden objektbezogene Sondertage des importierten Objekts.
- **Begründung:** Mehrere Quellen würden bei den IDs kollidieren (`1`…`17`). Ein Umschlüsseln würde die Prüfsummen brechen (IDs sind Teil von v1 und `content_hash`). Neu angelegte Objekte haben UUIDs und kollidieren nicht.
- **Verworfen:** Import mehrerer Datenbanken mit Umschlüsseln (bricht v1), Präfixe an IDs (ebenso).
- **Auswirkungen:** Werden weitere Datenbanken bekannt, gehen deren Pläne nicht als Historie in den Server ein. Sie werden als Export (PDF/Excel) archiviert.
- **Technik:** `dienstplan-import import --site-name … --site-code …`. Ein Abbruch erfolgt, wenn die Zieldatenbank bereits ein Objekt enthält.
- **Tests:** Ein Import ohne Name bricht ab. Ein zweiter Import in ein befülltes Ziel bricht ab. Die Sondertage gehören zum Objekt.
- **Risiken:** keine über den blockierten Teil hinaus.
- **Blockierter Teil:** **Name und Kürzel des Objekts** sowie die Bestätigung, **dass auf keinem anderen Rechner eine weitere Dienstplan-Datenbank gepflegt wird**. Das ist in Phase 0 offen geblieben (Abschnitt F, Blockade 4). Nötig ist beides erst für Phase 6 (Probeläufe; ersatzweise mit Platzhaltern) bzw. Phase 8.

#### F16 – Lokaler Modus

- **Frage:** Bleibt ein lokaler Modus? Ist PostgreSQL führend? Gibt es einen Export als Ausfallhilfe?
- **Entscheidung:**
  - Nach der Umstellung gibt es **keinen lokalen Modus** und **keine Synchronisation**. PostgreSQL ist die einzige führende Datenbank. Die lokale SQLite-Datenbank wird archiviert und nicht mehr beschrieben.
  - **Ausfallhilfe:** SA und OL können jederzeit den laufenden und den nächsten Monat als PDF und Excel exportieren. Vor jedem Monatsbeginn wird die gültige Freigabe als PDF abgelegt. Die Ablage ist eine organisatorische Pflicht des OL.
  - Später kommt das Offline-Lesen der eigenen Dienste hinzu (Phase 9, [target-architecture.md](target-architecture.md) 6).
- **Begründung:** Zwei führende Datenbanken erzeugen unauflösbare Konflikte. Ein Export ist für den kurzen Ausfall die einfachste verlässliche Hilfe.
- **Verworfen:** Lokaler Modus mit Synchronisation (Konflikte), Desktop-App als Rückfall nach Nutzungsbeginn (Datenverlust, [migration-strategy.md](migration-strategy.md) Schritt 10).
- **Auswirkungen:** Vor der Umstellung wird ein spätester Rückkehrzeitpunkt festgelegt (Abnahme Phase 8).
- **Technik:** Export-Endpunkte (B10). Keine Schreibwege in die SQLite-Datei aus dem Server.
- **Tests:** Der Export ist vollständig gegenüber der Monatsansicht.
- **Risiken:** Bei einem Serverausfall ist keine Planung möglich, nur das Lesen über Exporte. Das ist akzeptiert.

#### F17 – Inhalt der Prüfsumme v2

- **Frage:** v2 wie v1 plus Objekt-ID? Sollen geänderte Wünsche Entwürfe veralten lassen? Sollen Positions-Schnappschüsse und der Fairness-Rückblick erfasst werden (P3)?
- **Änderung in der zweiten Prüfung (Ä4):**
  - *Bisherige Entscheidung:* Kennzeichen „aus Wunsch“ = `source_request_id` vorhanden **oder** Notiz beginnt mit „Automatisch aus Freiwunsch“.
  - *Neue Entscheidung:* Maßgeblich ist allein das strukturierte Feld `shifts.origin` (Regeln unten, „Herkunftskennzeichnung“). Die Notiz wird nirgends technisch ausgewertet, weder in der Prüfsumme noch im Generator noch in der Anzeige-Logik.
  - *Begründung:* Notizen sind frei änderbar. Ein Tippfehler, eine Übersetzung oder ein absichtlich eingetippter Text hätte einen Eintrag zu einem festen Wunsch-„Frei“ gemacht oder ihm diese Eigenschaft genommen. Damit hätten sich Planung und Prüfsumme verändert. Die bisherige Oder-Regel wich zudem vom lokalen Generator ab, der nur den Notizanfang auswertet (`repository.rs`, `label == "Frei" && note.starts_with(…)`).
  - *Auswirkungen:* F9, G20, D.1, D.8, D.9, E.2 (M4), E.4.
- **Änderung in der Abschlussprüfung (Ä13):**
  - *Bisherige Entscheidung:* Einziger zulässiger Wechsel von `origin`: `freiwunsch → manuell` bei Artänderung. Entwurfsdienste tragen das Kennzeichen „aus Wunsch“. Einstellungs-Hash aus dem gespeicherten JSON-Text. Importfehler werden „durch erneute Annahme“ korrigiert.
  - *Neue Entscheidung:* `origin` wird bei jeder Änderung von Art, Person oder Datum vom Server neu bestimmt. Kein Kennzeichen an Entwurfsdiensten. `site_settings.value` als `text`. Ausführbarer Korrekturweg. Bytegenaue v2-Spezifikation vor Phase 3.
  - *Begründung:* Die Krankmeldung ersetzt vorhandene Einträge, die Herkunft hätte aber nicht wechseln dürfen (Widerspruch). Entwürfe enthalten nur Arbeitsdienste, nie „Frei“. Ein `jsonb`-Wert bewahrt keinen gespeicherten Text. Ein angenommener Wunsch kann nicht erneut angenommen werden.
  - *Auswirkungen:* F9, G27, D.1, D.9, E.2 (M1, M4, M5).
- **Entscheidung:**
  - **v2 enthält:**
    - Kennung `dienstplan:basis`, Version 2
    - Objekt-ID, Jahr, Monat, Planungsmodell, Regelkennung und Einstellungs-Hash
    - alle fachlichen Eingaben von v1, eingegrenzt nach D1–D5
    - zusätzlich den Abschnitt `Z` (D6)
    - je Eintrag das Kennzeichen „aus Wunsch“ = `origin = 'freiwunsch'` (`1`/`0`). Nur dieses Kennzeichen geht ein, nicht der übrige Wert von `origin`. Eine Übernahme aus einem Entwurf und eine manuelle Eingabe desselben Inhalts ergeben so dieselbe Prüfsumme.
  - **Herkunftskennzeichnung (maßgebliches Feld):**
    1. `shifts.origin text NOT NULL`, CK auf die Werte `manuell`, `entwurf` (Übernahme), `freiwunsch` (Annahme nach F9), `krankmeldung` (Aktion nach B5), `import` (Bestand). CK `origin <> 'freiwunsch' OR shift_type = 'Frei'`.
    2. Der Server setzt `origin` beim Anlegen nach dem Weg, auf dem der Eintrag entsteht. Ein vom Client gesendeter Wert wird ignoriert bzw. abgewiesen. Neue Einträge mit `freiwunsch` entstehen nur über die Wunschannahme und tragen immer `source_request_id`.
    3. **Notiz ändern:** `origin` bleibt unverändert. Die v2-Prüfsumme bleibt gleich (Notizen gehen nicht ein), und der Generator verhält sich gleich.
    4. **Art, Person oder Datum ändern** (Ä13): Der Server bestimmt `origin` neu nach dem Weg der Änderung (`manuell`, bei der Krankmeldung `krankmeldung`, bei der Entwurfsübernahme `entwurf`). Ein Wunsch-„Frei“, das verschoben, einer anderen Person zugeordnet oder in eine andere Art geändert wird, verliert damit `freiwunsch`. Das wird protokolliert. `source_request_id` bleibt zur Nachvollziehbarkeit erhalten, und die UQ verhindert eine zweite Erzeugung aus demselben Wunsch. Ein von Hand angelegtes „Frei“ ist immer `manuell`, auch wenn seine Notiz mit „Automatisch aus Freiwunsch“ beginnt.
    5. Ohne Änderung von Art, Person oder Datum ist `origin` unveränderlich. Ein `UPDATE` setzt nie `freiwunsch` oder `import` (Trigger).
  - **Bestehende Datensätze und Migration älterer Einträge:**
    1. Der Server enthält vor dem Import keine Einträge. Ältere Einträge gibt es nur in der SQLite-Datenbank.
    2. Beim Import (Phase 6/8) wird `origin` **einmalig** abgeleitet, und zwar mit genau der Regel, die der lokale Generator heute anwendet: `origin = 'freiwunsch'`, wenn `shift_type = 'Frei'` **und** die Notiz bytegenau mit `Automatisch aus Freiwunsch` beginnt. Sonst gilt `origin = 'import'`. So plant der Server auf importierten Daten wie die lokale App.
    3. Der Importbericht zählt und listet drei Auffälligkeiten (mit Eintrags-ID, ohne Namen): (a) `source_request_id` gesetzt, aber ohne Notizpräfix (wird `import`, wie lokal nicht fest), (b) Notizpräfix ohne `source_request_id` (wird `freiwunsch`, wie lokal), (c) Notizpräfix bei einer anderen Art als „Frei“ (wird `import`). Der SA prüft die Liste vor der Abnahme von Phase 8. Korrekturen erfolgen danach nur über die normalen Wege: Soll ein Eintrag nicht mehr fest aus einem Wunsch stammen, wird er gelöscht und von Hand neu angelegt. Soll er es werden, wird er gelöscht, ein neuer Wunsch angelegt und angenommen (Ä13).
    4. Die Notiz wird bytegleich übernommen.
    5. Die lokale App behält ihre Notizerkennung bis zur Umstellung (F9).
  - **Nachvollziehbarkeit zwischen den Versionen:**
    - v1 enthält weder Notiz noch Herkunft ([checksum-design.md](checksum-design.md), P3) und bleibt bytegleich.
    - v2 wird zusammen mit `origin` eingeführt (beides Phase 3). Es gibt deshalb nie einen v2-Wert, der aus der Notiz berechnet wurde.
    - Die v2-Spezifikation definiert das Kennzeichen ausschließlich über `origin`.
    - Jede künftige Änderung dieser Definition ist eine **neue Version** (v3) mit eigener Kennung, nie eine Umdeutung von v2. `fingerprint_algorithm` im Entwurf zeigt, nach welcher Version ein gespeicherter Wert berechnet wurde.
    - Importierte v1-Entwürfe werden nach v1 weiter geprüft und beim Übergang auf v2 ([checksum-design.md](checksum-design.md) 4.3) aus `origin` berechnet.
  - Jeder Wert ist längenpräfixiert, jeder Abschnitt benannt, auch wenn er leer ist. Die Berechnung erfolgt nur in Rust.
  - Der **Einstellungs-Hash** wird in v2 aus dem **gespeicherten JSON-Text** berechnet, nicht aus der neu serialisierten Programmstruktur (behebt P6 für v2). Dafür ist `site_settings.value` vom Typ `text` mit `CHECK (value IS JSON)` statt `jsonb`, das den Text umformt (Ä13). Gibt es keine Zeile, geht ein festes Kennzeichen „Vorgabe“ ein.
  - Die **bytegenaue v2-Spezifikation** (Abschnittsfolge, Kodierung, Sortierung, Eingaben von `wishes_hash`) wird mit **Testvektoren** zusammen mit dem SQL nach K11 vor Phase 3 zur Prüfung vorgelegt.
  - **Nicht in v2:** Wünsche, Positions-Schnappschüsse, Namen, Notizen (vollständig; das Kennzeichen stammt aus `origin`) und der Fairness-Rückblick vor dem Ladefenster.
  - **Wünsche:** Der Entwurf speichert einen getrennten Wert `wishes_hash` über die in den Generator eingehenden Wünsche des Objekts im Monat (F9 Nr. 6: Person, Datum, Priorität, Status). Er hat **nur Hinweischarakter**. Weicht er ab, zeigt die Oberfläche „Wünsche haben sich seit der Erstellung geändert“. Der Entwurf veraltet dadurch nicht. Übernahme und Freigabe prüfen jedoch gegen die **aktuellen** Wünsche; ein Entwurfsdienst an einem „Fest“-Tag blockiert die Übernahme wie heute.
- **Begründung:**
  - Die Herkunft „aus Wunsch“ ändert das Verhalten des Generators (P3). Sie muss deshalb in die Aktualitätsprüfung. Als planungswirksames Merkmal braucht sie ein strukturiertes, geschütztes Feld, keinen Freitext.
  - Wünsche ändern sich häufig. „Normal“ und „Wichtig“ sind weich; „Fest“ ist hart und wird bei Übernahme und Freigabe ohnehin gegen den aktuellen Stand geprüft. Würden Wünsche die Entwürfe veralten lassen, entstünde ständiger Neuprüfaufwand.
  - Schnappschüsse beschreiben die Vergangenheit, nicht die Eingaben.
  - Der Fairness-Rückblick betrifft Monate vor dem Fenster. Sie sind in der Regel freigegeben und gesperrt.
- **Verworfen:** Wünsche in v2 (zu häufiges Veralten), v2 identisch zu v1 ohne Herkunftskennzeichen (P3 bliebe offen), Rückblick in v2 (36 Monate Eingaben, teuer und selten wirksam). Herkunft über die Notiz (fehleranfällig, Ä4). Herkunft nur über `source_request_id`: Importierte Einträge ohne diese ID würden ihr Verhalten gegenüber der lokalen App ändern, und eine Artänderung ließe sich nicht abbilden. Den vollen Wert von `origin` in v2 aufzunehmen: Eine Übernahme würde die Prüfsumme ohne Änderung der Planung verändern.
- **Auswirkungen:** Neue Spalten `fingerprint_algorithm` (vorgesehen) und `wishes_hash text NULL` in `schedule_drafts`, `origin` in `shifts`. Entwurfsdienste erhalten **kein** solches Kennzeichen: Sie enthalten nur Arbeitsdienste. Feste Einträge liest der Generator aus `shifts` (Ä13). v1 bleibt eingefroren. „Erneut prüfen“ stellt auf v2 um ([checksum-design.md](checksum-design.md) 4.3).
- **Technik:** eigenes Modul `fingerprint_v2` in `domain`, festes Testvektor-Set. Die Datenzugriffsschicht liefert `auto_from_wish` aus `origin`. Der Generatorkern bleibt unverändert.
- **Tests:** Je Abschnitt ein Fall „Änderung ⇒ andere Prüfsumme“. Längenpräfix gegen P4-Kollision. Wunschänderung: Prüfsumme gleich, Hinweis sichtbar. Ein neues Einstellungsfeld ohne Wertänderung lässt die v2-Prüfsumme gleich. **Herkunft:** Notiz eines Wunsch-„Frei“ ändern: v2 gleich, Generator gleich. Manuelles „Frei“ mit dem Notizpräfix: nicht fest, Kennzeichen 0. Wunsch-„Frei“ in eine andere Art ändern oder verschieben: `origin = 'manuell'`, Prüfsumme ändert sich. Krankmeldung auf einen bestehenden Eintrag: `origin = 'krankmeldung'`. Ein vom Client gesendetes `origin` wird ignoriert. Import: Die drei Auffälligkeitsklassen erscheinen im Bericht. Der Generator liefert auf importierten Daten dieselben festen Einträge wie die lokale App.
- **Risiken:** Eine Änderung im Fairness-Rückblick (Bearbeitung eines Vormonats) lässt den Entwurf nicht veralten. Abgemildert ist das durch die Änderungssperre (B11) und die Freigabesperre.

#### F18 – Sicherungen

- **Frage:** Täglich `pg_dump`, verschlüsselt, nach außerhalb, nur anhängen, Rückspielprobe. Offen waren Ziel, tolerierter Datenverlust, Aufbewahrung und Schlüsselverwahrung.
- **Änderung in der zweiten Prüfung (Ä5):**
  - *Bisherige Entscheidung:* Ein lokales Volume und ein Ziel außerhalb des Servers mit „nur anhängen“. Privater Schlüssel offline an zwei Orten. Monatliche automatische Rückspielprobe in eine Wegwerf-Instanz, vierteljährliche manuelle Probe.
  - *Neue Entscheidung:* Häufigkeit, Verschlüsselung, Aufbewahrung und 24-Stunden-Grenze bleiben. Präzisiert bzw. neu sind: Mindestkriterien für ein unabhängiges Ziel, Schutz gegen gegenseitige Kompromittierung, technische Durchsetzung der Unveränderbarkeit, Schlüsselverwahrung und -wechsel, ein gesichertes Schlüsselpaket, die Wiederherstellung ohne den ursprünglichen Server und drei Prüfstufen mit Voraussetzungen. Das lokale Volume ist ausdrücklich **keine** Sicherung.
  - *Begründung:* Ein Verzeichnis oder Volume auf demselben Server fällt mit dem Server aus und ist mit ihm kompromittiert. Die bisherige „monatliche automatische Rückspielprobe“ mit Entschlüsselung hätte den privaten Schlüssel auf einem automatisierten System verlangt. Das widerspricht der Offline-Verwahrung. Ohne TOTP- und Siegelschlüssel wäre eine zurückgespielte Datenbank nur eingeschränkt nutzbar (G23).
  - *Auswirkungen:* F10/F11 (Netz `dienstplan-backup-egress`), F13, F14 Nr. 9, G7, G14, G23, Blockade 5.
- **Änderung in der Abschlussprüfung (Ä14):**
  - *Bisherige Entscheidung:* Eine Sicherung täglich um 02:30 Uhr (Europe/Berlin), Warnung ab 26 Stunden. Monatliche Probe in einer „Wegwerf-Instanz im internen Netz, ohne Volume“ mit dem unverschlüsselten Dump, ohne Schutzvorgaben. Prüfung eines „Empfänger-Fingerabdrucks im `age`-Kopf“. Je Aufbewahrungsstufe ein „Bereich“ mit Standard-Sperrfrist.
  - *Neue Entscheidung:* Zwei Läufe täglich zu festen UTC-Zeiten. Verbindlicher Schutz der Probe: nur im Arbeitsspeicher, innerhalb des Sicherungscontainers. Prüfung gegen den fest hinterlegten öffentlichen Schlüssel. Eigene Buckets je Stufe. Wiederherstellung auch ohne Registry und Repository-Dienst.
  - *Begründung:* „Ohne Volume“ schreibt in die Containerschicht auf der Festplatte, und das offizielle PostgreSQL-Abbild legt ohnehin ein anonymes Volume an. Einen Wegwerf-Container zu starten verlangte den Docker-Socket, den F10 verbietet. Der `age`-Kopf eines X25519-Empfängers enthält **keine** Empfängerkennung; die Prüfung war nicht ausführbar. Standard-Sperrfristen gelten bei S3 je Bucket, nicht je Präfix. 02:30 Ortszeit entfällt bzw. doppelt sich bei der Zeitumstellung, und bei einem Lauf je Tag führt jeder Fehlschlag zur Verletzung der 24-Stunden-Grenze.
  - *Auswirkungen:* F10 (Sicherungscontainer), G28, D.2, E.1 (Phase 7), Blockade 5.
- **Entscheidung:**
  - **Häufigkeit und Datenverlust:** **zweimal täglich um 01:30 und 13:30 UTC** (Ä14) `pg_dump` im Custom-Format, zusätzlich **vor jeder Migration bzw. jedem Deployment**. Tolerierter Datenverlust: **höchstens 24 Stunden**. Die Grenze gilt nur dann als eingehalten, wenn die Sicherung **erfolgreich im externen Ziel abgelegt und dort geprüft** ist. Eine nur lokal vorhandene Sicherung zählt nicht.
  - **Verschlüsselung (unverändert):** mit `age` (X25519, ChaCha20-Poly1305, authentisierte Verschlüsselung), asymmetrisch. Auf dem Server liegt **nur der öffentliche Schlüssel**. Wer den Server übernimmt, kann alte Sicherungen nicht lesen. Jede Sicherung hat eine SHA-256-Datei und den Fingerabdruck des verwendeten öffentlichen Schlüssels in ihren Metadaten. Der Dump wird **ohne Klartextdatei** erzeugt (`pg_dump` direkt in `age`). Die einzige Ausnahme ist die monatliche Probe (unten), und auch dort liegt Klartext nie auf einem Datenträger.
  - **Lokales Volume:** Es dient nur der schnellen Rückspielung nach einem Bedienfehler. Es ist **keine** Sicherung im Sinne dieser Entscheidung und zählt weder für die 24-Stunden-Grenze noch für die Aufbewahrung. Es enthält nur verschlüsselte Dateien der letzten 3 Tage.
  - **Was als externes, unabhängiges Ziel gilt (Mindestkriterien, alle Pflicht):**
    1. **Andere Verwaltungsdomäne:** bei einem anderen Anbieter als der Server oder mindestens in einem anderen Kundenkonto. Der Zugang zum Serverkonto darf keinen Zugriff auf das Ziel geben und umgekehrt. Ein Verzeichnis, Volume, Snapshot oder zusätzlicher Datenträger desselben Servers oder desselben Kontos gilt **nicht** als extern.
    2. **Andere Hardware und anderer Standort** als der Server.
    3. **Unveränderbarkeit durch das Ziel selbst (WORM):** Objektspeicher mit aktivierter Versionierung und Objektsperre im **Compliance-Modus**. In diesem Modus kann innerhalb der Sperrfrist niemand Objekte löschen oder überschreiben, auch nicht der Kontoinhaber. Ein Ziel, das nur über Rechte des Server-Zugangs „anhängend“ ist, genügt nicht.
    4. **Kein Einhängen** in das Dateisystem des Servers (kein NFS, SMB, sshfs o. ä.). Der Zugriff erfolgt nur über die API des Ziels.
    5. **Auftragsverarbeitung** mit dem Anbieter des Ziels, sobald echte Daten gesichert werden (Blockade 3).
  - **Schutz gegen gegenseitige Kompromittierung:**
    - **Server → Ziel:** Der Server hat einen eigenen Zugang, der nur Objekte ablegen und die eigenen Objekte lesen darf (Ablageprüfung). Er hat kein Recht zum Löschen, zum Löschen von Versionen, zum Ändern von Sperrfristen, Lebenszyklusregeln, Richtlinien oder Bucket-Einstellungen und zum Umgehen der Sperre. Selbst mit diesem Zugang kann ein Angreifer vorhandene Sicherungen nicht zerstören, nur neue hinzufügen.
    - **Ziel → Server:** Das Ziel hat keinerlei Zugang zum Server (Push-Verfahren, kein eingehender Zugriff, kein Schlüssel des Servers beim Ziel). Ein kompromittiertes Ziel liefert nur verschlüsselte Daten, die ohne den privaten Schlüssel unlesbar sind.
    - **Verwaltungszugang des Ziels** (Konto mit Rechten an Sperre und Lebenszyklus): nie auf dem Server, nur bei den Verwahrern (unten), mit zweitem Faktor.
    - **Vergiftete Sicherungen:** Ein Angreifer auf dem Server kann ab dem Angriff manipulierte Sicherungen ablegen. Ältere bleiben unverändert und gesperrt. Im Ernstfall wird auf den letzten Stand vor dem Angriff zurückgespielt. Die Aufbewahrung von 12 Monaten deckt auch spät entdeckte Angriffe ab.
  - **Aufbewahrung (unverändert) und Sperrfristen:** 14 tägliche, 8 wöchentliche und 12 monatliche Sicherungen. Jede Stufe liegt in einem **eigenen Bucket** mit Standard-Sperrfrist gleich der Aufbewahrung: 14 Tage, 56 Tage und 366 Tage (Ä14). Beide Läufe eines Tages liegen in der Tagesstufe. Die Lebenszyklusregel berücksichtigt auch ältere Objektversionen. Der Server-Zugang darf keine Sperrfristen setzen oder ändern; Objektnamen enthalten den Zeitstempel. Nach Ablauf löscht eine Lebenszyklusregel des Ziels. Diese Regel richtet der Verwaltungszugang ein, nicht der Server. Kürzere Höchstfristen aus F14 gehen vor und werden vor der ersten Sicherung echter Daten eingestellt (G7).
    **Zählweise und Auswahl** (Präzisierung; die Wochen- und Monatsauswahl, die Tagesstufe für Sicherungen vor Migrationen und Deployments, die stündliche Wiederholung und die Reihenfolge bei der SHA-256-Datei hat der Projektverantwortliche bestätigt):
    - Die Zahlen bezeichnen **Aufbewahrungszeiträume**, nicht eine feste Zahl von Objekten: 14 Kalendertage, 8 Wochen (56 Tage) und 12 Monate (366 Tage), jeweils ab der Ablage.
    - **Tagesstufe:** **jede** Sicherung, also beide planmäßigen Läufe (bei durchgehendem Erfolg bis zu 28 Objekte in 14 Tagen) und zusätzlich die Sicherungen vor Migrationen bzw. Deployments sowie Wiederholungen.
    - **Wochen- und Monatsstufe:** Die erste erfolgreich abgelegte und geprüfte Sicherung jeder ISO-Woche bzw. jedes Kalendermonats (beides nach UTC) wird **zusätzlich**, mit demselben verschlüsselten Inhalt, im Wochen- bzw. Monats-Bucket abgelegt. Schlägt diese Ablage fehl, holt der nächste erfolgreiche Lauf desselben Zeitraums sie nach.
    - **Gültig** ist eine Sicherung erst, wenn Objekt und SHA-256-Datei vorliegen und übereinstimmen. Die SHA-256-Datei wird erst abgelegt, nachdem das Sicherungsobjekt erfolgreich zurückgelesen und geprüft wurde (Prüfstufe 1). Objekte ohne sie zählen weder für die 24-Stunden-Grenze noch für Auswahl oder Wiederherstellung.
    - **Fehlschlag:** Es folgt die Warnung, und der Lauf wird bis zum Erfolg mindestens stündlich wiederholt. Liegt 24 Stunden lang keine gültige externe Sicherung vor, ist die Grenze verletzt und als Störung zu behandeln. Ein Zeitraum ohne jede gültige Sicherung bleibt leer; ältere Sicherungen werden nicht umetikettiert oder verlängert.
    - **Doppelte oder ungültige Objekte** (etwa nach Wiederholungen) werden nicht vom Server gelöscht oder überschrieben. Sie laufen wie alle anderen ab.
    - **Lebenszyklusregel:** je Bucket; sie löscht Objekte und ihre Versionen frühestens nach Ablauf der Sperrfrist, unabhängig davon, wie viele neuere Sicherungen es gibt. Die Löschung kann beim Anbieter verzögert erfolgen. Fallen die Läufe länger aus, leert sich deshalb die Tagesstufe; darauf weist die Warnung vorher hin.
  - **Schlüsselpaket:** Ohne die Schlüssel außerhalb der Datenbank wäre eine Wiederherstellung unvollständig. Deshalb wird ein Paket aus TOTP-Verschlüsselungsschlüssel (F13), Siegelschlüsseln mit Schlüssel-IDs ([checksum-design.md](checksum-design.md) 4.5) und WireGuard-Serverschlüssel mit Peer-Liste (F10) mit demselben `age`-Empfänger verschlüsselt. Es wird bei jeder Änderung und mindestens monatlich in einen eigenen gesperrten Bucket (366 Tage) abgelegt; die jeweils neueste Fassung wird nie durch eine Lebenszyklusregel gelöscht. Alte Siegelschlüssel bleiben im Paket, solange Siegel mit ihnen existieren. Das Löschjournal (F14 Nr. 9) hat einen eigenen Bucket, ebenso die Anker der Protokollketten (B.5 KA10, Ä26). Datenbankpasswörter gehören nicht dazu; sie werden bei der Wiederherstellung neu gesetzt. Die TLS-Zertifikate werden neu ausgestellt.
  - **Privater Entschlüsselungsschlüssel:**
    - Er wird **offline** erzeugt, auf einem Rechner ohne Verbindung zum Server.
    - Er ist mit einer Passphrase geschützt (`age`-Passphrasenverschlüsselung der Schlüsseldatei).
    - Er wird auf **zwei** Offline-Datenträgern an **zwei räumlich getrennten Orten** verwahrt, je einer bei der verwahrenden Person und bei einer Vertretung.
    - Die Passphrase liegt getrennt vom Datenträger (Passwortmanager der jeweiligen Person bzw. versiegelter Umschlag).
    - Der Schlüssel liegt **nie** auf dem Server, im Repository, in CI, im Sicherungsziel oder in einem Cloud-Speicher.
    - Er wird nur auf dem Wiederherstellungsrechner und nur für die Dauer der Wiederherstellung bzw. Probe geladen.
    - **Wechsel:** jährlich, beim Wechsel einer verwahrenden Person und bei Verdacht auf Offenlegung. Der Server erhält den neuen öffentlichen Schlüssel. Alte private Schlüssel werden verwahrt, bis die letzte damit verschlüsselte Sicherung abgelaufen ist.
    - Jede Entnahme wird schriftlich vermerkt (Datum, Person, Zweck).
  - **Vollständige Wiederherstellung ohne den ursprünglichen Server:**
    - Voraussetzungen: ein beliebiger Ersatzrechner mit Linux und Docker, der Lesezugang zum Ziel (bei den Verwahrern), der private Schlüssel sowie Quellstand, Abbilder und Konfiguration des zuletzt ausgerollten Releases (aus dem Ziel, siehe unten).
    - Jedes Deployment legt in einem eigenen gesperrten Bucket ab: Compose-Dateien und Konfiguration ohne Geheimnisse, die Liste der Abbild-Digests, den **Quellstand** (Git-Bundle des ausgerollten Tags) und die **Abbilder selbst** (`docker save`). Die Wiederherstellung hängt so nicht davon ab, dass Registry oder Repository-Dienst erreichbar sind oder Digests noch existieren (Ä14). Die Abbilder enthalten keine Geheimnisse und keine Personendaten.
    - Die Verwahrer brauchen außerdem Zugang zum DNS-Konto und können einen neuen DNS-API-Zugang für Zertifikate anlegen (Blockaden 1 und 5).
    - **Ablauf:**
      1. Ersatzrechner bereitstellen.
      2. Jüngste gültige Sicherung und Schlüsselpaket vom Ziel laden.
      3. SHA-256 und Schlüssel-Fingerabdruck prüfen, dann entschlüsseln.
      4. Abbilder laden und Stack aus dem gesicherten Quellstand starten.
      5. Datenbankrollen neu anlegen.
      6. `pg_restore` ausführen.
      7. Schlüsselpaket als Docker-Secrets einspielen.
      8. Zeilenzahlen, v1/v2-Prüfsummen und Siegel prüfen.
      9. Den DNS-Namen des WireGuard-Endpunkts auf die neue Adresse setzen.
      10. Löschjournal anwenden (F14 Nr. 9, ab Phase 8), nach der Prozedur in B.5 KA9 und **bevor** der Dienst erreichbar ist.
    - Die Geräte brauchen keine neue Konfiguration.
    - **Wiederherstellungsziel:** betriebsbereit innerhalb eines Arbeitstags (8 Arbeitsstunden) nach Bereitstellung des Ersatzrechners.
    - Das Ablaufdokument (Runbook) kommt in Phase 7 ins Repository. Es enthält keine Geheimnisse.
  - **Prüfungen:**
    1. **Automatisch nach jeder Sicherung (auf dem Server):** Das abgelegte Objekt wird zurückgelesen. Geprüft werden SHA-256 gegen die lokale Datei, die gesetzte Sperrfrist und vor der Verschlüsselung, dass der verwendete öffentliche Schlüssel dem bei der Einrichtung fest hinterlegten Fingerabdruck entspricht. Dass die Datei mit dem privaten Schlüssel lesbar ist, belegt nur Stufe 3. Schlägt etwas fehl, folgt eine Warnung.
    2. **Automatisch monatlich (auf dem Server, ohne privaten Schlüssel):** Der Dump dieses Laufs wird vor der Verschlüsselung in eine Wegwerf-Instanz zurückgespielt. Verglichen werden Zeilenzahlen und v1/v2-Prüfsummen mit dem **selben Snapshot** (`pg_export_snapshot`, `pg_dump --snapshot`). Danach wird genau diese Datei verschlüsselt abgelegt. Diese Stufe prüft die Verwendbarkeit des Dumps, **nicht** die externe Kopie und nicht den Schlüssel. **Verbindlicher Schutz des Klartexts** (Ä14):
       - **Ort:** Dump und Datenverzeichnis der Wegwerf-Instanz liegen ausschließlich auf **`tmpfs`** (Arbeitsspeicher) im Sicherungscontainer, mit fester Größe. Die Instanz läuft als Prozess in diesem Container, nicht als eigener Container; es gibt keinen Docker-Socket. Das Verzeichnis, für das das Basisabbild ein Volume vorsieht, ist ebenfalls `tmpfs`, damit kein anonymes Volume entsteht.
       - **Kein Auslagern:** Für den Container gilt `memswap_limit` = `mem_limit` (kein Swap).
       - **Rechte:** nicht-privilegierter Benutzer, `umask 077`, Verzeichnisse 0700, Dateien 0600, Wurzeldateisystem schreibgeschützt.
       - **Erreichbarkeit:** nur Unix-Socket (`listen_addresses = ''`), kein TCP.
       - **Ausgaben:** Protokollierung der Instanz ohne Anweisungen und Zeileninhalte (wie F14 Nr. 7). Fehlertexte von `pg_restore` können Zeilen enthalten und werden **nicht** weitergegeben: Gemeldet werden nur Ergebniscode, betroffenes Objekt und Zählwerte. Speicherabbilder sind abgeschaltet.
       - **Aufräumen:** Eine Abschlussroutine stoppt die Instanz und löscht alles bei Erfolg, Fehler und Abbruchsignal. Vor jeder Probe und beim Containerstart werden Reste entfernt. Bei hartem Abbruch oder Neustart verschwindet `tmpfs` mit dem Container. Ein Überschreiben ist im Arbeitsspeicher nicht erforderlich.
       - **Platzmangel:** Reicht `tmpfs` nicht, schlägt die Probe mit Warnung fehl. Es gibt **keinen** Rückfall auf die Festplatte. Die Sicherung selbst läuft dann wie üblich ohne Klartextdatei.
       - **Restrisiko:** Root auf dem Host kann den Arbeitsspeicher lesen; er hat ohnehin Zugriff auf die Datenbank.
    3. **Manuell vierteljährlich (ohne den ursprünglichen Server):** vollständige Wiederherstellung nach obigem Ablauf auf dem Wiederherstellungsrechner, aus dem externen Ziel und mit dem offline verwahrten Schlüssel. Ergebnis, Dauer und Abweichungen werden protokolliert (ohne personenbezogene Daten). Zusätzlich Pflicht: als Abnahmekriterium von Phase 7 (mit erfundenen Daten), vor dem Start von Phase 8 und nach jeder Änderung am Sicherungsverfahren.
  - **Voraussetzungen für Rückspielproben:**
    - Die Probe-Umgebung ist vom Produktivbetrieb getrennt: kein Zugriff auf Produktionsdatenbank und Produktionsnetze, keine ausgehenden Benachrichtigungen, kein VPN-Endpunkt für Geräte.
    - Sie wird nach der Probe vollständig gelöscht.
    - Bei echten Daten (ab Phase 8) nur auf einem Rechner unter der Kontrolle des Verantwortlichen, mit verschlüsseltem Datenträger, und protokollierter Löschung.
    - Der private Schlüssel wird nach der Probe aus dem Arbeitsspeicher und von temporären Datenträgern entfernt.
  - **Überwachung:**
    - Warnung, wenn eine Sicherung, Ablage oder Probe fehlschlägt oder die jüngste geprüfte externe Sicherung älter als 14 Stunden ist (ein ausgefallener Lauf fällt so auf, bevor die 24-Stunden-Grenze verletzt ist).
    - Die Altersprüfung läuft **zusätzlich außerhalb des Servers** (Prüfung der jüngsten gültigen Sicherung im Ziel, also mit SHA-256-Datei, mit einem reinen Lesezugang oder Alarmierung des Anbieters). Fällt der Server ganz aus, bleibt die Warnung sonst aus.
  - **Datenbankrolle:** `dienstplan_backup` hat nur Leserechte, und zwar auf **alle** Tabellen und Sequenzen (auch künftige, über Vorgaberechte). Fehlt ein Recht, schlägt die Sicherung fehl und warnt.
- **Begründung:** Planungsdaten ändern sich überwiegend tagsüber. Ein Tag Verlust lässt sich aus Exporten (F16) und Erinnerung nachtragen. Asymmetrische Verschlüsselung trennt Sicherung und Lesbarkeit. Erst eine Unveränderbarkeit, die das Ziel selbst durchsetzt, schützt gegen einen vollständig kompromittierten Server. Ein Recht, das nur der Server-Zugang nicht hat, schützt dagegen nicht gegen eine Kompromittierung des Kontos. Die Prüfstufen trennen das, was ohne Schlüssel automatisierbar ist, von dem, was nur mit dem offline verwahrten Schlüssel geprüft werden kann.
- **Verworfen:**
  - Fortlaufende WAL-Archivierung (aufwendiger, für die Datenmenge unverhältnismäßig).
  - Symmetrische Passphrase auf dem Server (sie läge neben den Daten).
  - Sicherung nur auf dem Server oder auf einem Volume bzw. Datenträger desselben Servers oder Kontos.
  - Sperre im Governance-Modus (vom Kontoinhaber aufhebbar).
  - Pull-Verfahren mit Zugang des Sicherungsrechners zum Server (eröffnet einen Weg vom Ziel zum Server).
  - Zweiter „Prüfschlüssel“ für automatische Proben mit Entschlüsselung: Er wäre ein dauerhaft online liegender Schlüssel zu allen Sicherungen.
- **Auswirkungen:** Ein Sicherungscontainer gehört zum Compose-Projekt, im internen Netz und im Netz `dienstplan-backup-egress` (F10, F11). Die Wiederherstellung ist ein Abnahmekriterium von Phase 7 und eine Voraussetzung für Phase 8.
- **Technik:** `pg_dump -Fc`, `age -r <public key>`, Upload über die S3-kompatible API mit einem Zugang nur zum Ablegen und Lesen eigener Objekte. Eigene Buckets für täglich, wöchentlich, monatlich, Schlüsselpaket, Deployment-Stände, Löschjournal und Anker. Der Sicherungscontainer baut auf dem PostgreSQL-17-Abbild auf und enthält `age`, den Upload-Client und das Prüfwerkzeug für v1/v2. Prüfskript und Runbook kommen im Repository dazu (Phase 7).
- **Tests (Phase 7):**
  - Vollständige Wiederherstellung ohne den ursprünglichen Server: identische Zeilenzahlen, v1/v2-Prüfsummen und gültige Siegel, Anmeldung mit TOTP funktioniert.
  - Monatliche Probe: Während und nach der Probe findet sich kein Klartext auf einem Datenträger (kein Volume, keine Containerschicht); nach erzwungenem Abbruch bleiben keine Reste; ein provozierter Rückspielfehler gibt keine Zeileninhalte aus.
  - Mit dem Server-Zugang schlagen fehl: Löschen eines Objekts, Löschen einer Version, Überschreiben ohne neue Version, Verkürzen der Sperrfrist und Ändern der Lebenszyklusregel.
  - Eine Warnung bei ausgefallener Sicherung wird ausgelöst, auch bei abgeschaltetem Server (Prüfung außerhalb).
- **Risiken:**
  - Verlust des privaten Schlüssels macht alle Sicherungen unlesbar. Deshalb zwei Verwahrorte und eine Vertretung.
  - Ein Angreifer mit Server-Zugang kann Speicherkosten durch viele Ablagen erhöhen. Abhilfe: Kostenwarnung beim Anbieter.
  - Die Wiederherstellung hängt von der Verfügbarkeit des Ziel-Anbieters ab. Das ist akzeptiert, weil der Server-Anbieter davon unabhängig ist.
- **Blockierter Teil:** **Anbieter und Konto des Ziels** (mit bestätigter Objektsperre im Compliance-Modus), **Zugangsdaten** für Ablage, Lesen und Verwaltung, **verwahrende Person und Vertretung** mit den zwei Verwahrorten, der **Wiederherstellungsrechner** für die manuellen Proben, das **Warnziel** (Empfänger und Kanal; ein Mailversand ist nicht eingerichtet, F13) und das **System für die Altersprüfung außerhalb des Servers** (Abschnitt F, Blockade 5). Alles ist für Phase 7 nötig. Die Auftragsverarbeitung mit dem Anbieter des Ziels gehört zu Blockade 3.

### B.3 Rollen und Berechtigungen (B1–B16)

Quelle der Fragen: [role-permission-matrix.md](role-permission-matrix.md) Abschnitt 10. Wo nichts anderes steht, gilt die Matrix in ihren Abschnitten 2–9 als **entschieden**. Die Kennzeichnung „NEU – ENTSCHEIDUNG ERFORDERLICH“ ist durch die folgenden Entscheidungen erledigt.

#### B1 – OL pflegt Schichten und Positionen

- **Frage:** Pflegt der OL Schichtdefinitionen und Positionen?
- **Entscheidung:** **Ja**, SA und OL des Objekts. Der DV liest nur (F7).
- **Begründung:** Der Katalog gehört zum Objekt. Die Objektleitung verantwortet ihn.
- **Verworfen:** Nur SA (Engpass, Objektwissen fehlt), auch DV (F7).
- **Auswirkungen:** Katalogänderungen lassen nur Entwürfe **desselben** Objekts veralten (behebt P2).
- **Technik:** Befugnis `catalog.manage` = SA, OL. `mark_open_drafts_stale` erhält den Filter `site_id`.
- **Tests:** Eine Katalogänderung in A lässt Entwürfe in B nicht veralten. Ändert der DV etwas, wird das verweigert.
- **Risiken:** keine.

#### B2 – Einsatzberechtigungen und Automatik-Ausschluss

- **Frage:** Verwaltet der OL Einsatzberechtigungen und den Automatik-Ausschluss? Darf der DV den Ausschluss ändern?
- **Entscheidung:** Einsatzberechtigungen verwalten SA, OL und DV (für den DV ist das Vorgabe). Den Automatik-Ausschluss ändern **nur SA und OL**. Der DV darf ihn **nicht** ändern, sieht ihn aber samt Grund (B6). Niemand ändert eigene Berechtigungen (B12).
- **Begründung:** Der Ausschluss nimmt eine Person ganz aus der Automatik. Das ist eine Personalentscheidung, keine Planungseinstellung. Die eigene Befugnis `employee.autoexclude` trennt das sauber von der allgemeinen Mitarbeiterbearbeitung (K1).
- **Verworfen:** Ausschluss durch den DV (Matrix K1).
- **Auswirkungen:** Der Ausschluss liegt an der Zuordnung, also je Objekt (Vorschlag der Datenbankbeschreibung, hiermit entschieden). Eine Änderung lässt Entwürfe des Objekts veralten (D6, Regel 3).
- **Technik:** Befugnisse `permission.manage` = SA, OL, DV und `employee.autoexclude` = SA, OL.
- **Tests:** Der DV setzt einen Ausschluss: verweigert. Der DV ändert eine Berechtigung: erlaubt. Die eigene Berechtigung ändern: verweigert.
- **Risiken:** keine.

#### B3 – Anträge und Wünsche

- **Frage:** Bearbeitet und entscheidet der OL Anträge? Darf der MA offene Anträge ändern? Gibt es eine Erfassung für Personen ohne Konto?
- **Entscheidung:** **Alles ja.**
  - SA, OL und DV bearbeiten und entscheiden Anträge und Wünsche. Für Urlaub gilt das nur im Stammobjekt (F2), nie in eigener Sache (B12).
  - MA ändern und ziehen **eigene offene** Anträge und Wünsche zurück (Status `eingereicht` bzw. `beantragt`). Entschiedene Anträge und Wünsche ändern sie nicht.
  - SA, OL und DV erfassen für Personen ohne Konto. `submitted_by` ist dann die erfassende Person.
  - Urlaubseinträge werden storniert, nicht gelöscht.
- **Begründung:** Personen ohne Konto müssen gleich behandelt werden. Was entschieden ist, bleibt nachvollziehbar.
- **Verworfen:** Nur DV entscheidet (der OL würde von seinem eigenen Objekt ausgeschlossen), MA ändert auch entschiedene Anträge.
- **Auswirkungen:** Endpunkte `/me/vacation-requests` und `/me/wishes` für MA.
- **Technik:** Statusübergänge als CK bzw. in der Anwendung. Versionsprüfung (409) bei gleichzeitiger Entscheidung und Änderung.
- **Tests:** MA ändert einen entschiedenen Antrag: verweigert. Erfassung für eine Person ohne Konto: erlaubt, Erfasser protokolliert. Gleichzeitig entscheiden und zurückziehen: genau einer gewinnt.
- **Risiken:** keine.

#### B4 – Entwürfe erzeugen, löschen, übernehmen

- **Frage:** Erzeugt, löscht und übernimmt der OL Entwürfe? Darf der DV Entwürfe löschen?
- **Entscheidung:** **Ja.** SA, OL und DV erzeugen, bearbeiten, verwerfen, löschen und übernehmen Entwürfe. Der DV löscht und verwirft ebenfalls. Produktive Einträge löschen SA, OL und DV nur in Monaten ohne gültige Freigabe. Für den DV gilt zusätzlich die zeitliche Sperre aus B11.
- **Begründung:** Planen schließt das Verwerfen ein. Die Freigabe ist die eigentliche Schutzgrenze.
- **Verworfen:** Löschen nur durch OL (Entwürfe würden sich beim DV stauen).
- **Auswirkungen:** Übernommene Entwürfe sind nicht löschbar (Status `Übernommen` bleibt als Nachweis).
- **Technik:** Befugnisse `draft.manage`, `draft.apply` = SA, OL, DV. Das Löschen eines Entwurfs mit Status `Übernommen` wird abgewiesen.
- **Tests:** Je Rolle ein Fall erlaubt bzw. verboten. Übernommener Entwurf löschen: verweigert.
- **Risiken:** keine.

#### B5 – Krankmeldungen

- **Frage:** Wer erfasst Krankmeldungen?
- **Entscheidung:** **SA, OL und DV** des Objekts, ohne Freitext (F14), mit dem bestehenden Bestätigungsmuster für Konflikte ([concurrency-design.md](concurrency-design.md) 3). MA erfassen keine Krankmeldung über die Anwendung, sehen aber ihre eigenen.
- **Begründung:** Krankmeldungen gehen in der Praxis bei der Planung ein und müssen den Plan sofort ändern können. Eine Selbsterfassung durch MA ersetzt nicht die Meldung an den Arbeitgeber und würde ungeprüfte Planänderungen auslösen.
- **Verworfen:** Nur OL (Verzögerung), Selbsterfassung durch MA.
- **Auswirkungen:** Befugnis `sickness.record` = SA, OL, DV. TOTP-Pflicht für den DV (F13).
- **Verhalten im Server** (Abschlussprüfung, Ä12 und Ä15):
  - Wie heute gilt „alles oder nichts“ mit Konfliktbestätigung; genehmigter Urlaub blockiert. Liegt ein Tag des Zeitraums außerhalb der Gültigkeit im erfassenden Objekt, wird abgewiesen.
  - Wird ein Eintrag ersetzt, wird seine Notiz geleert (F14 Nr. 4).
  - **Tage, an denen die Person in einem anderen Objekt eingetragen ist,** kann das erfassende Objekt nicht ändern (F4). Sie bleiben unverändert und werden in der Antwort als „anderweitig eingeplant“ genannt (ohne Objektnamen); die eigenen Tage werden geschrieben. Der Server legt je Tag einen **Abwesenheitshinweis** an (`absence_notices`: Person, betroffenes Objekt, Datum; keine Art, kein Text). Das betroffene Objekt sieht „Verfügbarkeit an diesem Tag prüfen“ (B.5 KA7, Ä23); SA und OL sehen den vollständigen Hinweis, der DV den neutralen Text mit Name und Tag, MA nichts (Ä31). Solange dort an diesem Tag ein Arbeitsdienst mit offenem Hinweis steht, ist die Freigabe blockiert (`ABSENCE_NOTICE_OPEN`). Der Hinweis wird **ausschließlich** durch eine ausdrückliche Bestätigung erledigt (R1, R2 unten).
  - **Freigegebener Monat im erfassenden Objekt:** Es bleibt die Änderungssperre (F8). Der DV bittet den OL, die Freigabe zurückzuziehen, die Meldung zu erfassen und neu freizugeben.
  - **Hinweis für einen freigegebenen Monat des betroffenen Objekts:** Der Hinweis wird trotzdem angelegt, und die Planenden dieses Objekts sehen ihn. Die vorhandene Freigabe bleibt **unverändert gültig**, bis SA oder OL sie ausdrücklich nach F8 zurückziehen. Es gibt **keine** automatische Rücknahme und keine Änderung an Freigabeinhalt oder Einträgen. Einträge werden erst nach der Rücknahme bearbeitet; die neue Freigabe unterliegt der Blockade.
  - **Blockade bei der Freigabe:** Die Freigabe liest die offenen Hinweise ihres Objekts und Monats in derselben SERIALIZABLE-Transaktion. Ein offener Hinweis an einem Tag mit Arbeitsdienst ist ein blockierender Fehler (`ABSENCE_NOTICE_OPEN`), keine bestätigbare Warnung. Die Krankmeldung sperrt beim Anlegen eines Hinweises auch die Monatszeile des betroffenen Objekts (D6 Regel 5), sodass Meldung und Freigabe nicht aneinander vorbeilaufen. Bei Einträgen ohne Arbeitsdienst („Frei“, „Urlaub“) blockiert der Hinweis nicht.
  - **R1 – Berechtigung zur Bestätigung** (entschieden vom Projektverantwortlichen):
    - Nur SA und OL des betroffenen Objekts dürfen einen Abwesenheitshinweis ausdrücklich bestätigen.
    - Der DV darf nicht bestätigen.
    - Bestätigung in eigener Sache ist ausnahmslos verboten (B12), auch für den SA.
    - Die Prüfung erfolgt serverseitig anhand der Rolle, des betroffenen Objekts und der eigenen Person.
    - Jede Bestätigung wird nach B9 und F14 nachvollziehbar protokolliert.
  - **R2 – Erledigung** (entschieden vom Projektverantwortlichen):
    - Ein Hinweis wird ausschließlich durch eine ausdrückliche Bestätigung nach R1 erledigt.
    - Änderung, Austausch, Verschiebung oder Löschung eines Arbeitsdienstes erledigt den Hinweis **nicht**.
    - Solange an dem betreffenden Tag kein Arbeitsdienst vorhanden ist, blockiert der offene Hinweis die Freigabe nicht.
    - Wird später an diesem Tag wieder ein Arbeitsdienst angelegt, blockiert der weiterhin offene Hinweis die Freigabe erneut.
    - Der Hinweis bleibt bis zur ausdrücklichen Bestätigung offen und nachvollziehbar gespeichert.
    - Die Bestätigung hebt die Blockade auf, ohne den Eintrag oder die Freigabe selbst zu verändern.
  - **Protokoll:** Handelnde, Rolle, Zeitpunkt, Objekt, Person und Tag, ohne Abwesenheitsart und ohne Freitext. Beim Anlage-Eintrag sieht nur der SA die handelnde Person (B.5 KA7). Es gelten B9 ohne Erweiterung (SA alle, OL das eigene Objekt; Hinweise gehören nicht zu den dort genannten Protokollgegenständen des DV) und F14 Nr. 13, auch für die Löschfristen.
  - **Wirkung der Bestätigung:** Sie vermerkt am Hinweis „bestätigt am/von“ und schreibt den Protokolleintrag, sonst nichts: kein Dienst, keine Freigabe, keine Freigabeposition und kein Entwurfsstand wird geändert, und es wird nichts automatisch freigegeben. Ein bestätigter Hinweis sperrt nicht mehr. Eine wiederholte Bestätigung ändert nichts. In einem freigegebenen Monat bleibt der Hinweis bis zur Rücknahme offen.
  - **Speicherung:** Der Hinweis hängt an Person, betroffenem Objekt und Tag, **nicht** an einem Dienst. Änderungen und Löschungen von Diensten berühren ihn deshalb nicht. Je Person, Objekt und Tag gibt es höchstens einen offenen Hinweis. Eine Krankmeldung nach einer Bestätigung legt für den Tag wieder einen offenen Hinweis an. Die Anwendungsrolle löscht keine Hinweise.
  - **Gleichzeitigkeit:** Die Bestätigung sperrt wie Dienständerung, Krankmeldung und Freigabe die Monatszeile des betroffenen Objekts (D6 Regel 5).
- **Technik:** wie heute `record_sickness`, im Server mit Objektfilter und Versionsprüfung.
- **Tests:** MA ruft den Endpunkt auf: 404. Der DV erfasst: erlaubt. Mit Notiz: abgewiesen. Person in B eingetragen, Meldung in A: B unverändert, Hinweis ohne Art sichtbar, Freigabe in B mit Arbeitsdienst blockiert. Bestätigung durch SA bzw. OL von B: Freigabe danach möglich, Dienst und bisherige Freigaben unverändert. DV, OL eines anderen Objekts und Bestätigung in eigener Sache: abgewiesen. Dienst ändern, tauschen, verschieben oder löschen: Hinweis bleibt offen. Löschen, Freigabe (gelingt), Rücknahme, neuer Arbeitsdienst am Tag: Freigabe wieder blockiert. Gleichzeitig bestätigen und freigeben: kein Zwischenstand.
- **Risiken:** Ist nur der DV erreichbar und der Monat freigegeben, verzögert sich die Erfassung. Die Information muss dann organisatorisch weitergegeben werden. Ist die einzige OL-Person selbst betroffen, bestätigt ein SA. Der Hinweis wirkt nur im betroffenen Objekt und erst bei der Freigabe: Generator und Entwurfsübernahme berücksichtigen ihn nicht, und wird der Dienst dort gelöscht, ist die Person an dem Tag für ein drittes Objekt ohne Hinweis planbar.

#### B6 – Welche Mitarbeiterdaten sieht der DV?

- **Frage:** Welche Mitarbeiterdaten sieht der DV (wie Matrix Abschnitt 4, oder ohne Vertragsangaben und Notiz)?
- **Entscheidung:** **Wie Matrix Abschnitt 4:** Name, Personalnummer, E-Mail, Telefon, Vertragsart, Arbeitstage, interne Notiz, Ausschlussgrund, Urlaub und Krankheit der für sein Objekt **sichtbaren** Mitarbeiter. (Ausnahme: Name und Tag in der Liste der Abwesenheitshinweise, auch für den DV; B.5 KA7. SA und OL sehen den vollständigen Hinweis, der DV nur den neutralen Text mit Name und Tag, MA keinen Hinweis; Ä31.) Sichtbar ist, wer dort einen nicht stornierten Zeitraum hat, dessen `valid_to` leer ist oder frühestens am ersten Tag des Vormonats liegt; für den OL des Stammobjekts außerdem jede Person mit diesem Stammobjekt (Präzisierung der Abschlussprüfung). Ältere Pläne bleiben nach B11 mit Namen lesbar, ohne Stammdaten. Daten gemeinsamer Mitarbeiter aus anderen Objekten sieht er nur nach Spalte „Anderes Objekt“.
- **Begründung:** Vertragsart und Arbeitstage bestimmen Soll und Zielbereiche, und die Notiz enthält Planungshinweise. Ohne sie kann der DV nicht planen. Gesundheitsangaben in Notizen sind ausgeschlossen (F14).
- **Verworfen:** DV ohne Vertragsangaben und Notiz: Die Planung wäre nicht nachvollziehbar, und die Prüfberichte enthalten diese Größen ohnehin.
- **Auswirkungen:** Befugnis `employee.read` = SA, OL, DV.
- **Technik:** Antworttyp „Mitarbeiter (Planung)“. Der Antworttyp „Mitarbeiter (anderes Objekt)“ enthält nur Name, Personalnummer und Kontakt.
- **Tests:** Der DV sieht im Fremdobjekt keine Vertragsart. MA erreichen diese Antwort nie.
- **Risiken:** keine.

#### B7 – Kontenverwaltung des OL begrenzen

- **Frage:** Soll die Kontenverwaltung des OL begrenzt werden?
- **Entscheidung:** **Ja.** Der OL legt Mitarbeiterkonten an, deaktiviert sie und setzt Passwörter zurück, **nur** für Konten, deren Mitarbeiter **sein Objekt als Stammobjekt** hat und die **in keinem Objekt eine OL- oder DV-Rolle** haben und kein SA sind. Rollen vergibt nur der SA (Vorgabe). Das Zurücksetzen von TOTP für Leitungskonten ist dem SA vorbehalten (F13).
- **Begründung:** Ohne Begrenzung könnte ein OL über das Zurücksetzen eines Passworts Zugang zu einem anderen Objekt oder zu Leitungsrechten erlangen.
- **Verworfen:** Unbegrenzte Kontenverwaltung durch den OL, gar keine Kontenverwaltung durch den OL (Vorgabe erlaubt sie).
- **Auswirkungen:** Leitungskonten verwaltet nur der SA.
- **Technik:** Die Prüfung erfolgt serverseitig über Stammobjekt und Rollen des Zielkontos in einer Abfrage.
- **Tests:** Der OL setzt das Passwort eines DV zurück: verweigert. Ebenso bei einem MA mit anderem Stammobjekt. Bei einem eigenen MA: erlaubt.
- **Risiken:** keine.

#### B8 – Eigene Daten der Mitarbeiter

- **Frage:** Was sieht und ändert ein MA an seinen eigenen Daten?
- **Entscheidung:**
  - **Sehen:** Name, Personalnummer, E-Mail, Telefon, Vertragsart, Arbeitstage, Urlaubsanspruch und -einträge, eigene Krankmeldungen, eigene Einsatzberechtigungen und eigene freigegebene Dienste (F6).
  - **Ändern:** nur E-Mail und Telefon, dazu Passwort und TOTP.
  - **Nicht in der Oberfläche:** interne Notiz und Ausschlussgrund. Beide werden bei einer Auskunftsanfrage vollständig mitgeteilt (G13).
- **Begründung:** Kontaktdaten kennt die Person selbst am besten. Die Notiz ist ein Arbeitsmittel der Planung. Das Auskunftsrecht bleibt über den Auskunftsweg gewahrt.
- **Verworfen:** Notiz sichtbar (Arbeitsnotizen würden vermieden oder in Nebenkanäle verlagert), MA ändert Name oder Personalnummer (Stammdaten gehören dem Stammobjekt).
- **Auswirkungen:** Die Auskunft wird als **Export „Auskunft“ durch den SA** umgesetzt (alle Daten einer Person als JSON und PDF).
- **Technik:** `GET/PATCH /api/v1/me/profile`. Der PATCH akzeptiert nur `email` und `phone`.
- **Tests:** Ein PATCH mit `note` wird ignoriert bzw. abgewiesen. Die Notiz erscheint in keiner `/me`-Antwort. Der Auskunftsexport enthält sie.
- **Risiken:** keine.

#### B9 – Protokolle

- **Frage:** Wer sieht welche Protokolle?
- **Entscheidung:**
  - **SA:** alle Protokolle.
  - **OL:** Änderungsprotokoll seines Objekts, außer Konten- und Sicherheitsereignissen.
  - **DV:** Änderungsprotokoll der Planungsgegenstände seines Objekts (Dienste, Entwürfe, Freigaben, Wünsche, Urlaub der Stamm-MA).
  - **MA:** eigene Anmelde- und Sicherheitsereignisse sowie eigene Sitzungen.
  - **Alle Rollen:** eigenes Passwort und eigene Sitzungen verwalten.
- **Begründung:** Wer handelt, muss Änderungen nachvollziehen können. Sicherheitsereignisse anderer Personen sind dagegen sensibel.
- **Verworfen:** OL sieht Sicherheitsereignisse seines Objekts (könnte Anmeldeverhalten überwachen).
- **Auswirkungen:** Befugnisse `audit.read.all` (SA), `audit.read.site` (OL), `audit.read.schedule` (DV), `/me/security-events`.
- **Ergänzung (B.5 KA7):** Den Auslöser eines Abwesenheitshinweises sieht im Protokoll ausschließlich der SA: Beim Anlage-Eintrag werden handelnde Person, Rolle, Anfrage-ID und IP nur ihm angezeigt. Das betroffene Objekt erhält keine Angabe zum Auslöser. Der DV sieht keine Protokolleinträge zu Hinweisen (Ä31).
- **Technik:** Filter über `audit_log.site_id` und `entity_type`. Die Inhalte `before`/`after` werden nach Antworttyp gekürzt (z. B. keine Notiz im DV-Protokoll anderer Objekte).
- **Tests:** Der OL sieht kein Protokoll von B. Der DV sieht keine Kontenänderungen. MA sehen nur eigene Ereignisse.
- **Risiken:** Protokolleinträge zu Krankeinträgen sind Gesundheitsdaten (F14 Nr. 6, ergänzt durch Ä3). Die Zugriffsregeln oben gelten deshalb ohne Ausnahme. Die Löschung nach Fristablauf folgt den Löschfristen aus Blockade 3.

#### B10 – Export

- **Frage:** Wer darf exportieren?
- **Entscheidung:** **SA, OL und DV** exportieren Monatspläne ihres Objekts (Excel, PDF). Die Ausgabeform ist standardmäßig **„Aushang“**: „Urlaub“ und „Krank“ erscheinen als „abwesend“. Die Ausgabeform **„Intern“** mit Abwesenheitsart ist gekennzeichnet und wird gesondert protokolliert (F14 Nr. 8, ergänzt durch Ä3). **MA** exportieren nur ihre **eigenen freigegebenen** Dienste (PDF), mit eigener Abwesenheitsart. Erzeugt wird **serverseitig aus Datenbankdaten**. Eine Tabellenbeschreibung des Clients wird nicht angenommen (security-concept 6). Zellen sind nie Formeln.
- **Begründung:** Planende brauchen Aushänge (F16). Für MA genügt die eigene Übersicht.
- **Verworfen:** MA exportieren den Gesamtplan (Vorgabe: keine fremden Daten).
- **Auswirkungen:** Befugnis `export` = SA, OL, DV sowie `/me/schedule/export`.
- **Technik:** Rate Limiting je Konto. Der Dateiname wird serverseitig bestimmt.
- **Tests:** MA-Export enthält nur eigene Zeilen. Eine Formelzeichenkette landet als Text. Fremdobjekt: 404. „Aushang“ unterscheidet nicht zwischen „Urlaub“ und „Krank“. „Intern“ erzeugt einen Protokolleintrag mit Ausgabeform.
- **Risiken:** Exporte verlassen das System. Abhilfe ist die Protokollierung jedes Exports.

#### B11 – Alte Pläne

- **Frage:** Wer sieht alte Pläne, und gibt es eine zeitliche Änderungssperre?
- **Entscheidung:**
  - **Lesen:**
    - SA, OL und DV lesen alle früheren Pläne und die Freigabehistorie **ihres Objekts**, auch für Personen mit beendeter Zuordnung.
    - MA lesen ihre eigenen früheren **freigegebenen** Dienste aus allen Objekten, solange ihr Konto besteht, auch nach Ende der Zuordnung.
  - **Ändern:**
    - Ein freigegebener Monat ist nur nach Rücknahme änderbar (F8).
    - **Zeitliche Sperre ohne Freigabe:** Der DV darf Einträge nur in Monaten ändern, die **nicht vor dem Vormonat** des aktuellen Kalendermonats liegen. SA und OL dürfen ältere, nicht freigegebene Monate ändern, aber nur mit **Pflichtbegründung**. Die Änderung wird als „rückwirkend“ protokolliert.
  - **Aufbewahrungsdauer:** gebunden an die Löschfristen aus F14 (blockiert). Bis dahin wird nichts gelöscht. Nach Fristablauf archivierte Monate sind gesperrt (B.5 KA6).
  - **Wiederöffnung** (Eigentümerentscheidung, Ä28): SA und OL des Objekts dürfen einen archivierten Monat kontrolliert wieder öffnen. Eine Begründung ist Pflicht; verantwortliche Person, Zeitpunkt und Grund werden protokolliert. Nach der Korrektur ist eine neue Freigabe erforderlich, und die bisherige Freigabehistorie bleibt erhalten. Ablauf und Grenzen: B.5 KA13.
- **Begründung:** Rückwirkende Änderungen an abgerechneten Monaten sind heikel. Eine Sperre für den DV und eine Begründungspflicht für die Leitung schützen ohne starres Verbot. Der Vormonat bleibt für Nachträge offen (Krankmeldungen am Monatsende).
- **Verworfen:** Keine Sperre (heutiger Stand), harte Sperre für alle (Korrekturen wären unmöglich).
- **Auswirkungen:** Neue Prüfung in jeder Dienständerung und Krankmeldung.
- **Technik:** Die Prüfung läuft unter der Monatszeilensperre. Der Vergleich nutzt das aktuelle Datum in der Zeitzone des Objekts. Das Feld `reason` ist Pflicht für SA und OL bei älteren Monaten.
- **Tests:** Der DV ändert einen Eintrag vom Vorvormonat: verweigert. Der OL ändert ihn ohne Grund: abgewiesen, mit Grund: erlaubt und protokolliert. MA sehen eigene alte Freigaben nach dem Zuordnungsende.
- **Risiken:** keine.

#### B12 – Entscheidungen in eigener Sache

- **Frage:** Welche Handlungen in eigener Sache sind erlaubt?
- **Entscheidung:**
  - **Verboten** und serverseitig geprüft:
    - über den eigenen Urlaub, Wunsch oder Antrag entscheiden, einschließlich eigene Urlaubseinträge anlegen, ändern oder stornieren und für sich selbst „Fest“ setzen
    - einen Abwesenheitshinweis zur eigenen Person bestätigen (B5, R1)
    - eigene Rollen, Einsatzberechtigungen, Ausschluss, Vertragsangaben, Urlaubsanspruch, Zuordnungen oder Stammobjekt ändern
  - **Erlaubt und protokolliert** (Kennzeichen „eigene Sache“ im Änderungsprotokoll):
    - sich selbst einplanen
    - als OL einen Plan freigeben, der eigene Dienste enthält
  - Das gilt auch für den SA. Fehlt eine andere berechtigte Person, entscheidet ein anderer SA.
- **Begründung:** Interessenkonflikte bei Genehmigungen sind zu vermeiden. Die Selbsteinplanung ist in kleinen Teams unvermeidbar und wird durch die Protokollierung nachvollziehbar.
- **Verworfen:** Selbstgenehmigung mit Protokoll (zu schwach), Verbot der Selbsteinplanung (Betrieb unmöglich).
- **Auswirkungen:** Die Rechteprüfung vergleicht `users.employee_id` mit dem Gegenstand.
- **Technik:** Eine zentrale Funktion `is_own_matter(session, subject)`. Der Fehlercode `OWN_MATTER_FORBIDDEN`.
- **Tests:** Je verbotener Handlung ein Fall pro Rolle. Selbsteinplanung erzeugt ein Protokoll mit Kennzeichen.
- **Risiken:** In einem Objekt mit nur einer Leitungsperson braucht deren Urlaub einen SA.

#### B13 – Volle Bearbeitungsrechte des SA

- **Frage:** Hat der SA volle Bearbeitungsrechte?
- **Entscheidung:**
  - **Ja**, volle Lese- und Bearbeitungsrechte in allen Objekten, jeweils protokolliert mit der Rolle „SA“.
  - Es gibt **immer mindestens einen aktiven SA**: Deaktivieren oder Herabstufen des letzten SA wird abgewiesen.
  - **Niemand gibt sich selbst höhere Rechte**. Eine SA-Ernennung erfolgt durch einen anderen SA oder den Kommandozeilenbefehl.
  - B12 gilt auch für den SA.
- **Begründung:** „Systemweiter Zugriff“ ist Vorgabe. Ohne Bearbeitungsrecht ließen sich Fehler und Vertretungen nicht lösen.
- **Verworfen:** SA nur lesend (Vertretung unmöglich).
- **Auswirkungen:** Matrix Abschnitt 1, Auslegung für SA: entschieden.
- **Technik:** Prüfung in derselben Transaktion (D6 Regel 5): Die Zeilen aller aktiven SA werden mit `SELECT id … FOR UPDATE` gesperrt, danach wird gezählt. (`count(*) … FOR UPDATE` ist in PostgreSQL nicht zulässig; korrigiert in der Abschlussprüfung.) Die Prüfung greift bei **jedem** Weg, der einen SA unwirksam macht: Rollenentzug, Kontosperre und Deaktivieren des Mitarbeiters.
- **Tests:** Letzten SA deaktivieren: abgewiesen. Sich selbst zum SA machen: abgewiesen. Gleichzeitiges Deaktivieren zweier SA: einer scheitert.
- **Risiken:** keine.

#### B14 – Systemeinstellungen und Standortdaten

- **Frage:** Systemeinstellungen nur durch den SA? Standortdaten durch den OL?
- **Entscheidung:** **Ja.**
  - Systemeinstellungen und unternehmensweite Sondertage pflegt nur der SA.
  - Bundesland, Adresse und Zeitzone des Objekts ändern SA und OL. Name, Kürzel und Status des Objekts ändert nur der SA.
  - Unternehmensweite Sondertage sehen SA, OL und DV.
- **Begründung:** Systemweites betrifft alle Objekte. Standortdaten kennt die Objektleitung.
- **Verworfen:** OL ändert Objektname bzw. Kürzel (diese sind Kennungen im Gesamtsystem).
- **Auswirkungen:** Eine Änderung des Bundeslands ändert die Feiertage und lässt offene Entwürfe **dieses** Objekts veralten.
- **Technik:** Befugnisse `system.settings` (SA), `site.profile` (SA, OL), `site.admin` (SA).
- **Tests:** Der OL ändert das Bundesland: erlaubt, Entwürfe von A veralten, B bleibt. Der OL ändert den Namen: verweigert.
- **Risiken:** keine.

#### B15 – Vertragsangaben und Urlaubsanspruch

- **Frage:** Ändert der OL Vertragsangaben und Urlaubsanspruch?
- **Entscheidung:** **Ja, SA und OL des Stammobjekts** (F2). Der DV darf das nicht. In eigener Sache ist es verboten (B12).
- **Begründung:** Vertragsdaten sind Personalangelegenheit der Leitung des Stammobjekts.
- **Verworfen:** DV ändert sie, OL jedes zugeordneten Objekts.
- **Auswirkungen:** Befugnis `contract.manage` = SA, OL (Stammobjekt).
- **Technik:** Prüfung des Stammobjekts wie F2.
- **Tests:** Der OL eines Nicht-Stammobjekts: verweigert. DV: verweigert.
- **Risiken:** keine.

#### B16 – Deaktivieren gegenüber Beenden der Zuordnung

- **Frage:** Wer deaktiviert global, und wer beendet Zuordnungen?
- **Entscheidung:**
  - **Global deaktivieren** (wirkt in allen Objekten, beendet keine Zuordnung, D2): SA oder OL des **Stammobjekts**.
  - **Eine Zuordnung befristen oder beenden:** SA oder OL **dieses** Objekts. Ein Zeitraum der **Stammzuordnung** darf nur beendet oder befristet werden, wenn keine andere Zuordnung der Person an einem Tag **nach** dem neuen Ende gültig ist. Sonst muss der SA zuerst das Stammobjekt umsetzen (G8; auf Gültigkeitstage umgestellt, Ä9).
  - Befristen und Beenden folgen D1 Nr. 5 (Abschluss nur bei einem Ende bis heute; Ä6). Es gelten die Schutzregeln aus D6 Regel 4, und die offenen Entwürfe des Objekts veralten (D6 Regel 3). Früher geleistete Dienste bleiben gültig.
  - **Stamm-Invariante** (Ä9): Das Stammobjekt ändert nur der SA. Ein neues Stammobjekt braucht einen heute oder künftig gültigen Zeitraum. Wird eine Nicht-Stammzuordnung angelegt oder verlängert, während die Stammzuordnung weder heute noch künftig gültig ist, wird das Stammobjekt in derselben Transaktion umgesetzt. Dabei wird zuerst das alte Kennzeichen gelöscht, dann das neue gesetzt.
  - Ein Mitarbeiterkonto wird beim Deaktivieren ebenfalls gesperrt. Die Sitzungen enden sofort. **Ausnahme** (Ä10): Hat die Person eine OL- oder DV-Rolle in irgendeinem Objekt oder ist sie SA, darf nur ein SA deaktivieren; sonst `ACCOUNT_REQUIRES_SYSTEM_ADMIN`. Der letzte aktive SA kann auch auf diesem Weg nicht deaktiviert werden (B13).
- **Begründung:** Global wirkt nur, wer global verantwortlich ist (Stammobjekt). Ein Objekt darf sich selbst von einer Person trennen, aber keine Person ohne Stammobjekt zurücklassen, solange sie anderswo arbeitet.
- **Verworfen:** Beliebiger OL deaktiviert global (Eingriff in fremde Objekte), Beenden löscht Zuordnungen (Verweise der Dienste).
- **Auswirkungen:** Befugnisse `employee.deactivate` (SA, OL Stammobjekt) und `assignment.end` (SA, OL des Objekts).
- **Technik:** Prüfung der Stamm-Invariante in derselben Transaktion unter Sperre der Mitarbeiterzeile. Höchstens ein Stammobjekt sichert die partielle UQ, mindestens eines ein am Transaktionsende geprüfter (aufgeschobener) Constraint-Trigger.
- **Tests:** Der OL eines Nicht-Stammobjekts deaktiviert: verweigert. Stammzuordnung beenden, während eine andere danach noch gültig ist: abgewiesen. Der OL des Stammobjekts deaktiviert eine Person mit Leitungsrolle: abgewiesen. Beenden zum 20.: Entwürfe veralten, alte Dienste bleiben gültig, die Person zählt im laufenden Monat noch und im Folgemonat nicht (D3, D4). Der OL reaktiviert: verweigert (nur SA).
- **Risiken:** keine.

---

### B.4 Übergreifende Regel: Wiederholte Anfragen (Abschlussprüfung, Ä17)

Ergänzend zu [concurrency-design.md](concurrency-design.md) Abschnitt 5:
- Anmeldung, CSRF- und **Rechteprüfung laufen vor** jeder Wiedergabe einer gespeicherten Antwort. Wer ein Recht verloren hat, erhält auch keine alte Antwort.
- Der Anfrage-Hash umfasst Methode, Pfad und Inhalt.
- Der Schlüssel wird in derselben Transaktion wie die Wirkung angelegt (D6 Regel 5). Von zwei gleichzeitigen Anfragen mit demselben Schlüssel wirkt genau eine.
- Gespeichert werden nur Status und Kennungen (F14 Nr. 13).
- Pflicht zusätzlich für Krankmeldung, Zuordnungsänderungen, die Wiederöffnung eines Monats (KA13) und die Sammelaktion für Wünsche.

---

### B.5 Konsolidierter Abschluss (KA1–KA14)

Dieser Abschnitt schließt die Fragen S1–S12 aus [database-schema.md](database-schema.md), die Prüfungen zur Protokollkette (S3) und zu den Abwesenheitshinweisen (S4) sowie die dabei gefundenen Konflikte KF1–KF5 ab. Die Konfliktnummern KF haben nichts mit K1–K11 oder K3 zu tun. **Weicht eine frühere Stelle dieses Berichts ab, gilt dieser Abschnitt**; die betroffenen Stellen sind angepasst (Abschnitt A.6). Aussagen zum Verhalten von PostgreSQL sind am Entwurf geprüft und **nicht getestet**.

#### KA1 – Struktur der Protokollkette

- Eine Kette je Objekt (`site:<site_id>`) und eine Kette `global`.
- Ein Eintrag gehört zur Kette seines `site_id`, ohne Objekt zu `global`.
- Personenbezogene Vorgänge ohne eigenes Objekt (Stammdaten, Arbeitstage, Urlaubsanspruch, Urlaub, Anträge) erhalten als `site_id` das **Stammobjekt zum Zeitpunkt des Vorgangs**, ohne Stammobjekt `global`. Konten-, Rollen- und Sicherheitsvorgänge sind `global`, Zuordnungsänderungen gehören zum betroffenen Objekt. Ein späterer Wechsel des Stammobjekts ändert vorhandene Einträge nicht.
- Objektübergreifende Vorgänge schreiben je betroffene Kette einen eigenen Eintrag. Ein Eintrag nennt nie das andere Objekt.
- Betrifft ein Vorgang mehrere Personen, entsteht je Person ein Eintrag.
- *Verworfen:* nur eine globale Kette (ein späterer Wechsel auf getrennte Sperren verlangte eine neue Verkettung der Historie).

#### KA2 – Schreibsperre

- Jede Transaktion, die in `audit_log` schreibt, nimmt als **erste Anweisung nach `BEGIN`** `LOCK TABLE audit_write_lock IN EXCLUSIVE MODE`. Davor stehen nur `SET LOCAL`-Anweisungen für Zeitlimits. `audit_write_lock` ist eine leere Tabelle, die nie beschrieben wird.
- Danach gelten unverändert SERIALIZABLE, die Sperrreihenfolge aus D6 Regel 5, höchstens drei Wiederholungen bei `40001`/`40P01`. Die Kettenköpfe (`audit_chains`) werden zuletzt gelesen und fortgeschrieben.
- **Zeitlimits:** `lock_timeout` 5 s, `idle_in_transaction_session_timeout` 10 s, `transaction_timeout` 30 s (Import, Migration und Wiederherstellung ausgenommen). Wird das Sperr-Zeitlimit erreicht, ist nichts geschrieben; es gibt keine automatische Wiederholung, die Antwort ist `CONFLICT_RETRY`.
- Auch Import, Löschlauf und Wiederherstellung schreiben ihre Einträge unter derselben Sperre; der Import protokolliert je Lauf zusammenfassend.
- **Ohne Sperre**, weil ohne Protokolleintrag: Sitzungen, `login_events`, `login_throttle`, `security_events`, `idempotency_keys` (Aufräumen), Fortschritt eines Generatorauftrags, `users.last_login_at`. Jede andere Änderung wird in `audit_log` protokolliert und nimmt die Sperre. Rechenarbeit und Dateierzeugung liegen außerhalb der Transaktion.
- *Begründung:* Unter SERIALIZABLE entsteht der Snapshot mit der ersten Abfrage, auch wenn diese selbst auf eine Sperre wartet. `LOCK TABLE` erzeugt keinen Snapshot. Die Sperre endet mit der Transaktion. Alle protokollierten Schreibvorgänge laufen damit nacheinander; für den erwarteten Umfang ist das angemessen (**Annahme**, durch Lasttests zu belegen).
- *Verworfen:* transaktionsweite Advisory- oder Zeilensperren (lösen das Snapshot-Problem nicht); sitzungsweite Advisory-Sperren (bleiben nach Rollback bestehen und können in den Verbindungspool zurückgelangen); Sperre im API-Prozess (API und Worker sind getrennt); nachträgliches Verketten (ungeschütztes Zeitfenster, zusätzliche Rolle).
- **Pflichtprüfung vor der Implementierung** (Ä30): Phase 3 beginnt mit einem Versuchsaufbau auf einer Wegwerfdatenbank: Verhalten der Sperre (T3-01), Lasttest (T3-09) und Fehlerfälle (T3-10). Besteht einer nicht, wird eine alternative Sperrstrategie beschlossen, **bevor** Schema und Schreibwege implementiert werden. T4-02 wiederholt Last und Fehlerfälle mit den echten Schreibwegen; besteht er nicht, gilt dasselbe für die weitere Umsetzung.
- **Bewertung der Tragfähigkeit** (Ä40): Die PostgreSQL-Dokumentation zu `LOCK` verlangt unter REPEATABLE READ und SERIALIZABLE genau dies, nämlich die Sperre vor der ersten Abfrage oder Änderung zu nehmen. Das Verfahren ist damit auf dem Papier tragfähig, aber **nicht erprobt**. Zu beachten: Der Datenbanktreiber darf vor der Sperre keine Abfrage absetzen. `LOCK … IN EXCLUSIVE MODE` setzt ein Änderungsrecht auf die Tabelle voraus, auch für `dienstplan_retention`. Lesende Zugriffe und `pg_dump` werden nicht blockiert. Nach einem Zeitlimit beendete Verbindungen muss der Verbindungspool verwerfen. `SELECT pg_advisory_xact_lock(…)` ist **kein** Ersatz, weil der Aufruf selbst den Snapshot erzeugt.
- **Rangfolge, falls die Pflichtprüfung scheitert** (Vorschlag für die dann nötige Entscheidung, keine Änderung von D6): (1) Scheitert T3-01: sitzungsweite Advisory-Sperre **vor** `BEGIN` auf eigenen Schreibverbindungen, die nach jedem Fehler verworfen werden. (2) Scheitern nur die Lastwerte: zuerst Transaktionen verkürzen, dann eine Sperre je Protokollkette in fester Reihenfolge. (3) Erst danach ein nachträgliches Verketten, das wegen des ungeschützten Zeitfensters eine ausdrückliche Entscheidung des Projektverantwortlichen braucht.

#### KA3 – Schutz vor Umgehung

- Schreibende Datenzugriffe sind nur über **eine** zentrale Funktion erreichbar, die Transaktion, Zeitlimits und Sperre setzt und den Commit verweigert, wenn Daten ohne Protokolleintrag geändert wurden.
- Ein Trigger auf `audit_log` weist Einfügungen ab, wenn die Sitzung die Sperre nicht hält, wenn `chain_seq`/`prev_hash` nicht zum Kettenkopf passen, wenn `content_deleted_at` gesetzt ist oder wenn die Anwendungsrolle eine Aktion `retention.*` oder `restore.*` schreibt.
- Ein Trigger auf `audit_chains` erlaubt nur das Fortschreiben um genau den eingefügten Eintrag.
- Ein Vollständigkeitstest prüft jeden ändernden Endpunkt auf seinen Protokolleintrag.
- **Grenze:** Eine kompromittierte Anwendung kann falsche neue Einträge schreiben und Fachdaten ohne Eintrag ändern. Dagegen schützt keine dieser Maßnahmen.

#### KA4 – Aufbau, Kodierung, Löschung der Inhalte

- Der Aufbau und die bytegenaue Kodierung (Version 1) stehen in [checksum-design.md](checksum-design.md) Abschnitt 4.6 und sind verbindlich. Testvektoren werden in Phase 3 maschinell erzeugt.
- Es gibt keinen getrennten Nutzdatenblock: Alle Inhalts- und Filterspalten gehen mit einem Salz (32 Byte je Eintrag) in `payload_hash` ein; `chain_key`, `chain_seq`, Zeitpunkt, `payload_hash` und Vorgänger in `entry_hash`. Die technische `id` geht **nicht** ein: Die Datenbank vergibt sie, nichts verweist auf sie, und maßgebliche Kennung ist `(chain_key, chain_seq)`.
- Beim Löschen werden alle Inhaltsspalten und das Salz geleert. Es bleibt das Gerüst `id`, `chain_key`, `chain_seq`, `hash_version`, `occurred_at`, `payload_hash`, `prev_hash`, `entry_hash`, `content_deleted_at`.
- **Löschvermerk:** Jeder Löschlauf schreibt in derselben Transaktion in jede betroffene Kette einen Eintrag `retention.audit_content` mit Laufkennung, Regel und den gelöschten `chain_seq`. Er enthält keine Personendaten. Löschvermerke und Wiederherstellungsvermerke werden nie geleert (Trigger).
- Die alte Notiz eines Eintrags, der „Krank“ wird, steht auch nicht in `before` (F14 Nr. 4).
- **Auskunft** (F14 Nr. 15): Einträge mit `subject_employee_id` oder handelnder Person gleich der betroffenen Person; Dritte nur mit Rolle. Gelöschte Inhalte sind nicht mehr auskunftsfähig.
- Das Gerüst bleibt vorläufig dauerhaft. Ob das rechtlich zulässig ist, gehört zu Blockade 3.

#### KA5 – Datenbankrollen und Rechte

| Rolle | Rechte an Protokoll, Freigaben und Hinweisen |
|---|---|
| `dienstplan_app` | `audit_log`: nur `SELECT`, `INSERT`. `audit_chains`: `SELECT`, `INSERT`, Fortschreiben. `audit_write_lock`: `UPDATE`-Recht allein zum Sperren, ein Trigger verbietet Zeilen. `absence_notices`: `SELECT`, `INSERT` (nur offen), Bestätigen; kein `DELETE`. Freigabepositionen und -ereignisse: `SELECT`, `INSERT`. `schedule_months`: `archived_at` und `reopened_*` nur in den beiden Übergängen aus KA13 (Trigger) |
| `dienstplan_retention` | Nur nach Fristablauf und nur in diese Richtung: Inhalte in `audit_log` leeren und Löschvermerke einfügen; Kettenköpfe fortschreiben und die Schreibsperre nehmen; bestätigte `absence_notices` löschen; Positionen und Ereignisse ganzer Freigabemonate löschen und Kopfdaten nach KA6 leeren; `schedule_months.archived_at` setzen (nicht bei offener Wiederöffnung, KA13) und `productive_content_deleted_at` setzen (nur zusammen mit einer solchen Löschung); `report_json`, `base_fingerprint` und Entwurfsdienste archivierter Monate sowie Fehlertexte der Generatoraufträge, Importberichte, `login_events` und `security_events` leeren bzw. löschen; Einträge in `shifts`, `free_requests`, `vacation_requests` und `vacation_entries` löschen, fehlende Monatszeilen archiviert anlegen und ausgeschiedene Personen pseudonymisieren, jeweils nur nach KA15 |
| `dienstplan_owner` | Eigentümer, Migrationen, Import und die Wiederherstellungsprozedur (KA9). Nicht von der laufenden Anwendung benutzt. Kann alle Schutzmaßnahmen abschalten |
| `dienstplan_backup` | nur Lesen, auch für neue Tabellen |

Der Löschlauf ist ein eigener, einmaliger Prozess im Sicherungscontainer (kein neues Netzmitglied). Das Passwort der Rolle `dienstplan_retention` wird nur für diesen Prozess bereitgestellt. Er läuft erst, wenn Fristen vorliegen (ab Phase 8).

#### KA6 – Freigaben nach Fristablauf und Archivmonate (KF1, KF4)

- *Konflikt KF1:* F14 Nr. 13 unterwirft auch die Prüfberichte der Freigaben den Löschregeln; Nr. 14 ließ die Kopfzeile samt `check_json` stehen.
- *Rückschluss:* `content_hash` und `fingerprint` sind ungesalzen. Wer die Datenbank und einen Aushang kennt, kann je „abwesend“ zwischen Urlaub und Krank durchprobieren; das ist auch bei einigen Dutzend unbekannten Feldern machbar.
- **Entscheidung:** Beim Löschen eines Freigabemonats werden außer Positionen und Ereignissen auch `check_json`, `content_hash`, `fingerprint` und `withdraw_reason` der Kopfzeile geleert. Es bleiben die übrigen Kopfdaten, `seal`, `seal_key_id`, `seal_kind` und `content_deleted_at` („Inhalt gelöscht“). Mit dem Siegelschlüssel lässt sich eine vorgelegte Kopie weiterhin prüfen.
- Jede Freigabe trägt ein Siegel. Importierte Freigaben erhalten ein ausdrücklich so bezeichnetes **Importsiegel** (`seal_kind = 'import'`), das nur Unverändertheit seit dem Import belegt.
- **Archivmonat** (KF4): Der Löschlauf setzt `schedule_months.archived_at`. In einem Archivmonat weist der Server jede Änderung an Diensten, Entwürfen, Wünschen, Freigaben und Hinweisen sowie jede Zuordnungsänderung ab, die dort die Gültigkeit eines Tages ändert (`MONTH_ARCHIVED`). Ebenso abgewiesen werden neue Generatoraufträge sowie jedes Anlegen, Ändern, Stornieren und Genehmigen von Urlaubseinträgen und -anträgen, deren alter oder neuer Zeitraum einen Tag eines Monats berührt, der in einem Objekt mit Zuordnung der Person archiviert ist (Ä37). Damit entfällt nach der Löschung keine Schutzwirkung unbemerkt. Geändert wird ein Archivmonat nur nach kontrollierter Wiederöffnung (B11, KA13).
- Ein Monat wird **nicht** archiviert, solange für ihn ein offener Abwesenheitshinweis besteht (KA8). Für einen Archivmonat entsteht kein neuer Hinweis.
- Der tägliche Prüflauf rechnet gelöschte Freigaben nicht nach, sondern prüft: Felder leer (`withdraw_reason` darf aus einer Rücknahme nach der Löschung stammen), Siegel vorhanden, Löschvermerk vorhanden.

#### KA7 – Abwesenheitshinweise: Anzeige, Sichtbarkeit, Wirkung

- **Text:** „Verfügbarkeit an diesem Tag prüfen“, ohne Art, Quelle und das Wort „abwesend“ (geändert gegenüber B5; Grund: Datensparsamkeit).
- **Sichtbarkeit** (Eigentümerentscheidung, Ä31), jeweils nur für das betroffene Objekt:
  - **SA und OL:** der vollständige Hinweis: Text, Name, Tag, Status, „bestätigt am/von“ und die Kennzeichen der Liste. Zum Auslöser enthält er nichts.
  - **DV:** nur offene Hinweise mit neutralem Text, Name und Tag; ohne Bestätigungsangaben und Kennzeichen.

| Was | SA, OL: offen | SA, OL: bestätigt | DV: offen | DV: bestätigt |
|---|---|---|---|---|
| Text, Name, Tag | ja | ja | ja | **nein** |
| Status, „bestätigt am/von“ | ja | ja | nein | nein |
| Kennzeichen der Liste | ja | – | nein | nein |
| Protokolleinträge zum Hinweis | SA alle; OL ohne Auslöser | SA alle; OL ohne Auslöser | nein | nein |

- **DV** (Ä35): Nach der Bestätigung verschwindet der Hinweis ohne Angabe, wer wann bestätigt hat. Auch die Freigabeprüfung (`release.check`) nennt dem DV bei `ABSENCE_NOTICE_OPEN` nur Text, Name und Tag. Die DV-Antwort enthält keine weiteren Felder.
- **Meldendes Objekt:** In beide Richtungen fließt nichts. Das betroffene Objekt erfährt nichts über Auslöser und meldendes Objekt; das meldende erfährt nur „anderweitig eingeplant“ und weder Objekt noch Bestätigungsstand des Hinweises.
- Bestätigen nur SA und OL, nie in eigener Sache (R1 unverändert). MA sehen keine Hinweise; die Auskunft enthält sie. Das erfassende Objekt sieht nur „anderweitig eingeplant“. Hinweise erscheinen nicht in Exporten, MA-Ansichten oder der anonymen Fremdbelegung.
- **Restrisiko:** Hinweise entstehen nur durch Krankmeldungen. Wer die Regel kennt, kann auf Krankheit schließen. Der Zweck lässt sich ohne diesen Rückschluss nicht erfüllen. Der Hinweis ist deshalb ein Gesundheitsdatum; die Bewertung gehört zur Folgenabschätzung (Blockade 3).
- *Verworfen:* Hinweise auch bei anderen Abwesenheiten (ein kurzfristiger Hinweis bliebe erkennbar; Urlaubsablauf und Freigabeblockaden würden erweitert); Ausschluss des DV (er plant um).
- **Protokoll:** Der Anlage-Eintrag in der Kette des betroffenen Objekts speichert die handelnde Person. Die API zeigt bei diesem Eintrag `actor_user_id`, `actor_role`, `request_id` und `ip` nur dem SA; OL des betroffenen Objekts sehen „System (Meldung)“.
- **Namensanzeige:** Die Liste der Hinweise zeigt Name und Tag auch dann, wenn die Person nach B6 sonst nicht mehr sichtbar wäre (sonst wäre R1 nicht ausübbar).
- **Liste je Objekt**, unabhängig vom Monatsplan; für SA und OL mit den Kennzeichen „ohne Arbeitsdienst“, „ohne gültige Zuordnung“, „Monat freigegeben“ und „älter als 14 Tage“.
- **Änderungen:** Verkürzen, Beenden, Stornieren, Deaktivieren von Person oder Objekt erledigen keinen Hinweis und werden durch Hinweise nicht blockiert. Die Antwort einer Zuordnungsänderung nennt betroffene offene Hinweise. Wird der Tag wieder gültig und entsteht ein Arbeitsdienst, blockiert der Hinweis erneut (R2). Bei deaktivierten Objekten bestätigt der SA.
- **Dienste:** Anlegen, Verschieben, Tauschen, Ersetzen und Löschen ändern den Hinweis nicht (R2). Er gilt für Person, Objekt und Tag, nicht für einen anderen Tag oder ein anderes Objekt (Risiko aus B5 bleibt).
- Ist die einzige berechtigte Person selbst betroffen, braucht es einen anderen SA (B12). Zwei SA-Konten werden empfohlen.

#### KA8 – Abwesenheitshinweise: Schema und Aufbewahrung (KF2)

- Spalten: [database-schema.md](database-schema.md) Abschnitt 6. Der Fremdschlüssel `(employee_id, site_id)` zeigt auf die **Zuordnung** (eine Zeile je Person und Objekt, D1), nicht auf Zeiträume. Die API liefert zwei Antworttypen (vollständig für SA und OL, neutral für den DV). Es gibt weder Ersteller noch Quellobjekt, Art, Text, `created_at` oder `updated_at`.
- Ein Trigger prüft beim Bestätigen zusätzlich Rolle und eigene Sache; die Serverprüfung bleibt führend.
- **Bestätigte** Hinweise löscht `dienstplan_retention` nach Fristablauf. Fristbeginn: Ende des Kalendermonats des späteren von `notice_date` und `confirmed_at`.
- **Offene** Hinweise werden **nie** automatisch gelöscht (R2 unverändert). *Konflikt KF2:* F14 Nr. 13 verlangt Löschregeln. **Lösung:** Hinweise sind jederzeit bestätigbar (in freigegebenen Monaten nach Rücknahme); nach 14 Tagen werden sie hervorgehoben; ein Monat mit offenem Hinweis wird nicht archiviert, und der Löschlauf meldet ihn dem SA als Löschhindernis. So erzwingt der Ablauf die Bestätigung, bevor gelöscht wird.
- Verlangt die rechtliche Prüfung eine Löschung auch ohne Bestätigung, wäre das eine ausdrückliche Änderung von R2 durch den Projektverantwortlichen (Blockade 3).
- Die **Dauer** der Frist ist eine Eigentümerentscheidung. Vorschlag ohne rechtliche Prüfung: 3 Monate. Bis dahin wird nichts gelöscht.

#### KA9 – Löschjournal und Wiederherstellung

- Das Journal wird **vor** der Löschung extern abgelegt (Absicht mit Kennungen), nach erfolgreicher Löschung folgt der Abschlussvermerk (geändert gegenüber F14 Nr. 9 „nach jedem Löschlauf“; Grund: keine Löschung ohne Journal bei Abbruch).
- Inhalt: fortlaufende Dateinummer, Hash der Vorgängerdatei, Laufkennung, Zeitpunkt, Regelkennung, Tabelle und Schlüssel (bei Protokolleinträgen `chain_key`, `chain_seq`). Keine Namen, Arten oder Inhalte.
- Wiederherstellung (F18 Schritt 10), **bevor der Dienst erreichbar ist**, als `dienstplan_owner`: Lücken in der Journalfolge prüfen; jede Löschung nachholen; fehlt der Datensatz, gilt das als Erfolg (wiederholbar). Ein im alten Stand offener Hinweis darf gelöscht werden, wenn die Journalregel belegt, dass er bestätigt und abgelaufen war. Die Wiederholung setzt `archived_at` nicht, wenn der Monat im Sicherungsstand nach dem Löschlauf wieder geöffnet wurde (KA13). Löscht sie produktive Inhalte, setzt sie immer `archived_at` und `productive_content_deleted_at`. Zum Schluss je Kette ein Eintrag `restore.performed` mit Sicherungsstand und letztem bekannten Anker.
- **Verlust seit der Sicherung:** Später angelegte Krankmeldungen und Hinweise fehlen, auch ihre Blockade. Das Runbook verlangt, Krankmeldungen seit dem Sicherungszeitpunkt vor der nächsten Freigabe neu zu erfassen. Verlorene Bestätigungen sind wieder offen.

#### KA10 – Externe Anker und Schutzgrenzen

- Nach jedem gültigen Sicherungslauf wird je Kette `(chain_key, head_seq, head_hash, Zeitpunkt)` aus demselben Datenstand in einen eigenen gesperrten Bucket (Sperrfrist 366 Tage) abgelegt (Ergänzung zu F18).
- Die Prüfung gegen die Anker erfolgt **außerhalb des Servers** durch die Verwahrer, mindestens bei den vierteljährlichen Proben. Widersprüchliche Anker ohne `restore.performed` gelten als Manipulation.
- Täglich prüft der Server Ketten und Siegel; ein Fehler ist ein Sicherheitsereignis mit Warnung.
- **Schutz:** gegen die Anwendungsrolle (alte Einträge unveränderlich); gegenüber Eigentümerrolle und Server-Root nur rückwirkend durch Anker. Nicht geschützt sind der Zeitraum seit dem letzten Anker und frei erfundene spätere Einträge durch Root.
- *Verworfen:* HMAC über die Kette (Schlüssel läge auf demselben Server; kein Schutz gegen Root).

#### KA11 – Übrige Schemafragen (S5, S7–S12) und KF3

- **S5:** `free_requests.decision_note` (Text, höchstens 500 Zeichen). Das System schreibt bei D6 Regel 4f „Zuordnung beendet“.
- **S6:** geklärt durch D1: `uuid` nur beim Zuordnungszeitraum (`id` und der Verweis `corrects_period_id`).
- **S7:** `ended_by`, `revoked_by`, `created_by`: `text`, Fremdschlüssel auf `users`. `ended_at`/`ended_by` und `revoked_at`/`revoked_by` sind jeweils gemeinsam leer oder gesetzt; `created_by` ist nur beim Import leer. Zusätzlich `row_version`, `updated_at`.
- **KF3:** Ein importierter Zeitraum hat kein `valid_from`; eine Korrektur nach D1 Nr. 7 hätte eines verlangt. **Entscheidung** (Ä25, Ä29): Ein leeres `valid_from` darf ausschließlich bei einer **dokumentierten Importkorrektur** übernommen werden. Nur der SA; in **einer** Transaktion wird ein Zeitraum mit leerem `valid_from` storniert (Pflichtgrund) und genau ein Ersatz angelegt, der mit `corrects_period_id` auf ihn verweist. Protokollaktion `assignment_period.import_correction`. Der Trigger erlaubt leeres `valid_from` nur, wenn der verwiesene Zeitraum zur selben Zuordnung gehört, selbst leeres `valid_from` hat und in dieser Transaktion storniert wurde. Ein solcher Zeitraum stammt damit immer aus dem Import oder einer früheren Importkorrektur. Alle anderen neuen Zeiträume brauchen ein `valid_from`.
  - **Berechtigung:** Der SA folgt aus F3 und D6 Regel 4e (Anlegen und Stornieren nur SA); es ist keine zusätzliche Einschränkung.
  - **Bedingungen** (Ä34): `corrects_period_id` wird nur beim Anlegen gesetzt und ist unveränderlich. Sie verweist auf einen Zeitraum **derselben** Zuordnung (zusammengesetzter Fremdschlüssel), und je Zeitraum gibt es höchstens einen Ersatz. Wer `corrects_period_id` trägt, hat leeres `valid_from`. Ein bestehendes `valid_from` wird nie nachträglich geleert. Die Anwendungsrolle kann keinen Zeitraum mit leerem `created_by` anlegen (Trigger, Ä38).
  - **Historie:** Ersetzter Zeitraum und Ersatz bleiben bestehen. Verweis und Stornogrund dokumentieren die Korrektur auch dann, wenn der Inhalt des Protokolleintrags nach Fristablauf gelöscht ist.
  - **Löschung und Aufbewahrung:** Zeiträume werden nicht gelöscht (KA15). Sollte die rechtliche Prüfung später eine Löschung verlangen, darf sie eine Korrekturkette nur als Ganzes entfernen; der Fremdschlüssel löscht nicht mit und leert nicht (`ON DELETE RESTRICT`).
- **S8:** Die Rolle MA folgt aus `users.employee_id`. Eigene Daten und eigene frühere Freigaben sind unabhängig von Zeiträumen lesbar (B11). Wählbar sind Objekte mit einem nicht stornierten Zeitraum, der heute oder künftig gilt. Ein Wunsch verlangt Gültigkeit am Wunschtag, ein Urlaubsantrag mindestens einen heute oder künftig gültigen Zeitraum.
- **S9:** `users.totp_last_step bigint`. `recovery_codes`: `id text` PK, `user_id`, `code_hash bytea` (SHA-256), `used_at?`, `created_at`; UQ `(user_id, code_hash)`; Codes mit mindestens 80 Bit Zufall. Neu erzeugen ersetzt alle.
- **S10:** Bei „Krank“ sind `note = ''`, `position_id`, `snapshot_code`, `snapshot_start_min`, `snapshot_duration_min`, `snapshot_night_rules` leer. Verstößt eine Quellzeile dagegen, bricht der Import ab.
- **S11:** Protokollspalten `is_retroactive`, `is_own_matter`, `reason`.
- **S12:** Höchstlängen in Zeichen: Notizen an Diensten, Wünschen, Anträgen und Urlaub, Entscheidungsnotizen, Begründungen und Stornogründe 500; interne Mitarbeiternotiz und Ausschlussgrund 2000; Entwurfstitel 200; Vor- und Nachname je 100; Objekt-, Positions- und Schichtname 200; Kürzel 20; E-Mail 254; Telefon 40. Überschreitet der Bestand eine Grenze, bricht der Import ab und meldet die IDs.
- **Weitere bisherige Vorschläge, jetzt entschieden:** Personalnummer eindeutig, soweit nicht leer; keine überlappenden nicht stornierten Urlaubszeiträume je Person (Ausschlussbedingung); keine Row-Level Security in der ersten Umsetzung (Fremdbelegung braucht objektübergreifendes Lesen; die Prüfung liegt zentral in der API, später ergänzbar); Rust-Server mit axum, sqlx und tokio; `domain` bleibt in Phase 2 innerhalb von `src-tauri`; kein „wird gerade bearbeitet“-Hinweis in der ersten Umsetzung.

#### KA12 – Nachweise

Die Tests T3-, T4- und T7- mit Bestehenskriterien, darunter die Pflichtprüfung vor der Implementierung (T3-01, T3-09, T3-10), stehen in [implementation-roadmap.md](implementation-roadmap.md), Abschnitt „Testplan“. Bis sie bestanden sind, sind Sperrverhalten, Lastwerte, Trigger, Rechte, Anker und Wiederherstellung **nicht nachgewiesen**.

---

#### KA13 – Wiederöffnung eines Archivmonats (B11, Ä28)

**Befugnis** `month.reopen`: SA und OL des Objekts, wie bei der Rücknahme (F8). Der DV und MA nicht.

**Sperre nach Datenlöschung** (Ä33): **Produktive Inhalte** sind Einträge in `shifts`, Wünsche (`free_requests`) und Urlaubsdaten (`vacation_entries`, `vacation_requests`), die den Monat betreffen.
- Löscht ein Lauf auch nur einen davon, setzt er in derselben Transaktion `schedule_months.productive_content_deleted_at` für jeden betroffenen Monat jedes Objekts. Das ist nur in archivierten Monaten ohne offene Wiederöffnung zulässig.
- Das Feld wird nur einmal gesetzt und nie geleert (Trigger).
- Ein so gekennzeichneter Monat wird **nie** wieder geöffnet (`MONTH_CONTENT_DELETED`) und bleibt archiviert. Das gilt für jede Rolle, auch für den SA.
- Es gibt **keinen** Wiederherstellungsprozess: Gelöschtes wird nicht nachgebildet oder neu erfasst. Eine Rückspielung wendet das Löschjournal erneut an (KA9).
- Die Anzeige nennt den Monat „unvollständig – Inhalte gelöscht“ und stellt fehlende Inhalte weder als leeren Plan noch als wiederherstellbar dar.
- Sind nur Freigabeinhalte oder Entwurfsinhalte gelöscht, die produktiven Einträge aber vollständig, bleibt die Wiederöffnung möglich. Die Anzeige weist auf die gelöschten Fassungen hin.

**Eine protokollierende Transaktion** (Schreibsperre, SERIALIZABLE, Monatszeilen, Idempotenzschlüssel):
1. Pflichtgrund (`REASON_REQUIRED`, höchstens 500 Zeichen, ohne Gesundheitsangaben).
2. Eine gültige Freigabe des Monats wird mit diesem Grund zurückgezogen (F8).
3. `archived_at` wird geleert; `reopened_at` und `reopened_by_user_id` werden gesetzt.
4. Offene Entwürfe mit gelöschtem Inhalt werden verworfen. Solche Entwürfe werden nie geprüft oder übernommen.
5. Protokolleintrag `schedule_month.reopen` mit Person, Rolle, Zeitpunkt und Grund.

Ist der Monat nicht archiviert, wird abgewiesen (`MONTH_NOT_ARCHIVED`).

**Während der Wiederöffnung** (`archived_at` leer, `reopened_at` gesetzt):
- Ändern dürfen nur SA und OL, mit den Pflichtbegründungen aus B11. Der DV nicht.
- Es gelten die normalen Regeln, auch für Hinweise und Zuordnungen.
- MA sehen den Monat erst wieder nach der neuen Freigabe (F6).
- Der Löschlauf archiviert und löscht in diesem Monat nichts.

**Abschluss nur durch eine neue Freigabe** mit allen normalen Prüfungen:
- Dieselbe Transaktion setzt `archived_at` wieder (Protokollaktion `schedule_month.rearchive`).
- Besteht noch ein offener Abwesenheitshinweis, bleibt der Monat nicht archiviert, bis eine spätere Freigabe ohne offenen Hinweis erfolgt (Rücknahme, Bestätigung, neue Freigabe). R2 und KA8 bleiben unverändert.
- Es gibt keinen Abbruch ohne Freigabe. Ist nichts zu korrigieren, wird der unveränderte Plan neu freigegeben. Scheitert die Prüfung, bleibt der Monat sichtbar als wiedergeöffnet.
- `reopened_at` bleibt als Angabe zur letzten Wiederöffnung stehen. Jede weitere Änderung braucht eine neue Wiederöffnung.

**Historie:** Die Wiederöffnung löscht nichts. Frühere Freigaben bleiben mit Version, Kopfdaten und Siegel erhalten; die neue Freigabe zählt weiter und verweist auf die vorige. Was der Löschlauf bereits gelöscht hat, kehrt nicht zurück: Dort besteht die Historie aus Kopfdaten und Siegel.

**Grenzen:**
- Den Löschweg für produktive Inhalte regelt KA15; er hält die Sperre nach Datenlöschung ein.
- Eine Wiederöffnung verlängert keine Frist (KA15). Ob nach einer Korrektur eine Nachlauffrist gelten soll, bestätigt die rechtliche Prüfung (Blockade 3).
- Eine nach dem Sicherungsstand erfolgte Wiederöffnung geht bei einer Wiederherstellung verloren und ist zu wiederholen.

#### KA14 – Monatszustände (Ä33)

**Begriffe**, je Objekt und Monat:
- **Freigabe:** eine Fassung in `schedule_releases`. Gültig ist sie mit Status `freigegeben`; **Rücknahme** beendet die Gültigkeit.
- **Archivierung:** Sperre des Monats (`archived_at` gesetzt).
- **Wiederöffnung:** Aufheben der Archivsperre nach KA13. Sie ist keine Freigabe.
- **Löschung:** Entfernen von Inhalten nach Fristablauf. Sie ist kein Zustand der Freigabe.

**Zustände.** Sie werden aus den Feldern abgeleitet; ein eigenes Statusfeld gibt es nicht.

| Zustand | `archived_at` | `reopened_at` | gültige Freigabe | Wer ändert den Plan | Was MA vom Monat sehen |
|---|---|---|---|---|---|
| **offen** | leer | leer | nein | SA, OL, DV (B11) | nichts |
| **freigegeben** | leer | leer | ja | niemand | eigene Dienste der Freigabe |
| **archiviert** | gesetzt | beliebig | beliebig | niemand | eigene Dienste einer gültigen Freigabe, soweit nicht gelöscht |
| **wiedergeöffnet** | leer | gesetzt | nein | SA, OL | nichts |
| **wiedergeöffnet und freigegeben** (nur mit offenem Hinweis bei der Freigabe) | leer | gesetzt | ja | niemand | eigene Dienste der Freigabe |
| **gesperrt (unvollständig)**, mit `productive_content_deleted_at` | gesetzt | beliebig | beliebig | niemand, endgültig | wie archiviert |

SA, OL und DV lesen ihr Objekt in allen Zuständen (B11), gelöschte Inhalte ausgenommen.

**Übergänge.** Alle anderen werden abgewiesen.

| Von → nach | Auslöser | Wer | Protokoll |
|---|---|---|---|
| offen → freigegeben | Freigabe | SA, OL | Freigabeereignis und Änderungsprotokoll |
| freigegeben → offen | Rücknahme mit Grund | SA, OL | ebenso |
| offen oder freigegeben → archiviert | Fristablauf, **kein offener Hinweis** | Löschlauf | `retention.month_archive` |
| archiviert → wiedergeöffnet | Wiederöffnung mit Grund (KA13) | SA, OL | `schedule_month.reopen` |
| wiedergeöffnet → archiviert | neue Freigabe ohne offenen Hinweis | SA, OL | Freigabeereignis und `schedule_month.rearchive` |
| wiedergeöffnet → wiedergeöffnet und freigegeben | neue Freigabe bei offenem Hinweis | SA, OL | Freigabeereignis |
| wiedergeöffnet und freigegeben → wiedergeöffnet | Rücknahme mit Grund | SA, OL | Freigabeereignis und Änderungsprotokoll |
| archiviert → gesperrt (unvollständig) | Löschung produktiver Inhalte | Löschlauf (KA15) | Löschjournal und Löschvermerk |

**Offene Hinweise (R2):** Nur die Bestätigung erledigt sie. Ein offener Hinweis an einem Tag mit Arbeitsdienst blockiert die Freigabe; einer ohne Arbeitsdienst blockiert sie nicht, verhindert aber die Archivierung. Bestätigt wird in einem nicht freigegebenen Zustand. Aus „wiedergeöffnet und freigegeben“ führt der Weg über Rücknahme, Bestätigung und neue Freigabe; eine Bestätigung allein archiviert nicht. In archivierten Monaten entsteht kein Hinweis und besteht keiner offen.

**Lebenszyklus in den Begriffen des Auftrags** (Ä39). Der Generator-Entwurf in `schedule_drafts` ist kein Monatszustand.

| Begriff | Zustand | Wer löst aus | Pflichtgrund | Protokoll | MA sehen | Historie |
|---|---|---|---|---|---|---|
| Entwurf | offen | Ausgangszustand; nach Rücknahme | Rücknahme: ja; Änderungen nach B11 | je Änderung | nichts | Änderungsprotokoll, frühere Fassungen |
| Freigegeben | freigegeben | SA, OL | nein | Freigabeereignis, Änderungsprotokoll | eigene Dienste | Fassung mit Siegel |
| Archiviert | archiviert | Löschlauf (Fristablauf) | nein, Regelkennung | `retention.month_archive` | eigene Dienste, soweit nicht gelöscht | alle Fassungen |
| Wiedereröffnet | wiedergeöffnet | SA, OL | **ja** | `schedule_month.reopen` | nichts | frühere Fassungen bleiben; die gültige wird mit Grund zurückgezogen |
| Erneut freigegeben | archiviert, bei offenem Hinweis wiedergeöffnet und freigegeben | SA, OL | nein | Freigabeereignis, ggf. `schedule_month.rearchive` | eigene Dienste der neuen Fassung | neue Version verweist auf die vorige |

#### KA15 – Aufbewahrung und Löschung (Ä36)

**Grundsätze**
- Dieses Konzept legt **keine Fristdauer** fest und behauptet keine gesetzliche. Die Dauern sind eine externe Voraussetzung (Blockade 3). Eine Regel ohne eingetragene Frist löscht nichts.
- Die Fristen sind Konfiguration des Löschlaufs, in der Anwendung nicht änderbar; jede Änderung wird mit Person und Datum festgehalten.
- Gelöscht wird nur durch `dienstplan_retention`, nach KA9 mit vorher abgelegtem Journal, unter der Schreibsperre, in kleinen Transaktionen (je Objekt und Monat, je Urlaubseintrag, je Person).
- Pseudonymisierungen stehen wie Löschungen im Löschjournal und werden nach einer Rückspielung erneut ausgeführt.
- Gelöschtes wird nicht nachgebildet. Unvollständiges wird als solches angezeigt, nie als leer.
- Benutzer löschen weiterhin nur, was die Anwendung heute erlaubt (B4); Urlaub wird storniert, nicht gelöscht (B3).

**Fristbeginn:** Ende des Kalendermonats, zu dem die Daten gehören: Dienste und Freigaben nach dem Planmonat, Wünsche nach dem Wunschtag, Urlaub nach dem letzten Tag, bestätigte Hinweise nach KA8, Protokolleinträge nach ihrem Zeitpunkt. Eine Wiederöffnung verlängert die Frist nicht. In offen wiedergeöffneten Monaten wird nichts gelöscht; bleibt eine Wiederöffnung stehen, meldet der Löschlauf sie als Hindernis.

| Daten | Löscheinheit und Bedingungen | Danach bleibt | Monat gesperrt (unvollständig) |
|---|---|---|---|
| Dienstplaneinträge einschließlich Frei, Urlaub, Krank | ganzer Monat eines Objekts; archiviert, keine offene Wiederöffnung, kein offener Hinweis, auch der Folgemonat des Objekts archiviert (Ladefenster; hat er keine Zeile, legt der Lauf sie nach dessen Fristablauf archiviert an) | Monatszeile mit `archived_at` und `productive_content_deleted_at` | ja |
| Mitarbeiterwünsche | mit dem Monat des Wunschtags, nach den Diensten; verweist noch ein Dienst eines anderen Monats auf den Wunsch, erst mit diesem | wie oben | ja |
| Urlaubseinträge und -anträge | Antrag und Eintrag gemeinsam; jeder berührte Monat in jedem Objekt mit Zuordnung der Person ist archiviert oder hat keine Zeile (dann legt der Lauf sie archiviert an), nirgends offene Wiederöffnung oder offener Hinweis; nie für das laufende oder vorige Kalenderjahr (technische Untergrenze für die Urlaubsrechnung, keine Aufbewahrungsfrist) | Monatszeilen; die Urlaubsübersicht eines betroffenen Jahres zeigt „unvollständig – Inhalte gelöscht“ und berechnet keinen Rest | ja, jeder berührte Monat |
| Abwesenheitshinweise | nur bestätigte (KA8); offene nie | Protokollgerüst | nein |
| Freigaben | Positionen und Ereignisse ganzer archivierter Monate (KA6) | Kopfdaten ohne Inhaltsfelder, Siegel | nein |
| Entwürfe und Generatoraufträge archivierter Monate | Entwurfsdienste, Berichte, Fingerabdruck, Fehlertexte | Entwurfskopf und Konfiguration (ohne Personenbezug; mit dem SQL zu bestätigen); Titel wird durch einen festen Text ersetzt | nein |
| Änderungsprotokoll | Inhalte je Eintrag (KA1, KA4) | Gerüst und Löschvermerk | nein |
| Anmelde- und Sicherheitsereignisse, Importberichte | je Eintrag | Kopf des Importlaufs | nein |
| Sitzungen, Codes, Drosselung, Idempotenz | Aufräumen nach Ablauf durch die Anwendung | – | nein |
| Zuordnungen, Zuordnungszeiträume, Importkorrekturen | werden **nicht** gelöscht | vollständige Kette; Stornogründe werden bei der Pseudonymisierung durch einen festen Text ersetzt | – |
| Stammdaten und Konten ausgeschiedener Personen | **Pseudonymisieren** statt löschen: erst wenn zur Person keine Dienste, Wünsche, Urlaubsdaten, Entwurfsdienste, Freigabepositionen und offenen Hinweise mehr bestehen, sie deaktiviert ist und kein heutiger oder künftiger Zeitraum gilt. Name, Personalnummer, Kontaktdaten, Notizen, Ausschlussgrund, Benutzername und Anmeldedaten werden ersetzt bzw. geleert | technische ID und Verweise | – |
| Sicherungen | Ablauf je Bucket (F18); das Löschjournal wirkt bei Rückspielungen | – | – |
| Exporte, Ausdrucke, lokale SQLite-Datenbank und ihre Sicherungen | außerhalb des Löschlaufs: organisatorisch nach denselben Fristen | – | – |

**Für die Nachvollziehbarkeit bleiben:** Monatszeilen mit ihren Zeitpunkten, Freigabekopfdaten mit Siegel, Protokollgerüst mit Löschvermerken, Zeitraumketten und das externe Löschjournal (so lange wie die älteste Sicherung).

**Schutz in der Datenbank:** Trigger erlauben `dienstplan_retention` das Löschen produktiver Inhalte nur, wenn die betroffenen Monate archiviert, nicht offen wiedergeöffnet und in derselben Transaktion gekennzeichnet sind.

**Folgen, bewusst in Kauf genommen:** Gelöschte Monate fehlen im Fairness-Rückblick des Generators (bis 36 Monate); er weist auf Lücken hin. Nie bestätigte Hinweise und nie abgeschlossene Wiederöffnungen verhindern die Löschung, bis jemand handelt.

**Extern zu prüfen** (Blockade 3): alle Fristdauern, auch abweichende für Gesundheitsangaben; Fristbeginn und Nachlauf; ob Pseudonymisierung genügt; ob Zuordnungsdaten und das Protokollgerüst dauerhaft bleiben dürfen; Umgang mit nie bestätigten Hinweisen.

## C. Abhängigkeitsübersicht

| Entscheidung | hängt ab von | wirkt auf | nötig vor Phase |
|---|---|---|---|
| D1 | K3 | D2, D4, D6, F2, F3, F4, B16 | 3 |
| D2 | K3, Importregel, D1 | G2, B16 | 3 |
| D3 | K3, Verwerfung der Ladefenster-Regel | D4, D5 | 3 |
| D4 | D1, D3 | D6, Generator-Eingrenzung | 3 |
| D5 | D3 | F1 (Abgrenzung) | 3 |
| D6 | D1, D4, F8, B11 | F17, Prüfbericht, Zuordnungs-Endpunkte | 3 (Schema), 4 (Prüfung) |
| F1 | P1, D5 | F4, F5, Übernahme/Freigabe | 3 |
| F2 | Stammobjekt, D1 | F7, B3, B15, B16 | 3 |
| F3 | F2, D1 | B16, D1 (Reaktivierung, Stornierung) | 4 |
| F4 | F1, D6 | F9, UQ auf `shifts` | 3 |
| F5 | F1, F2 | Generator, Validierung | 3 |
| F6 | Freigaben | B8, B10, B11 | 4 |
| F7 | Vorgabe DV | B1, B2, B3, B4 | 4 |
| F8 | Vorgabe Freigabe | B11 | 4 |
| F9 | F4, K1 der Gleichzeitigkeitsanalyse | Generator (unverändert), Import (`bestand`) | 4 |
| F10 | F11, F13 | Phase 7, F11, F12, F18 | 7 (**Blockade 1, 2**) |
| F11 | K6, K7, K10, F10 | F10, F18, Datenbankrollen | 7 |
| F12 | F10 | Phase 9 | 9 |
| F13 | B5, F7 | Konten, Sitzungen, F18 (Schlüsselpaket) | 4 |
| F14 | – | Phase 8, B8, B9, B10, B11, F18, M7 | 8 (**Blockade 3**) |
| F15 | v1-IDs | Import | 6/8 (**Blockade 4**) |
| F16 | F18 | Phase 8 | 8 |
| F17 | D6, F9, P3, P4, P6 | Entwürfe, Freigaben, Import, Generator-Eingabe | 3 |
| F18 | F10, F11, F13, F14 | Phase 7, Phase 8 (Wiederherstellung als Voraussetzung) | 7 (**Blockade 5**) |
| B1 | F7 | P2 | 4 |
| B2 | K1 der Phase-1-Prüfung | D6 Regel 3 | 4 |
| B3 | F2, B12 | Endpunkte `/me` | 4 |
| B4 | F7, B11 | – | 4 |
| B5 | F14, F4, B9, B12, D6 Regel 5 | F13, Freigabeprüfung | 4 |
| B6 | Matrix Abschnitt 4 | Antworttypen | 4 |
| B7 | F13 | – | 4 |
| B8 | F14 | Auskunftsexport | 4 |
| B9 | F14, B5 | Antworttypen Protokoll | 4 |
| B10 | F6, F14, F16 | Export-Endpunkte | 4 |
| B11 | F8, F14, B.5 KA13 | Dienständerung, Wiederöffnung, Löschlauf | 3 (Schema), 4 |
| B12 | – | B3, B5, B15, F7, F9 | 4 |
| B13 | – | Kontenverwaltung | 4 |
| B14 | – | Feiertage, Entwürfe | 4 |
| B15 | F2 | – | 4 |
| B16 | D1, D2, D6, F2, F3 | Zuordnungen | 3 (Invariante), 4 |
| B.4 | concurrency-design 5, D6 Regel 5, F14 | alle ändernden Endpunkte | 4 |
| B.5 | D6 Regel 5, F14, F18, B5, B6, B9, B11 | Schema, Schreibwege, Sicherung | 3 (Pflichtprüfung T3-01/09/10, Schema), 4, 7 |

**Folge für die Roadmap:** Alle in [implementation-roadmap.md](implementation-roadmap.md) für Phase 3 und 4 verlangten Entscheidungen (F1–F9, F13, F15, F17, B1–B16, K3-D1 bis D6) liegen vor, in der Fassung der zweiten Prüfung und der Abschlussprüfung. Die Rückfragen R1 und R2 zu B5 sind entschieden. Für Phase 3 bleibt die Vorlage des vollständigen SQL (K11). Es umfasst jetzt zusätzlich die Zeitraumtabelle mit Ausschlussbedingung, `shifts.origin` und die löschfähige Protokollkette. Für Phase 6, 7 und 8 fehlen nur die Angaben aus Abschnitt F. Phase 8 setzt zusätzlich eine erfolgreiche Wiederherstellung ohne den ursprünglichen Server voraus (F18).

---

## D. Auswirkungen auf die Zielarchitektur

### D.1 Datenmodell

- `employee_site_assignments` (Zuordnung): PK `(employee_id, site_id)` bleibt. Die Spalten `valid_from`, `valid_to` und `ended_at` entfallen hier. Der Automatik-Ausschluss liegt an der Zuordnung (B2). UQ `(employee_id) WHERE is_home` (D1, F2; geändert durch Ä1).
- **Neu:** `employee_site_assignment_periods` (Zuordnungszeitraum) mit `valid_from`, `valid_to` (einschließlich), `ended_at` (Abschlussvermerk), `revoked_at`/`revoke_reason` (Stornierung), Ausschlussbedingung gegen Überschneidung (`btree_gist`), Abschluss nur bei `valid_to` bis heute, Unveränderlichkeits-Trigger, kein `DELETE` (D1, Ä1, Ä6).
- Invariante: Genau ein Stammobjekt je Person mit Zuordnung (F2, B16).
- `shifts`: UQ `(employee_id, shift_date)` objektübergreifend entschieden (F4). Das `[offen]` in [database-schema.md](database-schema.md) Abschnitt 8 ist erledigt. **Neu:** `origin text NOT NULL` mit CK und Trigger (F17, Ä4, Ä13); CK „`Krank` ⇒ leere Notiz“ (F14, Ä12). Entwurfsdienste ohne Herkunftskennzeichen.
- **Neu:** `absence_notices` (Person, betroffenes Objekt, Datum, bestätigt am/von; keine Art, kein Text) (B5, Ä15). Kein Fremdschlüssel auf einen Dienst, höchstens ein offener Hinweis je Person, Objekt und Tag, kein `DELETE` durch die Anwendungsrolle (R2).
- `site_settings.value`: `text` mit `CHECK (value IS JSON)` (F17, Ä13).
- `free_requests`: UQ je Person, Objekt und Tag für offene bzw. angenommene Wünsche (F9).
- `schedule_release_items`/`…_events`: Löschweg für ganze Monate nur über `dienstplan_retention` (F14 Nr. 14, Ä12).
- `schedule_releases`: `content_deleted_at`, `seal_kind`, Siegel immer; `schedule_months.archived_at`, `reopened_at`, `reopened_by_user_id`, `productive_content_deleted_at` (B.5 KA6, KA13, KA14); `corrects_period_id` am Zuordnungszeitraum (KA11).
- **Neu:** `audit_chains`, `audit_write_lock` (B.5 KA1, KA2); `free_requests.decision_note` (KA11).
- `schedule_drafts`: zusätzlich `wishes_hash text NULL` (F17).
- `audit_log`: Die Verkettung sichert Inhalts-Hashes, damit Inhalte nach Fristablauf löschbar sind (F14 Nr. 6, Ä3). Aufbau nach B.5 KA4.
- `users`: zusätzlich `totp_secret_enc`, `totp_enabled_at`, `totp_last_step`. Neue Tabelle `recovery_codes` (F13).
- `schedule_releases`: Rücknahmegrund Pflicht (F8; CK und Trigger nach Ä32).
- `special_days`: Import ausschließlich objektbezogen (F15).
- Mindestens ein Stammobjekt über aufgeschobenen Constraint-Trigger (B16, Ä9).

### D.2 Datenbank

- Eigene PostgreSQL-17-Instanz im Dienstplan-Compose-Projekt mit den Rollen `dienstplan_owner`, `dienstplan_app` und `dienstplan_backup` (F11). Damit ist die Frage, wem die Datenbank gehört (database-schema 11, `[offen]`), für die eigene Instanz geklärt.
- Erweiterung `btree_gist` in der eigenen Instanz (D1).
- Netze und Firewallregeln nach F10 (drei Ebenen, vier Netze, eigene nftables-Tabelle). Sicherung nach F18 in ein unabhängiges, unveränderbares Ziel.
- Zusätzliche Rolle `dienstplan_retention`, von der Anwendung nicht verwendet (F14 Nr. 14; Rechte nach B.5 KA5). Protokolleinstellungen nach F14 Nr. 7.
- Alle schreibenden Transaktionen SERIALIZABLE (D6 Regel 5), protokollierende mit Schreibsperre und Zeitlimits (B.5 KA2).
- Die Grenze aus K7 entfällt.
- Keine Row-Level Security in der ersten Umsetzung (B.5 KA11).

### D.3 Backend

- **Eingrenzung je Objekt** mit je einer Funktion für „zählende Zuordnung“ (D4) und „gültig am Tag“ (D1 Nr. 3), verwendet für Prüfsumme, Generator-Eingabe und Prüfung je Tag. `ended_at` wird in keiner dieser Funktionen ausgewertet.
- Schutzregeln bei Zuordnungsänderungen (D6 Regel 4), einschließlich Ablehnen offener Wünsche (4f).
- SERIALIZABLE mit begrenzter Wiederholung und fester Sperrreihenfolge (D6 Regel 5).
- Krankmeldung nach B5: Notiz leeren, Abwesenheitshinweise, Freigabeblockade; Bestätigung nach R1, Erledigung nur nach R2.
- Generator-Eingabe der Wünsche nach F9 Nr. 6.
- Idempotenz nach B.4.
- `origin` wird ausschließlich serverseitig gesetzt. Die Datenzugriffsschicht liefert `auto_from_wish` aus `origin` (F17).
- Betriebsprotokolle ohne Namen, Eintragsarten und Inhalte (F14 Nr. 7).
- **Anonyme Belegung anderer Objekte** als zusätzliche Eingabe für Generator und Validierung (F1, F5).
- Höchstwert des Stammobjekts als Eingabe (F5).
- Schreibsperre, Kettenschreiber und Archivprüfung `MONTH_ARCHIVED` in der zentralen Schreibfunktion (B.5 KA2, KA3, KA6); Wiederöffnung und Wiederarchivierung nach KA13, Monatszustände nach KA14.
- Neue blockierende Prüfungen: `ASSIGNMENT_NOT_VALID_ON_DAY` (D6), objektübergreifende Belegung (F1) und `ABSENCE_NOTICE_OPEN` bei der Freigabe (B5).
- Ausdrückliches Veralten bei Zuordnungs-, Katalog- und Einstellungsänderungen, **nur im eigenen Objekt** (D6, B1, B14).
- Die Wunschannahme erzeugt „Frei“ transaktional. Die Startumwandlung entfällt (F9).
- Zeitliche Änderungssperre (B11) und Prüfung in eigener Sache (B12).

### D.4 API

- Pfade `/api/v1/sites/{siteId}/…` für Planende, `/api/v1/me/…` für MA (`profile`, `schedule`, `schedule/export`, `wishes`, `vacation-requests`, `security-events`, `sessions`).
- SA-Endpunkte: `/api/v1/admin/…` für Objekte, Konten, Rollen, Zuordnungen und den Auskunftsexport.
- Neue Fehlercodes: `ASSIGNMENT_NOT_VALID_ON_DAY`, `ASSIGNMENT_CHANGE_CONFLICT`, `ASSIGNMENT_PERIOD_OVERLAP`, `OWN_MATTER_FORBIDDEN`, `MONTH_LOCKED_FOR_ROLE`, `MONTH_RELEASED`, `REASON_REQUIRED`, `OCCUPIED_ELSEWHERE`, `LAST_SYSTEM_ADMIN`, `CONFLICT_RETRY`, `ABSENCE_NOTICE_OPEN`, `ACCOUNT_REQUIRES_SYSTEM_ADMIN`, `CLIENT_OUTDATED`, `MONTH_ARCHIVED`, `MONTH_NOT_ARCHIVED`, `MONTH_CONTENT_DELETED`. `CONFLICT_RETRY` gilt auch beim Sperr-Zeitlimit (B.5 KA2).
- Zuordnungs-Endpunkte für Befristen/Beenden (SA, OL) sowie Anlegen, Verlängern, Reaktivieren und Stornieren (SA) (D6 Regel 4e).
- Wiederöffnung eines Archivmonats (SA, OL) mit Pflichtgrund (KA13); Importkorrektur eines Zeitraums (SA, KA11).
- Zwei Antworttypen für Abwesenheitshinweise: vollständig (SA, OL), neutral (DV) (KA7).
- Export-Parameter „Ausgabeform“ (`aushang` als Vorgabe, `intern`) (B10).
- Herkunft `https://bosch.bz`, API-Host `https://api.bosch.bz`. CORS mit genau einem Ursprung, CSRF-Token (F11).

### D.5 Frontend

- Objektauswahl. Mitarbeiteransicht nur mit freigegebenen eigenen Diensten (F6).
- Anzeige „anderweitig belegt“ und „abwesend“ ohne Objektname (F1, F4). Abwesenheitshinweis „Verfügbarkeit an diesem Tag prüfen“ (B5, B.5 KA7) mit Liste je Objekt (SA und OL vollständig, DV nur Text, Name, Tag), sichtbar bis zur Bestätigung; die Bestätigung wird nur SA und OL angeboten, nie in eigener Sache.
- Hinweis, wenn ein „Fest“-Wunsch ohne Eintrag „Frei“ den Tag sperrt (F9 Nr. 6).
- Hinweis „Wünsche geändert“ (F17).
- Begründungsfeld bei rückwirkenden Änderungen (B11).
- Der Monatszustand nach KA14 ist gekennzeichnet, einschließlich „unvollständig – Inhalte gelöscht“; Wiederöffnen nur für SA und OL, mit Begründungsfeld (B11).
- Kein Notizfeld bei Krankmeldungen (F14).
- Hinweis an **jedem** Freitextfeld (keine Gesundheitsangaben), mit Längenbegrenzung (F14 Nr. 5).
- Export mit Auswahl der Ausgabeform. Vorgabe ist „Aushang“ (B10).
- Zuordnungsverlauf je Person mit allen Zeiträumen und ihrem Zustand (laufend, befristet, beendet, storniert) (D1 Nr. 4).
- Keine Aussage zur Datenschutzkonformität in der Oberfläche (F14 Nr. 12).
- MA wählen „Fest“ nicht (F9).

### D.6 Benutzerverwaltung

- Erster SA per Kommandozeile. Aktivierungs- und Rücksetzcodes werden persönlich übergeben (F13).
- TOTP-Pflicht für SA, OL und DV.
- Der OL verwaltet nur Konten nach B7. Deaktivieren nach B16.

### D.7 Rollen und Berechtigungen

- Die Matrix in [role-permission-matrix.md](role-permission-matrix.md) gilt mit den Präzisierungen B1–B16 als **entschieden**.
- Neue bzw. umbenannte Befugnisse:

| Befugnis | Rollen |
|---|---|
| `assignment.manage` | SA |
| `assignment.end` | SA, OL des Objekts |
| `employee.deactivate` | SA, OL des Stammobjekts |
| `audit.read.all` | SA |
| `audit.read.site` | OL |
| `audit.read.schedule` | DV |
| `system.settings` | SA |
| `site.profile` | SA, OL |
| `site.admin` | SA |
| `absence_notice.confirm` | SA, OL des betroffenen Objekts; nie in eigener Sache (B5, R1) |
| `month.reopen` | SA, OL des Objekts (B11, KA13) |

- Die Anpassung der Matrix-Datei selbst ist nicht Teil dieses Auftrags (Abschnitt E.4).

### D.8 Generator

- Die Fachlogik bleibt unverändert.
- Neu als **Eingaben** (Phase 3/4, nicht Phase 2):
  - aktive Zuordnungszeiträume je Person: an Tagen ohne Gültigkeit wird nicht eingeplant
  - anonyme Fremdbelegung
  - Höchstwert des Stammobjekts
- Fairness bleibt je Objekt (F5).
- „Frei“ aus Wunsch wirkt wie bisher fest. Das Eingabemerkmal `auto_from_wish` stammt im Server aus `origin`, nicht aus der Notiz (F17).

### D.9 Prüfsummen und Freigaben

- v1 bleibt eingefroren und objektweise eingegrenzt (D1–D5). Importbestand: identische Bytefolge.
- v2 nach F17 mit Abschnitt `Z` je zählendem Zeitraum (D6) und Herkunftskennzeichen „aus Wunsch“ aus `origin`.
- Übernahme und Freigabe prüfen in SERIALIZABLE erneut: Gültigkeit je Tag (D6), Fremdbelegung (F1) und aktuelle Wünsche (F17).
- Offene Abwesenheitshinweise prüft nur die Freigabe, in derselben SERIALIZABLE-Transaktion; an Tagen mit Arbeitsdienst blockieren sie (`ABSENCE_NOTICE_OPEN`). Die Entwurfsübernahme prüft sie nicht (B5).
- Freigabe durch SA und OL, Rücknahme durch SA und OL mit Pflichtgrund (F8).
- Siegel (HMAC) und verkettetes Protokoll wie in [checksum-design.md](checksum-design.md) 4.5 und 4.6.

### D.10 Mehr-Objekt-Verwaltung

- Objekte legt nur der SA an (Vorgabe). Weitere Objekte entstehen in der Webanwendung, nicht durch Import (F15).
- Weitere Zuordnungen legt nur der SA an (F3).
- Stammobjekt-Prinzip für Stammdaten, Vertrag, Urlaub und Höchststunden (F2, F5, B15, B16).
- Berührungspunkt gemeinsamer Mitarbeiter: ausschließlich über die anonyme Belegung und die eintägige Eindeutigkeit (F1, F4).

---

## E. Umsetzungsgrundlage

Dieser Abschnitt beschreibt, **was** umzusetzen ist, sobald die jeweilige Phase freigegeben ist. Er gibt **keine** Phase frei.

### E.1 Reihenfolge

1. **Phase 2 (Fundament):** **gesperrt bis zur ausdrücklichen Freigabe.** Inhaltlich unverändert nach Roadmap. Keine der 40 Entscheidungen verlangt eine Verhaltensänderung in Phase 2, auch nicht in der Fassung der zweiten Prüfung. Auch die Abschlussprüfung (Ä6–Ä17) verlangt keine Verhaltensänderung in Phase 2. Zusätzlich: Vergleichstests für die D4-Funktion (jetzt über Zeiträume mit `revoked_at`, D1 Nr. 3) und den v1-Kodierer mit Eingrenzung, nur gegen erfundene Daten.
2. **Phase 3:** vollständiges SQL einschließlich D1–D6 (Zeitraumtabelle, Ausschlussbedingung, Trigger), F4, F17 (`origin`), F13-Spalten und löschfähiger Protokollkette (F14 Nr. 6), dazu `absence_notices`, die Krank-CK, die Stamm-Trigger, die Entscheidungen aus B.5 und die bytegenaue v2-Spezifikation mit Testvektoren, zur Prüfung vorlegen (K11). Zuerst wird die Schreibsperre auf einer Wegwerfdatenbank geprüft (T3-01, T3-09, T3-10); besteht sie nicht, wird vor der Implementierung eine andere Sperrstrategie beschlossen. Das Referenzmodell `scope()` und die Referenztests auf die zählende Zuordnung über Zeiträume umstellen ([checksum-design.md](checksum-design.md) 4.1.1). Danach Schema, eingegrenzte Datenzugriffe, v2.
3. **Phase 4:** Rechte nach B1–B16 und F2/F3/F6–F9, TOTP, Prüfungen je Tag und Fremdbelegung, Schutzregeln bei Zuordnungsänderungen (D6 Regel 4), Wunschannahme mit `origin`, Export-Ausgabeformen, SERIALIZABLE-Schreibwege, Idempotenz (B.4), Krankmeldung mit Abwesenheitshinweisen und deren Bestätigung (`absence_notice.confirm`), Wiederöffnung von Archivmonaten (`month.reopen`), Importkorrektur.
4. **Phase 5:** Oberfläche nach D.5.
5. **Phase 6:** Import mit F15-Parametern, ein Zeitraum ohne Grenzen je Person, Ableitung von `origin` mit Importbericht (F17). Platzhalter sind für Probeläufe zulässig. Probeläufe mit echtem Bestand nur nach F14 Nr. 2.
6. **Phase 7:** eigener Stack nach F10 (Regelwerk auf drei Ebenen), F11 und F18, `.dockerignore` als Positivliste, Protokolleinstellungen nach F14 Nr. 7. Vorher lesende Kollisionsprüfung auf dem Server, mit eigener Freigabe. Abnahme schließt die Netztests aus F10 und eine vollständige Wiederherstellung ohne den ursprünglichen Server ein.
7. **Phase 8:** erst nach Auflösung von Blockade 3 (F14) und 4 (F15), nach der Bereinigung bzw. Bestätigung der Seed-Datei (F14 Nr. 11), mit Freigabe nach F14 Nr. 3 und einer erfolgreichen Wiederherstellung unmittelbar vor dem Start (F18).
8. **Phase 9:** F12.

### E.2 Migrationen (Beschreibung, nichts erstellt)

| Nr. | Inhalt |
|---|---|
| M1 | Objekte, Einstellungen (`value` als `text` mit `IS JSON`), Konten, Rollen, Sitzungen, TOTP und Wiederherstellungscodes |
| M2 | Mitarbeiter, Zuordnungen (mit Stamm-Invariante `UQ (employee_id) WHERE is_home`), **Zuordnungszeiträume** (Erweiterung `btree_gist`, Ausschlussbedingung, CKs, Unveränderlichkeits- und Abschluss-Trigger; Ä1, Ä6), Stamm-Trigger (Ä9), Arbeitstage, Ansprüche |
| M3 | Katalog und Berechtigungen mit zusammengesetzten Fremdschlüsseln |
| M4 | Dienste mit UQ `(employee_id, shift_date)`, `origin` (CK, Trigger; Ä4, Ä13) und Krank-CK (Ä12), Wünsche, Urlaub, Anträge, `absence_notices` (Ä15) |
| M5 | Entwürfe (`fingerprint_algorithm`, `wishes_hash`), Entwurfsdienste, Generatoraufträge |
| M6 | Freigaben, Positionen, Ereignisse, Unveränderlichkeits-Trigger mit Löschweg für ganze Monate (F14 Nr. 14), CK Rücknahmegrund |
| M7 | Änderungsprotokoll (verkettet über Inhalts-Hashes, Inhalte löschfähig; Ä3) mit `audit_chains` und `audit_write_lock` (B.5), Sicherheitsereignisse, Idempotenz, Importläufe |
| M8 | Rechte der Rollen `dienstplan_app`, `dienstplan_backup` (alle Tabellen und Sequenzen, lesend) und `dienstplan_retention` |

Alle Migrationen sind additiv und werden als `dienstplan_owner` ausgeführt ([migration-strategy.md](migration-strategy.md) Schritt 3). Weil das Schema in eine leere Datenbank angelegt wird, entsteht durch Ä1 und Ä4 **keine** Umbau-Migration vorhandener Serverdaten. Die Zeiträume und `origin` entstehen beim Import (Phase 6/8):
- Zuordnung: ein Zeitraum je Person mit leerem `valid_from`, `valid_to`, `ended_at` und `revoked_at` (G2).
- `origin`: einmalige Ableitung nach F17 mit Importbericht.

Die Importreihenfolge in [migration-strategy.md](migration-strategy.md) Schritt 4 erhält nach „Zuordnungen“ den Schritt „Zuordnungszeiträume“.

### E.3 API-Grundlage

- Befugnistabelle nach D.7 als zentrale Rechtetabelle mit Vollständigkeitstest (Muster `access.rs`).
- Antworttypen je Rolle: Planung, anderes Objekt, MA.
- Pflichttests: jede Zelle der Matrix erlaubt und verboten, jeder Endpunkt mit fremden IDs, Pflichttests der Gleichzeitigkeit sowie die Tests aus Abschnitt B.

### E.4 Vorarbeiten (Dokumentation, jeweils mit eigener Freigabe)

**Stand der letzten Abschlussprüfung:** Die Dokumente unter `docs/architecture/` und `docs/phase-1-handover.md` sind angepasst. Die ursprüngliche Liste ist damit erledigt:
- [checksum-design.md](checksum-design.md) 4.1.1, 4.1.2, 4.2, 4.4 und 4.5: Verweis auf D1–D6 (Zeiträume, „aktiv“ = nicht storniert) und F17 (`origin`), P3 (Notiz nicht mehr planungswirksam im Server), löschfähige Protokollkette
- [database-schema.md](database-schema.md): Abschnitte 4, 5 (Zeitraumtabelle, UQ Stammobjekt), 8 (`origin`), 9, 10 (`audit_log`), 11 nach D.1/D.2
- [concurrency-design.md](concurrency-design.md): Abschnitt 3 Nr. 4 (Generator und Anzeige werten im Server `origin` aus, nicht die Notiz), Abschnitte 4 und 5 (SERIALIZABLE für alle Schreibwege, Idempotenz nach B.4), Abschnitt 6 (Wunschstatus)
- [role-permission-matrix.md](role-permission-matrix.md): „NEU – ENTSCHEIDUNG ERFORDERLICH“ durch die Entscheidungen ersetzen, neue Befugnisse eintragen, Zuordnungsbefugnisse nach D6 Regel 4e
- [security-concept.md](security-concept.md): F10 (Regelwerk), F13, F14 (Einstufung, Freitext, Protokolle, Exporte), F18 (Ziel, Schlüssel, Wiederherstellung), Abschnitt 4 (B11/B12 entschieden)
- [target-architecture.md](target-architecture.md): Abschnitt 5 (eigener Stack, vier Netze) und Abschnitt 7 (F12)
- [migration-strategy.md](migration-strategy.md): F15, D2 als entschieden, Zuordnungszeiträume und Ableitung von `origin` beim Import, Abbruch bei Krankeinträgen mit Notiz, Generalprobe mit echtem Bestand erst nach Blockade 3
- [implementation-roadmap.md](implementation-roadmap.md): Vorbedingungen der Phasen 3 und 4 als erfüllt kennzeichnen
- [phase-1-handover.md](../phase-1-handover.md) Abschnitt 8: Verweis auf diesen Bericht

---

## F. Offene Blockaden

Blockiert ist jeweils **nur** der genannte Teil. Die übrigen Entscheidungen der betroffenen Punkte gelten. Keine Angabe wurde angenommen oder erfunden.

| Nr. | Betrifft | Fehlende Information | Wer kann sie liefern | Benötigt vor |
|---|---|---|---|---|
| 1 | F10, Zertifikate (auch F11) | **DNS-Anbieter von `bosch.bz`** und ob ein auf das Nötige begrenzter API-Zugang (Token) für DNS-Einträge bzw. eine Delegation von `_acme-challenge` eingerichtet werden darf. Ohne das ist keine automatische Zertifikatsausstellung für einen nur über VPN erreichbaren Dienst möglich. | Projektverantwortlicher (Inhaber der Domain) | Phase 7 |
| 2 | F10, Zugangsliste | **Personen und Geräte**, die VPN-Zugang erhalten (Anzahl, Gerätearten), und wer neue Geräte freigibt | Projektverantwortlicher | Phase 7 |
| 3 | F14, Datenschutz (in der zweiten Prüfung vervollständigt) | Nachweis **aller** folgenden Punkte (F14 Nr. 3): (1) **Verantwortliche Stelle** (Arbeitgeber/Gesellschaft); (2) **Rechtsgrundlage** für Beschäftigtendaten und für die Gesundheitsangabe „krank“; (3) **Auftragsverarbeitung**: Vertrag mit dem Hoster (Hetzner) **und** mit dem Anbieter des Sicherungsziels (F18); (4) **Verzeichnis der Verarbeitungstätigkeiten**; (5) Prüfung, ob eine **Datenschutz-Folgenabschätzung** nötig ist, und ggf. deren Durchführung; (6) Dokumentation der **technischen und organisatorischen Maßnahmen**; (7) ob ein **Betriebsrat** besteht und beteiligt werden muss, ggf. dessen Zustimmung; (8) ob ein **Datenschutzbeauftragter** zu benennen bzw. benannt ist; (9) **Löschfristen** für Pläne, Krankeinträge, Änderungsprotokolle, Exporte und Sicherungen; (10) **Information der Beschäftigten** (Informationspflichten); (11) **Verfahren bei Datenschutzverletzungen** einschließlich Meldewegen und Fristen; (12) schriftliche Anweisung zu Freitextfeldern (F14 Nr. 5); dazu aus B.5: Zulässigkeit des dauerhaften Protokollgerüsts, Bewertung des Rückschlusses aus Abwesenheitshinweisen, Fristdauer für bestätigte Hinweise, Umgang mit nie bestätigten Hinweisen, die Fristdauern je Regel aus KA15 und die dort unter „Extern zu prüfen“ genannten Punkte | Projektverantwortlicher, ggf. mit Rechtsberatung | Phase 8 (echte Daten); Löschfristen auch für B11, F18 und das Löschjournal |
| 4 | F15, Import | **Name und Kürzel des Objekts**; Bestätigung, dass **keine weitere Dienstplan-Datenbank** auf anderen Rechnern gepflegt wird; ob die Namen in `src/data/employees.seed.json` **echte Personen** sind (F14 Nr. 11) | Projektverantwortlicher | Phase 8 (für Probeläufe in Phase 6 genügen Platzhalter) |
| 5 | F18, Sicherungen (in beiden Nachprüfungen vervollständigt) | (1) **Anbieter und Konto des Sicherungsziels**, getrennt vom Server-Konto, mit bestätigter **Objektsperre im Compliance-Modus** und Versionierung; (2) **Zugangsdaten**: Ablagezugang für den Server, Lesezugang für Prüfung und Wiederherstellung, Verwaltungszugang mit zweitem Faktor; (3) **verwahrende Person und Vertretung** für den privaten Schlüssel mit **zwei räumlich getrennten Verwahrorten**; (4) **Wiederherstellungsrechner** für die manuellen Proben; (5) **Warnziel** (Empfänger und Kanal; kein Mailversand eingerichtet); (6) **System für die Altersprüfung außerhalb des Servers**; dazu ein Bucket für die Anker der Protokollketten (B.5 KA10); das Ziel muss außerdem **getrennte Buckets mit eigener Standard-Sperrfrist** und getrennte Rechte für Ablage und Sperrfristen unterstützen; (7) wer von den Verwahrern Zugang zum **DNS-Konto** für die Wiederherstellung hat | Projektverantwortlicher | Phase 7 |

Zusätzlich (keine Blockade einer Entscheidung, aber Voraussetzung für Phase 7): eine **lesende Bestandsaufnahme auf dem Server** zur Kollisionsprüfung. Sie umfasst freien UDP-Port, Namen von Containern, Netzen und Volumes, freie Adressbereiche für die vier Dienstplan-Netze, das vorhandene Host-Firewall-Werkzeug und seine Regeln, die externe Netzschnittstelle, die Resolver des Hosts, verfügbaren Arbeitsspeicher (monatliche Probe, F18) sowie die Verfügbarkeit des WireGuard-Kernelmoduls. Sie braucht eine eigene Freigabe.

### F.1 Einstufung aller offenen Voraussetzungen (Ä41)

Stufen: **Kritisch** vor jeder weiteren Entwicklung · **Hoch** vor externem Testbetrieb (Phase 7) · **Mittel** vor Produktivbetrieb (Phase 8) · **Niedrig** spätere Verbesserung.

| Stufe | Voraussetzung |
|---|---|
| Kritisch | K-1: geprüfte, verschlüsselte Sicherung des heutigen Bestands auf einem Datenträger außerhalb dieses PCs |
| Kritisch | K-2: Verwahrung der Passphrase samt Vertretung festgelegt und ein Entschlüsselungsversuch damit bestanden |
| Kritisch | K-3: Arbeitsregel „keine Release-Starts, Entwicklung nur über das Startskript“; Prüfwert der Originaldatenbank mit dem gesicherten Referenzstand verglichen |
| Hoch | Laufwerksverschlüsselung geklärt; unverschlüsselte Kopien und Exporte bereinigt; temporäre Datenbankdateien geprüft und gezielt entfernt; Release-EXE und Installer entfernt |
| Hoch | Blockaden 1, 2 und 5 (DNS, VPN-Personen und -Geräte, Sicherungsziel, Zugänge, Verwahrende, Wiederherstellungsrechner, Warnweg, externe Altersprüfung); freigegebene lesende Bestandsaufnahme auf dem Server |
| Mittel | Blockade 3 (Recht, Datenschutz, Fristen); Blockade 4 (Objektname und -kennung, keine zweite Datenbank, Seed-Namen bzw. deren Ersatz) |
| Niedrig | Tests räumen ihre temporären Verzeichnisse selbst auf; Release-Builds technisch gegen versehentlichen Zugriff absichern; ältere Sicherungen testweise zurückspielen |

Für die **Freigabe von Phase 2** fehlen die ausdrückliche Freigabe des Projektverantwortlichen und K-1 bis K-3. Eine Fachentscheidung wird nicht benötigt (K5).

---

*Ende des Entscheidungsberichts.*
