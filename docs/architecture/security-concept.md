# Sicherheitskonzept

Status: Konzept aus Phase 1, an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (05.12.2026). **Weicht etwas ab, gilt der Bericht.** Nichts ist implementiert oder getestet. Die Argon2id-Parameter sind Startwerte und auf dem Server zu messen.

## 1. Schutzgüter und Angreifer

**Schutzgüter:** Personaldaten, Kontakt- und Vertragsdaten, **Krankheitseinträge** (Gesundheitsdaten, besonders schutzwürdig), Dienstpläne (verraten, wer wann wo ist), Freigabenachweise, Zugangsdaten.

**Angreifer:** Unbekannte aus dem Internet; angemeldete Personen, die auf fremde Objekte oder Daten zugreifen wollen; jemand mit gestohlenem Gerät oder Passwort; ein kompromittierter Nachbardienst auf demselben Server (RoadPilot).

## 2. Anmeldung

| Thema | Festlegung |
|---|---|
| Passwort-Hash | **Argon2id**, Start: 64 MiB, 3 Durchläufe, Parallelität 1, 16 Byte Salt; Ziel rund 0,3–1 s auf dem Server. Parameter stehen im Hash, Anhebung beim nächsten Login |
| Überlastschutz | begrenzte Zahl gleichzeitiger Hash-Berechnungen |
| Passwortregeln | mindestens 12 Zeichen, keine Zeichenklassen-Pflicht, Abgleich gegen bekannte/triviale Passwörter, kein erzwungener Turnus |
| Erstzugang | einmaliger, befristeter Aktivierungscode; niemand kennt das Passwort eines anderen |
| Zurücksetzen | ohne Mailversand: Einmalcode, persönlich übergeben; Aktivierung 72 Stunden, Zurücksetzen 24 Stunden; wer darf: F13 und B7 |
| Ändern | nur mit altem Passwort; beendet alle anderen Sitzungen |
| Fehlermeldung | immer gleich; bei unbekanntem Namen trotzdem Hash rechnen |
| Brute Force | wachsende Wartezeit je Konto und je IP (ab 5 Fehlversuchen, höchstens 15 Minuten); keine dauerhafte Sperre; Ereignisse protokollieren |
| Zweiter Faktor | TOTP verpflichtend für SA, OL und DV, ab echtem Betrieb (F13); 10 Wiederherstellungscodes mit mindestens 80 Bit |
| Erster Administrator | Kommandozeilenbefehl auf dem Server; keine Standardzugänge |

## 3. Sitzungen

Serverseitige Sitzungen statt selbsttragender Tokens, damit Deaktivierung sofort wirkt.

- 256 Bit Zufall; in der Datenbank nur der SHA-256 davon
- Cookie `__Host-dp_session`: `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/`, ohne `Domain`
- Leerlauf 30 Minuten, absolut 12 Stunden (F13); neue Kennung nach Anmeldung und Rechteänderung
- Abmelden, Deaktivierung, Passwortänderung und Rollenentzug beenden Sitzungen sofort
- Kein Token im `localStorage`

**Deaktivierung:** Konto sperren, Sitzungen und offene Codes ungültig, Daten und Historie bleiben.

## 4. Autorisierung

Siehe [role-permission-matrix.md](role-permission-matrix.md). Zum Schutz vor IDOR:

- Objekt-ID kommt aus dem Pfad und wird bei **jeder** Anfrage gegen die Rollen der Sitzung geprüft
- jede Abfrage nach einer Datensatz-ID filtert zusätzlich nach `site_id`
- zusammengesetzte Fremdschlüssel verhindern objektfremde Verweise
- Mitarbeiter-Endpunkte (`/me/…`) leiten die Person nur aus der Sitzung ab
- Rolle, Benutzer und Mitarbeiter-ID werden nie aus Anfragedaten übernommen
- Antworten sind eigene Typen je Rolle, keine Datenbankzeilen
- Fremdes und Unbekanntes antworten gleich (404)
- Entscheidungen in eigener Sache werden serverseitig geprüft (B12, [Matrix](role-permission-matrix.md) Abschnitt 8)
- Zugriff auf alte Pläne und die zeitliche Änderungssperre folgen B11 ([Matrix](role-permission-matrix.md) Abschnitt 6); Archivmonate sind gesperrt und nur durch SA oder OL mit protokolliertem Pflichtgrund wieder zu öffnen, nie nach Löschung produktiver Inhalte (Bericht B.5 KA13, KA14)
- Tests rufen jeden Endpunkt mit fremden IDs auf
- Keine Row-Level Security in der ersten Umsetzung (Bericht B.5 KA11)

