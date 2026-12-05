# Rollen- und Berechtigungsmatrix

Status: Konzept aus Phase 1, überarbeitet nach der Abschlussprüfung (Korrekturen K1, K2, K9). Nichts ist implementiert.

**Verbindlich** sind nur die vier Rollen und die von Ihnen vorgegebenen Rechte. Jede Zelle, die darüber hinausgeht – auch ein Verbot oder eine Einschränkung –, ist in der Spalte „Offen“ mit **NEU – ENTSCHEIDUNG ERFORDERLICH** gekennzeichnet. Der dort gezeigte Wert ist ein **Vorschlag, keine Entscheidung**. Die Kennungen B1–B16 sind in Abschnitt 10 erklärt, F1–F9 im [Architekturbericht](../phase-1-architecture-report.md).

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

**Auslegung für SA:** „Systemweiter Zugriff auf alle Objekte“ wird als volles Lese- und Bearbeitungsrecht verstanden. **NEU – ENTSCHEIDUNG ERFORDERLICH** (B13); das gilt für alle SA-Zellen ohne ausdrückliche Vorgabe.

## 2. Objekte, Konten, System

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Zugewiesene Objekte sehen und wechseln | L | ✔ | ✔ | ✔ | ✔ | Vorgabe |
| Objekte anlegen, bearbeiten, deaktivieren | E B Lö | ✔ | – | – | – | Vorgabe |
| Bundesland und Standortdaten ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B14) |
| Systemeinstellungen ändern | V | ✔ | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B14) |
| Unternehmensweite Sondertage pflegen | E B Lö | ✔ | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B14) |
| …ansehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B14) |
| Benutzer und Rollen verwalten, OL und DV ernennen | V | ✔ | – | – | – | Vorgabe |
| Mitarbeiterkonten anlegen und deaktivieren | E Lö | ✔ | ✔ | – | – | Vorgabe |
| …nur Konten mit Stammobjekt beim OL und ohne Leitungsrolle | V | – | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B7) |
| Passwort anderer zurücksetzen | V | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B7) |
| Eigenes Passwort und eigene Sitzungen | B | ✔ | ✔ | ✔ | ✔ | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B9) |
| Sicherheits- und Anmeldeprotokoll | L | ✔ | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B9) |
| Änderungsprotokoll | L | ✔ | Objekt | Dienstplan | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B9) |

Vorschlag ohne eigene Kennung, ebenfalls **NEU – ENTSCHEIDUNG ERFORDERLICH** (B13): Es bleibt immer mindestens ein aktiver Systemadministrator; niemand gibt sich selbst höhere Rechte.

**Begründung zu B7:** Ohne Begrenzung könnte ein Objektleiter über das Zurücksetzen eines Passworts Zugang zu einem anderen Objekt erlangen.

## 3. Mitarbeiter

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Mitarbeiter des Objekts sehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (B6) |
| Mitarbeiter anlegen und bearbeiten | E B | ✔ | ✔ | – | – | Vorgabe (OL) |
| Mitarbeiter deaktivieren (wirkt in **allen** Objekten) | Lö | ✔ | nur Stammobjekt | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B16) |
| Zuordnung zum eigenen Objekt beenden | Lö | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B16) |
| Zuordnung zu weiteren Objekten | V | ✔ | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F3) |
| Stammdaten gemeinsamer Mitarbeiter | B | ✔ | nur Stammobjekt | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F2) |
| Eigene Daten sehen | L | – | – | – | eigen | Vorgabe |
| Eigene Kontaktdaten ändern | B | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (Vorgabe: „gegebenenfalls“) (B8) |
| Vertragsangaben, Arbeitstage, Urlaubsanspruch ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B15) |
| Einsatzberechtigungen verwalten | V | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B2) |
| Eigene Einsatzberechtigungen sehen | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B8) |
| Ausschluss von der Automatik ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B2) |

**Zum Ausschluss von der Automatik (K1):** Die frühere Fassung erlaubte ihn dem DV in der Tabelle, aber nicht in der Befehlszuordnung. Er wird heute über `update_employee` gespeichert (`employee.manage`). Vorschlag ist „DV –“. Entscheiden Sie anders, braucht der Ausschluss eine eigene Befugnis; der DV darf dadurch nicht die allgemeine Mitarbeiterbearbeitung erhalten.

## 4. Zugriff auf persönliche Daten (je Datenfeld)

Der Zugriff von MA auf die eigenen Daten und der Ausschluss fremder Daten entsprechen Ihrer Vorgabe. Die Aufteilung je Datenfeld ist insgesamt **NEU – ENTSCHEIDUNG ERFORDERLICH** (B6, B8).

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

Das Verbergen der internen Notiz vor der betroffenen Person berührt Auskunftsrechte und ist mit den Datenschutzfragen (F14) zu klären.

## 5. Katalog und Objekteinstellungen

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Objekteinstellungen (Planung, Feiertage, Sondertage des Objekts) | L E B Lö | ✔ | ✔ | – | – | Vorgabe (OL) |
| …ansehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (F7) |
| Schichtdefinitionen und Positionen pflegen | E B Lö | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B1, F7) |
| …ansehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (F7) |

