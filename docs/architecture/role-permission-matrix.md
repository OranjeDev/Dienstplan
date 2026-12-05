# Rollen- und Berechtigungsmatrix

Status: Konzept aus Phase 1. Die vier Rollen und die in der Vorgabe genannten Rechte sind verbindlich. Mit **\*** markierte Zellen sind Ergänzungen, die die Vorgabe nicht regelt, und müssen bestätigt werden.

## 1. Rollen und Reichweite

| Kürzel | Rolle | Reichweite | Gespeichert als |
|---|---|---|---|
| SA | Systemadministrator | alle Objekte | `users.is_system_admin` |
| OL | Objektleiter | zugewiesene Objekte | `site_roles` |
| DV | Dienstplanverantwortlicher | zugewiesene Objekte | `site_roles` |
| MA | Mitarbeiter | eigene Daten in zugewiesenen Objekten | Konto mit Mitarbeiterbezug und Zuordnung |

Eine Person kann je Objekt verschiedene Rollen haben und zugleich Mitarbeiter sein. Die Rechte gelten **je Objekt**: OL in Objekt A hat in Objekt B nichts außer dem, was die dortige Rolle erlaubt.

**Aktionen:** L Lesen · E Erstellen · B Bearbeiten · D Löschen/Deaktivieren · F Freigeben/Entscheiden · V Verwalten (Rechte, Zuordnungen, Konfiguration)
„–“ kein Zugriff · „eigen“ nur eigene Daten

## 2. System, Objekte, Konten

| Gegenstand | SA | OL | DV | MA |
|---|---|---|---|---|
| Objekte | L E B D V | L (eigene) | L (eigene) | L (eigene, nur Name)\* |
| Systemeinstellungen | L E B V | – | – | – |
| Unternehmensweite Sondertage | L E B D | L | L | – |
| Konten von Systemadministratoren | L E B D V | – | – | – |
| Rollen OL und DV vergeben/entziehen | V | – | – | – |
| Mitarbeiterkonten (anlegen, deaktivieren, Passwort zurücksetzen) | L E B D V | L E B D (Einschränkung unten) | – | – |
| Eigenes Passwort, eigene Sitzungen | B | B | B | B |
| Sicherheits- und Anmeldeprotokoll | L | – | – | eigen: L\* |
| Änderungsprotokoll | L (alle) | L (Objekt)\* | L (Dienstplan des Objekts)\* | – |

Es muss immer mindestens ein aktiver Systemadministrator existieren. Niemand kann sich selbst höhere Rechte geben.

**Einschränkung für Mitarbeiterkonten durch OL\*:** nur Konten, deren **Stammobjekt** er leitet und die keine Rolle OL, DV oder SA haben. Sonst könnte ein Objektleiter über das Zurücksetzen eines Passworts Zugang zu einem anderen Objekt erlangen.

## 3. Mitarbeiter

| Gegenstand | SA | OL | DV | MA |
|---|---|---|---|---|
| Mitarbeiter des Objekts | L E B D | L E B D | L | eigen: L |
| Kontaktdaten | L B | L B | L\* | eigen: L B |
| Vertragsangaben, Arbeitstage | L B | L B (Stammobjekt)\* | L\* | eigen: L |
| Interne Notiz | L B | L B | L\* | – |
| Zuordnung zu **weiteren** Objekten | V | –\* | – | – |
| Ausschluss von der Automatik | B | B | B\* | – |
| Einsatzberechtigungen (Positionen) | V | V | V | eigen: L\* |
| Urlaubsanspruch und Übertrag | L B | L B | L\* | eigen: L |

Für gemeinsam eingesetzte Mitarbeiter ändert nur das Stammobjekt (oder SA) die Stammdaten\*. Das andere Objekt sieht Name, Zuordnung, Berechtigungen im eigenen Objekt und Verfügbarkeit.

## 4. Katalog und Einstellungen je Objekt

| Gegenstand | SA | OL | DV | MA |
|---|---|---|---|---|
| Schichtdefinitionen, Positionen | L E B D | L E B D | L\* | – |
| Planungseinstellungen | L B | L B | L\* | – |
| Feiertags- und Bankfeiertagsoptionen | L B | L B | L\* | – |
| Bundesland und Standortdaten | L B | L\* | L | – |
| Objektspezifische Sondertage | L E B D | L E B D | L\* | – |

## 5. Dienstplan

| Gegenstand | SA | OL | DV | MA |
|---|---|---|---|---|
| Entwürfe (erzeugen, bearbeiten, verwerfen) | L E B D | L E B D | L E B D | – |
| Entwurf in den Dienstplan übernehmen | F | F | F\* | – |
| Dienstplaneinträge | L E B D | L E B D | L E B D | eigen: L, nur freigegeben\* |
| Krankmeldung erfassen | E B | E B | E B\* | –\* |
| **Dienstplan endgültig freigeben** | **F** | **F** | **–** | **–** |
| Freigabe zurückziehen | F | F | –\* | – |
| Freigabehistorie | L | L | L | – |
| Export (Excel, PDF) | ja | ja | ja | eigene Dienste\* |

