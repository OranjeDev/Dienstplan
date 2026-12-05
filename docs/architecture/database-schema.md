# PostgreSQL-Datenmodell (Entwurf)

Status: Konzept aus Phase 1. Kein SQL wurde ausgeführt.

**Unvollständig (Abschlussprüfung, K11):** Dies ist eine Übersicht, **kein** vollständiges Datenbankschema. An mehreren Stellen fehlen Typen, Verweisziele, Löschregeln und Vorgabewerte. Vor Phase 3 ist vollständiges SQL zur Prüfung vorzulegen; erst danach gilt das Modell als abgestimmt.

## 1. Grundsätze

- **IDs sind `text`.** Bestehende IDs (`1`…`17`, UUIDs, 32-stellige Hex-Werte, `k…`-Kennungen der Krankmeldungen) bleiben unverändert. Neue IDs sind UUIDs als Text.
- **Kalendertage `date`, Zeitpunkte `timestamptz`** (UTC), Ja/Nein `boolean`. Die Prüfsumme v1 braucht `1`/`0`; das erledigt der Kodierer im Programm, nicht die Datenbank (siehe [checksum-design.md](checksum-design.md)).
- **Keine Sortierung der Datenbank in Prüfsummen.** Sortiert wird im Programm binär.
- **Objekttrennung in den Schlüsseln:** Objektbezogene Tabellen tragen `site_id`; Verweise sind zusammengesetzt (`(position_id, site_id)`), damit ein Dienst nie auf eine fremde Position zeigen kann.
- **Nichts Fachliches wird hart gelöscht.** Stammdaten werden deaktiviert, Zuordnungen beendet. Fremdschlüssel sind `ON DELETE RESTRICT`, außer wo angegeben.
- **`row_version bigint NOT NULL DEFAULT 1`** in allen änderbaren Tabellen (unten „+V“); `created_at`, `updated_at timestamptz NOT NULL DEFAULT now()` (unten „+Z“).

Notation: `PK` Primärschlüssel, `FK` Fremdschlüssel, `UQ` eindeutig, `IX` Index, `CK` Prüfbedingung, `?` = darf leer sein (sonst `NOT NULL`).

## 2. Global und objektbezogen

| Global | Je Objekt |
|---|---|
| `users`, `sessions`, `password_tokens`, `login_events`, `login_throttle`, `security_events` | `site_roles`, `employee_site_assignments`, `site_settings` |
| `employees`, `employee_work_week`, `vacation_entitlements`, `vacation_entries`, `vacation_requests` | `shift_definitions`, `positions`, `employee_position_permissions` |
| `sites`, `system_settings` | `schedule_months`, `shifts`, `free_requests` |
| `special_days` ohne `site_id` | `schedule_drafts`, `schedule_draft_assignments`, `generation_jobs` |
| `idempotency_keys`, `import_runs` | `schedule_releases`, `…_items`, `…_events`, `special_days` mit `site_id` |
| `audit_log` (mit optionalem `site_id`) | |

## 3. Objekte und Einstellungen

### `sites`
| Spalte | Typ | |
|---|---|---|
| id | text | PK |
| name | text | UQ `lower(name)` |
| short_code | text | UQ |
| status | text | CK `aktiv`, `deaktiviert` |
| street?, postal_code?, city? | text | |
| federal_state? | text | CK gültiges Länderkürzel |
| timezone | text | Vorgabe `Europe/Berlin` |
| +V, +Z | | |

Objekte werden deaktiviert, nie gelöscht.

### `site_settings`
`site_id` text FK `sites` · `key` text · `value` jsonb · +V, +Z · PK `(site_id, key)` · CK `key IN ('planning_settings_model2','holiday_options','bank_holidays')`

### `system_settings`
`key` text PK · `value` jsonb · +V, +Z

