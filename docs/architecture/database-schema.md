# PostgreSQL-Datenmodell (Entwurf)

Status: Konzept aus Phase 1, an den [Entscheidungsbericht](phase-2-decision-record.md) einschließlich des konsolidierten Abschlusses (B.5) und der Eigentümerentscheidungen (A.7) angepasst (05.12.2026). **Weicht etwas ab, gilt der Bericht.** Kein SQL wurde ausgeführt, nichts davon ist implementiert.

**Unvollständig (Abschlussprüfung, K11):** Dies ist eine Übersicht, **kein** vollständiges Datenbankschema. An mehreren Stellen fehlen Typen, Verweisziele, Löschregeln und Vorgabewerte. Vor Phase 3 ist vollständiges SQL zur Prüfung vorzulegen; erst danach gilt das Modell als abgestimmt. Abschnitt 13 nennt, wie die früher offenen Schemafragen entschieden sind.

## 1. Grundsätze

- **IDs sind `text`.** Bestehende IDs (`1`…`17`, UUIDs, 32-stellige Hex-Werte, `k…`-Kennungen der Krankmeldungen) bleiben unverändert. Neue IDs sind UUIDs als Text. Abweichend davon legt der Bericht (D1) für den Zuordnungszeitraum `id uuid` fest (Abschnitt 5). Technische Zähler (`audit_log`, `login_events`, `security_events`) sind `bigint identity`.
- **Kalendertage `date`, Zeitpunkte `timestamptz`** (UTC), Ja/Nein `boolean`. Die Prüfsumme v1 braucht `1`/`0`; das erledigt der Kodierer im Programm, nicht die Datenbank (siehe [checksum-design.md](checksum-design.md)). „Heute“ und Kalendertage von Zuordnungen gelten in der Zeitzone des Objekts.
- **Keine Sortierung der Datenbank in Prüfsummen.** Sortiert wird im Programm binär.
- **Objekttrennung in den Schlüsseln:** Objektbezogene Tabellen tragen `site_id`; Verweise sind zusammengesetzt (`(position_id, site_id)`), damit ein Dienst nie auf eine fremde Position zeigen kann.
- **Nichts Fachliches wird hart gelöscht.** Stammdaten werden deaktiviert, Zuordnungszeiträume beendet oder storniert. Fremdschlüssel sind `ON DELETE RESTRICT`, außer wo angegeben. Davon getrennt ist das Löschen nach Ablauf der Löschfristen (F14; Abschnitte 9 und 10). Produktive Dienste und Entwürfe werden nach den Regeln der Anwendung gelöscht (B4). Nach Fristablauf gilt für alle Datenarten das Konzept im Bericht B.5 KA15.
- **`row_version bigint NOT NULL DEFAULT 1`** in allen änderbaren Tabellen (unten „+V“); `created_at`, `updated_at timestamptz NOT NULL DEFAULT now()` (unten „+Z“).
- **Alle datenändernden Transaktionen laufen in SERIALIZABLE** mit fester Sperrreihenfolge (D6 Regel 5; Abschnitt 11).
- **Freitextfelder** haben eine Längenbegrenzung und dürfen keine Gesundheitsangaben enthalten (F14 Nr. 5). Höchstlängen in Zeichen (Prüfbedingung `char_length`): Notizen an Diensten, Wünschen, Anträgen, Urlaub, Entscheidungsnotizen, Begründungen, Stornogründe 500; interne Mitarbeiternotiz und Ausschlussgrund 2000; Entwurfstitel 200; Vor- und Nachname je 100; Objekt-, Positions-, Schichtname 200; Kürzel 20; E-Mail 254; Telefon 40.

Notation: `PK` Primärschlüssel, `FK` Fremdschlüssel, `UQ` eindeutig, `IX` Index, `CK` Prüfbedingung, `?` = darf leer sein (sonst `NOT NULL`).

## 2. Global und objektbezogen

| Global | Je Objekt |
|---|---|
| `users`, `recovery_codes`, `sessions`, `password_tokens`, `login_events`, `login_throttle`, `security_events` | `site_roles`, `employee_site_assignments`, `employee_site_assignment_periods`, `site_settings` |
| `employees`, `employee_work_week`, `vacation_entitlements`, `vacation_entries`, `vacation_requests` | `shift_definitions`, `positions`, `employee_position_permissions` |
| `sites`, `system_settings` | `schedule_months`, `shifts`, `free_requests`, `absence_notices` |
| `special_days` ohne `site_id` | `schedule_drafts`, `schedule_draft_assignments`, `generation_jobs` |
| `idempotency_keys`, `import_runs`, `audit_chains`, `audit_write_lock` | `schedule_releases`, `…_items`, `…_events`, `special_days` mit `site_id` |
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
`site_id` text FK `sites` · `key` text · `value` **text** CK `value IS JSON` · +V, +Z · PK `(site_id, key)` · CK `key IN ('planning_settings_model2','holiday_options','bank_holidays')`

`value` ist `text` statt `jsonb`, weil der Einstellungs-Hash der Prüfsumme v2 aus dem gespeicherten Text entsteht und `jsonb` den Text umformt (F17).

### `system_settings`
`key` text PK · `value` jsonb · +V, +Z

### `special_days` (ersetzt `company_special_days`)
`id` text PK · `site_id?` text FK (leer = unternehmensweit) · `special_date` date · `name` text · `note` text · +Z
UQ `(special_date) WHERE site_id IS NULL` · UQ `(site_id, special_date) WHERE site_id IS NOT NULL`

