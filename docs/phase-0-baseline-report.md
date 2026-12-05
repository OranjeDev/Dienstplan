# Phase 0 – Ausgangszustand (Baseline)

Stand: 05.12.2026, Sicherungszeitstempel `20261205-004534`

**Ergebnis:** Der Ausgangszustand ist gesichert. Der Projektstand wurde testweise wiederhergestellt, neu gebaut und getestet. Einschränkungen stehen in Abschnitt 9.

An Anwendungscode, Konfiguration, Datenbank und Server wurde nichts geändert. Es gab keine Migration, keinen Commit, keinen Push, kein Tag und kein Release. Neu sind nur dieser Bericht und der Ordner `backups\`.

## 1. Projekt- und Git-Ausgangszustand

| Punkt | Stand |
|---|---|
| Projekt | `C:\Projekte\Dienstplan` (einziger Worktree) |
| Branch | `main`, gleichauf mit `origin/main` |
| Commit | `84318736159dd7b75ef39538c8f52b9780b1fe13` (02.12.2026, Excel- und PDF-Export) |
| Remote | `OranjeDev/Dienstplan` (privat) |
| Weiterer Remote-Branch | `origin/wip/phase3-generator` (`e9895a3`, laut Commit-Text nicht freigegeben) |
| Vorgemerkt / Stash / Tags | keine / keiner / keine |
| Geändert, nicht committet | 12 Dateien (+657 / −104 Zeilen) |
| Unversioniert | 14 Dateien |

**Geändert:** `.gitignore`, `README.md`, `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/capabilities/default.json`, `src-tauri/tauri.conf.json`, `src-tauri/src/database.rs`, `src-tauri/src/lib.rs`, `src/App.tsx`, `src/components/PlanningSettingsView.tsx`

**Unversioniert:** `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `docs/updates.md`, `release-notes/v0.1.0.md`, `scripts/release/` (3 Dateien), `src-tauri/tauri.release.conf.json`, `src/api/update.ts`, `src/components/UpdateSection.tsx` und `.css`, `src/lib/updateStore.ts`, `tests/release/release.test.mjs`, `tests/ui/updateStore.test.ts`

**Vorhandene Dokumentation:** `README.md`, `docs/updates.md`, `docs/security-architecture.md`, `docs/generator-spezifikation.md`

**Werkzeuge:** Node 26.13.1, npm 11.20.0, rustc und cargo 1.100.1, Windows 11. `core.autocrlf=true`.

### Update-Funktion

Sie ist vollständig vorhanden und unverändert: Tauri-Updater-Plugin, Oberfläche und Zustandslogik, Tauri-Berechtigungen, Release-Konfiguration, zwei GitHub-Actions-Workflows, Prüfskripte, Tests und Dokumentation. Zur selben uncommitteten Änderung gehört, dass neue Installationen **ohne Mitarbeiter** starten (der Seed-Import wurde aus `database.rs` entfernt).

**Sie ist noch nicht betriebsbereit:**

- `plugins.updater.pubkey` ist leer. Der Signaturschlüssel wurde noch nicht erzeugt.
- Das Repository `OranjeDev/Dienstplan-Releases` wurde nicht gefunden (nicht angelegt oder nicht sichtbar).
- Im privaten Repository sind keine Actions-Secrets hinterlegt.
- Die Workflows sind unversioniert und liefen daher noch nie auf GitHub mit diesem Stand.
- Ein Update wurde noch nie von Anfang bis Ende durchgespielt.

## 2. Datenbanksicherung

