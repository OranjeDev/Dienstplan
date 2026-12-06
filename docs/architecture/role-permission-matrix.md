# Rollen- und Berechtigungsmatrix

Status: an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). Nichts ist implementiert. **Weicht etwas ab, gilt der Bericht.**

Alle Zellen sind **verbindlich**: Sie folgen aus den Vorgaben oder aus den Entscheidungen B1–B16 und F1–F9 des Berichts. Die Spalte „Grundlage“ nennt die Quelle.

## 1. Rollen und Reichweite

| Kürzel | Rolle | Reichweite | Gespeichert als |
|---|---|---|---|
| SA | Systemadministrator | alle Objekte | `users.is_system_admin` |
| OL | Objektleiter | zugewiesene Objekte | `site_roles` |
| DV | Dienstplanverantwortlicher | zugewiesene Objekte | `site_roles` |
| MA | Mitarbeiter | eigene Daten in zugewiesenen Objekten | Konto mit Mitarbeiterbezug und Zuordnung |

Eine Person kann je Objekt verschiedene Rollen haben und zugleich Mitarbeiter sein. Die Rechte gelten **je Objekt**: OL in Objekt A hat in Objekt B nichts außer dem, was die dortige Rolle erlaubt.

**Lesart:** ✔ erlaubt · – nicht erlaubt · eigen = nur eigene Daten.
**Aktionen:** L Lesen · E Erstellen · B Bearbeiten · Lö Löschen/Deaktivieren · F Freigeben/Entscheiden · V Verwalten

**Auslegung für SA:** „Systemweiter Zugriff auf alle Objekte“ ist ein volles Lese- und Bearbeitungsrecht, protokolliert mit der Rolle SA (B13). Die Regeln zur eigenen Sache (Abschnitt 8) gelten auch für den SA.

## 2. Objekte, Konten, System

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Zugewiesene Objekte sehen und wechseln | L | ✔ | ✔ | ✔ | ✔ | Vorgabe |
| Objekte anlegen, bearbeiten, deaktivieren | E B Lö | ✔ | – | – | – | Vorgabe |
| Bundesland und Standortdaten ändern | B | ✔ | ✔ | – | – | entschieden (OL) (B14) |
| Systemeinstellungen ändern | V | ✔ | – | – | – | entschieden (B14) |
| Unternehmensweite Sondertage pflegen | E B Lö | ✔ | – | – | – | entschieden (B14) |
| …ansehen | L | ✔ | ✔ | ✔ | – | entschieden (OL, DV) (B14) |
| Benutzer und Rollen verwalten, OL und DV ernennen | V | ✔ | – | – | – | Vorgabe |
| Mitarbeiterkonten anlegen und deaktivieren | E Lö | ✔ | ✔ | – | – | Vorgabe |
| …nur Konten mit Stammobjekt beim OL und ohne Leitungsrolle | V | – | ✔ | – | – | entschieden (B7) |
| Passwort anderer zurücksetzen | V | ✔ | ✔ | – | – | entschieden (OL) (B7) |
| Eigenes Passwort und eigene Sitzungen | B | ✔ | ✔ | ✔ | ✔ | entschieden (B9) |
| Sicherheits- und Anmeldeprotokoll | L | ✔ | – | – | eigen | entschieden (B9) |
| Änderungsprotokoll | L | ✔ | Objekt | Dienstplan | – | entschieden (OL, DV) (B9) |

Es bleibt immer mindestens ein aktiver Systemadministrator; niemand gibt sich selbst höhere Rechte (B13). Befugnisse: `system.settings` (SA), `site.profile` (SA, OL), `site.admin` (SA), `audit.read.all` (SA), `audit.read.site` (OL), `audit.read.schedule` (DV).

**Begründung zu B7:** Ohne Begrenzung könnte ein Objektleiter über das Zurücksetzen eines Passworts Zugang zu einem anderen Objekt erlangen.