Der Import legt Sondertage ausschließlich objektbezogen an (F15). Gesetzliche Feiertage bleiben **berechnet** (aus `federal_state` und `holiday_options`); es gibt keine Feiertagstabelle.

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
| totp_secret_enc? | bytea | mit einem Schlüssel außerhalb der Datenbank verschlüsselt (F13) |
| totp_enabled_at? | timestamptz | |
| totp_last_step? | bigint | letzter genutzter Zeitschritt, damit ein Code nicht doppelt gilt |
| +V, +Z | | |

Konten werden nie gelöscht. Mitarbeiter ohne Konto sind vollwertig planbar. TOTP ist für SA, OL und DV verpflichtend (F13).

Es gibt immer mindestens einen aktiven SA (B13). Geprüft wird in der schreibenden Transaktion: Die Zeilen aller aktiven SA werden mit `SELECT id … FOR UPDATE` gesperrt, danach wird gezählt.

### `recovery_codes` (neu)
`id` text PK · `user_id` FK · `code_hash` bytea (SHA-256) · `used_at?` · `created_at` · UQ `(user_id, code_hash)`
10 Einmal-Codes je Konto mit mindestens 80 Bit Zufall, einmal nutzbar (F13). Neu erzeugen ersetzt alle.

### `site_roles`
`user_id` FK · `site_id` FK · `role` text CK `objektleiter`, `dienstplanverantwortlicher` · `granted_by` FK `users` · `granted_at` timestamptz · `revoked_at?` · `revoked_by?`
PK `(user_id, site_id, role, granted_at)` · UQ `(user_id, site_id, role) WHERE revoked_at IS NULL` · IX `(site_id) WHERE revoked_at IS NULL`
Beliebig viele Personen je Rolle und Objekt. Rollen vergibt nur der SA.

Die Rolle **Mitarbeiter** wird nicht hier gespeichert: Sie folgt aus `users.employee_id` und den Zuordnungen. So gibt es nur eine Quelle. Eigene Daten und eigene frühere Freigaben sind unabhängig von Zeiträumen lesbar (B11). Wählbar sind Objekte mit einem nicht stornierten Zeitraum, der heute oder künftig gilt. Ein Wunsch verlangt Gültigkeit am Wunschtag, ein Urlaubsantrag einen heute oder künftig gültigen Zeitraum (Bericht B.5 KA11). Die Rolle **Systemadministrator** ist `users.is_system_admin`.

### `sessions`
`token_hash` bytea PK · `user_id` FK · `csrf_hash` bytea · `created_at`, `last_seen_at`, `idle_expires_at`, `absolute_expires_at` · `revoked_at?` · `ip?` inet · `user_agent?` · IX `(user_id) WHERE revoked_at IS NULL`
30 Minuten Leerlauf, höchstens 12 Stunden (F13).

### `password_tokens`
`token_hash` bytea PK · `user_id` FK · `purpose` CK `aktivierung`, `zuruecksetzen` · `created_by` FK · `expires_at` · `used_at?`
Aktivierung gilt 72 Stunden, Zurücksetzen 24 Stunden (F13).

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
| personnel_number | text | Vorgabe leer; UQ nur für nicht leere Werte |
| active | boolean | |
| contract_type | text | |
| note | text | |
| email?, phone? | text | neu; einzige Kontaktdaten (F14 Nr. 10) |
| weekly_hours | numeric(5,2) | Bestand, wird nicht ausgewertet |
| shift_profile | text | Bestand |
| individual_early, individual_late, individual_night, individual_day | boolean | Bestand |
| +V, +Z | | |

Die Bestandsspalten bleiben, damit beim Import nichts verloren geht.

`active` ist die globale Aktivität. Sie beendet keine Zuordnung und ist nicht das „aktiv“ aus K3 (D2).

### `employee_site_assignments` (Zuordnung)
`employee_id` FK · `site_id` FK · `is_home` boolean · `exclude_from_auto_planning` boolean · `auto_planning_note` text · +V, +Z
PK `(employee_id, site_id)` · UQ `(employee_id) WHERE is_home` · IX `(site_id)`

Die dauerhafte Verbindung Person–Objekt. Sie wird **nie gelöscht** und bleibt Ziel der Fremdschlüssel aus `shifts`, `free_requests` und `employee_position_permissions`. Diese belegen nur, dass die Zuordnung **je bestand**. Sie hat **keine** Gültigkeitsspalten; `valid_from`, `valid_to` und `ended_at` stehen am Zeitraum (D1). Der Automatik-Ausschluss liegt an der Zuordnung (B2).

**Stammobjekt-Invariante** (F2, B16):
- Jede Person mit mindestens einer Zuordnung hat **genau ein** Stammobjekt. Höchstens eines sichert die partielle UQ, mindestens eines ein **aufgeschobener Constraint-Trigger**, geprüft am Transaktionsende.
- Das Stammobjekt bleibt auch nach dem Ende aller Zeiträume bestehen, bis der SA es umsetzt.
- Nur der SA setzt es um. Das neue braucht einen heute oder künftig gültigen Zeitraum. Zuerst wird das alte Kennzeichen gelöscht, dann das neue gesetzt.
- Ein Zeitraum der Stammzuordnung darf nur befristet oder beendet werden, wenn keine andere Zuordnung der Person an einem Tag nach dem neuen Ende gültig ist.
- Wird eine Nicht-Stammzuordnung angelegt oder verlängert, während die Stammzuordnung weder heute noch künftig gültig ist, wird das Stammobjekt in derselben Transaktion umgesetzt.
- Geprüft wird unter Sperre der Mitarbeiterzeile.

