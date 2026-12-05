# Zielarchitektur

Status: Konzept aus Phase 1, an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). **Weicht etwas ab, gilt der Bericht.** Nichts davon ist implementiert oder auf einem Server geprüft.

## 1. Überblick

```
 Browser (React/TS, mit Vite gebaut)          optional später: Tauri-Client
        │  HTTPS                                      │  HTTPS
        ▼                                             ▼
 ┌─────────────────────────── Hetzner-Server (Debian 13) ───────────────────────────┐
 │  Caddy: TLS, statisches Frontend, Weiterleitung an die API, interner Zugang      │
 │        │                                                                         │
 │        ▼                                                                         │
 │  dienstplan-api (Rust)                      dienstplan-worker (Rust)             │
 │  Anmeldung · Rechte · Fachlogik · Audit     Generatorläufe, Wartungsaufgaben     │
 │        │                                            │                            │
 │        └──────────────► PostgreSQL 17, Datenbank `dienstplan` ◄──────────────────┘
 └──────────────────────────────────────────────────────────────────────────────────┘
```

Eine Installation, eine Datenbank, beliebig viele Objekte (Standort = Objekt). Clients greifen nie direkt auf die Datenbank zu.

## 2. Bausteine

| Baustein | Aufgabe | Herkunft |
|---|---|---|
| `domain` (Rust-Bibliothek, **existiert noch nicht**) | Generator, Validierung, Regeln, Fairness, Urlaubs- und Feiertagsrechnung, Prüfsummen | soll aus `src-tauri/src/scheduler` herausgelöst werden, Verhalten unverändert; erfordert Umbau |
| `server` (Rust) | HTTP-API, Anmeldung, Rechte, Transaktionen, Datenzugriff PostgreSQL | neu, mit axum, sqlx und tokio |
| `worker` | lange Läufe außerhalb der HTTP-Anfrage | neu; zunächst derselbe Prozess wie `server` möglich |
| `import` | einmalige Übernahme aus SQLite | neu, siehe [migration-strategy.md](migration-strategy.md) |
| `web` (React/TS) | Oberfläche | bestehendes `src/`, Transport ersetzt |
| `src-tauri` | optionaler Desktop-Client | bleibt; Update-Funktion bleibt |

### Warum die Fachlogik erhalten werden kann

**Planungslogik und Datenzugriff sind heute nicht vollständig getrennt** (Abschlussprüfung, K4; im Code nachgeprüft).

| Befund | Module |
|---|---|
| enthalten selbst weder SQL noch Tauri | `calendar`, `catalog`, `distribution`, `fairness_history`, `feasibility`, `free_days`, `generator`, `holidays`, `model`, `planning_settings`, `position_balance`, `position_generator`, `position_validate`, `quality`, `rules`, `schedule_view`, `scoring`, `sequence_rules`, `targets`, `vacation`, `validate` |
| …hängen aber an einem Modul mit SQL und Tauri | `model` (nutzt `bank_holidays::rule_date`) und `position_validate` (zusätzlich den Typ `BankHoliday`). Über `model` betrifft das **mittelbar den größten Teil** der oben genannten Module |
| mischen Fachregeln und SQL | `repository` (rund 2.300 Zeilen), `release` (rund 1.400), `vacation_repository`, `catalog_repository`, `settings_repository`, `bank_holidays`, `sickness` |
| verweisen gegenseitig aufeinander | u. a. `repository` ↔ `release`, `release` ↔ `vacation_repository`, `repository` ↔ `settings_repository` |

Außerdem liegt SQL in `database*.rs`, `migrations.rs` und einzelnen Kommandohüllen. Erst muss `bank_holidays` in reine Regeln und Datenzugriff geteilt werden, dann sind die Verflechtungen aufzulösen. Ob dabei alle Regeln unverändert bleiben, ist **nicht belegt** und muss durch Vergleichstests vor dem Umbau abgesichert werden. Das ist der aufwendigste und riskanteste Teil.

### Frontend