| Punkt | Wert |
|---|---|
| Original | `%APPDATA%\de.dienstplan.app\dienstplan.db` (`C:\Users\balle\AppData\Roaming\…`) |
| Sicherung | `C:\Projekte\Dienstplan\backups\phase-0\dienstplan-v7-20261205-004534.db` |
| Verfahren | SQLite-Backup-API (`node:sqlite`), Quelle nur lesend geöffnet |
| Größe | 1.261.568 Byte (308 Seiten), Original ebenso |
| `PRAGMA integrity_check` | `ok` (Original und Sicherung) |
| `PRAGMA foreign_key_check` | 0 Verstöße |
| Inhaltsvergleich | Schema und alle 20 Tabellen identisch |
| SHA-256 Original (vorher und nachher gleich) | `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c` |
| SHA-256 Sicherung | `9bc51b98e73f7d4cec9c63f441e31cba0f51a16f2a4a54cc58971170ae4b8b02` |

Die Datei-Prüfsummen von Original und Sicherung unterscheiden sich, weil die Backup-API den Dateikopf neu schreibt. Der Inhalt ist gleich. Das Prüfprotokoll mit Prüfsummen je Tabelle liegt neben der Sicherung (`….verify.json`).

Die Anwendung lief während der Sicherung nicht. Es gab keine WAL- oder Journal-Datei, keine Umleitung über `DIENSTPLAN_DB_PATH` und noch keinen `backups`-Ordner der Anwendung.

**Auf diesem Rechner ist die App nicht als Programm installiert** (`%LOCALAPPDATA%\dienstplan` fehlt). Gesichert ist die Datenbank dieses Rechners. Falls auf anderen Rechnern Daten gepflegt werden, sind sie nicht erfasst.

## 3. Projektsicherung

Ordner: `C:\Projekte\Dienstplan\backups\phase-0\` (rund 6 MB)

| Datei | Inhalt |
|---|---|
| `project-full-20261205-004534.tar.gz` | Vollständiger Arbeitsordner inkl. `.git`, ohne `node_modules`, `src-tauri/target`, `backups` |
| `repo-20261205-004534.bundle` | Gesamte Git-Historie aller Branches |
| `uncommitted-20261205-004534.patch` | Binärfähiger Diff der 12 geänderten Dateien |
| `untracked-20261205-004534.tar.gz` und `.txt` | Die 14 unversionierten Dateien und ihre Liste |
| `manifest-20261205-004534.sha256` | SHA-256 von 220 Projektdateien |
| `git-state-20261205-004534.txt` | Branch, Commits, Status |
| `fingerprints-20261205-004534.txt`, `fingerprint-probe-…rs.txt` | Entwurfs-Prüfsummen und der Test dazu |
| `SHA256SUMS` | Prüfsummen aller Sicherungsdateien |
| `logs\` | Ausgaben der Tests und Builds |

`backups\.gitignore` schließt den ganzen Ordner von Git aus, ohne eine bestehende Datei zu ändern.

**Die Sicherungen enthalten unverschlüsselte Personendaten** (Datenbank; im Quellstand `src/data/employees.seed.json`).

### Wiederherstellungstest

| Weg | Ergebnis |
|---|---|
| Vollarchiv in leeren Ordner entpackt | 220 von 220 Dateien bytegleich, `git status` identisch |
| Bundle klonen, Patch anwenden, Unversioniertes entpacken | 220 von 220 Dateien gleich bis auf Zeilenenden (CRLF/LF) |
| Neubau aus dem entpackten Vollarchiv (`npm ci`, Build, UI-, Release-, Rust-Tests, fmt) | gleiche Ergebnisse wie im Original, eigenes leeres Rust-Zielverzeichnis |

### Wiederherstellen

```powershell
$B = "C:\Projekte\Dienstplan\backups\phase-0"
# Projekt: immer in einen NEUEN, leeren Ordner
New-Item -ItemType Directory C:\Projekte\Dienstplan-restore
tar -xzf "$B\project-full-20261205-004534.tar.gz" -C C:\Projekte\Dienstplan-restore

