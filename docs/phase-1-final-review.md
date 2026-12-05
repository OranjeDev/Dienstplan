# Phase 1 – Abschlussprüfung und Entscheidungsgrundlage

Stand: 05.12.2026 · Commit `8431873` (`main`) mit uncommittetem Stand · **Phase 2 ist nicht freigegeben und nicht begonnen.**

Grundlagen: [phase-0-baseline-report.md](phase-0-baseline-report.md), [phase-1-architecture-report.md](phase-1-architecture-report.md), [architecture/](architecture/), Projektcode und die von Ihnen genannten Rahmenbedingungen. Der Server wurde nicht kontaktiert; alle Angaben dazu sind ungeprüft.

Kennzeichnung: **[offen]** = aus Projekt und Unterlagen nicht zu klären. **[Einordnung]** = allgemeines technisches Wissen, nicht an Ihrer Infrastruktur geprüft.

Seit Phase 1 unverändert: Projektdateien (Abgleich mit dem Phase-0-Manifest) und lokale Datenbank (SHA-256).

**Inhalt:** 0 Korrekturen · 1 F10–F18 · 2 Berechtigungen · 3 Sicherheit und Infrastruktur · 4 Risiken · 5 Phase 2 · 6 Zusammenfassung

---

## 0. Korrekturen an den Phase-1-Unterlagen

Die kritische Durchsicht hat Fehler und Lücken ergeben. **Nachtrag:** K1–K11 wurden mit Ihrer Freigabe in die Phase-1-Dokumente eingearbeitet ([Ausführungsbericht](phase-1-approval-execution-report.md)). Die Tabelle beschreibt den Befund vor der Korrektur. Zu K3 liegt inzwischen Ihre verbindliche Entscheidung vor: „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“

| Nr. | Befund |
|---|---|
| K1 | **Widerspruch in der Matrix:** Der Dienstplanverantwortliche darf dort den Ausschluss von der Automatik ändern. Nach der Befehlszuordnung läuft das aber über `update_employee`, das ihm verwehrt ist. |
| K2 | **Ergänzungen nicht markiert:** u. a. Katalogpflege und Einsatzberechtigungen durch den Objektleiter, seine Entscheidungen über Urlaub und Wünsche, das Erzeugen von Entwürfen durch ihn, Krankmeldungen. Abschnitt 2 markiert sie jetzt. |
| K3 | **Lücke im Prüfsummenkonzept:** Zuordnungen werden laut Datenmodell nur „beendet“. Ob beendete oder zeitlich nicht gültige Zuordnungen in die Prüfsumme zählen, ist nicht festgelegt. Zählen sie mit, veraltet ein Entwurf nicht, obwohl jemand das Objekt verlassen hat. |
| K4 | **Zu optimistisch:** Die Planungslogik ist nicht vollständig vom Datenzugriff getrennt. `model.rs` und `position_validate.rs` hängen an `bank_holidays.rs` (enthält SQL und Tauri). `repository.rs`, `release.rs`, `vacation_repository.rs` und `settings_repository.rs` sind untereinander verflochten. |
| K5 | **Abhängigkeit falsch angegeben:** F1–F9 sind technisch erst vor Phase 3 (Datenmodell) nötig, nicht vor Phase 2, solange Phase 2 das Verhalten nicht ändert. |
| K6 | **RoadPilot-Netze:** Ein eigenes Docker-Netz allein genügt nicht; Caddy muss dann daran angeschlossen werden, was eine Änderung am Caddy-Container bedeutet. |
| K7 | **Datenbanktrennung:** Teilen sich beide Anwendungen eine PostgreSQL-Instanz, lässt sich der Zugriff von `dienstplan_app` auf andere Datenbanken nicht sicher sperren, ohne deren Einstellungen zu ändern. |
| K8 | **Fehlte:** Zertifikatsausstellung bei beschränktem Zugang; Ermittlung der echten Client-IP hinter Caddy. |
| K9 | **Fehlte:** Regeln für Entscheidungen in eigener Sache und für den Zugriff auf alte Pläne nach Ende einer Zuordnung. |
| K10 | Durch Ihre Angabe überholt: `bosch.bz` gehört ausschließlich dem Dienstplan. Die Begründung „andere Anwendungen unter `*.bosch.bz`“ für das CSRF-Token entfällt; das Token bleibt als zweite Schutzschicht empfohlen. |
| K11 | Das Datenmodell ist an mehreren Stellen verkürzt (fehlende Typen und Verweisziele). Vor Phase 3 ist vollständiges SQL zur Prüfung nötig. |

---

## 1. Entscheidungen F10–F18

### F10 – Wie bleibt die Anwendung intern?

- **Frage:** Wie wird verhindert, dass `bosch.bz` und `api.bosch.bz` für Unbefugte erreichbar sind?
- **Vorschlag:** Zugriff nur über ein VPN (z. B. WireGuard). Zusätzlich beschränkt Caddy die beiden Dienstplan-Adressen auf die VPN-Adressen.
- **Technische Begründung:** DNS-Namen und TLS schützen nicht vor Zugriff. Zertifikatsnamen sind öffentlich einsehbar **[Einordnung]**.
- **Sicherheitsrelevanz:** Sehr hoch. Ein Anmeldefehler wäre sonst aus dem ganzen Internet ausnutzbar, mit Personal- und Krankheitsdaten dahinter.
- **Auswirkungen auf die Infrastruktur:** Neuer VPN-Dienst auf dem Host und Firewall-Regeln; Änderung an der Caddy-Konfiguration nur für die Dienstplan-Adressen. Ob Caddy gemeinsam mit RoadPilot läuft, ist **[offen]**. Zertifikate: Die übliche automatische Ausstellung setzt Erreichbarkeit von außen voraus; bei vollständiger Sperre braucht es eine DNS-basierte Prüfung mit passendem Caddy-Modul **[Einordnung]**. DNS-Anbieter **[offen]**.
- **Alternativen:** (a) IP-Freigabeliste in Caddy – einfach, aber nur bei festen IP-Adressen brauchbar. (b) Client-Zertifikate – stark, aber aufwendig auf Mobilgeräten. (c) Vorgeschaltetes Passwort – schwach, nur Notbehelf. (d) Bis zur Freigabe gar kein Server, nur lokale Tests.
- **Empfehlung:** VPN. Bis dahin (d).
- **Ihre Entscheidung:** VPN, IP-Liste oder Client-Zertifikate? Welche Personen und Geräte brauchen Zugang? Darf auf dem Host ein VPN-Dienst eingerichtet werden (erst in Phase 7)?