- Die Dateien unter `src/api/` kapseln die Tauri-Aufrufe bereits. `src/App.tsx` ruft `invoke` zusätzlich direkt auf; diese Aufrufe wandern nach `src/api/`.
- Ein Transport (HTTP) ersetzt `invoke`. Jede Anfrage nennt das Objekt im Pfad: `/api/v1/sites/{siteId}/…`.
- Neu: Anmeldung, Objektauswahl und -wechsel, Konfliktmeldungen, eine eigene schlanke Mitarbeiteransicht.
- Beim Objektwechsel wird der gesamte geladene Zustand verworfen.
- Tauri-gebunden und im Browser zu ersetzen:

| Heute | Im Browser |
|---|---|
| Excel über `save_schedule_xlsx_command` (Speicherdialog) | Server erzeugt die Datei mit demselben Rust-Code, Browser lädt sie |
| PDF im Frontend erzeugt, Rust speichert | Download direkt im Browser |
| `revealItemInDir` | entfällt |
| Fortschritt über Tauri-`Channel` | Auftragsstatus per Server-Sent Events oder Abfrage |
| Updater | entfällt (siehe Abschnitt 7) |

## 3. Datenfluss

**Lesen:** Browser → Sitzung prüfen → Rolle für *dieses* Objekt prüfen → Abfrage mit Objektfilter → Antwort mit Versionsnummern.

**Ändern:** zusätzlich CSRF- und Herkunftsprüfung, Idempotenzschlüssel, erwartete Version → eine Transaktion: sperren, prüfen, schreiben, Änderungsprotokoll → Antwort mit neuer Version. Details: [concurrency-design.md](concurrency-design.md).

**Generieren:** Auftrag anlegen → Worker liest alle Eingaben aus **einem** Datenstand, berechnet die Prüfsumme desselben Stands → Generator läuft ohne offene Transaktion → Entwurf in kurzer Transaktion speichern.

**Fehler:** einheitliches Format mit Code und deutscher Meldung. Interne Details werden nur protokolliert.

## 4. Mehrstandort

- **Global:** Benutzerkonten, Mitarbeiterstammdaten, Urlaub und Urlaubskontingente, vertragliche Arbeitstage, Systemeinstellungen, unternehmensweite Sondertage.
- **Je Objekt:** Zuordnungen, Rollen, Schichten, Positionen, Einsatzberechtigungen, Dienstpläne, Entwürfe, Wünsche, Freigaben, Planungs- und Feiertagseinstellungen, objektspezifische Sondertage.
- Ein Mitarbeiter hat **einen** Datensatz, **ein** Konto und mehrere Zuordnungen, davon genau eine als Stammobjekt (F2).

**Gemeinsam eingesetzte Mitarbeiter** sind die einzige Stelle, an der sich Objekte berühren. Doppelbelegung, Ruhezeiten, Nachtblöcke und Höchststunden müssen objektübergreifend gelten. Das andere Objekt erhält nur eine anonyme Belegung (Datum, Beginn, Dauer, Nachtkennzeichen), ohne Objektname, Position, Art oder Notiz (F1).

## 5. Betrieb auf dem Server (nur Konzept)

Die Angaben zum Server stammen aus der Vorgabe. Er wurde **nicht** geprüft, es gab keine Verbindung. Maßgeblich sind F10, F11 und F18 des Berichts.

| Thema | Konzept |
|---|---|
| Ort | `/opt/dienstplan/app` mit eigenem Compose-Projekt |
| Container | WireGuard, eigener Caddy (im Netz-Namensraum von WireGuard), API, Worker, eigene PostgreSQL-17-Instanz, Sicherung |
| Netze | `dienstplan-wg-uplink`, `dienstplan-edge` (intern), `dienstplan-internal` (intern), `dienstplan-backup-egress`; kein Beitritt zu RoadPilot-Netzen; eigene nftables-Tabelle auf dem Host |
| PostgreSQL | eigene Instanz, kein veröffentlichter Port; Rollen `dienstplan_owner`, `_app`, `_backup`, `_retention` |
| Domains | Frontend `https://bosch.bz`, API `https://api.bosch.bz`, beide über den eigenen Caddy; `roadpilot.cc` gehört RoadPilot |
| Zugang | ausschließlich WireGuard |
| Zertifikate, Client-IP | ACME DNS-01; [security-concept.md](security-concept.md) 8.1 |
| Umgebungen | lokale Entwicklung → Test auf dem Server mit erfundenen Daten → echte Daten erst nach Blockade 3 |
| Sicherungen | zweimal täglich, mit `age` verschlüsselt, externes unveränderbares Ziel, Prüfstufen, Löschjournal, Anker der Protokollketten (F18, B.5 KA9/KA10) |
| Löschläufe | einmaliger Prozess im Sicherungscontainer mit der Rolle `dienstplan_retention`, erst wenn Fristen vorliegen |
| Überwachung | Zustands-Endpunkt, strukturierte Protokolle ohne Personendaten, Warnungen nach F18, täglicher Prüflauf für Ketten und Siegel |
| Zeit | Server und Datenbank in UTC; Dienstdaten sind Kalendertage der Zeitzone des Objekts (`Europe/Berlin`) |