## 3. Mitarbeiter

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Mitarbeiter des Objekts sehen | L | ✔ | ✔ | ✔ | – | entschieden (DV) (B6) |
| Mitarbeiter anlegen und bearbeiten | E B | ✔ | ✔ | – | – | Vorgabe (OL); Stammdaten nur im Stammobjekt (F2) |
| Mitarbeiter deaktivieren (wirkt in **allen** Objekten) | Lö | ✔ | nur Stammobjekt | – | – | entschieden (B16) |
| Zuordnung zum eigenen Objekt befristen oder beenden (`assignment.end`) | Lö | ✔ | ✔ | – | – | entschieden (B16) |
| Zuordnungen anlegen, verlängern, reaktivieren, stornieren, Stammobjekt (`assignment.manage`) | V | ✔ | – | – | – | entschieden (F3) |
| Stammdaten gemeinsamer Mitarbeiter | B | ✔ | nur Stammobjekt | – | – | entschieden (F2) |
| Eigene Daten sehen | L | – | – | – | eigen | Vorgabe |
| Eigene Kontaktdaten ändern | B | – | – | – | eigen | entschieden (Vorgabe: „gegebenenfalls“) (B8) |
| Vertragsangaben, Arbeitstage, Urlaubsanspruch ändern | B | ✔ | nur Stammobjekt | – | – | entschieden (OL, DV) (B15) |
| Einsatzberechtigungen verwalten | V | ✔ | ✔ | ✔ | – | DV Vorgabe; entschieden (OL) (B2) |
| Eigene Einsatzberechtigungen sehen | L | – | – | – | eigen | entschieden (B8) |
| Ausschluss von der Automatik ändern | B | ✔ | ✔ | – | – | entschieden (OL, DV) (B2) |

**Zum Ausschluss von der Automatik (K1, B2):** Der DV darf ihn nicht ändern. Er hat die eigene Befugnis `employee.autoexclude` (SA, OL).

## 4. Zugriff auf persönliche Daten (je Datenfeld)

Der Zugriff von MA auf die eigenen Daten und der Ausschluss fremder Daten entsprechen Ihrer Vorgabe. Die Aufteilung je Datenfeld ist entschieden (B6, B8). Sichtbar ist, wer im Objekt einen nicht stornierten Zeitraum hat, dessen `valid_to` leer ist oder frühestens am ersten Tag des Vormonats liegt; für den OL des Stammobjekts außerdem jede Person mit diesem Stammobjekt.

| Datenfeld | SA | OL | DV | MA (eigen) | Anderes Objekt bei gemeinsamem Mitarbeiter |
|---|---|---|---|---|---|
| Name | ✔ | ✔ | ✔ | ✔ | ✔ |
| Personalnummer | ✔ | ✔ | ✔ | ✔ | ✔ |
| E-Mail, Telefon (neu) | ✔ | ✔ | ✔ | ✔ | ✔ |
| Vertragsart, Arbeitstage | ✔ | ✔ | ✔ | ✔ | – (nur Stammobjekt) |
| Interne Notiz | ✔ | ✔ | ✔ | – | – |
| Ausschlussgrund | ✔ | ✔ | ✔ | – | nur der eigene |
| Urlaub | ✔ | ✔ | ✔ | ✔ | als „abwesend“ |
| Krankheit | ✔ | ✔ | ✔ | ✔ | als „abwesend“, ohne Art |
| Dienste in anderem Objekt | ✔ | – | – | ✔ | als „belegt“ mit Zeitraum (F1) |

Die interne Notiz und der Ausschlussgrund erscheinen nicht in der Oberfläche der betroffenen Person, werden aber bei einer Auskunft vollständig mitgeteilt (B8). Dienste anderer Objekte erhalten Generator und Prüfung nur als anonyme Belegung (F1).

**Abwesenheitshinweise** (B5, R1, R2, Bericht B.5 KA7):

| Handlung | SA | OL | DV | MA |
|---|---|---|---|---|
| Neutralen **offenen** Hinweis mit Name und Tag sehen, auch in der Freigabeprüfung („Verfügbarkeit an diesem Tag prüfen“, auch außerhalb der Sichtbarkeit oben) | ✔ | ✔ | ✔ | – |
| Vollständigen Hinweis sehen (Status, „bestätigt am/von“, Kennzeichen, bestätigte Hinweise); der DV sieht bestätigte Hinweise gar nicht | ✔ | ✔ | – | – |
| Bestätigen (`absence_notice.confirm`), nie in eigener Sache | ✔ | ✔ | – | – |
| Auslöser im Protokoll sehen (handelnde Person, Rolle, Anfrage-ID, IP des Anlage-Eintrags) | ✔ | – | – | – |