### `employee_site_assignment_periods` (Zuordnungszeitraum, neu)
| Spalte | Typ | |
|---|---|---|
| id | uuid | PK |
| employee_id, site_id | text | FK `(employee_id, site_id)` → Zuordnung |
| valid_from? | date | erster Einsatztag, einschließlich; leer = seit jeher |
| valid_to? | date | letzter Einsatztag, einschließlich; leer = unbefristet |
| ended_at? | timestamptz | Abschlussvermerk; setzt nur der Server auf `now()` |
| ended_by? | text | FK `users` |
| revoked_at? | timestamptz | Stornierung: gilt als nie wirksam |
| revoked_by? | text | FK `users` |
| revoke_reason? | text | |
| corrects_period_id? | uuid | ersetzter Zeitraum derselben Zuordnung; nur Importkorrektur; UQ |
| created_at | timestamptz | |
| created_by? | text | FK `users`; leer nur beim Import |
| +V, updated_at | | |

Eine Zuordnung hat einen oder mehrere Zeiträume.

**Bedingungen:**
- CK `valid_to >= valid_from`
- CK `ended_at IS NULL OR valid_to IS NOT NULL`
- UQ `(id, employee_id, site_id)`; FK `(corrects_period_id, employee_id, site_id)` auf diese Spalten, `ON DELETE RESTRICT`
- CK `corrects_period_id IS NULL OR valid_from IS NULL`; CK `valid_from IS NOT NULL OR created_by IS NULL OR corrects_period_id IS NOT NULL`
- Trigger: `corrects_period_id` ist unveränderlich; `valid_from` wird nie nachträglich geleert
- CK `ended_at`/`ended_by` gemeinsam leer oder gesetzt, ebenso `revoked_at`/`revoked_by`
- CK `revoked_at IS NULL OR length(trim(revoke_reason)) > 0`
- **Ausschlussbedingung** (`btree_gist`): `EXCLUDE USING gist (employee_id WITH =, site_id WITH =, daterange(valid_from, valid_to, '[]') WITH &&) WHERE (revoked_at IS NULL)`. Aneinandergrenzende Zeiträume sind zulässig. Wäre `btree_gist` nicht verfügbar, ersetzt sie ein Trigger unter Sperre der Zuordnungszeile; das wäre mit dem SQL vorzulegen.
- **Keine** Eindeutigkeit für offene Zeiträume und keine Anzahlgrenze.

**Trigger:**
- `ended_at` ist nur setzbar, wenn `valid_to` höchstens der heutige Tag in der Zeitzone des Objekts ist.
- `ended_at` und `revoked_at` wechseln nur von leer auf `now()`, nie zurück.
- Ein beendeter Zeitraum ist in allen Fachspalten unveränderlich, ein stornierter vollständig.

Die Anwendungsrolle hat **kein** `DELETE`. Vom Client gesendete Werte für `ended_at` oder `revoked_at` werden ignoriert bzw. abgewiesen. Neu angelegte Zeiträume haben immer ein `valid_from` (Trigger). Leer ist es nur aus dem Import und bei einer **dokumentierten Importkorrektur** (nur SA): In einer Transaktion wird ein Zeitraum mit leerem `valid_from` storniert und genau ein Ersatz mit `corrects_period_id` auf ihn angelegt; der Trigger prüft selbe Zuordnung, leeres `valid_from` und Stornierung in dieser Transaktion. Protokollaktion `assignment_period.import_correction` (Bericht B.5 KA11). Jede Änderung wird mit Vorher-Stand protokolliert.

**Begriffe:**

| Begriff | Bedingung |
|---|---|
| aktiv | `revoked_at IS NULL` |
| an Tag d gültig | aktiv und `COALESCE(valid_from, '-infinity') <= d <= COALESCE(valid_to, 'infinity')` |
| im Planungsmonat gültig | aktiv und das Intervall enthält mindestens einen Kalendertag des Monats |

`ended_at` geht in **keine** dieser Bedingungen ein. Welche Zuordnungen in Prüfsummen zählen, regelt K3: „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Die Umsetzung steht in [checksum-design.md](checksum-design.md) Abschnitt 4.1.1.

**Zustände** (nicht gespeichert): *laufend* (`ended_at` und `valid_to` leer), *befristet* (`ended_at` leer, `valid_to` gesetzt), *beendet* (`ended_at` gesetzt), *storniert* (`revoked_at` gesetzt).

**Vorgänge** (D1, D6 Regel 4, B16, F3):

| Vorgang | Wirkung | Wer |
|---|---|---|
| Befristen | setzt `valid_to`, ohne Abschluss; Weg für jedes Ende in der Zukunft; bleibt änderbar | SA, OL des Objekts |
| Beenden | nur bei `valid_to` bis heute; setzt `ended_at = now()` in derselben Transaktion | SA, OL des Objekts |
| Anlegen, Verlängern, Beginn ändern | | SA |
| Reaktivieren | immer ein **neuer** Zeitraum; beendete und stornierte werden nie wieder geöffnet | SA |
| Stornieren | mit Pflichtgrund; Korrektur eines irrtümlichen Abschlusses durch Stornieren und Neuanlegen in derselben Transaktion | SA |