### `special_days` (ersetzt `company_special_days`)
`id` text PK · `site_id?` text FK (leer = unternehmensweit) · `special_date` date · `name` text · `note` text · +Z
UQ `(special_date) WHERE site_id IS NULL` · UQ `(site_id, special_date) WHERE site_id IS NOT NULL`

Gesetzliche Feiertage bleiben **berechnet** (aus `federal_state` und `holiday_options`); es gibt keine Feiertagstabelle.

## 4. Konten, Anmeldung, Rollen

### `users`
| Spalte | Typ | |
|---|---|---|
| id | text | PK |
| username | text | UQ `lower(username)`, CK 3–40 Zeichen |
| password_hash? | text | Argon2id im PHC-Format; leer bis zur Aktivierung |
| status | text | CK `eingeladen`, `aktiv`, `deaktiviert` |
| is_system_admin | boolean | Vorgabe `false` |
| employee_id? | text | FK `employees`, UQ |
| must_change_password | boolean | |
| password_changed_at?, last_login_at?, deactivated_at? | timestamptz | |
| +V, +Z | | |

Konten werden nie gelöscht. Mitarbeiter ohne Konto sind vollwertig planbar.

### `site_roles`
`user_id` FK · `site_id` FK · `role` text CK `objektleiter`, `dienstplanverantwortlicher` · `granted_by` FK `users` · `granted_at` timestamptz · `revoked_at?` · `revoked_by?`
PK `(user_id, site_id, role, granted_at)` · UQ `(user_id, site_id, role) WHERE revoked_at IS NULL` · IX `(site_id) WHERE revoked_at IS NULL`
Beliebig viele Personen je Rolle und Objekt.

Die Rolle **Mitarbeiter** wird nicht hier gespeichert: Sie folgt aus `users.employee_id` und den aktiven Zuordnungen. So gibt es nur eine Quelle. Die Rolle **Systemadministrator** ist `users.is_system_admin`.

### `sessions`
`token_hash` bytea PK · `user_id` FK · `csrf_hash` bytea · `created_at`, `last_seen_at`, `idle_expires_at`, `absolute_expires_at` · `revoked_at?` · `ip?` inet · `user_agent?` · IX `(user_id) WHERE revoked_at IS NULL`

### `password_tokens`
`token_hash` bytea PK · `user_id` FK · `purpose` CK `aktivierung`, `zuruecksetzen` · `created_by` FK · `expires_at` · `used_at?`

### `login_events`
`id` bigint identity PK · `occurred_at` · `username_entered` text · `user_id?` · `outcome` CK `erfolg`, `falsch`, `gesperrt`, `deaktiviert` · `ip?` · IX `(user_id, occurred_at)`, `(ip, occurred_at)`

### `login_throttle`
`key` text PK (Konto oder IP) · `failures` int · `blocked_until?` timestamptz

### `security_events`
`id` bigint identity PK · `occurred_at` · `kind` text · `actor_user_id?` · `subject_user_id?` · `site_id?` · `detail` jsonb · nur Einfügen

## 5. Mitarbeiter

### `employees`
| Spalte | Typ | |
|---|---|---|
| id | text | PK |
| first_name, last_name | text | IX `(lower(last_name), lower(first_name))` |
| personnel_number | text | Vorgabe leer; UQ nur für nicht leere Werte **[Vorschlag]** |
| active | boolean | |
| contract_type | text | |
| note | text | |
| email?, phone? | text | neu, für Kontaktdaten |
| weekly_hours | numeric(5,2) | Bestand, wird nicht ausgewertet |
| shift_profile | text | Bestand |
| individual_early, individual_late, individual_night, individual_day | boolean | Bestand |
| +V, +Z | | |

Die Bestandsspalten bleiben, damit beim Import nichts verloren geht. Weitere Kontaktfelder erst bei Bedarf (Datensparsamkeit).

