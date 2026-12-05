# Dienstplan – Phase-1-Abschluss und Projektübergabe

**Stichtag:** 05.12.2026  
**Repository:** Privates Repository  
**Arbeitsbranch:** `backup/phase1-approved`  
**Status:** Phase 1 abgeschlossen, Phase 2 nicht freigegeben

## 1. Git- und Repository-Stand

Drei Commits wurden auf `backup/phase1-approved` erstellt und gepusht.

| Commit | Inhalt |
|---|---|
| `9b1712e` | Erster freigegebener Projektstand mit 40 Dateien |
| `b098457` | K1–K11-Korrekturen, K3-Entscheidung und erste Fassung des Ausführungsberichts |
| `107eaba` | Nachtrag zum zweiten Durchlauf und Beschreibung des dritten Durchlaufs |

Der dritte Commit enthält ausschließlich den [Ausführungsbericht](phase-1-approval-execution-report.md).

Die tatsächlichen Ergebnisse des dritten Durchlaufs stehen separat in:

`D:\Dienstplan-Backups\protokoll-20261205-034758.txt`

Dieses Protokoll bleibt auf D: und wird nicht in Git aufgenommen.

Lokaler und entfernter Branch stimmen überein.

`main` ist lokal und remote unverändert auf `8431873`.

Es wurden keine Pull Requests, Tags oder Releases erstellt.

Zusätzlicher vorhandener GitHub-Branch:

- `wip/phase3-generator`
- Commit `e9895a3`
- Datum: 26.11.2026

Dieser Branch wurde nicht in die drei freigegebenen Commits integriert.

## 2. Fachliche Entscheidungen

K1–K11 wurden dokumentarisch eingearbeitet.

K3 ist verbindlich beschlossen:

**Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.**

Die Detailfragen D1–D6 bleiben offen ([checksum-design.md](architecture/checksum-design.md), Abschnitt 4.1.2).

F1–F18 und B1–B16 wurden nicht abschließend entschieden.

## 3. Sicherungen

Drei verschlüsselte AES-256-Sicherungen wurden auf D: erstellt.

Die dritte Sicherung:

`dienstplan-vollsicherung-20261205-034758.tar.gz.gpg`

Größe: 7.557.619 Byte

SHA-256:

`f3774a1d95007b095309708bba468d963e2b9167c65ac63ae3faa5d226651354`

Prüfergebnis:

- 450 von 450 Dateien identisch.
- Datenbankintegrität erfolgreich.
- Keine Fremdschlüsselfehler.
- Datenbankversion 7.
- Git-Integritätsprüfung erfolgreich.
- Originaldatenbank unverändert.

Die beiden älteren Sicherungen `dienstplan-vollsicherung-20261205-015910.tar.gz.gpg` und `dienstplan-vollsicherung-20261205-033141.tar.gz.gpg` wurden nicht testweise wiederhergestellt. Nur ihre Prüfsummen wurden geprüft.

Alle drei Sicherungen liegen auf D:. Eine zusätzliche Kopie außerhalb dieses PCs wurde noch nicht nachgewiesen.

Die sichere und getrennte Verwahrung der Passphrase wurde nicht überprüft.

## 4. Wiederherstellungstest

### Stufe 1 – Dateien und Datenbank

Bestanden:

- Entschlüsselung erfolgreich.
- 450 von 450 Dateien identisch.
- Datenbankintegrität erfolgreich.
- Keine Fremdschlüsselfehler.
- Datenbank-Hash stimmt mit dem Referenzwert überein.
- Git-Integrität erfolgreich.

Protokoll:

`D:\Dienstplan-Backups\wiederherstellung-20261205-034758-test-20261205-040345.txt`

### Stufe 2 – Anwendung

Testlauf B bestanden:

- Entwicklungsbuild offline erstellt.
- `cargo fetch --locked --offline` scheiterte, weil 22 Pakete im lokalen Cache fehlten.
- `cargo build --locked --offline` gelang.
- `npm ci --offline` gelang.
- Testkennung: `de.dienstplan.app.restoretest`.
- Anwendung erfolgreich gestartet.
- Dashboard und Monatsansicht geprüft.
- Mitarbeiter, Positionen und Schichten kontrolliert.
- Urlaubsplanung geöffnet.
- Arbeitsdatenbank blieb bytegleich.
- Original- und Entwicklungsdatenbank blieben unverändert.

Der erfolgreiche Offline-Build verwendete die vorhandenen npm- und Cargo-Paket-Caches dieses Rechners. Auf einem anderen Rechner wären eine neue Einrichtung und voraussichtlich Downloads erforderlich.

Protokoll:

`D:\Dienstplan-Backups\wiederherstellung-stufe2-lauf-b-20261205-045200.txt`

Lauf A wurde bewusst nicht durchgeführt. Der direkte Nachweis des Datenbankzugriffs durch einen gezielten Schreibtest fehlt daher.

Eine Wiederherstellung auf einem zweiten Rechner wurde ebenfalls nicht getestet.

## 5. Bereinigung nach den Wiederherstellungstests