Schutzregeln, in der schreibenden Transaktion geprüft:
- Tage mit produktiven Einträgen der Person in diesem Objekt dürfen nicht ungültig werden (`ASSIGNMENT_CHANGE_CONFLICT`). Nichts wird automatisch gelöscht. Entwurfsdienste blockieren nicht; die Übernahme prüft die Gültigkeit.
- Tage mit einer Position einer gültigen Freigabe dürfen nicht ungültig werden (`MONTH_RELEASED`).
- Rückwirkende Grenzen brauchen eine Begründung.
- Beim Stornieren werden diese Regeln auf das Ergebnis der Transaktion angewandt.
- Wünsche mit Status `eingereicht` oder `bestand` auf ungültig werdenden Tagen werden auf `abgelehnt` gesetzt (Abschnitt 6).
- Jede Änderung an Zuordnung oder Zeitraum lässt die offenen Entwürfe dieses Objekts veralten.

**Import:** je Person, auch bei inaktiven, eine Zuordnung mit genau einem Zeitraum, bei dem `valid_from`, `valid_to`, `ended_at` und `revoked_at` leer sind.

**Leeres `created_by`** ist nur beim Import erlaubt: Ein Trigger weist es für `dienstplan_app` ab (Bericht B.5 KA11). Zeiträume werden nicht gelöscht (KA15).

### `employee_work_week`
`employee_id` PK FK · `weekdays` smallint CK 1–127 · +V, +Z

### `vacation_entitlements`
`employee_id` FK · `year` int · `entitlement_days?` numeric(5,1) CK ≥ 0 · `carry_over_days?` numeric(5,1) CK ≥ 0 · +V, +Z · PK `(employee_id, year)`
Falls Bestandswerte feiner als eine Nachkommastelle sind, wird der Import abgebrochen und der Typ angepasst.

## 6. Abwesenheiten und Wünsche

### `vacation_entries` (wie bisher, global je Mitarbeiter)
`id` text PK · `employee_id` FK · `start_date`, `end_date` date CK `end_date >= start_date` · `status` CK `vorgemerkt`, `genehmigt`, `storniert` · `note` text · `counted_days?` int · +V, +Z · IX `(employee_id, start_date)`
Benutzer stornieren Urlaubseinträge, sie löschen sie nicht (B3). Nach Fristablauf löscht nur `dienstplan_retention` (Bericht B.5 KA15). Berührt ein Zeitraum einen archivierten Monat eines Objekts mit Zuordnung der Person, wird jede Änderung abgewiesen (`MONTH_ARCHIVED`, KA6).
Ausschlussbedingung (`btree_gist`): keine überlappenden Zeiträume je Mitarbeiter, solange nicht storniert.

### `vacation_requests` (neu, Antrag eines Mitarbeiters)
`id` PK · `employee_id` FK · `start_date`, `end_date` · `status` CK `beantragt`, `genehmigt`, `abgelehnt`, `zurueckgezogen` · `note` · `submitted_by` FK · `decided_by?` · `decided_at?` · `decision_note?` · `vacation_entry_id?` FK UQ · +V, +Z
Erst die Genehmigung erzeugt einen Eintrag. Bestehende `shifts`-Einträge „Urlaub“ werden **nicht** zu Anträgen.

### `free_requests`
`id` PK · `site_id` FK · `employee_id` FK · `request_date` date · `request_type` text · `priority` CK `Normal`, `Wichtig`, `Fest` · `note` · `status` CK `bestand`, `eingereicht`, `angenommen`, `abgelehnt`, `zurueckgezogen` · `submitted_by?` · `decided_by?` · `decided_at?` · `decision_note?` text · +V, +Z
FK `(employee_id, site_id)` → Zuordnung · IX `(site_id, request_date)`, `(employee_id)` · UQ `(site_id, employee_id, request_date) WHERE status IN ('eingereicht','angenommen')`
`bestand` kennzeichnet importierte Wünsche, ohne eine Entscheidung zu erfinden. Vor dem Import auf Doppeleinträge prüfen.

In Generator und Prüfung gehen nur Wünsche „Frei“ mit Status `bestand`, `eingereicht` oder `angenommen` ein (F9 Nr. 6).

Beim Ablehnen wegen einer Zuordnungsänderung (D6 Regel 4f) schreibt das System `decision_note = 'Zuordnung beendet'`.

### `absence_notices` (Abwesenheitshinweise, neu; B5)
| Spalte | Typ | |
|---|---|---|
| id | text | PK (UUID als Text) |
| employee_id, site_id | text | FK `(employee_id, site_id)` → Zuordnung (eine Zeile je Person und Objekt, nicht auf Zeiträume) |
| notice_date | date | |
| confirmed_at? | timestamptz | |
| confirmed_by_user_id? | text | FK `users` |
| +V | | |

**Keine** Abwesenheitsart, **kein** Freitext, kein Ersteller, kein Quellobjekt, kein `created_at`/`updated_at`.