### `employee_site_assignments`
`employee_id` FK · `site_id` FK · `is_home` boolean · `exclude_from_auto_planning` boolean · `auto_planning_note` text · `valid_from?` date · `valid_to?` date · `ended_at?` · +V, +Z
PK `(employee_id, site_id)` · UQ `(employee_id) WHERE is_home AND ended_at IS NULL` · IX `(site_id)` · CK `valid_to >= valid_from`

Zuordnungen werden beendet, nicht gelöscht, weil alte Dienste darauf verweisen. Welche Zuordnungen in Prüfsummen zählen, ist entschieden (K3): „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Offene Umsetzungsfragen stehen in [checksum-design.md](checksum-design.md) Abschnitt 4.1.2. Die Fremdschlüssel auf die Zuordnung belegen nur, dass sie **je existiert hat**; ob sie am Diensttag gültig ist, muss die Anwendung prüfen. Der Ausschluss von der Automatik ist heute eine Mitarbeitereigenschaft und wird je Zuordnung geführt **[Vorschlag]**.

### `employee_work_week`
`employee_id` PK FK · `weekdays` smallint CK 1–127 · +V, +Z

### `vacation_entitlements`
`employee_id` FK · `year` int · `entitlement_days?` numeric(5,1) CK ≥ 0 · `carry_over_days?` numeric(5,1) CK ≥ 0 · +V, +Z · PK `(employee_id, year)`
Falls Bestandswerte feiner als eine Nachkommastelle sind, wird der Import abgebrochen und der Typ angepasst.

## 6. Abwesenheiten und Wünsche

### `vacation_entries` (wie bisher, global je Mitarbeiter)
`id` text PK · `employee_id` FK · `start_date`, `end_date` date CK `end_date >= start_date` · `status` CK `vorgemerkt`, `genehmigt`, `storniert` · `note` text · `counted_days?` int · +V, +Z · IX `(employee_id, start_date)`
**[Vorschlag]** Ausschlussbedingung (`btree_gist`): keine überlappenden Zeiträume je Mitarbeiter, solange nicht storniert.

### `vacation_requests` (neu, Antrag eines Mitarbeiters)
`id` PK · `employee_id` FK · `start_date`, `end_date` · `status` CK `beantragt`, `genehmigt`, `abgelehnt`, `zurueckgezogen` · `note` · `submitted_by` FK · `decided_by?` · `decided_at?` · `decision_note?` · `vacation_entry_id?` FK UQ · +V, +Z
Erst die Genehmigung erzeugt einen Eintrag. Bestehende `shifts`-Einträge „Urlaub“ werden **nicht** zu Anträgen.

### `free_requests`
`id` PK · `site_id` FK · `employee_id` FK · `request_date` date · `request_type` text · `priority` CK `Normal`, `Wichtig`, `Fest` · `note` · `status` CK `bestand`, `eingereicht`, `angenommen`, `abgelehnt`, `zurueckgezogen` · `submitted_by?` · `decided_by?` · `decided_at?` · +V, +Z
FK `(employee_id, site_id)` → Zuordnung · IX `(site_id, request_date)`, `(employee_id)` · UQ `(site_id, employee_id, request_date) WHERE status IN ('eingereicht','angenommen')`
`bestand` kennzeichnet importierte Wünsche, ohne eine Entscheidung zu erfinden. Vor dem Import auf Doppeleinträge prüfen.

## 7. Katalog und Berechtigungen

### `shift_definitions`
`id` PK · `site_id` FK · `name`, `color` text · `start_min`, `end_min` smallint CK 0–1439, `start_min <> end_min` · `workdays` smallint CK 1–127 · `night_rules`, `active` boolean · `sort_order` int · +V, +Z · UQ `(id, site_id)`

### `positions`
`id` PK · `site_id` · `code`, `name` text · `shift_id` · `color?` · `demand` int CK ≥ 0 · `active` boolean · `sort_order` int · +V, +Z
UQ `(id, site_id)` · UQ `(site_id, lower(code))` · FK `(shift_id, site_id)` → `shift_definitions(id, site_id)`