# Datenbank: Anwendung schließen, vorhandene Datei aufheben, Sicherung kopieren
$D = "$env:APPDATA\de.dienstplan.app"
Rename-Item "$D\dienstplan.db" "dienstplan.db.alt"
Copy-Item "$B\dienstplan-v7-20261205-004534.db" "$D\dienstplan.db"
```

## 4. Tests und Builds

Ausgeführt im Originalprojekt, nach den Sicherungen.

| Befehl | Ergebnis | Details |
|---|---|---|
| `node scripts/release/check-release.mjs` | bestanden | Version 0.1.0 |
| `npm ci` | bestanden | 45 Pakete, 0 bekannte Schwachstellen |
| `npm run build` | bestanden | `tsc` und Vite, 104 Module; 1 Warnung |
| `npm run test:ui` | bestanden | **98/98**, 0 fehlgeschlagen, 0 übersprungen |
| `npm run test:release` | bestanden | **10/10**, 0 fehlgeschlagen, 0 übersprungen |
| `node scripts/release/personal-data.mjs dist` | bestanden | 7 Dateien, 0 Funde |
| `cargo fmt --check` | bestanden | keine Abweichungen |
| `cargo test --locked` | bestanden | **442 bestanden**, 0 fehlgeschlagen, **8 ignoriert**, keine Warnungen |
| `npm run tauri build -- --no-bundle -- --locked` | bestanden | Release-Profil, EXE gebaut, kein Installer |
| `node scripts/release/check-release.mjs v0.1.0` | **fehlgeschlagen (erwartet)** | öffentlicher Signaturschlüssel fehlt |

**Warnung:** Vite meldet Pakete über 500 kB (`pdfmake` 833 kB, `vfs_fonts` 855 kB). Das ist nur ein Größenhinweis.

**Ignorierte Rust-Tests** (manuelle Hilfs- und Echtdatentests, nicht ausgeführt): `render_spec_file`, `balanced_capture`, `print_comparison`, `print_wishes`, `real_data_comparison`, `real_data_free_days_and_min_hours`, `print_sample_plan`, `migration_of_a_real_copy_keeps_everything`

**Nicht geprüft:** NSIS-Installer, Signierung, Bedienung der laufenden Oberfläche, `cargo clippy`, `cargo audit` (für Rust-Abhängigkeiten gibt es damit keine Schwachstellenaussage).

**Auswirkung auf den Projektordner:** `npm ci` und die Builds haben weder Quellen noch Lockfiles verändert (Manifest danach identisch). `node_modules`, `dist`, `src-tauri/target` und `src-tauri/gen` wurden neu geschrieben; alle sind von Git ausgenommen.

## 5. Datenbestand und Migrationsstand

**Schemaversion:** `user_version = 7`, entspricht `LATEST_VERSION = 7`. Keine Migration steht aus. Journal-Modus `delete`, UTF-8.

Die Auswertung erfolgte nur lesend an der Sicherung.

### Tabellen

PK = Primärschlüssel, FK = Fremdschlüssel. T = TEXT, I = INTEGER, R = REAL.

| Tabelle | Zeilen | Spalten | Schlüssel |
|---|---:|---|---|
| `employees` | 15 | id, first_name, last_name, personnel_number T; active I; shift_profile T; individual_early/late/night/day I; weekly_hours R; contract_type, note T; exclude_from_auto_planning I; auto_planning_note, created_at, updated_at T | PK id |
| `shifts` | 334 | id, employee_id, shift_date, shift_type, note, position_id, snapshot_code T; snapshot_start_min, snapshot_duration_min, snapshot_night_rules I; created_at, updated_at T | PK id; FK employee (CASCADE), position; eindeutig (employee_id, shift_date) |
| `free_requests` | 0 | id, employee_id, request_date, request_type, priority, note, created_at, updated_at T | PK id; FK employee (CASCADE) |
| `vacation_entries` | 0 | id, employee_id, start_date, end_date, status, note T; counted_days I; created_at, updated_at T | PK id; FK employee (CASCADE) |
| `vacation_entitlements` | 0 | employee_id T; year I; entitlement_days, carry_over_days R; updated_at T | PK (employee_id, year); FK employee |
| `employee_work_week` | 0 | employee_id T; weekdays I; updated_at T | PK, FK employee |
| `company_special_days` | 0 | id, special_date, name, note, created_at T | PK id; eindeutig special_date |
| `shift_definitions` | 5 | id, name, color T; start_min, end_min, workdays, night_rules, active, sort_order I; created_at, updated_at T | PK id |
| `positions` | 10 | id, code, name, shift_id, color T; demand, active, sort_order I; created_at, updated_at T | PK id; FK shift (RESTRICT); eindeutig code |
| `employee_position_permissions` | 95 | employee_id, position_id T; allowed I; updated_at T | PK (beide); FK (CASCADE) |
| `app_settings` | 4 | key, value, updated_at T | PK key |
| `schedule_drafts` | 3 | id T; plan_year, plan_month I; status, title, generator_version T; seed I; config_json, report_json, base_fingerprint T; is_stale I; stale_since, validated_at, created_at, updated_at, applied_at T; planning_model I | PK id |
| `schedule_draft_assignments` | 773 | id, draft_id, employee_id, shift_date, shift_type, source, position_id, created_at, updated_at T | PK id; FK draft, employee (CASCADE), position; eindeutig (draft_id, employee_id, shift_date) |
| `schedule_releases` | 0 | id T; plan_year, plan_month, version, planning_model I; status, source, draft_id, fingerprint, content_hash, previous_release_id, approved_by/at, withdrawn_by/at, withdraw_reason, check_json T; Identitätsfelder; identity_verified I | PK id; eindeutig (year, month, version); nur eine aktive Freigabe je Monat |
| `schedule_release_items` | 0 | release_id, employee_id, employee_name, shift_date, label, position_id T | PK (release, employee, date); FK release |
| `schedule_release_events` | 0 | id, release_id, kind, actor, note, occurred_at, actor_user_id, actor_role T; identity_verified I | PK id; FK release |
| `users` | 0 | id, username, role T; active, must_change_password I; Zeitstempel T | PK id; Rolle nur 2 Werte; 1 aktives Konto je Rolle |
| `card_credentials` | 0 | id, user_id, card_hmac, key_id, status T; Anlage- und Sperrfelder T | PK id; FK user |
| `security_events` | 0 | id I; occurred_at, kind, Akteurfelder, detail T | PK id |
| `sqlite_sequence` | 0 | name, seq | intern |

**Indizes:** `idx_employees_active`, `idx_shifts_employee`, `idx_shifts_date`, `idx_shifts_position`, `idx_free_requests_date`, `idx_free_requests_employee`, `idx_vacation_entries_employee`, `idx_positions_code` (eindeutig), `idx_positions_shift`, `idx_schedule_drafts_month`, `idx_draft_assignments_draft`, `idx_schedule_releases_active` (eindeutig, teilweise), `idx_users_username`, `idx_users_one_active_per_role`, `idx_card_credentials_hmac`, dazu die automatischen Schlüsselindizes.

**Trigger (17), keine Views:** Freigaben nicht löschbar und nur zurückziehbar; Freigabepositionen, Freigabe- und Sicherheitsereignisse unveränderlich; Konten nicht löschbar, Identität unveränderlich, keine Reaktivierung, Leitungskonto bleibt aktiv, höchstens zwei; Karten nicht löschbar, nur sperrbar, höchstens zwei, letzte Leitungskarte bleibt.

### Mitarbeiter-IDs

15 Datensätze, davon 13 aktiv, 2 inaktiv. IDs (Text): `1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 16, 17`. Inaktiv: `2`, `11`. Neue Mitarbeiter, Dienste und Freiwünsche erhalten UUIDs; Entwürfe, Positionen und Schichttypen haben 32-stellige Hex-IDs.

### Dienstplan, Urlaub, Abwesenheiten

Alle 334 Einträge liegen im **Dezember 2026**.

| Art | Anzahl |
|---|---:|
| Positionsdienste (IK1F, IK1S, IK1N, LF, LS, LN je 31; IK2F 23; IK2S 20; IK3 20) | 249 |
| **Urlaub** (8 Mitarbeiter, 01.–31.12.2026, ohne Notizen) | **58** |
| Frei (06.–31.12.2026) | 27 |
| Krank | 0 |

Die **58 Urlaubstage** sind vorhanden und gesichert. Sie stehen nur in `shifts`; `vacation_entries` ist leer. Sie dürfen nicht automatisch zu Urlaubsanträgen werden.

### Freiwünsche und Einstellungen

Freiwünsche: 0. Urlaubsansprüche, Arbeitswochen, Sondertage: 0. Einstellungsschlüssel: `planning_settings_model2`, `bank_holidays`, `holiday_options`, `holiday_state`. Einsatzberechtigungen: 95 Zeilen (83 erlaubt, 12 nicht erlaubt).

### Entwürfe und Freigaben

| Monat | Status | Modell | Generator | Dienste | Prüfsumme heute |
|---|---|---|---|---:|---|
| 12/2026 | Übernommen | 2 | 2.1.0 | 249 | abweichend |
| 01/2027 | **Entwurf (offen)** | 2 | 2.2.0 | 272 | **stimmt überein** |
| 02/2027 | Verworfen | 2 | 2.1.0 | 252 | abweichend |

- Der **offene Januar-Entwurf ist gültig**. Er ist der Referenzfall für jede Migration: Seine Prüfsumme muss danach noch passen.
- Beim übernommenen Dezember ist die Abweichung zu erwarten, weil die Übernahme selbst den Plan ändert. Beim verworfenen Februar ist sie ohne Wirkung; die Ursache wurde nicht untersucht.
- Die Neuberechnung lief in einer Wegwerfkopie des Projekts gegen eine Kopie der Datenbank, schreibgeschützt.
- **Es gibt keine Freigaben** (0 Freigaben, 0 Ereignisse). Der übernommene Dezemberplan wurde in dieser Datenbank nicht freigegeben. Historische Freigaben, die geschützt oder als nicht verifiziert behalten werden müssten, liegen hier nicht vor.

### Folgen für die Migration nach PostgreSQL

1. **Prüfsumme gilt heute global.** Sie liest alle Mitarbeiter, Schichttypen, Positionen und Berechtigungen. Kommt ein zweites Objekt dazu, würden Entwürfe des ersten veralten. Sie muss je Objekt eingegrenzt werden und für das bestehende Objekt **dieselbe Bytefolge** erzeugen.
2. **Datentypen gehen in die Prüfsumme ein.** Werte wie `active` oder `night_rules` werden als `0`/`1` verkettet. Echte Booleans, andere Datums- oder Zahlenformate ändern das Ergebnis.
3. **Sortierung** muss der SQLite-Binärsortierung entsprechen (in PostgreSQL `COLLATE "C"`).
4. **IDs sind Teil der Prüfsummen** (`base_fingerprint`, `content_hash` der Freigaben). Sie müssen unverändert bleiben.
5. **Nummern-IDs kollidieren,** falls je Daten aus mehreren Installationen zusammengeführt werden.
6. **Globale Eindeutigkeiten** passen nicht zu mehreren Objekten: Positionscode, aktive Freigabe und Version je Monat, Sondertag je Datum, Einstellungsschlüssel, Konten je Rolle. Keine Tabelle hat eine Objektspalte.
7. „Ein Dienst je Mitarbeiter und Tag“ sollte auch objektübergreifend gelten.

## 6. Sicherheitsbefunde

Es wurden keine Passwörter, Schlüssel oder Tokens ausgegeben. Im Projekt liegen keine Schlüssel- oder `.env`-Dateien. Dies ist eine Bestandsaufnahme, kein vollständiges Sicherheitsaudit. Der Hetzner-Server wurde nicht untersucht.

### Vorhanden

- Startprüfung: Eine fehlende oder beschädigte Datenbank wird nicht durch eine leere ersetzt.
- Automatische, geprüfte Sicherung vor Migrationen; jede Migration in eigener Transaktion.
- Fremdschlüssel aktiv; Freigaben und Protokolle durch Trigger unveränderlich.
- Freigaben müssen ausdrücklich bestätigt werden und werden ehrlich als nicht verifiziert (`identity_verified = 0`, „Lokale Planung“) gespeichert.
- Update-Signaturprüfung inkl. signierter Version (konfiguriert, Schlüssel fehlt noch).
- Actions per Commit-SHA festgelegt, minimale Workflow-Rechte, Prüfung der Artefakte auf Mitarbeiternamen.
- Eng gefasste Updater-Berechtigungen.

### Fehlt

| Befund | Bedeutung |
|---|---|
| Keine Anmeldung, keine Rollen, keine Sitzungen (seit `f44c8b4`) | Alle Funktionen sind für jeden mit Zugriff auf das Windows-Konto nutzbar |
| Keine personenbezogene Protokollierung | Die verlangte Protokollierung jeder Freigabe durch den Systemadministrator ist so nicht möglich |
| Datenbank und Sicherungen unverschlüsselt | Personendaten im Klartext |
| `csp: null` in `tauri.conf.json` | Keine Content-Security-Policy; vor Netzwerkzugriff zu setzen |
| Mitarbeiternamen in `src/data/employees.seed.json`, versioniert und in der Historie | Privates Repository; nie öffentlich machen |
| Keine Server-API, kein TLS-, Mandanten- oder Missbrauchsschutz | Vollständig neu zu bauen |

### Frühere Konzepte (Stand `f44c8b4^`)

**Wiederverwendbar als Muster:**
- zentrale Rechtetabelle über alle Befehle, abgesichert durch einen Test, dass kein Befehl fehlt
- Prüfung und Sitzung ausschließlich im Backend
- Tabelle `security_events` und die Akteurfelder der Freigaben
- Testfälle zu Rechten und Sitzungsablauf

**Anzupassen oder zu ersetzen:**
- Nur **zwei** Rollen (Objektleiter, Dienstplanverantwortlicher); Systemadministrator und Mitarbeiter fehlen.
- Datenbankregeln erlauben höchstens zwei aktive Konten, eines je Rolle. Das widerspricht mehreren Verantwortlichen je Objekt.
- Rechte waren nicht je Objekt vergeben.
- Freigeben durfte nur der Objektleiter.
- Kartenanmeldung, lokaler Schlüsselspeicher, DPAPI und Datenbankverschlüsselungskonzept sind auf einen Einzelplatz ausgelegt und für den Server nicht geeignet.

### Für den zentralen Server nötig

Die Programme dürfen nicht direkt auf PostgreSQL zugreifen, sondern nur über eine eigene API. Dazu: serverseitige Anmeldung mit gehashten Passwörtern, Sitzungen oder kurzlebige Tokens, Rechteprüfung je Anfrage **und je Objekt**, Prüfprotokoll mit Benutzer-ID, TLS, Begrenzung von Anmeldeversuchen, Geheimnisverwaltung außerhalb des Repositorys, verschlüsselte Sicherungen mit Rückspielprobe, Zugriff zunächst nur intern (z. B. VPN) und ein Datenschutzkonzept.

## 7. Offene Probleme und Risiken

**Vorbestehend** (schon vor Phase 0 vorhanden):

1. Die Update-Funktion ist nicht committet. Außer auf diesem Rechner gibt es keine Kopie.
2. Die Update-Funktion ist nicht betriebsbereit (Abschnitt 1).
3. **Widerspruch zur Vorgabe „nicht öffentlich“:** Das Update-Konzept sieht ein **öffentliches** Release-Repository vor. Die Installer wären für jeden herunterladbar. Vor der Einrichtung ist eine Entscheidung nötig.
4. `npm run tauri dev` verwendet **dieselbe Datenbank** wie die normale Nutzung. Für die weitere Entwicklung `DIENSTPLAN_DB_PATH` auf eine Kopie setzen.
5. Eine alte Dateikopie `src/Dienstplan_V1_6_5_Fix/src/App.tsx` ist versioniert (vom TypeScript-Build ausgeschlossen).
6. `README.md` ist größtenteils noch die Vorlage.
7. Die Rust-Version ist nicht festgelegt (CI nutzt „stable“).

**Aus Phase 0:**

8. Alle Sicherungen liegen **auf demselben Laufwerk** wie die Originale. Bei einem Defekt gehen sie mit verloren.

**Offene fachliche Fragen:**

- Darf der Dienstplanverantwortliche Pläne freigeben, oder nur Objektleiter und Systemadministrator?
- Kann ein Mitarbeiter in mehreren Objekten eingesetzt werden?
- Wird auf weiteren Rechnern mit eigenen Datenbanken gearbeitet?
- Wie greifen Mitarbeiter zu (Desktop-Programm, Web, mobil)?
- Muss die Anwendung ohne Serververbindung weiterarbeiten können?

## 8. Empfehlungen für die nächsten Phasen

**Vor Phase 1** (nur mit Freigabe):

1. `backups\phase-0\` zusätzlich auf einen getrennten, verschlüsselten Datenträger kopieren.
2. Den Stand der Update-Funktion auf einem Branch committen und in das private Repository pushen.
3. Release-Repository und Signaturschlüssel zurückstellen, bis Befund 3 entschieden ist.

**Phase 1 – Zielmodell und Migrationskonzept** (ohne Server und ohne Änderung an echten Daten):

1. Offene fachliche Fragen klären.
2. PostgreSQL-Zielschema mit Objektbezug, vier Rollen und mehreren Verantwortlichen je Objekt entwerfen.
3. Referenztests für `base_fingerprint` und `content_hash` anlegen, bevor sich am Datenzugriff etwas ändert.
4. Migrationskonzept mit Prüfliste festlegen: IDs erhalten, Zeilenzahlen gleich, 58 Urlaubstage, Januar-Entwurf weiterhin gültig, nichts nachträglich als verifiziert markieren.
5. API- und Rechtekonzept (Rolle × Objekt × Aktion) beschreiben.

**Danach:** Phase 2 Server-API mit Anmeldung und Rechten in einer Testumgebung, Phase 3 Probemigration mit Datenkopie, Phase 4 Umstellung des Programms auf die API. Den Hetzner-Server vor Phase 2 gesondert und zunächst nur lesend aufnehmen.

## 9. Ist der Ausgangszustand gesichert und reproduzierbar?

**Ja.** Datenbank und Projektstand dieses Rechners sind vollständig gesichert und geprüft. Der Projektstand ließ sich aus der Sicherung wiederherstellen, bauen und mit gleichen Ergebnissen testen.

**Grenzen dieser Aussage:**

- Der Neubau lief auf demselben Rechner mit denselben Werkzeugen und vorhandenen Paket-Caches, nicht auf einem frischen System.
- Abhängigkeiten sind nicht in der Sicherung. Sie werden über die Lockfiles aus den Paketquellen geladen.
- Nicht erfasst sind Datenbanken anderer Rechner, die Oberflächeneinstellungen unter `%LOCALAPPDATA%\de.dienstplan.app` und alles auf dem Server.
- Die Rückspielung der Datenbank in die laufende Anwendung wurde nicht ausprobiert; die Sicherung wurde nur strukturell und inhaltlich geprüft.