## 5. Katalog und Objekteinstellungen

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Objekteinstellungen (Planung, Feiertage, Sondertage des Objekts) | L E B Lö | ✔ | ✔ | – | – | Vorgabe (OL) |
| …ansehen | L | ✔ | ✔ | ✔ | – | entschieden (DV) (F7) |
| Schichtdefinitionen und Positionen pflegen | E B Lö | ✔ | ✔ | – | – | entschieden (OL, DV) (B1, F7) |
| …ansehen | L | ✔ | ✔ | ✔ | – | entschieden (DV) (F7) |

## 6. Dienstpläne, Freigabe, Historie

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Dienstplan bearbeiten | L B | ✔ | ✔ | ✔ | – | Vorgabe |
| Dienstplan und Entwürfe erstellen | E | ✔ | ✔ | ✔ | – | DV Vorgabe; entschieden (OL) (B4) |
| Einträge und Entwürfe löschen oder verwerfen | Lö | ✔ | ✔ | ✔ | – | entschieden (B4) |
| Entwurf in den Dienstplan übernehmen | F | ✔ | ✔ | ✔ | – | entschieden (F7, B4) |
| Krankmeldung erfassen | E B | ✔ | ✔ | ✔ | – | entschieden (B5) |
| **Endgültig freigeben** | F | ✔ | ✔ | **–** | **–** | Vorgabe |
| Freigabe zurückziehen | F | ✔ | ✔ | – | – | entschieden (F8) |
| Archivierten Monat wieder öffnen (`month.reopen`), mit Pflichtgrund | F | ✔ | ✔ | – | – | Eigentümerentscheidung (B11) |
| Eigene Dienste sehen | L | – | – | – | eigen | Vorgabe |
| …nur freigegebene Fassungen | L | – | – | – | eigen | entschieden (F6) |
| Dienste von Kollegen | L | ✔ | ✔ | ✔ | – | Vorgabe (MA: keine fremden Daten) |
| Export (Excel, PDF) | L | ✔ | ✔ | ✔ | eigen | entschieden (B10) |

Jede Freigabe und Rücknahme speichert Benutzer-ID, Benutzername, Rolle im Moment der Aktion, Objekt, Zeitpunkt und Prüfbericht (F8); jede Freigabe ist versiegelt.

### Historische Dienstpläne (K9)

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Frühere Pläne des Objekts | L | ✔ | ✔ | ✔ | – | entschieden (B11) |
| Freigabehistorie (Versionen, wer, wann, Grund) | L | ✔ | ✔ | ✔ | – | entschieden (B11) |
| Eigene frühere Dienste, auch nach Ende der Zuordnung | L | – | – | – | eigen | entschieden (B11) |
| Frühere Pläne ändern oder löschen | B Lö | nach Rücknahme; älter als Vormonat nur mit Begründung | wie SA | nur ohne Freigabe und nicht vor dem Vormonat | – | entschieden (B11) |

Die zeitliche Sperre ist entschieden (B11). **Archivmonate** (nach Fristablauf) sind gesperrt (`MONTH_ARCHIVED`, Bericht B.5 KA6). SA und OL können sie mit Pflichtgrund wieder öffnen; bis zur neuen Freigabe ändern nur SA und OL (KA13). Sind produktive Inhalte gelöscht, öffnet niemand mehr, auch nicht der SA. Rechte je Monatszustand: Bericht B.5 KA14. Die Aufbewahrungsdauer ist blockiert (Blockade 3).

## 7. Urlaub und Wünsche

| Berechtigung | Akt. | SA | OL | DV | MA | Grundlage |
|---|---|---|---|---|---|---|
| Urlaubsantrag und Wunsch einreichen | E | – | – | – | eigen | Vorgabe |
| Eigene offene Anträge ändern, zurückziehen | B Lö | – | – | – | eigen | entschieden (B3) |
| Anträge und Wünsche bearbeiten | L B | ✔ | ✔ | ✔ | – | DV Vorgabe; entschieden (OL) (B3) |
| Für Mitarbeiter ohne Konto erfassen | E | ✔ | ✔ | ✔ | – | entschieden (B3) |
| Urlaubseinträge pflegen (stornieren statt löschen) | E B Lö | ✔ | ✔ | ✔ | – | entschieden (OL, DV) (B3, F7) |
| Eigene Urlaubseinträge sehen | L | – | – | – | eigen | Vorgabe |
| Urlaub genehmigen oder ablehnen | F | ✔ | ✔ | ✔ | – | entschieden (F7, B3) |
| Wunsch annehmen oder ablehnen | F | ✔ | ✔ | ✔ | – | entschieden (F9) |
| Priorität „Fest“ wählen | E | ✔ | ✔ | ✔ | – | entschieden (F9) |
| Urlaub gemeinsamer Mitarbeiter entscheiden | F | ✔ | nur Stammobjekt | nur Stammobjekt | – | entschieden (F2) |