- UQ `(employee_id, site_id, notice_date) WHERE confirmed_at IS NULL` · IX `(site_id, notice_date) WHERE confirmed_at IS NULL`
- CK `confirmed_at`/`confirmed_by_user_id` gemeinsam leer oder gesetzt
- Trigger: Einfügen nur offen; nur offen → bestätigt, einmalig; übrige Spalten unveränderlich; beim Bestätigen zusätzlich Rolle (SA oder OL des Objekts) und keine eigene Sache (zweite Linie, R1)
- Höchstens **ein offener** Hinweis je Person, Objekt und Tag. Bestätigte bleiben daneben bestehen; eine neue Krankmeldung nach einer Bestätigung legt wieder einen offenen an.
- **Kein** Fremdschlüssel auf einen Dienst. Änderungen, Verschiebungen und Löschungen von Diensten berühren den Hinweis nicht.
- Erledigt wird ein Hinweis **ausschließlich** durch die Bestätigung durch SA oder OL des betroffenen Objekts, nie in eigener Sache (R1, R2). Die Bestätigung ändert nur den Hinweis und schreibt einen Protokolleintrag; eine wiederholte Bestätigung ändert nichts. In einem freigegebenen Monat bleibt der Hinweis bis zur Rücknahme offen.
- Die Anwendungsrolle hat **kein** `DELETE`.
- Der Inhalt kann die Angabe „krank“ erkennen lassen; es gelten dieselben Zugriffs- und Löschregeln (F14 Nr. 13). Nach Fristablauf löscht `dienstplan_retention` **nur bestätigte** Hinweise. Offene werden nie automatisch gelöscht; solange einer besteht, wird sein Monat nicht archiviert (Bericht B.5 KA8). Die Fristdauer ist blockiert.
- Anzeigetext „Verfügbarkeit an diesem Tag prüfen“. SA und OL sehen den vollständigen Hinweis, der DV nur offene Hinweise mit Text, Name und Tag, MA keine; den Auslöser sieht im Protokoll nur der SA (Bericht B.5 KA7).

**Wirkung nur auf die Freigabe:** Die Freigabe liest die offenen Hinweise ihres Objekts und Monats in derselben SERIALIZABLE-Transaktion. Steht an dem Tag ein Arbeitsdienst, blockiert der Hinweis (`ABSENCE_NOTICE_OPEN`). Die Entwurfsübernahme und der Generator prüfen ihn **nicht**. Deshalb darf keine Bedingung und kein Trigger auf `shifts`, `schedule_drafts` oder `schedule_draft_assignments` von offenen Hinweisen abhängen.

Die Krankmeldung sperrt beim Anlegen eines Hinweises auch die Monatszeile des betroffenen Objekts (D6 Regel 5).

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
`site_id` FK · `plan_year` int · `plan_month` smallint CK 1–12 · `version` bigint · `updated_at` · `archived_at?`, `reopened_at?` timestamptz · `reopened_by_user_id?` FK `users` · CK `reopened_at`/`reopened_by_user_id` gemeinsam · `productive_content_deleted_at?` timestamptz, CK nur mit `archived_at` · PK `(site_id, plan_year, plan_month)`

Monatszeilen werden **nie gelöscht**. Erstmals setzt `archived_at` nur `dienstplan_retention` (er legt dafür fehlende Zeilen an, KA15); in einem Archivmonat weist der Server Änderungen ab (`MONTH_ARCHIVED`, Bericht B.5 KA6). **Wiederöffnung** (KA13): Die Anwendung darf `archived_at` nur leeren, wenn sie zugleich `reopened_at` und `reopened_by_user_id` setzt, und es nur in der Transaktion einer neuen Freigabe eines wiedergeöffneten Monats wieder setzen (Trigger). Bei offener Wiederöffnung (`archived_at` leer, `reopened_at` gesetzt) setzt `dienstplan_retention` nichts. `productive_content_deleted_at` setzt nur `dienstplan_retention` bei der Löschung produktiver Inhalte; es wird nie geleert, und ein so gekennzeichneter Monat kann nicht wieder geöffnet werden (Trigger, `MONTH_CONTENT_DELETED`). Zustände und Übergänge: Bericht B.5 KA14. Eine fehlende Zeile wird mit `INSERT … ON CONFLICT DO NOTHING` angelegt und danach mit `SELECT … FOR UPDATE` gesperrt (Abschnitt 11).

### `shifts` (produktive Einträge einschließlich Frei, Urlaub, Krank)
| Spalte | Typ | |
|---|---|---|
| id | text | PK |
| site_id, employee_id | text | FK `(employee_id, site_id)` → Zuordnung |
| shift_date | date | |
| shift_type | text | |
| note | text | reiner Anzeigetext |
| origin | text | Herkunft (F17), siehe unten |
| position_id? | text | FK `(position_id, site_id)` → `positions` |
| snapshot_code? | text | |
| snapshot_start_min?, snapshot_duration_min? | smallint | |
| snapshot_night_rules? | boolean | |
| source_request_id? | text | FK `free_requests`, UQ |
| created_by?, updated_by? | text | FK `users`; leer bei Bestand |
| +V, +Z | | |

UQ `(employee_id, shift_date)`, **objektübergreifend**: Je Person und Kalendertag gibt es genau einen produktiven Eintrag. Ein „Frei“ in Objekt A belegt den Tag auch für Objekt B (entschieden, F4). · IX `(site_id, shift_date)`, `(position_id)`, `(employee_id, shift_date)`

**Gültigkeit am Tag:** Der Fremdschlüssel genügt nicht. Die Anwendung prüft je Eintrag und Tag gegen die Zuordnungszeiträume, für alle Eintragsarten: bei manueller Bearbeitung sofort, bei Übernahme und Freigabe für den ganzen Monat (D6 Regel 2).

