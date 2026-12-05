# Sicherheitskonzept

Status: Konzept aus Phase 1. Zahlenwerte sind **[Vorschlag]** und vor der Festlegung zu messen oder zu bestätigen.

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
| Zurücksetzen | durch berechtigte Person per Einmalcode **[offen: Mailversand ist nicht eingerichtet]** |
| Ändern | nur mit altem Passwort; beendet alle anderen Sitzungen |
| Fehlermeldung | immer gleich; bei unbekanntem Namen trotzdem Hash rechnen |
| Brute Force | wachsende Wartezeit je Konto und je IP (ab 5 Fehlversuchen, höchstens 15 Minuten); keine dauerhafte Sperre; Ereignisse protokollieren |
| Zweiter Faktor | **[Vorschlag]** TOTP verpflichtend für Systemadministratoren und Objektleiter, vor echtem Betrieb |
| Erster Administrator | Kommandozeilenbefehl auf dem Server; keine Standardzugänge |

## 3. Sitzungen

Serverseitige Sitzungen statt selbsttragender Tokens, damit Deaktivierung sofort wirkt.

- 256 Bit Zufall; in der Datenbank nur der SHA-256 davon
- Cookie `__Host-dp_session`: `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/`, ohne `Domain`
- Leerlauf 30 Minuten, absolut 12 Stunden **[Vorschlag]**; neue Kennung nach Anmeldung und Rechteänderung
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
- Tests rufen jeden Endpunkt mit fremden IDs auf
- **[Vorschlag]** Row-Level Security als zweite Linie

Heikel sind Sammelantworten, Exporte, Suchlisten, Fehlermeldungen mit Namen (etwa Konfliktmeldungen) und Ereignisströme: alle müssen objektgefiltert sein.

## 5. CSRF, CORS, Browser

Liegen Frontend (`bosch.bz`) und API (`api.bosch.bz`) auf verschiedenen Hosts, ist das dieselbe *Site*. `SameSite` schützt dann **nicht** vor anderen Anwendungen unter `*.bosch.bz`. Deshalb zusätzlich:

- CSRF-Token (an die Sitzung gebunden) als Header bei jeder ändernden Anfrage
- `Origin` muss exakt dem Frontend entsprechen; `Sec-Fetch-Site` prüfen
- CORS: genau ein Ursprung, `credentials`, kein Platzhalter
- ändernde Aktionen nie per `GET`; nur `application/json`
- Ein gemeinsamer Ursprung (API unter `/api`) wäre einfacher **[Vorschlag zur Prüfung]**

**Content Security Policy** (Ausgangspunkt):

```
default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:;
font-src 'self' data:; connect-src 'self' https://api.bosch.bz; worker-src 'self';
manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'
```

React-Inline-Stile und die PDF-Erzeugung sind dagegen zu testen; Lockerungen nur gezielt. Auch der Tauri-Client bekommt eine CSP (heute `null`).

**Weitere Header:** `Strict-Transport-Security` (ohne `includeSubDomains`, solange andere Dienste der Domain nicht geprüft sind), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Permissions-Policy` ohne Gerätezugriffe, `Cross-Origin-Opener-Policy: same-origin`, für API-Antworten `Cache-Control: no-store`.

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
| Änderungsprotokoll | wer, wann, Objekt, Aktion, vorher/nachher; in derselben Transaktion |
| Freigabeverlauf | unveränderlich, jede Freigabe und Rücknahme |
| Betriebsprotokoll | technische Meldungen **ohne** Namen, Inhalte, Cookies oder Codes |

Protokolle sind für die Anwendung nur ergänzbar. Aufbewahrungsfristen **[offen]**.

## 8. Geheimnisse, Transport, Datenbank

- Geheimnisse (Datenbankpasswort, Siegelschlüssel, TOTP-Verschlüsselung, Sicherungsschlüssel) als Dateien mit engen Rechten bzw. Docker Secrets; nie im Repository, Image oder Protokoll; Wechsel muss möglich sein
- HTTPS mit automatischen Zertifikaten durch Caddy, TLS 1.2 oder neuer; HTTP nur zur Umleitung
- PostgreSQL nur im internen Netz, `scram-sha-256`, getrennte Rollen (siehe [database-schema.md](database-schema.md)), `statement_timeout`
- Verschlüsselte Sicherungen; Schlüssel nicht auf demselben Server; Rückspielprobe
- Container ohne Root, schreibgeschützt, minimale Rechte; Betriebssystem und Abbilder aktuell halten
- `cargo audit` und `npm audit` in der CI

**RoadPilot:** eigene Netze, Datenbankrollen, Geheimnisse, Cookies und Protokolle. Ein Cookie darf nie für die ganze Domain gesetzt werden.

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

**[offen]**, vor echten Daten auf dem Server zu klären: Auftragsverarbeitungsvertrag mit dem Hoster, Verzeichnis der Verarbeitungstätigkeiten, Information der Beschäftigten, Löschfristen, Umgang mit Krankheitsdaten, ggf. Mitbestimmung durch einen Betriebsrat, Vorgehen bei Datenpannen. Dies ist keine Rechtsberatung.

Außerdem: Die versionierte Datei `src/data/employees.seed.json` enthält Namen. Sie darf nie in Server-Abbilder oder öffentliche Ablagen gelangen; ihre Entfernung ist gesondert zu entscheiden.

## 11. Vor dem ersten internen Einsatz mit echten Daten

- [ ] Zugang nur intern (VPN oder Beschränkung)
- [ ] Rechte-Matrix vollständig getestet, inklusive fremder Objekte
- [ ] Brute-Force-Schutz, CSRF, CSP, Header geprüft
- [ ] Sicherung **und Rückspielung** erprobt
- [ ] keine Geheimnisse in Repository, Abbild oder Protokoll
- [ ] Abhängigkeiten geprüft
- [ ] Datenschutzfragen entschieden
- [ ] unabhängige Sicherheitsprüfung vorgesehen