Heikel sind Sammelantworten, Exporte, Suchlisten, Fehlermeldungen mit Namen (etwa Konfliktmeldungen) und Ereignisströme: alle müssen objektgefiltert sein.

## 5. CSRF, CORS, Browser

Liegen Frontend (`bosch.bz`) und API (`api.bosch.bz`) auf verschiedenen Hosts, ist das dieselbe *Site*. `bosch.bz` gehört laut Ihrer Angabe ausschließlich dem Dienstplan; RoadPilot nutzt `roadpilot.cc` und ist damit eine fremde *Site* (K10). `SameSite` bleibt dennoch nur eine von mehreren Schutzschichten. Deshalb zusätzlich:

- CSRF-Token (an die Sitzung gebunden) als Header bei jeder ändernden Anfrage
- `Origin` muss exakt dem Frontend entsprechen; `Sec-Fetch-Site` prüfen
- CORS: genau ein Ursprung, `credentials`, kein Platzhalter
- ändernde Aktionen nie per `GET`; nur `application/json`
- Ein gemeinsamer Ursprung (API unter `/api`) ist verworfen (F11)

**Content Security Policy** (Ausgangspunkt):

```
default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:;
font-src 'self' data:; connect-src 'self' https://api.bosch.bz; worker-src 'self';
manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'
```

React-Inline-Stile und die PDF-Erzeugung sind dagegen zu testen; Lockerungen nur gezielt. Auch der Tauri-Client bekommt eine CSP (heute `null`).