### Verhältnis zu RoadPilot

Der Befund K6 (eine gute Netztrennung über den vorhandenen Caddy verlangt eine Änderung an ihm) gilt weiter. Er ist durch den **eigenen Stack** gegenstandslos: Der vorhandene Caddy und die vorhandene PostgreSQL-Instanz werden weder genutzt noch verändert (F11). Host, Kernel und Docker-Dienst bleiben gemeinsam.

Vor Phase 7 braucht es eine rein lesende Bestandsaufnahme zur Kollisionsprüfung, mit eigener Freigabe. Domain, DNS und Compose werden erst in einer freigegebenen Betriebsphase angefasst.

## 6. Offlinebetrieb (später, nicht Teil der ersten Umsetzung)

- Nur Lesen, nur die **eigenen freigegebenen** Dienste eines begrenzten Zeitraums (z. B. laufender und nächster Monat).
- Speicherung im Browser (Service Worker für Programmdateien, IndexedDB für Daten), sichtbarer Stand („Stand vom …“), Ablauf nach z. B. 14 Tagen, Löschen bei Abmeldung.
- Keine Krankheitsangaben, keine Kontaktdaten Dritter, keine Daten anderer Mitarbeiter auf dem Gerät.
- Verschlüsselung mit nicht exportierbarem WebCrypto-Schlüssel. Das schützt begrenzt: Wer das entsperrte Gerät samt Browserprofil hat, kann lesen.
- **Keine Offline-Änderungen und keine Zusammenführung.** Anträge und Planänderungen brauchen den Server.
- Eine Deaktivierung wirkt auf ein Offline-Gerät erst beim nächsten Kontakt oder Ablauf.

## 7. Updates und Veröffentlichung

**Browseranwendung:** Ein Update ist ein neues Deployment. Reihenfolge: Sicherung → Datenbankmigration (additiv) → API → Frontend. Die Oberfläche vergleicht ihre Version mit der des Servers und bittet um Neuladen. Die API bleibt eine Version lang abwärtskompatibel.

**Tauri-Client (optional):** später ein dünner Client mit derselben Oberfläche gegen dieselbe API, ohne eigene Datenbank (F12). Die vorhandene Update-Funktion (Signaturprüfung, signierte Version, Oberfläche, Workflow) bleibt erhalten und wird jetzt nicht verändert.

**Widerspruch:** Das heutige Release-Konzept sieht ein öffentliches Repository vor.

| Möglichkeit | Bewertung |
|---|---|
| Installer und `latest.json` auf dem eigenen Server hinter dem VPN | **entschieden** (F12, Phase 9); nichts wird öffentlich, Signaturprüfung bleibt |
| Privates GitHub-Repository mit Token in der App | abzulehnen: Token läge in jeder Installation |
| Öffentliches Repository wie bisher | verworfen (F12) |

Bis dahin: kein Tag, keine Schlüssel, keine Secrets, kein Release.

## 8. Übergang

Die lokale Anwendung bleibt unverändert nutzbar, bis die Umstellung freigegeben ist. Es gibt **keinen Parallelbetrieb mit Synchronisation** zwischen SQLite und PostgreSQL. Nach der Umstellung ist PostgreSQL die einzige führende Datenbank.