### `employee_position_permissions`
`employee_id` · `position_id` · `site_id` · `allowed` boolean · +V, +Z · PK `(employee_id, position_id)`
FK `(position_id, site_id)` → `positions` · FK `(employee_id, site_id)` → `employee_site_assignments` · IX `(site_id)`

## 8. Dienstplanung

### `schedule_months` (neu: Anker für Sperren und Versionen)
`site_id` FK · `plan_year` int · `plan_month` smallint CK 1–12 · `version` bigint · `updated_at` · PK `(site_id, plan_year, plan_month)`

### `shifts` (produktive Einträge einschließlich Frei, Urlaub, Krank)
| Spalte | Typ | |
|---|---|---|
| id | text | PK |
| site_id, employee_id | text | FK `(employee_id, site_id)` → Zuordnung |
| shift_date | date | |
| shift_type | text | |
| note | text | |
| position_id? | text | FK `(position_id, site_id)` → `positions` |
| snapshot_code? | text | |
| snapshot_start_min?, snapshot_duration_min? | smallint | |
| snapshot_night_rules? | boolean | |
| source_request_id? | text | FK `free_requests`, UQ |
| created_by?, updated_by? | text | FK `users`; leer bei Bestand |
| +V, +Z | | |

UQ `(employee_id, shift_date)` (**objektübergreifend**, wie die heutige Regel „ein Eintrag je Tag“) · IX `(site_id, shift_date)`, `(position_id)`, `(employee_id, shift_date)`

Folge: Ein „Frei“ in Objekt A belegt den Tag auch für Objekt B. **[offen]** Siehe Bericht, Frage F4.

### `schedule_drafts`
`id` PK · `site_id` FK · `plan_year`, `plan_month` · `status` CK `Entwurf`, `Übernommen`, `Verworfen` · `title` · `generator_version` · `seed` bigint · `config_json` text · `report_json` text · `base_fingerprint` text · `fingerprint_algorithm` smallint (1 oder 2) · `is_stale` boolean · `stale_since?`, `validated_at?`, `applied_at?` · `planning_model` smallint · `created_by?` · +V, +Z · IX `(site_id, plan_year, plan_month, status)` · UQ `(id, site_id)`

`config_json` und `report_json` bleiben `text`, damit der Inhalt byte-gleich erhalten bleibt.

### `schedule_draft_assignments`
`id` PK · `draft_id` · `site_id` · `employee_id` · `shift_date` · `shift_type` · `source` CK `generiert`, `manuell` · `position_id?` · +Z
FK `(draft_id, site_id)` → `schedule_drafts` **ON DELETE CASCADE** · FK `(position_id, site_id)` · FK `(employee_id, site_id)` · UQ `(draft_id, employee_id, shift_date)`

### `generation_jobs`
`id` PK · `site_id` · `plan_year`, `plan_month` · `planning_model` · `status` CK `wartet`, `läuft`, `fertig`, `fehler`, `abgebrochen` · `progress` smallint · `requested_by` · `draft_id?` · `error?` · +Z · UQ `(site_id, plan_year, plan_month) WHERE status IN ('wartet','läuft')`

## 9. Freigaben

### `schedule_releases`
`id` PK · `site_id` FK · `plan_year`, `plan_month` CK · `version` int CK ≥ 1 · `status` CK `freigegeben`, `zurückgezogen` · `source` CK `entwurf`, `dienstplan` · `draft_id?` · `planning_model` · `fingerprint` · `fingerprint_algorithm` · `content_hash` · `previous_release_id?` FK · `approved_by` text · `approved_at` timestamptz · `approved_by_user_id?`, `approved_by_username?`, `approved_by_role?` · `withdrawn_by?`, `withdrawn_at?`, `withdraw_reason?`, `withdrawn_by_user_id?`, `withdrawn_by_username?`, `withdrawn_by_role?` · `identity_verified` boolean Vorgabe `false` · `check_json` text · `seal?` text · `seal_key_id?` text