**`origin`** (F17):
- CK auf `manuell`, `entwurf` (Übernahme), `freiwunsch` (Wunschannahme), `krankmeldung`, `import` (Bestand)
- CK `origin <> 'freiwunsch' OR shift_type = 'Frei'`
- Nur der Server setzt den Wert; ein Wert vom Client wird ignoriert bzw. abgewiesen.
- Bei Änderung von Art, Person oder Datum wird er neu bestimmt.
- **Trigger:** Ohne eine solche Änderung ist er unveränderlich. Ein `UPDATE` setzt nie `freiwunsch` oder `import`.
- Neue Einträge mit `freiwunsch` entstehen nur durch die Wunschannahme und tragen immer `source_request_id`. Importierte können ohne sie sein.
- Das Generator-Merkmal `auto_from_wish` leitet die Datenzugriffsschicht aus `origin = 'freiwunsch'` ab. Es ist keine Spalte.
- Die Notiz ist im Server weder Herkunfts- noch Planungsmerkmal. Einzige Ausnahme ist die einmalige Ableitung beim Import: `freiwunsch`, wenn die Art „Frei“ ist und die Notiz bytegenau mit `Automatisch aus Freiwunsch` beginnt, sonst `import`.

**Krankeinträge** (F14 Nr. 4): CK `shift_type = 'Krank'` ⇒ `note = ''` und `position_id`, `snapshot_code`, `snapshot_start_min`, `snapshot_duration_min`, `snapshot_night_rules` leer. `source_request_id` darf bestehen bleiben.

### `schedule_drafts`
`id` PK · `site_id` FK · `plan_year`, `plan_month` · `status` CK `Entwurf`, `Übernommen`, `Verworfen` · `title` · `generator_version` · `seed` bigint · `config_json` text · `report_json?` text · `base_fingerprint?` text · `fingerprint_algorithm` smallint (1 oder 2) · `wishes_hash?` text · `is_stale` boolean · `stale_since?`, `validated_at?`, `applied_at?` · `planning_model` smallint · `created_by?` · +V, +Z · IX `(site_id, plan_year, plan_month, status)` · UQ `(id, site_id)`

`config_json` und `report_json` bleiben `text`, damit der Inhalt byte-gleich erhalten bleibt. `report_json` und `base_fingerprint` sind nur in Monaten leer, die archiviert sind oder wieder geöffnet wurden (`archived_at` oder `reopened_at` gesetzt; Trigger; geleert von `dienstplan_retention`, die dort auch die Entwurfsdienste löscht). `wishes_hash` hat nur Hinweischarakter (F17). Übernommene Entwürfe sind nicht löschbar (B4). `report_json` kann die Angabe „krank“ enthalten (F14 Nr. 13).

### `schedule_draft_assignments`
`id` PK · `draft_id` · `site_id` · `employee_id` · `shift_date` · `shift_type` · `source` CK `generiert`, `manuell` · `position_id?` · +Z
FK `(draft_id, site_id)` → `schedule_drafts` **ON DELETE CASCADE** · FK `(position_id, site_id)` · FK `(employee_id, site_id)` · UQ `(draft_id, employee_id, shift_date)`

Entwurfsdienste tragen **kein** Herkunftskennzeichen (F17).

### `generation_jobs`
`id` PK · `site_id` · `plan_year`, `plan_month` · `planning_model` · `status` CK `wartet`, `läuft`, `fertig`, `fehler`, `abgebrochen` · `progress` smallint · `requested_by` · `draft_id?` · `error?` · +Z · UQ `(site_id, plan_year, plan_month) WHERE status IN ('wartet','läuft')`

`error` kann die Angabe „krank“ enthalten (F14 Nr. 13).

## 9. Freigaben

### `schedule_releases`
`id` PK · `site_id` FK · `plan_year`, `plan_month` CK · `version` int CK ≥ 1 · `status` CK `freigegeben`, `zurückgezogen` · `source` CK `entwurf`, `dienstplan` · `draft_id?` · `planning_model` · `fingerprint?` · `fingerprint_algorithm` · `content_hash?` · `previous_release_id?` FK · `approved_by` text · `approved_at` timestamptz · `approved_by_user_id?`, `approved_by_username?`, `approved_by_role?` · `withdrawn_by?`, `withdrawn_at?`, `withdraw_reason?`, `withdrawn_by_user_id?`, `withdrawn_by_username?`, `withdrawn_by_role?` · `identity_verified` boolean Vorgabe `false` · `check_json?` text · `seal` text · `seal_key_id` text · `seal_kind` text CK `freigabe`, `import` · `content_deleted_at?` timestamptz
CK: `fingerprint`, `content_hash`, `check_json` sind gesetzt, solange `content_deleted_at` leer ist, und danach leer

UQ `(site_id, plan_year, plan_month, version)` · UQ `(site_id, plan_year, plan_month) WHERE status='freigegeben'`
CK `NOT identity_verified OR approved_by_user_id IS NOT NULL`
CK: bei Rücknahme ist `withdraw_reason` gesetzt und nicht leer, solange `content_deleted_at` leer ist (F8, Ä32). Der Übergang zu `zurückgezogen` verlangt immer einen Grund (Trigger), auch bei gelöschtem Inhalt.

Freigeben und zurücknehmen dürfen SA und OL, die Rücknahme nur mit Begründung (F8).

### `schedule_release_items`
`release_id` FK · `employee_id` · `employee_name` · `shift_date` · `label` · `position_id?` · PK `(release_id, employee_id, shift_date)`
Bewusst ohne FK auf Mitarbeiter und Positionen: Es ist ein Abbild zum Freigabezeitpunkt.

### `schedule_release_events`
`id` PK · `release_id` FK · `kind` CK `freigegeben`, `zurückgezogen` · `actor` · `note` · `occurred_at` · `actor_user_id?`, `actor_role?` · `identity_verified` boolean

**Unveränderlichkeit** (doppelt abgesichert): Trigger erlauben nur den Übergang `freigegeben → zurückgezogen`; die Anwendungsrolle erhält auf Positionen und Ereignisse weder `UPDATE` noch `DELETE`.