Nach Stufe 1 wurde der Testordner `%LOCALAPPDATA%\Dienstplan-Wiederherstellungstest\20261205-034758\` gelöscht.

Löschprotokoll:

`D:\Dienstplan-Backups\loeschung-testordner-20261205-042027.txt`

Nach Stufe 2 wurden folgende Testverzeichnisse gelöscht:

- `%LOCALAPPDATA%\DP-RT\`
- `%LOCALAPPDATA%\de.dienstplan.app.restoretest\`

Alle Löschungen erfolgten regulär, nicht durch sicheres Überschreiben der SSD.

Die Projektdateien, Originaldatenbank, Entwicklungsdatenbank und Sicherungen blieben unverändert.

Der leere Elternordner `%LOCALAPPDATA%\Dienstplan-Wiederherstellungstest\` besteht noch.

Löschprotokoll:

`D:\Dienstplan-Backups\loeschung-testbereiche-stufe2-20261205-045504.txt`

## 6. Bekannte technische Einschränkungen

### Datenbankzugriff

- `DIENSTPLAN_DB_PATH` wirkt nur in Entwicklungsbuilds.
- Release-Builds öffnen immer die Originaldatenbank.
- Eine Release-EXE liegt unter `src-tauri\target\release\`.
- Die Trennung der Entwicklungsumgebung ist nicht vollständig technisch erzwungen.
- Die Umgebungsvariable `DIENSTPLAN_DB_PATH` ist dauerhaft für das Benutzerkonto auf die Entwicklungsdatenbank gesetzt.

### Weitere bekannte Risiken

- Das bekannte Verhalten O6 betrifft die automatische Übernahme von Freiwünschen. Diese kann im Entwicklungsmodus doppelt laufen.
- Der Generator kann bereits beim Öffnen eines Entwurfs Schreibvorgänge auslösen.
- Der direkte Datenbankpfadnachweis durch Lauf A fehlt.
- Die beiden älteren Sicherungen wurden nicht testweise wiederhergestellt.

## 7. Datenschutz und Sicherungssicherheit

Folgende Punkte sind noch offen:

### Unverschlüsselte Personendaten auf C:

- Originaldatenbank
- Entwicklungsdatenbank
- `backups\phase-0` im Projekt

BitLocker war laut bisheriger Abfrage nicht aktiv. Die Ergebnisse der Abfrage sind nicht abschließend.

### Sicherungen

Alle drei verschlüsselten Sicherungen befinden sich auf D:, einem eigenständigen Laufwerk innerhalb desselben PCs.

Eine externe oder außer Haus aufbewahrte Kopie fehlt.

### Passphrase

Die sichere Verwahrung und getrennte Aufbewahrung der Passphrase wurde nicht überprüft.

### Temporäre Testdaten

Unter `%TEMP%` wurden rund 2.069 Ordner mit etwa 2.100 Datenbankdateien und insgesamt ungefähr 755 MB festgestellt.

Die Inhalte wurden nicht geprüft. Es ist daher nicht belegt, welche Daten diese Dateien enthalten.

## 8. Offene Architekturentscheidungen

| Bereich | Offene Punkte |
|---|---|
| Prüfsummendesign | D1–D6 |
| Architektur und Infrastruktur | F1–F18 |
| Rollen und Berechtigungen | B1–B16 |

Diese Punkte müssen entsprechend ihrer Relevanz vor den späteren Implementierungsphasen geklärt werden.

## 9. Eingangskontrolle vor Phase 2

Vor einer späteren Freigabe von Phase 2 sollen folgende Bereiche geprüft werden:

1. Datenschutz und Sicherungen: Laufwerksverschlüsselung, externe Sicherung, Passphrase-Verwahrung und temporäre Personendaten.
2. Entwicklungsumgebung: Datenbankpfade, Release-Schutz und dauerhafte Umgebungsvariablen.
3. Git und Projektstand: Branches, Commits, offene Änderungen und Referenztests.
4. Architektur: O6, K3-Detailfragen und relevante Abhängigkeiten.
5. Wiederherstellbarkeit: gegebenenfalls Wiederherstellung auf einem zweiten Rechner.

Die Eingangskontrolle ist noch nicht durchgeführt.

## 10. Freigabestatus

**Phase 1:** Abgeschlossen und dokumentiert.

**Wiederherstellungstest Stufe 1:** Bestanden.

**Wiederherstellungstest Stufe 2, Lauf B:** Bestanden.

**Lauf A:** Bewusst ausgelassen.

**Phase 2:** Nicht begonnen und ausdrücklich gesperrt.

Es liegt keine Freigabe für Serveränderungen, Datenbankmigrationen, Codeimplementierungen, Veröffentlichungen oder Änderungen an `main` vor.

## 11. Nächster geplanter Schritt

Vorbereitung der Eingangskontrolle für Phase 2:

- Sicherheits- und Datenschutzrisiken prüfen.
- Entwicklungsumgebung absichern.
- Git-Projektstand kontrollieren.
- Relevante Architekturentscheidungen priorisieren.
- Umfang und Abnahmekriterien für Phase 2 festlegen.

Die tatsächliche Ausführung von Phase 2 benötigt eine separate ausdrückliche Freigabe des Projektverantwortlichen.

---

**Ende des Übergabedokuments – 05.12.2026**