**Archivmonate:** Urlaubseinträge, Anträge und Wünsche, die einen archivierten Monat berühren, kann keine Rolle ändern (`MONTH_ARCHIVED`, Bericht B.5 KA6). Das Löschen nach Fristablauf und die Pseudonymisierung sind keine Befugnis der Anwendung (KA15).

## 8. Entscheidungen in eigener Sache (K9)

Wer zugleich DV oder OL und Mitarbeiter ist, könnte ohne Regel den eigenen Urlaub oder Wunsch genehmigen, die eigenen Einsatzberechtigungen ändern, sich selbst einplanen und den eigenen Plan freigeben.

| Handlung in eigener Sache | Regel | Grundlage |
|---|---|---|
| Über eigenen Urlaub oder Wunsch entscheiden | verboten, serverseitig geprüft | entschieden (B12) |
| Eigene Rechte, Einsatzberechtigungen, Ausschluss, Vertragsangaben, Urlaubsanspruch, Zuordnungen oder Stammobjekt ändern; eigene Urlaubseinträge; „Fest“ für sich; Abwesenheitshinweis zur eigenen Person bestätigen | verboten | entschieden (B12) |
| Sich selbst einplanen | erlaubt, protokolliert | entschieden (B12) |
| Plan mit eigenen Diensten freigeben (OL) | erlaubt, protokolliert | entschieden (B12) |

## 9. Zuordnung der bestehenden 61 Befehle

✓ und – entsprechen den Tabellen oben. Die letzte Spalte nennt die Grundlage.

| Befugnis | Bestehende Befehle | SA | OL | DV | Grundlage |
|---|---|---|---|---|---|
| `employee.read` | `get_employees` | ✓ | ✓ | ✓ | B6 |
| `employee.manage` | `create_employee`, `update_employee` (ohne Ausschlussfelder), `delete_employee` (künftig deaktivieren) | ✓ | ✓ | – | B16 |
| `employee.autoexclude` (neu) | Ausschlussfelder aus `update_employee` | ✓ | ✓ | – | B2 |
| `wish.read` / `wish.manage` | `get_free_requests`, `create_/update_/delete_free_request` | ✓ | ✓ | ✓ | B3 |
| `schedule.read` | `get_shifts`, `get_month_schedule` | ✓ | ✓ | ✓ | – |
| `schedule.edit` | `create_/update_/delete_shift` | ✓ | ✓ | ✓ | B4 (Löschen) |
| `sickness.record` | `record_sickness` | ✓ | ✓ | ✓ | B5 |
| `draft.manage` | `check_planning_feasibility`, `generate_/list_/get_/validate_/revalidate_/discard_/delete_schedule_draft`, `update_draft_assignment`, `update_position_draft` | ✓ | ✓ | ✓ | B4 |
| `draft.apply` | `apply_schedule_draft` | ✓ | ✓ | ✓ | F7, B4 |
| `release.read` / `release.check` | `get_month_releases`, `check_draft_release`, `check_plan_release` | ✓ | ✓ | ✓ | B11 |
| `release.approve` | `approve_draft_release`, `approve_plan_release` | ✓ | ✓ | **–** | Vorgabe |
| `release.withdraw` | `withdraw_release` | ✓ | ✓ | – | F8 |
| `month.reopen` (neu) | kein bestehender Befehl | ✓ | ✓ | – | B11 |
| `export` | `save_schedule_xlsx`, `save_schedule_pdf` | ✓ | ✓ | ✓ | B10 |
| `vacation.read` / `vacation.decide` | `get_vacation_overview`, `preview_vacation`, `create_/update_/cancel_vacation_entry` | ✓ | ✓ | ✓ | F7, B3 |
| `contract.manage` | `set_employee_work_week`, `set_vacation_entitlement` | ✓ | ✓ | – | B15 |
| `site.settings` | `set_holiday_settings`, `set_bank_holiday_settings`, `add_/delete_special_day`, `save_/reset_planning_settings` | ✓ | ✓ | – | F7 |
| `site.settings.read` | `get_bank_holiday_settings`, `get_planning_settings`, `get_catalog_overview` | ✓ | ✓ | ✓ | F7 (DV) |
| `catalog.manage` | `create_/update_/delete_shift_definition`, `set_shift_definition_active`, `create_/update_/delete_position`, `set_position_active` | ✓ | ✓ | – | B1, F7 |
| `permission.manage` | `get_permission_matrix`, `set_position_permission`, `set_position_permissions` | ✓ | ✓ | ✓ | B2 (OL) |
| entfällt / öffentlich | `database_startup_error` (wird zum Zustands-Endpunkt) | | | | |