### F11 – Frontend-Adresse und Trennung von RoadPilot

- **Frage:** Wer liefert das Frontend, und teilen sich Dienstplan und RoadPilot PostgreSQL, Netze oder Caddy?
- **Geklärt durch Ihre Angabe:** `bosch.bz` nur Dienstplan, `roadpilot.cc` nur RoadPilot.
- **Vorschlag:** Frontend unter `bosch.bz`, API unter `api.bosch.bz`. Vor jeder Serveränderung eine **rein lesende** Bestandsaufnahme.
- **Technische Begründung:** Beides entspricht Ihrer Domainvorgabe. Ob die Netze `roadpilot-internal` und `roadpilot-proxy` oder die PostgreSQL-Instanz gemeinsam genutzt werden, geht aus keiner Unterlage hervor.
- **Sicherheitsrelevanz:** Hoch. Im gemeinsamen Netz können sich Container direkt erreichen, an Caddy vorbei.
- **Auswirkungen:** Siehe Abschnitt 3.2 und 3.3.
- **Alternativen:** Ein Ursprung (`bosch.bz/api`) – kein CORS, einfacher, aber abweichend von Ihrer API-Domain.
- **Empfehlung:** Zwei Hosts wie vorgegeben; Trennung erst nach der Bestandsaufnahme festlegen.
- **Ihre Entscheidung:** Liefert `bosch.bz` das Frontend? Erlauben Sie später eine lesende Bestandsaufnahme? **[offen]** Gehören Caddy und PostgreSQL zum RoadPilot-Compose-Projekt?

### F12 – Updates ohne öffentliches Repository

- **Frage:** Wie werden Updates des optionalen Tauri-Clients verteilt?
- **Vorschlag:** Browser: Update = neues Deployment. Tauri: Installer, Signatur und `latest.json` auf dem eigenen Server hinter dem internen Zugang.
- **Technische Begründung:** `tauri.conf.json` zeigt heute auf `OranjeDev/Dienstplan-Releases` (öffentlich vorgesehen). `release.yml` lädt dorthin. `pubkey` ist leer, es gibt also noch keine updatefähige Version mit diesem Ziel; ein Wechsel ist derzeit folgenlos (auf diesem Rechner ist nichts installiert, andere Rechner **[offen]**).
- **Sicherheitsrelevanz:** Hoch. Der Signaturschlüssel entscheidet, welcher Code auf den Rechnern läuft. Die Signaturprüfung bleibt in jedem Fall.
- **Auswirkungen:** Später Änderung von Endpunkt und Veröffentlichungsschritt; Speicherplatz und eine Caddy-Route. Wie ein privater CI-Lauf Dateien auf den Server bringt, ist **[offen]**. Ob der Updater den nötigen Zugang (VPN oder Kopfzeilen) unterstützt, ist vor der Umsetzung zu prüfen.
- **Alternativen:** (a) öffentliches Repository wie bisher – widerspricht Ihrer Vorgabe. (b) privates Repository mit Token in der App – abzulehnen. (c) manuelle Verteilung. (d) ganz auf Tauri verzichten.
- **Empfehlung:** Jetzt nichts ändern. Bis zum Tauri-Client in Phase 9 gilt der eigene Server als Ziel.
- **Ihre Entscheidung:** Bestätigen Sie den eigenen Server als Verteilweg? Braucht es überhaupt einen Desktop-Client?

### F13 – Zweiter Faktor, Sitzungen, Passwort-Zurücksetzen

- **Frage:** Wie stark ist die Anmeldung, und wie kommt man ohne E-Mail wieder hinein?
- **Vorschlag:** TOTP verpflichtend für Systemadministratoren und Objektleiter vor echtem Betrieb; Sitzung 30 Minuten Leerlauf, 12 Stunden maximal; Aktivierung und Zurücksetzen durch befristete Einmalcodes; erster Administrator per Kommandozeile auf dem Server.
- **Technische Begründung:** Im Projekt ist kein Mailversand vorgesehen. Die Zeiten sind Vorschläge ohne Messgrundlage; die frühere lokale Anmeldung nutzte 15 Minuten.
- **Sicherheitsrelevanz:** Sehr hoch (Konten können freigeben und Daten aller Objekte sehen).
- **Auswirkungen:** Keine zusätzlichen Dienste. Ein Geheimnis zur Verschlüsselung der TOTP-Werte; Wiederherstellungscodes und ein Notfallweg für den Fall, dass der einzige Administrator seinen zweiten Faktor verliert.
- **Alternativen:** Nur Passwort hinter VPN; Passkeys; später Mailversand.
- **Empfehlung:** Wie vorgeschlagen.
- **Ihre Entscheidung:** TOTP für welche Rollen? Sitzungsdauer? Wer darf Codes ausstellen? Gibt es künftig E-Mail? **[offen]**

### F14 – Datenschutz, Löschfristen, Mitbestimmung

- **Frage:** Unter welchen Voraussetzungen dürfen echte Personaldaten auf den Server?
- **Vorschlag:** Vor dem ersten echten Datensatz klären: Auftragsverarbeitungsvertrag mit dem Hoster, Verarbeitungsverzeichnis, Information der Beschäftigten, Löschfristen je Datenart, Umgang mit Krankheitsdaten, ggf. Betriebsrat, Vorgehen bei Datenpannen.
- **Technische Begründung:** Löschfristen wirken auf Datenmodell, Protokolle und Sicherungen; heute wird nichts hart gelöscht und Protokolle sind unveränderlich vorgesehen.
- **Sicherheitsrelevanz:** Sehr hoch (Krankheit = Gesundheitsdaten; Kontaktdaten und Einsatzorte).
- **Auswirkungen:** Aufbewahrungsregeln für Datenbank, Protokolle und Sicherungen.
- **Alternativen:** Testbetrieb dauerhaft nur mit erfundenen Daten, bis alles geklärt ist.
- **Empfehlung:** Bis zur Klärung ausschließlich erfundene Daten auf dem Server. Fachliche Prüfung durch eine zuständige Stelle; dies ist keine Rechtsberatung.
- **Ihre Entscheidung:** Wer ist verantwortlich? Gibt es einen Datenschutzbeauftragten oder Betriebsrat? **[offen]** Welche Fristen gelten? **[offen]**

