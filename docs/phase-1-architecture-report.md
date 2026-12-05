# Phase 1 – Architekturbericht

Stand: 05.12.2026 · Grundlage: Commit `8431873` mit dem uncommitteten Stand aus [Phase 0](phase-0-baseline-report.md)

**Ergebnis:** Das Konzept liegt zur Prüfung vor. Es ist **nicht** implementiert. Mehrere fachliche Fragen sind offen (Abschnitt 9).

**Nachtrag:** Die Korrekturen K1–K11 aus der [Abschlussprüfung](phase-1-final-review.md) sind in diesen Bericht und die Architekturdokumente eingearbeitet. Das Datenmodell ist noch nicht vollständig ausgearbeitet (K11). Die folgende Aussage zu unveränderten Dateien beschreibt den Stand beim Abschluss von Phase 1.

Nur neue Dateien unter `docs\` wurden angelegt. Keine bestehende Datei, Datenbank, Serverkonfiguration oder Update-Funktion wurde geändert; kein Paket installiert, kein Commit, Push, Tag oder Release.

## Dokumente

| Dokument | Inhalt |
|---|---|
| [target-architecture.md](architecture/target-architecture.md) | Gesamtbild, Datenfluss, Betrieb, Offline, Updates |
| [database-schema.md](architecture/database-schema.md) | PostgreSQL-Modell |
| [role-permission-matrix.md](architecture/role-permission-matrix.md) | vier Rollen, 61 Befehle |
| [migration-strategy.md](architecture/migration-strategy.md) | SQLite → PostgreSQL |
| [checksum-design.md](architecture/checksum-design.md) | Prüfsummen und Referenztests |
| [security-concept.md](architecture/security-concept.md) | Sicherheit |
| [concurrency-design.md](architecture/concurrency-design.md) | Mehrbenutzerbetrieb |
| [implementation-roadmap.md](architecture/implementation-roadmap.md) | Phasen und Abnahme |

## 1. Zielarchitektur

Browser (React/TypeScript) → Caddy → Rust-API → PostgreSQL 17. Eine Installation, eine Datenbank, viele Objekte. Die vorhandene Planungslogik soll als Rust-Bibliothek weiterverwendet werden; dafür muss sie erst vom Datenzugriff getrennt werden, was heute nicht vollständig der Fall ist ([Befund](architecture/target-architecture.md), K4). Tauri bleibt optional.

## 2. Wichtigste technische Entscheidungen (Vorschläge)

1. Fachlogik herauslösen statt neu schreiben (erfordert Umbau, K4).
2. Bestehende IDs bleiben, Typ `text`.
3. Objekttrennung in API **und** Datenbankschlüsseln.
4. Prüfsumme v1 unverändert, nur auf ein Objekt eingegrenzt; v2 zusätzlich; Manipulationsschutz getrennt durch Siegel.
5. Serverseitige Sitzungen mit Cookie, kein Token im Browser-Speicher.
6. Versionsprüfung statt Bearbeitungssperren.
7. Keine automatische Verarbeitung beim Öffnen.
8. Kein Parallelbetrieb mit Synchronisation.

## 3. Datenbankmodell

Das Modell ist eine Übersicht, noch kein vollständiges SQL (K11).

Global: Konten, Mitarbeiter, Urlaub, Kontingente, Arbeitstage. Je Objekt: Zuordnungen, Rollen, Katalog, Berechtigungen, Pläne, Wünsche, Entwürfe, Freigaben, Einstellungen. Neu sind unter anderem `sites`, `employee_site_assignments`, `site_roles`, `schedule_months`, `vacation_requests`, `audit_log`, `sessions`. Ein Mitarbeiter hat höchstens einen Eintrag je Tag, über alle Objekte.

## 4. Berechtigungskonzept

Systemadministrator überall; Objektleiter und Dienstplanverantwortliche je Objekt, beliebig viele; Mitarbeiter nur eigene Daten. Freigeben dürfen nur Systemadministrator und Objektleiter. Ergänzungen und Einschränkungen gegenüber der Vorgabe sind in der Matrix mit **NEU – ENTSCHEIDUNG ERFORDERLICH** markiert (B1–B16, F1–F9) und **noch nicht bestätigt**. Dazu gehören Entscheidungen in eigener Sache und der Zugriff auf alte Pläne (K9).

## 5. Migrationsstrategie

Geprüfte Kopie → Analyse → Probelauf mit Rollback → Import in einer Transaktion → Vergleich von IDs, Zahlen, Inhalten, fachlichen Ergebnissen und Prüfsummen. Der Bestand wird einem Objekt zugeordnet, **alle** Mitarbeiter inklusive inaktiver. Keine erfundenen Anträge, Konten oder Verifizierungen.

## 6. Prüfsummenkonzept

**Bestätigt:** Die heutige Prüfsumme ist global; ein zweites Objekt macht Entwürfe des ersten ungültig (mit dem unveränderten Rust-Code nachgewiesen).

**Lösung:** Eingrenzung auf das Objekt. Dabei bleibt der bisherige Wert byte-genau erhalten, auch wenn ein zweites Objekt existiert.

**Zuordnungen (K3, entschieden):** „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ ([Prüfsummen](architecture/checksum-design.md) 4.1.1). Offen sind nur Umsetzungsdetails (4.1.2); die Referenztests setzen die Entscheidung noch nicht um.

**Referenztests:** 12 von 12 bestanden, darunter die Nachrechnung des echten Januar-Entwurfs aus der Sicherung. Sie prüfen ein JavaScript-Referenzmodell, dessen Vergleichswerte vom Rust-Code stammen – noch keinen Servercode.

**Weitere Befunde:** Wünsche und ältere Dienste gehen nicht ein; Trennzeichen sind nicht maskiert; ein neues Einstellungsfeld würde offene Entwürfe veralten lassen; `content_hash` wird nie nachgeprüft.

## 7. Sicherheitskonzept

Argon2id, serverseitige Sitzungen, CSRF-Token zusätzlich zu `SameSite`, Zertifikate und Client-IP hinter Caddy (K8), Rechteprüfung je Anfrage und Objekt, Rate Limiting in der Anwendung, CSP und Header, unveränderliche Protokolle, minimale Datenbankrechte, Trennung von RoadPilot (mit Grenzen bei Netzen und gemeinsamer Datenbankinstanz, K6, K7; `bosch.bz` gehört ausschließlich dem Dienstplan, K10). Aus der früheren Implementierung sind vor allem die zentrale Rechtetabelle mit Vollständigkeitstest, das Sitzungsprinzip und die Protokollfelder wiederverwendbar.

## 8. Mehrbenutzerkonzept

Eine Transaktion je Änderung, `row_version` mit 409 bei Konflikt, Idempotenzschlüssel, Monatszeile als Sperranker, `SERIALIZABLE` für Übernahme und Freigabe, ein Datenstand für den Generator.

**Befunde im heutigen Code:** Prüfen und Schreiben sind an mehreren Stellen getrennt; der Generator lädt Daten und Prüfsumme nicht aus einem Stand; ein gelöschter automatischer „Frei“-Eintrag entsteht beim nächsten Programmstart erneut. Diese Verhaltensweisen bestehen heute und wurden nicht geändert.

## 9. Offene Fragen

Alle folgenden Punkte sind **nicht abschließend geklärt**.

### Vor Phase 3 und 4 zu entscheiden

Für Phase 2 ist keine dieser Fragen nötig, solange sie das Verhalten nicht ändert (K5). F1–F5 werden vor Phase 3 gebraucht, F6–F9 vor Phase 4. Hinzu kommen die Berechtigungsfragen B1–B16. Die Zuordnungsregel (K3) ist entschieden; vor Phase 3 sind noch ihre Umsetzungsdetails zu klären.

| Nr. | Frage | Empfehlung |
|---|---|---|
| F1 | Wie wirken Dienste anderer Objekte bei gemeinsamen Mitarbeitern? | nicht in die Prüfsumme; anonym als Belegung; Prüfung bei Übernahme und Freigabe |
| F2 | Wer pflegt Stammdaten und entscheidet Urlaub bei mehreren Objekten? | Stammobjekt |
| F3 | Wer ordnet Mitarbeiter weiteren Objekten zu? | nur Systemadministrator (Objektleiter dürfen fremde Mitarbeiter nicht durchsuchen) |
| F4 | Soll ein „Frei“ in Objekt A den Tag auch für Objekt B belegen? | zunächst ja (wie die heutige Regel); Alternative: nur Arbeitsdienste und Abwesenheiten sperren |
| F5 | Gelten Höchststunden, Ruhezeiten und Fairness objektübergreifend? | Stunden und Ruhezeiten ja, Fairness je Objekt |
| F6 | Sehen Mitarbeiter nur freigegebene Pläne, und Kollegen? | nur freigegebene eigene Dienste. **Hinweis:** Heute ist kein Plan freigegeben |
| F7 | Darf der Dienstplanverantwortliche Katalog und Objekteinstellungen ändern, Urlaub genehmigen, Entwürfe übernehmen? | Katalog/Einstellungen nur lesen; Urlaub und Übernahme ja |
| F8 | Wer darf eine Freigabe zurückziehen? | wie Freigeben: Systemadministrator und Objektleiter |
| F9 | Wie werden Freiwünsche verarbeitet, und wer darf „Fest“ wählen? | bei Annahme; „Fest“ nur durch Planende |

### Vor dem Serverbetrieb zu klären

| Nr. | Frage | Stand |
|---|---|---|
| F10 | Wie wird der Zugriff intern gehalten? | Empfehlung VPN |
| F11 | Liefert `bosch.bz` das Frontend? Teilt RoadPilot PostgreSQL, Netze und Caddy? | **ungeprüft**, Server nicht kontaktiert |
| F12 | Wie werden Updates ohne öffentliches Repository verteilt? | Empfehlung eigener Server |
| F13 | Zweiter Faktor, Sitzungsdauer, Zurücksetzen ohne E-Mail? | Vorschläge im Sicherheitskonzept |
| F14 | Datenschutz, Löschfristen, Mitbestimmung? | offen |
| F15 | Name des ersten Objekts? Gibt es Datenbanken auf weiteren Rechnern? | offen seit Phase 0 |
| F16 | Bleibt nach der Umstellung ein lokaler Modus? | Empfehlung nein |
| F17 | Soll Prüfsumme v2 auch Wünsche und Rückblick erfassen? | zunächst nein |
| F18 | Wohin gehen die Sicherungen außerhalb des Servers? | offen |

Außerdem ungeprüft: Eigentümerrechte der Datenbankrolle `dienstplan_app`, alle übrigen Serverangaben, und ob der Generator auf anderer Plattform bei gleichem Startwert denselben Plan erzeugt.

## 10. Risiken

| Risiko | Gegenmaßnahme |
|---|---|
| Auftrennung von `repository.rs` und `release.rs` verändert unbemerkt Verhalten | Vergleichstests **vor** dem Umbau |
| Datenleck zwischen Objekten | doppelte Absicherung, Tests mit fremden IDs |
| Bestehende Prüfsummen werden ungültig | Pflichtvergleich beim Import, v1 eingefroren |
| Änderungen in der lokalen App während der Umstellung | Änderungssperre, Prüfsumme der Quelle |
| Öffentliche Domains machen die Anwendung versehentlich erreichbar | interner Zugang vor erstem Deployment |
| Update-Funktion uncommittet, Sicherungen auf demselben Laufwerk (aus Phase 0) | behoben: Branch gepusht, verschlüsselte Sicherung auf zweiter Festplatte; Sicherung regelmäßig wiederholen |
| Entwicklung auf der echten Datenbank | `DIENSTPLAN_DB_PATH` auf Kopie |
| Umfang der Umstellung | kleine Phasen mit Abnahme |

## 11. Empfohlene Reihenfolge

1. Update-Stand sichern und Sicherung auf zweiten Datenträger (mit Freigabe erledigt, [Ausführungsbericht](phase-1-approval-execution-report.md)).
2. Phase 2 nach eigener Freigabe: Verhalten durch Tests festschreiben, dann Fachlogik herauslösen.
3. F1–F5, F15, F17, B16 entscheiden und vollständiges SQL prüfen.
4. Phase 3 PostgreSQL → 4 API und Sicherheit → 5 Weboberfläche; Phase 6 Import parallel ab Phase 3.
5. Vor Phase 7 F10, F11, F14, F18 klären. Phase 7 interner Testbetrieb, Phase 8 Umstellung, Phase 9 Mitarbeiterzugang.

**Phase 2 wird nicht ohne ausdrückliche Freigabe begonnen.**