UQ `(site_id, plan_year, plan_month, version)` · UQ `(site_id, plan_year, plan_month) WHERE status='freigegeben'`
CK `NOT identity_verified OR approved_by_user_id IS NOT NULL`

### `schedule_release_items`
`release_id` FK · `employee_id` · `employee_name` · `shift_date` · `label` · `position_id?` · PK `(release_id, employee_id, shift_date)`
Bewusst ohne FK auf Mitarbeiter und Positionen: Es ist ein Abbild zum Freigabezeitpunkt.

### `schedule_release_events`
`id` PK · `release_id` FK · `kind` CK `freigegeben`, `zurückgezogen` · `actor` · `note` · `occurred_at` · `actor_user_id?`, `actor_role?` · `identity_verified` boolean

**Unveränderlichkeit** (wie heute, doppelt abgesichert): Trigger erlauben nur den Übergang `freigegeben → zurückgezogen`; die Anwendungsrolle erhält auf Positionen und Ereignisse weder `UPDATE` noch `DELETE`.

## 10. Protokolle und Technik

### `audit_log`
`id` bigint identity PK · `occurred_at` · `actor_user_id?` · `actor_role?` · `site_id?` · `action` text · `entity_type`, `entity_id` text · `before?`, `after?` jsonb · `request_id` text · `ip?` · `prev_hash?`, `entry_hash?` bytea
IX `(site_id, occurred_at)`, `(entity_type, entity_id)`, `(actor_user_id, occurred_at)` · nur Einfügen
Keine Passwörter, Hashes oder Sitzungswerte. Krankheitsangaben nur als Tatsache, ohne Freitext.

### `idempotency_keys`
`user_id` · `key` text · `request_hash` bytea · `status_code?` · `response?` jsonb · `created_at`, `expires_at` · PK `(user_id, key)` · IX `(expires_at)`

### `import_runs`
`id` PK · `started_at`, `finished_at?` · `source_sha256` · `source_schema_version` int · `target_site_id` · `outcome` · `report` jsonb

### `schema_migrations`
Vom Migrationswerkzeug verwaltet.

## 11. Rechte in der Datenbank

| Rolle | Rechte |
|---|---|
| `dienstplan_owner` | besitzt das Schema, führt Migrationen aus; nicht von der laufenden API benutzt |
| `dienstplan_app` (laut Vorgabe vorhanden) | nur `SELECT/INSERT/UPDATE/DELETE` wo nötig; auf Protokolle und Freigabeabbilder nur `SELECT/INSERT` |
| `dienstplan_backup` | nur Lesen |

**[Vorschlag]** Zusätzlich Row-Level Security auf allen objektbezogenen Tabellen (`SET LOCAL app.site_id` je Transaktion) als zweite Verteidigungslinie. Die Rechteprüfung in der API bleibt führend. **[offen]** Ob `dienstplan_app` heute Eigentümer der Datenbank ist, wurde nicht geprüft.

**Grenze bei gemeinsam genutzter Instanz (Abschlussprüfung, K7):** Diese Rollen begrenzen die Rechte **innerhalb** der Datenbank `dienstplan`. Dient dieselbe PostgreSQL-Instanz auch RoadPilot, lässt sich der Zugriff von `dienstplan_app` auf andere Datenbanken nicht sicher sperren, ohne deren Rechte oder die Instanzkonfiguration zu ändern. Das ist ohne Ihre ausdrückliche Ausnahme nicht zulässig.

## 12. Nicht übernommene Bestandstabellen

`users`, `card_credentials`, `security_events` (SQLite) gehören zum früheren Zwei-Rollen-Konzept. Sie sind im Referenzstand leer. Enthalten sie beim Import Zeilen, werden diese unverändert in ein Archivschema `legacy` kopiert und **nicht** zu Konten. `sqlite_sequence` entfällt.