### F15 – Erstes Objekt und weitere Datenbestände

- **Frage:** Wie heißt das Objekt für den Bestand, und gibt es weitere Datenbanken?
- **Vorschlag:** Name und Kürzel werden beim Import angegeben, nicht im Programm festgelegt.
- **Technische Begründung:** Die SQLite-Datenbank kennt keinen Standort außer dem Bundesland (`NW`). In Ihrem Beispiel kommt Leverkusen vor; daraus lässt sich der Name nicht ableiten. Gesichert ist nur die Datenbank dieses Rechners.
- **Sicherheitsrelevanz:** Mittel (unbekannte Kopien mit Personendaten).
- **Auswirkungen:** Keine auf den Server. Gäbe es mehrere führende Datenbanken, wäre das Zusammenführen eine eigene Aufgabe: Die IDs `1`…`17` würden kollidieren.
- **Alternativen:** Vorläufiger Name, später änderbar (die ID bleibt).
- **Empfehlung:** Vor Phase 3 beantworten.
- **Ihre Entscheidung:** Objektname und Kürzel? Arbeitet jemand auf einem anderen Rechner mit eigenem Datenbestand? **[offen]**

### F16 – Lokaler Modus nach der Umstellung

- **Frage:** Darf nach der Umstellung weiter lokal mit SQLite gearbeitet werden?
- **Vorschlag:** Nein. PostgreSQL führt allein; die letzte SQLite-Datei wird archiviert.
- **Technische Begründung:** Entspricht Ihrer Festlegung „PostgreSQL führend“. Eine Synchronisation ist nicht entworfen.
- **Sicherheitsrelevanz:** Hoch. Der lokale Modus hat keine Anmeldung und keine Verschlüsselung.
- **Auswirkungen:** Ohne Serververbindung keine Planung; Verfügbarkeit des Servers wird wichtiger.
- **Alternativen:** (a) lokaler Nur-Lese-Zugriff auf das Archiv. (b) beide Modi – doppelte Pflege, abzulehnen.
- **Empfehlung:** Nein, mit Export (Excel/PDF) als Ausfallhilfe.
- **Ihre Entscheidung:** Zustimmung? Wie lange Serverausfall ist hinnehmbar? **[offen]**

### F17 – Umfang der Prüfsumme v2

- **Frage:** Soll v2 auch Wünsche, Positions-Schnappschüsse und ältere Dienste (Fairness-Rückblick) erfassen?
- **Vorschlag:** Zunächst nein; v2 erfasst dasselbe wie v1, zusätzlich die Objekt-ID und eindeutig kodiert.
- **Technische Begründung:** So ändert sich nicht unbemerkt, wann Entwürfe veralten. Heute gehen diese Werte nicht ein.
- **Sicherheitsrelevanz:** Gering bis mittel. Es geht um Aktualität, nicht um Manipulationsschutz (den leistet das Siegel). Fachlich kann ein Entwurf übernommen werden, obwohl sich Wünsche geändert haben.
- **Auswirkungen:** Keine auf die Infrastruktur.
- **Alternativen:** Vollständig erfassen; oder nur Wünsche ergänzen.
- **Empfehlung:** Nein; in Phase 4 prüfen, ob bei geänderten Wünschen wenigstens ein Hinweis erscheinen soll.
- **Ihre Entscheidung:** Sollen geänderte Wünsche Entwürfe veralten lassen?
- **K3 (entschieden, nicht Teil von F17):** „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Umsetzungsdetails: [checksum-design.md](architecture/checksum-design.md) 4.1.2.

### F18 – Sicherungen außerhalb des Servers

- **Frage:** Wohin gehen die Sicherungen?
- **Vorschlag:** Täglich `pg_dump` der Datenbank `dienstplan`, verschlüsselt vor der Übertragung, an ein Ziel außerhalb des Servers; regelmäßige Rückspielprobe; Warnung bei Fehlschlag.
- **Technische Begründung:** Eine Sicherung auf demselben System schützt nicht gegen dessen Verlust.
- **Sicherheitsrelevanz:** Sehr hoch (Verfügbarkeit und Vertraulichkeit).
- **Auswirkungen:** Geplanter Auftrag, Speicherziel, Schlüsselverwaltung. Ob für RoadPilot schon eine Sicherung existiert, ist **[offen]**; sie wird nicht verändert.
- **Alternativen:** Speicherdienst beim selben Anbieter; eigener Rechner, der abholt; verschlüsselter Datenträger.
- **Empfehlung:** Ein Ziel, auf das der Server nur anhängen, nicht löschen kann.
- **Ihre Entscheidung:** Ziel? Wie viele Stunden Datenverlust sind hinnehmbar? Aufbewahrungsdauer? Wer verwahrt den Schlüssel? Alle **[offen]**

---

## 2. Rollen- und Berechtigungsmatrix

**Lesart:** ✔ erlaubt · – nicht erlaubt · eigen = nur eigene Daten. SA Systemadministrator, OL Objektleiter, DV Dienstplanverantwortlicher, MA Mitarbeiter. OL, DV und MA wirken nur in zugewiesenen Objekten.

Die letzte Spalte nennt, welche Zellen **über Ihre Vorgaben hinausgehen**; auch Verbote und Einschränkungen zählen dazu. „Vorgabe“ heißt: aus Ihren Angaben ableitbar. Für SA wird „systemweiter Zugriff auf alle Objekte“ als volles Lese- und Bearbeitungsrecht ausgelegt: **NEU – ENTSCHEIDUNG ERFORDERLICH (B13)**; das gilt für alle SA-Zellen ohne ausdrückliche Vorgabe.

Aktionen: L Lesen · E Erstellen · B Bearbeiten · Lö Löschen/Deaktivieren · F Freigeben/Entscheiden · V Verwalten

### 2.1 Objekte, Konten, System