**Weitere Header:** `Strict-Transport-Security` (`includeSubDomains` ist möglich, sobald feststeht, dass alle Subdomains von `bosch.bz` über HTTPS laufen), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Permissions-Policy` ohne Gerätezugriffe, `Cross-Origin-Opener-Policy: same-origin`, für API-Antworten `Cache-Control: no-store`.

## 6. Missbrauch und Eingaben

- Rate Limiting **in der Anwendung** (Anmeldung, Generator, Export, allgemein); Caddy bringt das nicht standardmäßig mit
- Größen- und Zeitlimits je Anfrage; ein Generatorlauf je Objekt und Monat
- serverseitige Prüfung aller Werte und Längen; nur parametrisierte Abfragen
- Dateinamen und Exportinhalte serverseitig bestimmen; Excel-Zellen immer als Text bzw. Zahl, nie als Formel
- Die heutige Export-Schnittstelle nimmt eine fertige Tabellenbeschreibung vom Client an. Im Server wird die Datei aus Datenbankdaten erzeugt oder die Beschreibung streng begrenzt

## 7. Protokollierung

| Protokoll | Inhalt |
|---|---|
| Anmeldeereignisse | Erfolg, Fehlschlag, Sperre |
| Sicherheitsereignisse | Rollen, Konten, Passwörter, verweigerte Zugriffe, Siegelfehler |
| Änderungsprotokoll | wer, wann, Objekt, Aktion, betroffene Person, vorher/nachher; in derselben Transaktion; verkettet, Inhalte löschfähig ([checksum-design.md](checksum-design.md) 4.6) |
| Freigabeverlauf | unveränderlich, jede Freigabe und Rücknahme |
| Betriebsprotokoll | technische Meldungen **ohne** Namen, Inhalte, Cookies oder Codes |

Protokolle sind für die Anwendung nur ergänzbar. Löschen darf nach Fristablauf nur `dienstplan_retention` (Bericht B.5 KA5). Die Aufbewahrungsfristen sind blockiert (Blockade 3); bis dahin wird nichts gelöscht. Das vollständige Lösch- und Aufbewahrungskonzept für alle Datenarten steht im Bericht B.5 KA15.

**Gesundheitsdaten (F14):** Schon „krank“ ist ein Gesundheitsdatum. Kein Freitext bei Krankeinträgen, Exportform „Aushang“ ohne Abwesenheitsart, Betriebs- und Datenbankprotokolle ohne Namen, Arten und Inhalte, neutrale Abwesenheitshinweise: vollständig für SA und OL, nur Text, Name und Tag offener Hinweise für den DV, keine für MA; den Auslöser sieht im Protokoll nur der SA (Bericht B.5 KA7).

**Grenzen:** Eigentümerrolle und Server-Root können Protokoll und Trigger umgehen. Rückwirkend erkennbar ist das nur über die externen Anker (Bericht B.5 KA10).

## 8. Geheimnisse, Transport, Datenbank

- Geheimnisse (Datenbankpasswort, Siegelschlüssel, TOTP-Verschlüsselung, Sicherungsschlüssel) als Dateien mit engen Rechten bzw. Docker Secrets; nie im Repository, Image oder Protokoll; Wechsel muss möglich sein
- HTTPS mit automatischen Zertifikaten durch Caddy, TLS 1.2 oder neuer; HTTP nur zur Umleitung
- Eigene PostgreSQL-17-Instanz nur im internen Netz, `scram-sha-256`, getrennte Rollen `dienstplan_owner`, `_app`, `_backup`, `_retention` ([database-schema.md](database-schema.md) 11), Zeitlimits nach Bericht B.5 KA2
- Sicherungen nach F18: zweimal täglich, mit `age` verschlüsselt, externes unveränderbares Ziel bei anderem Anbieter bzw. Konto, privater Schlüssel offline, Prüfstufen und Wiederherstellung ohne den ursprünglichen Server, Löschjournal und Anker (Bericht B.5 KA9, KA10)
- Container ohne Root, schreibgeschützt, minimale Rechte; Betriebssystem und Abbilder aktuell halten
- Kein auf dem Host veröffentlichter Port für API und Datenbank
- `cargo audit` und `npm audit` in der CI

**RoadPilot:** Der Dienstplan läuft als eigener Stack (F10, F11): eigener WireGuard-Zugang, eigener Caddy, eigene PostgreSQL-Instanz, vier eigene Netze, eigene nftables-Tabelle. Zugriff nur über VPN. RoadPilot wird nicht verändert. Gemeinsam bleiben Host, Kernel und Docker-Dienst.

Session-Cookies werden ohne `Domain`-Attribut gesetzt.

### 8.1 Zertifikate und Client-IP (Abschlussprüfung, K8)

**Zertifikate:** ACME mit DNS-01 über den eigenen Caddy (F10). Der DNS-Anbieter fehlt (Blockade 1). Nicht an der Infrastruktur geprüft.

**Client-IP:** Hinter Caddy sieht die API nur die Adresse des Proxys. Die echte Adresse darf ausschließlich aus Kopfzeilen stammen, die der **vertrauenswürdige** Proxy setzt; von anderen Absendern werden sie verworfen. Ohne diese Regel ist das Rate Limiting umgehbar oder sperrt alle Personen gemeinsam. Vertrauenswürdig ist allein die feste Edge-Adresse von Caddy (F10, F11).

## 9. Wiederverwendung aus früheren Implementierungen (`f44c8b4^`)

| Baustein | Urteil |
|---|---|
| zentrale Rechtetabelle mit Vollständigkeitstest (`access.rs`) | **als Muster übernehmen**, um Objektbezug und vier Rollen erweitern |
| Rolle nur aus der Backend-Sitzung, nie aus Parametern | übernehmen |
| Argon2id-Parameter, einheitliche Fehlermeldung, Dummy-Berechnung, wachsende Wartezeit | übernehmen und anpassen |
| `security_events`, Akteurfelder, `identity_verified` | übernehmen |
| Testfälle zu Sitzungsablauf und Rechten | als Vorlage |
| eine Sitzung im Arbeitsspeicher | ersetzen |
| Zwei Rollen, höchstens zwei Konten | verwerfen |
| Kartenanmeldung, Keystore, DPAPI, SQLCipher, Wiederherstellungsschlüssel | für den Server nicht geeignet |

## 10. Datenschutz und Organisation

**Blockiert** bis zum Nachweis durch den Verantwortlichen: alle Punkte aus Bericht Abschnitt F, Blockade 3. Bis dahin nur erfundene Daten. Es wird keine Datenschutzkonformität behauptet (F14). Dies ist keine Rechtsberatung.

Außerdem: Die versionierte Datei `src/data/employees.seed.json` enthält Namen. Sie darf nie in Server-Abbilder oder öffentliche Ablagen gelangen (`.dockerignore` als Positivliste). Vor Phase 8 wird sie ersetzt oder entfernt, es sei denn, die Namen sind bestätigt erfunden (F14 Nr. 11).

**Entwicklungsrechner:** Der heutige echte Bestand liegt dort. Befunde und priorisierte Maßnahmen: [Übergabedokument](../phase-1-handover.md) Abschnitt 9, Einstufung im Bericht F.1.

## 11. Vor dem ersten internen Einsatz mit echten Daten

- [ ] Zugang nur über VPN (F10)
- [ ] Rechte-Matrix vollständig getestet, inklusive fremder Objekte
- [ ] Brute-Force-Schutz, CSRF, CSP, Header geprüft
- [ ] Sicherung **und Rückspielung** erprobt
- [ ] keine Geheimnisse in Repository, Abbild oder Protokoll
- [ ] Abhängigkeiten geprüft
- [ ] Blockade 3 vollständig nachgewiesen und schriftlich freigegeben
- [ ] unabhängige Sicherheitsprüfung vorgesehen