`employee.autoexclude` und `sickness.record` sind gegenüber der früheren Fassung eigene Befugnisse, damit B2 und B5 unabhängig entschieden werden können.

MA erhält **keinen** dieser Befehle. Für Mitarbeiter gibt es eigene Endpunkte (`/me/…`), die ausschließlich aus der Sitzung wissen, um wen es geht, und nie eine Mitarbeiter-ID vom Client annehmen.

**Achtung:** `get_month_schedule` und Entwurfsdetails liefern heute alle Mitarbeiter samt Berechtigungen und Ausschlussgründen. Solche Antworten dürfen Mitarbeiter nie erreichen.

## 10. Berechtigungsentscheidungen (entschieden, Bericht B.3)

| Nr. | Frage | Entscheidung |
|---|---|---|
| B1 | OL pflegt Schichten und Positionen? | ja |
| B2 | OL verwaltet Einsatzberechtigungen und Automatik-Ausschluss? DV den Ausschluss? | OL ja; DV Ausschluss nein |
| B3 | OL bearbeitet und entscheidet Anträge; MA ändert offene; Erfassung für Personen ohne Konto? | alle ja |
| B4 | OL erzeugt, löscht, übernimmt Entwürfe; DV löscht? | ja |
| B5 | Wer erfasst Krankmeldungen? | SA, OL, DV |
| B6 | Welche Mitarbeiterdaten sieht der DV? | wie Abschnitt 4; Abwesenheitshinweis nur neutral mit Name und Tag |
| B7 | Kontenverwaltung des OL begrenzen? | ja |
| B8 | Was sieht und ändert MA an eigenen Daten? | Kontaktdaten ändern; Notiz nicht in der Oberfläche, aber in der Auskunft |
| B9 | Wer sieht Protokolle? | wie Abschnitt 2; Auslöser eines Hinweises nur SA |
| B10 | Wer darf exportieren? | wie Abschnitt 6 |
| B11 | Zugriff auf alte Pläne? | Planende: alle ihres Objekts; MA: eigene freigegebene, solange das Konto besteht; Archivmonate nur nach Wiederöffnung durch SA oder OL änderbar |
| B12 | Entscheidungen in eigener Sache? | wie Abschnitt 8 |
| B13 | Hat SA volle Bearbeitungsrechte? | ja, protokolliert |
| B14 | Systemeinstellungen nur SA; Standortdaten durch OL? | ja |
| B15 | OL ändert Vertragsangaben und Urlaubsanspruch? | ja, für Stammobjekt |
| B16 | Deaktivieren gegenüber Beenden der Zuordnung? | global deaktivieren nur SA oder Stammobjekt |

## 11. Durchsetzung

1. Standard ist **verweigern**. Jeder Endpunkt nennt seine Befugnis an einer zentralen Stelle.
2. Ein Test stellt sicher, dass kein Endpunkt ohne Eintrag existiert (Muster aus der früheren `access.rs`).
3. Prüfung in dieser Reihenfolge: Sitzung → Konto aktiv → Objekt aktiv → Rolle in diesem Objekt → Gegenstand gehört zum Objekt.
4. Fremde oder unbekannte Objekte und Datensätze ergeben dieselbe Antwort (404).
5. Die Oberfläche blendet nur aus; entschieden wird im Server.
6. Für jede Zelle dieser Matrix gibt es einen Test mit erlaubtem und verbotenem Fall.