| Berechtigung | Akt. | SA | OL | DV | MA | Herkunft |
|---|---|---|---|---|---|---|
| Zugewiesene Objekte sehen und wechseln | L | ✔ | ✔ | ✔ | ✔ | Vorgabe |
| Objekte anlegen, bearbeiten, deaktivieren | E B Lö | ✔ | – | – | – | Vorgabe |
| Bundesland und Standortdaten ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B14) |
| Systemeinstellungen, unternehmensweite Sondertage | V | ✔ | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (nur SA) (B14) |
| Benutzer und Rollen verwalten, OL und DV ernennen | V | ✔ | – | – | – | Vorgabe |
| Mitarbeiterkonten anlegen und deaktivieren | E Lö | ✔ | ✔ | – | – | Vorgabe |
| …davon nur Konten mit Stammobjekt beim OL und ohne Leitungsrolle | V | – | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B7) |
| Passwort anderer zurücksetzen | V | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, im Rahmen B7) |
| Eigenes Passwort und eigene Sitzungen | B | ✔ | ✔ | ✔ | ✔ | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B9) |
| Sicherheits- und Anmeldeprotokoll | L | ✔ | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B9) |
| Änderungsprotokoll | L | ✔ | Objekt | Dienstplan | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL, DV) (B9) |

### 2.2 Mitarbeiter

| Berechtigung | Akt. | SA | OL | DV | MA | Herkunft |
|---|---|---|---|---|---|---|
| Mitarbeiter des Objekts sehen | L | ✔ | ✔ | ✔ | – | OL, MA Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (B6) |
| Mitarbeiter anlegen und bearbeiten | E B | ✔ | ✔ | – | – | Vorgabe (OL) |
| Mitarbeiter deaktivieren (wirkt in allen Objekten) | Lö | ✔ | nur Stammobjekt | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B16) |
| Zuordnung zum eigenen Objekt beenden | Lö | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B16) |
| Zuordnung zu weiteren Objekten | V | ✔ | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F3) |
| Stammdaten gemeinsamer Mitarbeiter | B | ✔ | nur Stammobjekt | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F2) |
| Eigene Daten sehen | L | – | – | – | eigen | Vorgabe |
| Eigene Kontaktdaten ändern | B | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (Vorgabe: „gegebenenfalls“) (B8) |
| Vertragsangaben, Arbeitstage, Urlaubsanspruch ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL ja, DV nein) (B15) |
| Einsatzberechtigungen verwalten | V | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B2) |
| Eigene Einsatzberechtigungen sehen | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B8) |
| Ausschluss von der Automatik ändern | B | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV: siehe K1) (B2) |

**Korrektur zu K1:** Empfohlen ist „DV –“. Soll der DV den Ausschluss pflegen, braucht er dafür eine eigene Befugnis statt der allgemeinen Mitarbeiterbearbeitung.

### 2.3 Zugriff auf persönliche Daten (je Datenfeld)

Jede Zeile außer den als Vorgabe bezeichneten Zellen: **NEU – ENTSCHEIDUNG ERFORDERLICH** (B6, B8).

| Datenfeld | SA | OL | DV | MA (eigen) | Anderes Objekt bei gemeinsamem Mitarbeiter |
|---|---|---|---|---|---|
| Name | ✔ | ✔ | ✔ | ✔ | ✔ |
| Personalnummer | ✔ | ✔ | ✔ | ✔ | ✔ |
| E-Mail, Telefon (neu) | ✔ | ✔ | ✔ | ✔ | ✔ |
| Vertragsart, Arbeitstage | ✔ | ✔ | ✔ | ✔ | – (nur Stammobjekt) |
| Interne Notiz | ✔ | ✔ | ✔ | **–** | – |
| Ausschlussgrund | ✔ | ✔ | ✔ | **–** | nur der eigene |
| Urlaub | ✔ | ✔ | ✔ | ✔ | als „abwesend“ |
| Krankheit | ✔ | ✔ | ✔ | ✔ | als „abwesend“, ohne Art |
| Dienste in anderem Objekt | ✔ | – | – | ✔ | als „belegt“ mit Zeitraum |

Das Verbergen der internen Notiz vor der betroffenen Person ist eine Einschränkung Ihrer Vorgabe „Zugriff auf die eigenen Mitarbeiterdaten“ und berührt Auskunftsrechte (mit F14 klären).

### 2.4 Katalog und Objekteinstellungen

| Berechtigung | Akt. | SA | OL | DV | MA | Herkunft |
|---|---|---|---|---|---|---|
| Objekteinstellungen (Planung, Feiertage, Sondertage) | L E B Lö | ✔ | ✔ | – | – | Vorgabe (OL) |
| …ansehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (F7) |
| Schichtdefinitionen und Positionen pflegen | E B Lö | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL ja: gilt Katalog als Objekteinstellung? DV nein) (B1, F7) |
| …ansehen | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (DV) (F7) |

### 2.5 Dienstpläne, Freigabe, Historie

| Berechtigung | Akt. | SA | OL | DV | MA | Herkunft |
|---|---|---|---|---|---|---|
| Dienstplan bearbeiten | L B | ✔ | ✔ | ✔ | – | Vorgabe |
| Dienstplan und Entwürfe erstellen | E | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B4) |
| Einträge und Entwürfe löschen oder verwerfen | Lö | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B4) |
| Entwurf in den Dienstplan übernehmen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F7, B4) |
| Krankmeldung erfassen | E B | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B5) |
| **Endgültig freigeben** | F | ✔ | ✔ | **–** | – | Vorgabe |
| Freigabe zurückziehen | F | ✔ | ✔ | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F8) |
| Eigene Dienste sehen | L | – | – | – | eigen | Vorgabe |
| …nur freigegebene Fassungen | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F6) |
| Dienste von Kollegen | L | ✔ | ✔ | ✔ | – | Vorgabe (MA: keine fremden Daten) |
| Frühere Pläne des Objekts | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Freigabehistorie (Versionen, wer, wann, Grund) | L | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Eigene frühere Dienste, auch nach Ende der Zuordnung | L | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Frühere Pläne ändern oder löschen | B Lö | nur nach Rücknahme | nur nach Rücknahme | nur ohne Freigabe | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B11) |
| Export (Excel, PDF) | L | ✔ | ✔ | ✔ | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B10) |

Jede Freigabe und Rücknahme wird mit Benutzer, Rolle, Objekt, Zeit und Prüfbericht protokolliert (Vorgabe für SA; Ausdehnung auf OL empfohlen).