Jede Freigabe und Rücknahme speichert Benutzer-ID, Benutzername, Rolle im Moment der Aktion, Objekt, Zeitpunkt und Prüfbericht. Das gilt ausdrücklich auch für den Systemadministrator.

## 6. Urlaub und Wünsche

| Gegenstand | SA | OL | DV | MA |
|---|---|---|---|---|
| Urlaubsanträge | L E B F | L E B F | L E B F\* | eigen: L E, zurückziehen solange offen\* |
| Urlaubseinträge | L E B D | L E B D | L E B D\* | eigen: L |
| Dienstplanwünsche | L E B D F | L E B D F | L E B D F | eigen: L E B D solange offen\* |

Die Vorgabe sagt, DV „kann Urlaubsanträge und Dienstplanwünsche bearbeiten“. Hier wird angenommen, dass das **Genehmigen und Ablehnen** einschließt\*. Bei gemeinsam eingesetzten Mitarbeitern entscheidet das Stammobjekt über Urlaub\*.

Kein Löschen bei genehmigtem Urlaub: Er wird storniert.

## 7. Zuordnung der bestehenden 61 Befehle

| Befugnis | Bestehende Befehle | SA | OL | DV |
|---|---|---|---|---|
| `employee.read` | `get_employees` | ✓ | ✓ | ✓ |
| `employee.manage` | `create_employee`, `update_employee`, `delete_employee` (künftig deaktivieren) | ✓ | ✓ | – |
| `wish.read` / `wish.manage` | `get_free_requests`, `create_/update_/delete_free_request` | ✓ | ✓ | ✓ |
| `schedule.read` | `get_shifts`, `get_month_schedule` | ✓ | ✓ | ✓ |
| `schedule.edit` | `create_/update_/delete_shift`, `record_sickness` | ✓ | ✓ | ✓ |
| `draft.manage` | `check_planning_feasibility`, `generate_/list_/get_/validate_/revalidate_/discard_/delete_schedule_draft`, `update_draft_assignment`, `update_position_draft` | ✓ | ✓ | ✓ |
| `draft.apply` | `apply_schedule_draft` | ✓ | ✓ | ✓\* |
| `release.read` / `release.check` | `get_month_releases`, `check_draft_release`, `check_plan_release` | ✓ | ✓ | ✓ |
| `release.approve` | `approve_draft_release`, `approve_plan_release` | ✓ | ✓ | **–** |
| `release.withdraw` | `withdraw_release` | ✓ | ✓ | –\* |
| `export` | `save_schedule_xlsx`, `save_schedule_pdf` | ✓ | ✓ | ✓ |
| `vacation.read` / `vacation.decide` | `get_vacation_overview`, `preview_vacation`, `create_/update_/cancel_vacation_entry` | ✓ | ✓ | ✓ |
| `contract.manage` | `set_employee_work_week`, `set_vacation_entitlement` | ✓ | ✓ | –\* |
| `site.settings` | `set_holiday_settings`, `set_bank_holiday_settings`, `add_/delete_special_day`, `save_/reset_planning_settings` | ✓ | ✓ | –\* |
| `site.settings.read` | `get_bank_holiday_settings`, `get_planning_settings`, `get_catalog_overview` | ✓ | ✓ | ✓ |
| `catalog.manage` | `create_/update_/delete_shift_definition`, `set_shift_definition_active`, `create_/update_/delete_position`, `set_position_active` | ✓ | ✓ | –\* |
| `permission.manage` | `get_permission_matrix`, `set_position_permission`, `set_position_permissions` | ✓ | ✓ | ✓ |
| entfällt / öffentlich | `database_startup_error` (wird zum Zustands-Endpunkt) | | | |

MA erhält **keinen** dieser Befehle. Für Mitarbeiter gibt es eigene Endpunkte (`/me/…`), die ausschließlich aus der Sitzung wissen, um wen es geht, und nie eine Mitarbeiter-ID vom Client annehmen.

**Achtung:** `get_month_schedule` und Entwurfsdetails liefern heute alle Mitarbeiter samt Berechtigungen und Ausschlussgründen. Solche Antworten dürfen Mitarbeiter nie erreichen.

## 8. Durchsetzung

1. Standard ist **verweigern**. Jeder Endpunkt nennt seine Befugnis an einer zentralen Stelle.
2. Ein Test stellt sicher, dass kein Endpunkt ohne Eintrag existiert (Muster aus der früheren `access.rs`).
3. Prüfung in dieser Reihenfolge: Sitzung → Konto aktiv → Objekt aktiv → Rolle in diesem Objekt → Gegenstand gehört zum Objekt.
4. Fremde oder unbekannte Objekte und Datensätze ergeben dieselbe Antwort (404).
5. Die Oberfläche blendet nur aus; entschieden wird im Server.
6. Für jede Zelle dieser Matrix gibt es einen Test mit erlaubtem und verbotenem Fall.