**Löschweg nach Fristablauf** (F14 Nr. 14): Positionen und Ereignisse **ganzer** Freigabemonate werden gelöscht. Kopfzeile und Siegel bleiben; `content_deleted_at` wird gesetzt („Inhalt gelöscht“) und `check_json`, `content_hash`, `fingerprint`, `withdraw_reason` werden geleert (eine spätere Rücknahme durch Wiederöffnung trägt wieder einen Grund ein). Das darf nur die Rolle `dienstplan_retention`; jeder Lauf wird protokolliert. Der Unveränderlichkeits-Trigger erlaubt dieser Rolle genau diesen einmaligen Übergang. Gelöscht wird erst, wenn Löschfristen vorliegen (blockiert).

## 10. Protokolle und Technik

### `audit_log`
| Spalte | Typ | Teil |
|---|---|---|
| id | bigint identity | PK; geht nicht in den Hash ein |
| chain_key | text, FK `audit_chains` | Gerüst |
| chain_seq | bigint | Gerüst |
| hash_version | smallint | Gerüst |
| occurred_at | timestamptz | Gerüst |
| actor_user_id?, actor_role? | text | Inhalt |
| site_id? | text | Inhalt |
| action, entity_type, entity_id | text | Inhalt |
| subject_employee_id? | text | Inhalt (Auskunft) |
| request_id | text | Inhalt |
| ip? | text | Inhalt |
| is_retroactive, is_own_matter | boolean | Inhalt |
| reason? | text | Inhalt |
| before?, after? | **text** | Inhalt; byte-gleich gespeichert |
| salt? | bytea (32) | wird mit dem Inhalt gelöscht |
| payload_hash, prev_hash, entry_hash | bytea | Gerüst |
| content_deleted_at? | timestamptz | Gerüst |

UQ `(chain_key, chain_seq)` · IX `(site_id, occurred_at)`, `(entity_type, entity_id)`, `(actor_user_id, occurred_at)`, `(subject_employee_id, occurred_at)`
CK: Solange `content_deleted_at` leer ist, sind `salt` und die Pflichtinhalte gesetzt; danach sind alle Inhaltsspalten und `salt` leer.

**Löschfähige Verkettung** (F14 Nr. 6): Die Kette sichert einen Hash des Inhalts, nicht den Inhalt selbst. Aufbau, Kodierung und Prüfung stehen in [checksum-design.md](checksum-design.md) 4.6, Ketten und Zuordnung im Bericht B.5 KA1.

**Trigger** (Bericht B.5 KA3): Einfügen nur unter der Schreibsperre und passend zum Kettenkopf; die Anwendungsrolle fügt weder gelöschte Einträge noch Aktionen `retention.*`/`restore.*` ein; Inhalte leert nur `dienstplan_retention`; Lösch- und Wiederherstellungsvermerke werden nie geleert.

Keine Passwörter, Hashes von Passwörtern oder Sitzungswerte. Krankheitsangaben nur als Tatsache, ohne Freitext; die alte Notiz eines Eintrags, der „Krank“ wird, steht nicht in `before`. Einträge zu Krankmeldungen sind Gesundheitsdaten; Zugriff nur nach B9.

Welche Daten wie gelöscht werden, regelt der Bericht B.5 KA15. Die Löschfristen selbst sind **blockiert** (Bericht Abschnitt F, Blockade 3). Bis dahin wird nichts gelöscht. Das **Löschjournal** ist keine Tabelle: Es liegt außerhalb der Datenbank (F14 Nr. 9, B.5 KA9).

### `audit_chains` (neu)
`chain_key` text PK (`site:<site_id>` oder `global`) · `head_seq` bigint · `head_hash` bytea. Anlage zusammen mit dem Objekt; Fortschreiben nur um genau den eingefügten Eintrag (Trigger).

### `audit_write_lock` (neu)
Leere Tabelle ohne Zeilen, nur Ziel der Schreibsperre.

### `idempotency_keys`
`user_id` · `key` text · `request_hash` bytea · `status_code?` · `response?` jsonb · `created_at`, `expires_at` · PK `(user_id, key)` · IX `(expires_at)`

`response` enthält nur Kennungen und Status; Aufbewahrung 24 Stunden (F14 Nr. 13). `request_hash` umfasst Methode, Pfad und Inhalt. Der Schlüssel wird in derselben Transaktion wie die Wirkung angelegt (B.4).

### `import_runs`
`id` PK · `started_at`, `finished_at?` · `source_sha256` · `source_schema_version` int · `target_site_id` · `outcome` · `report?` jsonb (nach Fristablauf geleert)

`report` kann Namen und die Angabe „krank“ enthalten (F14 Nr. 13).

### `schema_migrations`
Vom Migrationswerkzeug verwaltet.

## 11. Instanz, Rechte und Transaktionen

### Instanz
Der Dienstplan hat eine **eigene PostgreSQL-17-Instanz** im eigenen Compose-Projekt (F11, D.2), mit der Erweiterung `btree_gist`. Sie teilt keine Datenbank mit RoadPilot. Die vorhandene Datenbank `dienstplan` auf der anderen Instanz wird weder verwendet noch verändert. Damit entfallen die frühere Grenze bei gemeinsam genutzter Instanz (K7) und die offene Frage nach deren Eigentümer.

### Rollen