**Frühere Pläne:** Ein Monat ohne Freigabe ist heute beliebig änderbar, auch rückwirkend. **[offen]** Soll es eine zeitliche Sperre geben?

### 2.6 Urlaubsanträge und Dienstwünsche

| Berechtigung | Akt. | SA | OL | DV | MA | Herkunft |
|---|---|---|---|---|---|---|
| Urlaubsantrag und Wunsch einreichen | E | – | – | – | eigen | Vorgabe |
| Eigene offene Anträge ändern, zurückziehen | B Lö | – | – | – | eigen | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B3) |
| Anträge und Wünsche bearbeiten | L B | ✔ | ✔ | ✔ | – | DV Vorgabe; **NEU – ENTSCHEIDUNG ERFORDERLICH** (OL) (B3) |
| Für Mitarbeiter ohne Konto erfassen | E | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B3) |
| Urlaub genehmigen oder ablehnen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F7, B3) |
| Wunsch annehmen oder ablehnen | F | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F9) |
| Priorität „Fest“ wählen | E | ✔ | ✔ | ✔ | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F9) |
| Über eigenen Antrag entscheiden | F | – | – | – | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (B12) |
| Urlaub gemeinsamer Mitarbeiter entscheiden | F | ✔ | nur Stammobjekt | nur Stammobjekt | – | **NEU – ENTSCHEIDUNG ERFORDERLICH** (F2) |

### 2.7 Geprüfte Sonderfälle

| Fall | Ergebnis | Offen |
|---|---|---|
| Mehrere OL je Objekt | Im Modell möglich (`site_roles`, keine Obergrenze). Die frühere Grenze „zwei Konten, eines je Rolle“ entfällt | Gleichzeitige Änderungen fängt die Versionsprüfung ab |
| Mehrere DV je Objekt | ebenso | – |
| Mitarbeiter ohne Konto | Vollständig planbar; Anträge erfassen Planende | B3 |
| Mehrere Objektzuordnungen | Ein Datensatz, ein Konto, Objektwechsel | F1–F5 |
| Rollen in mehreren Objekten | Rechte gelten je Objekt, keine Vererbung | – |
| Objektübergreifende Rechte | Nur SA. Einzige Berührung sonst: gemeinsame Mitarbeiter, anonymisiert | F1, F2 |
| Person ist zugleich DV oder OL und Mitarbeiter | Könnte eigenen Urlaub oder Wunsch selbst genehmigen und sich selbst einplanen | **B12**; Empfehlung: nicht selbst entscheiden; Selbsteinplanung erlaubt, protokolliert |
| Letzter SA | Darf nicht deaktiviert werden | Notfallweg F13 |

### 2.8 Liste der Berechtigungsentscheidungen

| Nr. | Entscheidung | Empfehlung |
|---|---|---|
| B1 | OL pflegt Schichten und Positionen? | ja |
| B2 | OL verwaltet Einsatzberechtigungen und Automatik-Ausschluss? DV den Ausschluss? | OL ja; DV Ausschluss nein |
| B3 | OL bearbeitet und entscheidet Anträge; MA ändert offene; Erfassung für Personen ohne Konto? | alle ja |
| B4 | OL erzeugt, löscht, übernimmt Entwürfe; DV löscht? | ja |
| B5 | Wer erfasst Krankmeldungen? | SA, OL, DV |
| B6 | Welche Mitarbeiterdaten sieht der DV? | wie Tabelle 2.3; Alternative: ohne Vertragsangaben und Notiz |
| B7 | Kontenverwaltung des OL begrenzen? | ja |
| B8 | Was sieht und ändert MA an eigenen Daten? | Kontaktdaten ändern; Notiz nicht sichtbar, vorbehaltlich F14 |
| B9 | Wer sieht Protokolle? | wie Tabelle 2.1 |
| B10 | Wer darf exportieren? | wie Tabelle 2.5 |
| B11 | Zugriff auf alte Pläne? | Planende: alle ihres Objekts; MA: eigene freigegebene, solange das Konto besteht |
| B12 | Entscheidungen in eigener Sache? | verbieten |
| B13 | Hat SA volle Bearbeitungsrechte? | ja, protokolliert |
| B14 | Systemeinstellungen nur SA; Standortdaten durch OL? | ja |
| B15 | OL ändert Vertragsangaben und Urlaubsanspruch? | ja, für Stammobjekt |
| B16 | Deaktivieren gegenüber Beenden der Zuordnung? | global deaktivieren nur SA oder Stammobjekt |

---

## 3. Sicherheit und Infrastruktur

Bekannt laut Ihrer Angabe: Debian 13, Docker und Compose, PostgreSQL 17, Caddy, Datenbank `dienstplan` mit Benutzer `dienstplan_app`, Netze `roadpilot-internal` und `roadpilot-proxy`, `/opt/dienstplan/app`, `bosch.bz` und `api.bosch.bz` (nur Dienstplan), `roadpilot.cc` (nur RoadPilot), privates Repository.

**Regel:** Bestehende RoadPilot-Dienste, -Datenbanken, -Netze und -Konfigurationen werden nicht verändert. Wo eine Lösung das doch verlangen würde, steht es unten ausdrücklich.

### 3.1 Trennung allgemein

Getrennt vorzusehen: Compose-Projekt, Verzeichnis, Domains, Datenbank, Datenbankrollen, Geheimnisse, Cookies, Protokolle, Sicherungen. Gemeinsam und damit nicht vollständig trennbar: Host, Kernel, Ressourcen, Docker-Dienst und vermutlich Caddy. Ein Ausfall oder Einbruch dort trifft beide. Ressourcengrenzen für die Dienstplan-Container schützen RoadPilot.

### 3.2 Docker-Netze

| Möglichkeit | Ändert Bestehendes? | Trennung |
|---|---|---|
| A: API-Container tritt zusätzlich `roadpilot-proxy` bei | nein (Netz selbst unverändert) | schwach: RoadPilot-Container in diesem Netz erreichen die API direkt |
| B: neues Netz, Caddy wird daran angeschlossen | **ja, am Caddy-Container**; falls Caddy zu RoadPilot gehört, nicht zulässig ohne Ihre Ausnahme | gut |
| C: eigenes Netz nur zwischen API und eigener Datenbank, plus A für Caddy | nein | Datenbank gut getrennt, API wie A |