## 6. Dienstpläne, Freigabe, Historie

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Dienstplan bearbeiten | L B | ✔ | ✔ | ✔ | – | Vorgabe |
| Dienstplan und Entwürfe erstellen | E | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B4) |
| Einträge und Entwürfe löschen oder verwerfen | Lö | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B4) |
| Entwurf in den Dienstplan übernehmen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F7, B4) |
| Krankmeldung erfassen | E B | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B5) |
| **Endgültig freigeben** | F | ✔ | ✔ | **–** | **–** | Vorgabe |
| Freigabe zurückziehen | F | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F8) |
| Eigene Dienste sehen | L | – | – | – | eigen | Vorgabe |
| …nur freigegebene Fassungen | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F6) |
| Dienste von Kollegen | L | ✔ | ✔ | ✔ | – | Vorgabe (MA: keine fremden Daten) |
| Export (Excel, PDF) | L | ✔ | ✔ | ✔ | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B10) |

Jede Freigabe und Rücknahme speichert Benutzer-ID, Benutzername, Rolle im Moment der Aktion, Objekt, Zeitpunkt und Prüfbericht. Für den Systemadministrator ist das Ihre Vorgabe; die Ausdehnung auf OL ist ein Vorschlag.

### Historische Dienstpläne (K9)

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Frühere Pläne des Objekts | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Freigabehistorie (Versionen, wer, wann, Grund) | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Eigene frühere Dienste, auch nach Ende der Zuordnung | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Frühere Pläne ändern oder löschen | B Lö | nach Rücknahme | nach Rücknahme | nur ohne Freigabe | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |

**[offen]** Ein Monat ohne Freigabe ist heute beliebig änderbar, auch rückwirkend. Ob es eine zeitliche Sperre geben soll und wie lange alte Pläne aufbewahrt werden (F14), ist nicht entschieden.

## 7. Urlaub und Wünsche

| Berechtigung | Akt. | SA | OL | DV | MA | Offen |
|---|---|---|---|---|---|---|
| Urlaubsantrag und Wunsch einreichen | E | – | – | – | eigen | Vorgabe |
| Eigene offene Anträge ändern, zurückziehen | B Lö | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B3) |
| Anträge und Wünsche bearbeiten | L B | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B3) |
| Für Mitarbeiter ohne Konto erfassen | E | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B3) |
| Urlaubseinträge pflegen (stornieren statt löschen) | E B Lö | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B3, F7) |
| Eigene Urlaubseinträge sehen | L | – | – | – | eigen | Vorgabe |
| Urlaub genehmigen oder ablehnen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F7, B3) |
| Wunsch annehmen oder ablehnen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F9) |
| Priorität „Fest“ wählen | E | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F9) |
| Urlaub gemeinsamer Mitarbeiter entscheiden | F | ✔ | nur Stammobjekt | nur Stammobjekt | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F2) |

## 8. Entscheidungen in eigener Sache (K9)

Wer zugleich DV oder OL und Mitarbeiter ist, könnte ohne Regel den eigenen Urlaub oder Wunsch genehmigen, die eigenen Einsatzberechtigungen ändern, sich selbst einplanen und den eigenen Plan freigeben.

| Handlung in eigener Sache | Vorschlag | Offen |
|---|---|---|
| Über eigenen Urlaub oder Wunsch entscheiden | verboten, serverseitig geprüft | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B12) |
| Eigene Rechte oder Einsatzberechtigungen ändern | verboten | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B12) |
| Sich selbst einplanen | erlaubt, protokolliert | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B12) |
| Plan mit eigenen Diensten freigeben (OL) | erlaubt, protokolliert | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B12) |

## 9. Zuordnung der bestehenden 61 Befehle

✓ und – entsprechen den Tabellen oben. Die Spalte „Offen“ nennt, was noch nicht entschieden ist.

| Befugnis | Bestehende Befehle | SA | OL | DV | Offen |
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

## 10. Offene Berechtigungsentscheidungen

| Nr. | Entscheidung | Empfehlung |
|---|---|---|
| B1 | OL pflegt Schichten und Positionen? | ja |
| B2 | OL verwaltet Einsatzberechtigungen und Automatik-Ausschluss? DV den Ausschluss? | OL ja; DV Ausschluss nein |
| B3 | OL bearbeitet und entscheidet Anträge; MA ändert offene; Erfassung für Personen ohne Konto? | alle ja |
| B4 | OL erzeugt, löscht, übernimmt Entwürfe; DV löscht? | ja |
| B5 | Wer erfasst Krankmeldungen? | SA, OL, DV |
| B6 | Welche Mitarbeiterdaten sieht der DV? | wie Abschnitt 4; Alternative: ohne Vertragsangaben und Notiz |
| B7 | Kontenverwaltung des OL begrenzen? | ja |
| B8 | Was sieht und ändert MA an eigenen Daten? | Kontaktdaten ändern; Notiz nicht sichtbar, vorbehaltlich F14 |
| B9 | Wer sieht Protokolle? | wie Abschnitt 2 |
| B10 | Wer darf exportieren? | wie Abschnitt 6 |
| B11 | Zugriff auf alte Pläne? | Planende: alle ihres Objekts; MA: eigene freigegebene, solange das Konto besteht |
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