| Rolle | Rechte |
|---|---|
| `dienstplan_owner` | besitzt das Schema, führt Migrationen, Import und die Wiederherstellungsprozedur aus; nicht von der laufenden API benutzt |
| `dienstplan_app` | nur `SELECT/INSERT/UPDATE/DELETE` wo nötig; Einschränkungen siehe unten |
| `dienstplan_backup` | nur Lesen, auf **alle** Tabellen und Sequenzen, auch künftige (Vorgaberechte; F18) |
| `dienstplan_retention` | nur nach Fristablauf, eng begrenzt (Bericht B.5 KA5): Protokollinhalte leeren und Löschvermerke einfügen, Kettenköpfe fortschreiben, bestätigte Abwesenheitshinweise löschen, Freigabemonate löschen und archivieren, Berichte und Fehlertexte archivierter Monate leeren, alte Anmelde- und Sicherheitsereignisse löschen; produktive Dienste, Wünsche und Urlaubsdaten löschen und ausgeschiedene Personen pseudonymisieren (KA15, mit Triggern); `UPDATE`-Recht auf `audit_write_lock` zum Sperren. Von der Anwendung nicht verwendet; jeder Lauf wird protokolliert |

Einschränkungen für `dienstplan_app`:

| Tabelle | Einschränkung |
|---|---|
| Protokolle (darunter `audit_log`), `schedule_release_items`, `schedule_release_events` | nur `SELECT/INSERT` |
| `audit_chains` | `SELECT/INSERT`, Fortschreiben nur über den Trigger-Rahmen |
| `audit_write_lock` | `UPDATE`-Recht allein zum Sperren; ein Trigger verbietet Zeilen |
| `employee_site_assignment_periods` | kein `DELETE` |
| `absence_notices` | kein `DELETE` |
| `schedule_months` | `archived_at` und `reopened_*` nur in den Übergängen der Wiederöffnung (Abschnitt 8) |
| `schedule_releases` | Änderung nur im Rahmen des Triggers (`freigegeben → zurückgezogen`) |

Keine Row-Level Security in der ersten Umsetzung (Bericht B.5 KA11); die Rechteprüfung liegt zentral in der API.

### Transaktionen (D6 Regel 5)
- Jede datenändernde Transaktion läuft in **SERIALIZABLE**, mit höchstens drei automatischen Wiederholungen bei `40001` oder `40P01`, danach `CONFLICT_RETRY`. Wiederholt wird immer die ganze Transaktion.
- Protokollierende Transaktionen nehmen als erste Anweisung `LOCK TABLE audit_write_lock IN EXCLUSIVE MODE`; `lock_timeout` 5 s, `idle_in_transaction_session_timeout` 10 s, `transaction_timeout` 30 s (Bericht B.5 KA2). Technische Prüfung und Lasttest vor der Implementierung sind Pflicht (T3-01, T3-09, T3-10).
- Sperrreihenfolge danach: Monatszeilen (nach Objekt, Jahr, Monat), dann Mitarbeiterzeilen (nach ID), dann Zuordnungs- und Zeitraumzeilen, danach alle sonstigen Zeilensperren, jeweils nach Primärschlüssel. Nie außer der Reihe nachsperren; kein `NOWAIT` oder `SKIP LOCKED`.
- Der Lesestand des Generators bleibt `REPEATABLE READ READ ONLY`.
- Das Verfahren steht vollständig im Bericht.

### Protokollierung der Instanz (F14 Nr. 7)
`log_error_verbosity = terse`, `log_min_error_statement = panic`, `log_statement = none`, keine Parameterprotokollierung. Speicherabbilder sind abgeschaltet.

## 12. Nicht übernommene Bestandstabellen

`users`, `card_credentials`, `security_events` (SQLite) gehören zum früheren Zwei-Rollen-Konzept. Sie sind im Referenzstand leer. Enthalten sie beim Import Zeilen, werden diese unverändert in ein Archivschema `legacy` kopiert und **nicht** zu Konten. `sqlite_sequence` entfällt.

## 13. Frühere offene Schemafragen

Alle zwölf sind entschieden. Maßgeblich ist der Bericht, Abschnitt B.5. Offen ist keine Schemafrage mehr; das vollständige SQL (K11) und die v2-Spezifikation (F17) sind Lieferungen vor Phase 3.

| Nr. | Frage | Entscheidung | Abschnitt |
|---|---|---|---|
| S1 | Löschrolle für Protokoll und Hinweise | `dienstplan_retention`, eng begrenzt (KA5) | 11 |
| S2 | „Inhalt gelöscht“ an Freigaben | `content_deleted_at`; Trigger erlaubt den einen Übergang (KA6) | 9 |
| S3 | Aufbau der Protokollkette | KA1–KA4; Kodierung in checksum-design 4.6 | 10 |
| S4 | `absence_notices` | KA8 | 6 |
| S5 | Entscheidungsvermerk an Wünschen | `decision_note` (KA11) | 6 |
| S6 | `id uuid` beim Zeitraum | durch D1 geklärt; UUID nur dort (`id`, `corrects_period_id`) | 5 |
| S7 | Felder der Zeiträume | Typen, `+V`, Trigger zu `valid_from` (KA11) | 5 |
| S8 | Rolle Mitarbeiter | `users.employee_id` (KA11) | 4 |
| S9 | TOTP und Wiederherstellungscodes | KA11 | 4 |
| S10 | Leere Spalten beim Krankeintrag | KA11 | 8 |
| S11 | „rückwirkend“, „eigene Sache“, Begründung | Protokollspalten (KA11) | 10 |
| S12 | Längen der Freitextfelder | KA11 | 1 |