Empfehlung: **erst Bestandsaufnahme**. Gehört Caddy nicht zu RoadPilot: B. Sonst: A bzw. C, mit der Auflage, dass die API Anfragen nie wegen ihrer Herkunft aus dem Netz vertraut, `X-Forwarded-For` nur von Caddy annimmt und keinen Port auf dem Host veröffentlicht. Veröffentlichte Docker-Ports können Host-Firewallregeln umgehen **[Einordnung]**. Ob die vorhandenen Netze für Dienstplan vorbereitet wurden oder zu RoadPilot gehören, ist **[offen]**.

### 3.3 Datenbankzugriffe

- Die Datenbank `dienstplan` ist laut Ihrer Angabe angelegt. Ob die Instanz auch RoadPilot dient, in welchem Netz sie liegt und welche Rechte `dienstplan_app` hat, ist **[offen]**.
- Liegt eine gemeinsame Instanz in `roadpilot-internal`, müsste die Dienstplan-API diesem Netz beitreten und könnte dort RoadPilot-Dienste erreichen. Das spricht für eine eigene Instanz oder eine ausdrückliche Annahme dieses Risikos.
- Rechte an der Datenbank `dienstplan` lassen sich begrenzen, ohne RoadPilot anzufassen. Den Zugriff von `dienstplan_app` auf **andere** Datenbanken der Instanz sicher zu sperren, kann eine Änderung an deren Rechten oder an der Instanzkonfiguration verlangen (K7).
- Vorgesehen: Eigentümerrolle für Migrationen, `dienstplan_app` nur mit Datenrechten, Leserolle für Sicherungen, kein öffentlicher Port. Neue Rollen sind eine Serveränderung (Phase 7).

### 3.4 Zugang, TLS, Caddy

Zugang siehe F10. Caddy: eigene Seitenblöcke nur für `bosch.bz` und `api.bosch.bz`; automatisches TLS; Sicherheitsheader und CSP; statisches Frontend; Weiterleitung an die API; Größenlimits. HSTS für `bosch.bz` kann Subdomains einschließen, sobald alle über HTTPS laufen. Änderungen an einer gemeinsamen Caddy-Datei: vorher sichern, syntaktisch prüfen, ohne Neustart neu laden, `roadpilot.cc` danach prüfen. Ob eine gemeinsame Datei existiert, ist **[offen]**. Zertifikate bei beschränktem Zugang: siehe F10.

### 3.5 Anmeldung, Sitzungen, Rollenprüfung

Prüfergebnis: Das Konzept ist schlüssig ([security-concept.md](architecture/security-concept.md)): Argon2id, serverseitige Sitzungen, `__Host-`-Cookie, CSRF-Token, Prüfung je Anfrage und Objekt, gleiche Antwort für Fremdes und Unbekanntes, Vollständigkeitstest der Befugnisse. **Nichts davon existiert heute**; der Code hat keine Anmeldung und keine Rollen.

Ergänzungen aus dieser Prüfung:
- Client-IP nur aus dem vertrauenswürdigen Proxy (sonst ist das Rate Limiting wirkungslos oder sperrt alle gemeinsam)
- Bremse je Konto darf nicht zum Aussperren fremder Konten missbraucht werden
- Wiederherstellung für TOTP und den letzten Administrator
- Verbot der Selbstentscheidung (B12) serverseitig
- Siegelschlüssel getrennt sichern, sonst sind Siegel nach einer Wiederherstellung nicht prüfbar

### 3.6 Sicherung und Wiederherstellung

Server: siehe F18. Zu sichern sind außerdem Geheimnisse, Siegelschlüssel und Compose-/Caddy-Dateien des Dienstplans. Eine Sicherung zählt erst nach erfolgreicher Rückspielprobe. Rückspielen nie in eine Datenbank von RoadPilot; bei gemeinsamer Instanz nur Sicherungen **einer** Datenbank verwenden.

Lokal (heute): Sicherungen aus Phase 0 liegen auf demselben Laufwerk und bilden den Stand vom 05.12.2026, 00:45 ab. Weiteres Arbeiten in der App ist darin nicht enthalten.

### 3.7 Updates ohne öffentliches Release-Repository

Siehe F12. Update-Funktion, Schlüssel, Secrets, Tags und Releases bleiben unangetastet.

---

## 4. Offene Risiken

„Ab“ nennt den Zeitpunkt, bis zu dem das Risiko behandelt sein muss.

### Kritisch

| Nr. | Risiko | Behandlung | Ab |
|---|---|---|---|
| R1 | Update-Funktion und Datenbankänderung sind uncommittet; sie existieren nur auf diesem Laufwerk (samt Sicherungen) | Auf einem Branch committen und pushen (mit Freigabe) | sofort |
| R2 | Lokale Datenbank und alle Sicherungen auf demselben Laufwerk | Frische Sicherung auf getrennten, verschlüsselten Datenträger; regelmäßig wiederholen | sofort |
| R3 | Ohne Anmeldung und Rechte darf der heutige Stand nie netzwerkfähig betrieben werden | Phase 4 vollständig vor jedem Serverbetrieb | Phase 7 |
| R4 | Datenleck zwischen Objekten | Filter, zusammengesetzte Schlüssel, Tests mit fremden IDs, ggf. Row-Level Security | Phase 3–4 |
| R5 | Versehentliche Erreichbarkeit aus dem Internet | F10 vor dem ersten Deployment | Phase 7 |
| R6 | Beeinträchtigung von RoadPilot oder Zugriff dorthin | Lesende Bestandsaufnahme, Abschnitt 3, Rückfallplan | Phase 7 |

### Hoch

| Nr. | Risiko | Behandlung | Ab |
|---|---|---|---|
| R7 | Umbau der Planungslogik ändert Verhalten unbemerkt (K4) | Vergleichstests **vor** dem Umbau | Phase 2 |
| R8 | Entwicklung auf der echten Datenbank (`tauri dev`) | `DIENSTPLAN_DB_PATH` auf eine Kopie setzen und prüfen | Phase 2 |
| R9 | Bestehende Prüfsummen werden durch Migration ungültig | v1 einfrieren, Pflichtvergleich, Referenztests | Phase 2–6 |
| R10 | Prüfsumme und beendete Zuordnungen (K3) | Regel entschieden; Details klären, umsetzen und testen | Phase 3 |
| R11 | Offene Entscheidungen F1–F9 und B1–B16 | entscheiden | Phase 3 |
| R12 | Selbstgenehmigung (B12) | Verbot im Server | Phase 4 |
| R13 | Datenschutz ungeklärt | F14 | Phase 7 |
| R14 | Öffentliches Release-Repository im bestehenden Konzept | F12; bis dahin nichts veröffentlichen | Phase 9 |
| R15 | Keine externe, erprobte Serversicherung | F18, Rückspielprobe | Phase 7 |
| R16 | Datenbank, Sicherungen und Wegwerfkopien enthalten unverschlüsselte Personendaten | Datenträgerverschlüsselung, Zugriff begrenzen, alte Kopien nach Freigabe löschen | sofort |

### Mittel

| Nr. | Risiko | Behandlung | Ab |
|---|---|---|---|
| R17 | Wettläufe im heutigen Code (Prüfen/Schreiben getrennt, Generator ohne gemeinsamen Datenstand) – im Einzelplatzbetrieb gering, zentral gravierend | [concurrency-design.md](architecture/concurrency-design.md) | Phase 4 |
| R18 | Automatische „Frei“-Einträge beim Start; gelöschte entstehen neu | bis zur Umstellung bekannt halten; F9 | Phase 4 |
| R19 | `content_hash` wird nie nachgeprüft | Siegel und Prüflauf | Phase 4 |
| R20 | Wünsche und ältere Dienste nicht in der Prüfsumme | F17 | Phase 3 |
| R21 | Neues Einstellungsfeld lässt Entwürfe veralten | Struktur nicht ändern, solange v1-Entwürfe offen sind | laufend |
| R22 | Derzeit ist kein Plan freigegeben; Mitarbeiter sähen bei F6 nichts | Vor Mitarbeiterzugang freigeben; Umgang mit Dezember 2026 festlegen | Phase 9 |
| R23 | Datenmodell noch kein vollständiges SQL (K11) | DDL zur Prüfung vorlegen | Phase 3 |
| R24 | Docker und PostgreSQL fehlen auf dem Entwicklungsrechner (Befehle nicht gefunden) | Installation freigeben | Phase 3 |
| R25 | Unbekannte weitere Datenbanken | F15 | Phase 3 |
| R26 | Installer, Signierung, Update-Ablauf und CI-Workflows nie ausgeführt | CI nach dem Push beobachten; Updatetest später | Phase 2 / 9 |
| R27 | `cargo audit` nicht verfügbar, Rust-Abhängigkeiten ungeprüft | Installation freigeben, in CI aufnehmen | Phase 3 |
| R28 | Namen in `src/data/employees.seed.json` und in der Git-Historie | Repository privat halten; Entfernen gesondert entscheiden | vor jeder Weitergabe |
| R29 | `csp: null` im Tauri-Client | CSP setzen | Phase 5 |
| R30 | Zertifikate und Client-IP (K8) | F10, Proxy-Konfiguration | Phase 7 |

### Niedrig

| Nr. | Risiko | Behandlung |
|---|---|---|
| R31 | Alte versionierte Kopie `src/Dienstplan_V1_6_5_Fix/src/App.tsx` | mit Freigabe entfernen |
| R32 | `README.md` weitgehend Vorlage | später ergänzen |
| R33 | Rust-Version nicht festgelegt | `rust-toolchain.toml` in Phase 2 erwägen |
| R34 | Große Frontend-Pakete (`pdfmake`) | beim Webbetrieb nachladen |
| R35 | Abweichung der Prüfsumme des verworfenen Februar-Entwurfs ungeklärt | in Phase 2 untersuchen |
| R36 | Gleichheit des Generators bei festem Startwert ungeprüft | in Phase 2 prüfen |
| R37 | Nicht freigegebener Branch `origin/wip/phase3-generator` | Verbleib entscheiden |
| R38 | Wiederherstellung nur auf diesem Rechner erprobt; Rückspielen in die laufende App nie getestet | an einer Kopie nachholen |
| R39 | Eindeutigkeit neuer Wünsche schließt importierte (`bestand`) nicht ein | Regel in Phase 3 anpassen |

---

## 5. Vorschlag für Phase 2 (nicht begonnen)

### Ziel
Das heutige Verhalten durch Tests festschreiben und die Planungslogik innerhalb des bestehenden Programms sauber vom Datenzugriff trennen. **Keine neue Funktion, kein Server, kein PostgreSQL, kein geändertes Verhalten.**

### Arbeitsschritte
1. Voraussetzungen erfüllen (siehe unten), Arbeitsbranch anlegen.
2. Vergleichstests am **unveränderten** Code mit erfundenen Daten: Prüfsumme v1 (die Vergleichswerte der Referenztests), `content_hash`, Einstellungs-Hash, Prüfberichte, Freigabeprüfung, Monatsansicht, Urlaubsrechnung, Generator mit festem Startwert (zuerst Reproduzierbarkeit prüfen).
3. `bank_holidays.rs` in reine Regeln und Datenzugriff trennen.
4. Verflechtungen zwischen `repository.rs`, `release.rs`, `vacation_repository.rs`, `settings_repository.rs` auflösen: Laden und Schreiben hinter Schnittstellen, Regeln ohne SQL.
5. Reine Module in einem Bereich `domain` **innerhalb** von `src-tauri` zusammenführen; ein Test verhindert SQL- und Tauri-Bezüge darin.
6. Prüfsumme v1 als eingefrorenes Modul.
7. Abschlussprüfung und Bericht.

**Eigene Bibliothek (Crate) erst in Phase 3 – Änderung gegenüber dem Fahrplan:** Ein Cargo-Arbeitsbereich verschöbe `Cargo.lock` und `target`. `release.yml` und `check-release.mjs` verwenden feste Pfade unter `src-tauri`; die Update-Funktion wäre betroffen. Alternative: schon jetzt eine Bibliothek als Pfadabhängigkeit, dann müssen beide Workflows deren Tests zusätzlich aufrufen.

### Abhängigkeiten
- Rust und Node wie in Phase 0 (vorhanden). Keine neuen Pakete geplant.
- Schritt 2 vor 3–6. F1–F9 nicht erforderlich (K5).

### Betroffene Dateien und Komponenten

| Bereich | Dateien | Art |
|---|---|---|
| Planungslogik | `src-tauri/src/scheduler/mod.rs`, `repository.rs`, `release.rs`, `vacation_repository.rs`, `settings_repository.rs`, `catalog_repository.rs`, `bank_holidays.rs`, `sickness.rs`, `model.rs`, `position_validate.rs` | Umbau ohne Verhaltensänderung |
| Kommandohüllen | `*_commands.rs`, `src-tauri/src/lib.rs` | nur Verweise; Befehlsnamen und Parameter unverändert |
| Tests | neue Testdateien unter `src-tauri/src/` | neu |
| **Nicht** betroffen | `src/` (Oberfläche), `migrations.rs`, `tauri*.conf.json`, `.github/`, `scripts/release/`, Update-Dateien | unverändert |

### Datenbankänderungen
**Keine.** Keine Migration, `user_version` bleibt 7.

### Teststrategie
- Alle vorhandenen Tests: mindestens 442 Rust (8 ignoriert), 98 Oberfläche, 10 Release; keiner wird entfernt oder abgeschwächt
- Neue Vergleichstests vor und nach jedem Schritt identisch
- Referenztests aus `docs/architecture/reference-tests/`, auch gegen eine Datenbankkopie (Januar-Entwurf gültig)
- Die vorhandenen ignorierten Echtdatentests vorher und nachher gegen eine Kopie, Ergebnisse vergleichen
- `cargo fmt --check`, Frontend-Build, Release-Build der EXE
- Manueller Durchgang in der App **mit Datenbankkopie**

### Sicherheitsmaßnahmen
- Entwicklung nur mit `DIENSTPLAN_DB_PATH` auf eine Kopie; Prüfsumme der echten Datenbank vor und nach jeder Sitzung festhalten
- Nur erfundene Personen in Tests; Namensprüfung vor jedem Commit
- Kein Serverzugriff, keine Schlüssel, Tags oder Releases
- Die App startet beim Öffnen weiterhin die Freiwunsch-Übernahme – deshalb nie gegen die echte Datenbank starten

### Rückfallstrategie
Arbeitsbranch, ein Commit je Schritt mit grünen Tests (**Commits brauchen Ihre Freigabe**). Bei Abweichung zurück auf den letzten grünen Commit; im Ganzen Branch verwerfen, `main` bleibt unberührt. Datenbank unverändert. Letzte Instanz: Phase-0-Sicherung.

### Voraussetzungen für den Start
1. Ihre ausdrückliche Freigabe für Phase 2
2. Update-Stand committet und gepusht (R1)
3. Frische, externe Sicherung der Datenbank und des Projekts (R2)
4. Erlaubnis für Branch und Commits
5. Entwicklungskopie der Datenbank eingerichtet

---

## 6. Zusammenfassung

### 6.1 Abschließend geklärt (Ihre Vorgaben)
- React/TypeScript, Vite, Rust-API, PostgreSQL; eine zentrale Installation und Datenbank; Tauri optional
- Standort = Objekt; beliebig viele Objekte, strikt getrennt
- Ein Mitarbeiter, ein Konto, mehrere Zuordnungen
- Vier Rollen; mehrere OL und DV je Objekt; DV gibt nicht endgültig frei; Freigaben werden protokolliert
- Mitarbeiter ohne Konto bleiben planbar
- `bosch.bz` nur Dienstplan, `roadpilot.cc` nur RoadPilot; RoadPilot bleibt unverändert
- Repository privat; keine öffentliche Freigabe
- Bestehende IDs, Daten und Planungslogik bleiben erhalten
- Phase 0 abgeschlossen

### 6.2 Fehlende Entscheidungen
| Wann | Entscheidungen |
|---|---|
| Vor Phase 2 | nur die Freigaben in 6.5 |
| Vor Phase 3 | F1–F5, F15, F17, B16; Umsetzungsdetails zu K3 |
| Vor Phase 4 | F6–F9, F13, B1–B15 |
| Vor Phase 7 | F10, F11, F14, F18 |
| Vor Phase 8 / 9 | F16 (vor 8), F12 (vor 9) |

### 6.3 Risiken, die vor Phase 2 behandelt sein müssen
**R1** (uncommitteter Stand), **R2** (Sicherungen auf demselben Laufwerk), **R8** (Entwicklung auf echter Datenbank). **R16** sollte gleichzeitig angegangen werden. **R7** ist Inhalt von Phase 2 selbst.

### 6.4 Ist die Architektur bereit für Phase 2?
**Ja, mit Bedingungen** – für Phase 2 in dem oben beschriebenen engen Zuschnitt, sobald R1, R2 und R8 behandelt sind.

**Nein** für Phase 3: Datenmodell und Prüfsummenregel hängen an offenen Entscheidungen und sind noch nicht vollständig ausgearbeitet.
**Nein** für jeden Serverbetrieb: Zugang, Trennung von RoadPilot, Datenschutz und Sicherung sind ungeklärt, der Server ist ungeprüft.

### 6.5 Benötigte Freigaben
Bitte einzeln mit ja oder nein beantworten:

1. Uncommitteten Stand auf einem eigenen Branch **committen** (einschließlich `docs/`, ohne `backups/`).
2. Diesen Branch in das private Repository **pushen**. Hinweis: Dadurch läuft noch kein Workflow, `ci.yml` reagiert auf Pushes nach `main` und auf Pull Requests; `release.yml` nur auf Tags.
3. Frische **Sicherung** erstellen; Sie nennen das externe Ziel oder kopieren selbst.
4. Eine **Entwicklungskopie** der Datenbank anlegen und verwenden.
5. Die **Korrekturen K1–K11** in die Phase-1-Dokumente einarbeiten (nur Dokumentation).
6. **Phase 2** im beschriebenen Zuschnitt starten, mit Commits je Schritt auf dem Arbeitsbranch.

Nicht angefragt und weiterhin ausgeschlossen: Merge nach `main`, Serverzugriff, Installationen, Schlüssel, Tags, Releases, Veröffentlichung.

**Ich warte auf Ihre ausdrückliche Freigabe.**
