# Dienstplan – Phase-1-Abschluss und Projektübergabe

**Stichtag:** 05.12.2026  
**Repository:** Privates Repository  
**Arbeitsbranch:** `backup/phase1-approved`  
**Status:** Phase 1 abgeschlossen; Phase 2 am 06.12.2026 freigegeben, am 07.12.2026 abgeschlossen ([Arbeitsbericht](phase-2-report.md)); Phase 3 nicht freigegeben  
**Nachtrag:** 06.12.2026. Der aktuelle Stand steht im folgenden Abschnitt und in den Abschnitten 2, 8, 10 und 11. Die Abschnitte 1, 3 bis 7 und die Befunde in Abschnitt 9 geben den Stand vom 05.12.2026 wieder.

## Aktueller Stand (06.12.2026)

| Punkt | Stand |
|---|---|
| Architektur- und Dokumentationsprüfung | abgeschlossen |
| Phase 2 | **freigegeben am 06.12.2026, abgeschlossen am 07.12.2026** ([Arbeitsbericht](phase-2-report.md)). K-1 und K-2 gelten durch Entscheidung des Projektverantwortlichen als erledigt; die folgenden Zeilen beschreiben den technischen Stand |
| K-1 Sicherung | neue lokale Vollsicherung auf D: erstellt und geprüft; **externe Kopie auf ein NAS offen**. K-1 ist nicht abgeschlossen |
| K-2 Passphrase | Entschlüsselung getestet; **Verwahrung und Vertretung offen** (nach Angabe des Projektverantwortlichen nur im Gedächtnis, keine Vertretung) |
| K-3 Datenbankvergleich | abgeschlossen: Originaldatenbank bytegleich mit dem geprüften Sicherungsstand |

### Sicherung vom 06.12.2026, 01:14

- Datei: `D:\Dienstplan-Backups\dienstplan-vollsicherung-20261206-011421.tar.gz.gpg`
- Größe: 7.827.943 Byte
- SHA-256: `28eebfc8cdae18406ef36371f3c5737badaae95a0789602ae02b43931fe15e93`
- Entschlüsselt und geprüft: 471 Dateien stimmen mit dem Verzeichnis überein; Datenbankintegrität ok, keine Fremdschlüsselfehler, Version 7; Git-Prüfung ok bei HEAD `958a8ab`.
- Protokoll: `D:\Dienstplan-Backups\protokoll-20261206-011421.txt`
- Die Sicherung enthält die Inhalte der sieben Architektur- und Übergabedokumente, aber **noch nicht** den später erstellten Commit `cb5130f` und nicht diese Aktualisierung.
- D: ist ein eigenes Laufwerk im selben PC. Die Sicherung schützt nicht gegen Verlust des PCs.

Zusätzlich wurde am 06.12.2026 das Archiv `dienstplan-vollsicherung-20261205-034758.tar.gz.gpg` ausschließlich im Arbeitsspeicher entschlüsselt: 450 von 450 Dateien identisch, Datenbankintegrität ok.

### Datenbankvergleich (K-3)

- SHA-256 der Originaldatenbank: `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c`
- Derselbe Wert wurde am 05.12.2026 um 00:45 festgehalten, also vor dem Start gegen 21:32, und steht auch in den geprüften Archiven. Die Originaldatenbank wurde durch diesen Start nicht verändert.
- Für die Zeit vor dem 05.12.2026, 00:45, liegt kein Prüfwert vor.
- Die Arbeitsregel gilt weiter: keine Release-EXE und keinen Installer starten, entwickeln nur über das Startskript.

### Git

- Die sieben Architektur- und Übergabedokumente wurden mit Commit `cb5130fea9d261a79003c3a94e27e45c689afe25` auf `backup/phase1-approved` übernommen.
- Der Commit wurde nicht gepusht.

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

D1–D6, F1–F18 und B1–B16 sind inzwischen entschieden. Maßgeblich ist der [Entscheidungsbericht](architecture/phase-2-decision-record.md).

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

## 8. Stand der Architekturentscheidungen

Alle 40 Punkte (D1–D6, F1–F18, B1–B16) sind entschieden. Offen sind nur Angaben, die der Projektverantwortliche oder eine rechtliche Prüfung liefern muss ([Entscheidungsbericht](architecture/phase-2-decision-record.md), Abschnitt F, Einstufung F.1). Die Architektur- und Dokumentationsprüfung wurde am 06.12.2026 abgeschlossen. Das ist keine Freigabe von Phase 2.

## 9. Eingangskontrolle vor Phase 2

Durchgeführt am 05.12.2026, ausschließlich lesend. Datenbanken wurden nicht geöffnet, Inhalte temporärer Dateien nicht geprüft. Befunde und Maßnahmenliste zeigen den Stand dieser Kontrolle; was bei K-1 bis K-3 inzwischen erledigt ist, steht unter „Aktueller Stand“.

### Befunde

| Bereich | Befund | Bewertung |
|---|---|---|
| Start der Anwendung am 05.12. gegen 21:32 | Ein Entwicklungsbuild wurde neu erzeugt und das Browserprofil der Produktivkennung beschrieben, also nicht über das Startskript. Welche Datenbank geöffnet wurde, ist nicht belegbar. Original- und Entwicklungsdatenbank trugen weiter den Änderungsstand vom 02.12. | Kein Hinweis auf eine Änderung. Abschluss über K-3 |
| Trennung Original/Entwicklung | Startskript schützt; `DIENSTPLAN_DB_PATH` ist gesetzt | nur organisatorisch gesichert |
| Release-EXE und Installer | vorhanden; sie öffnen immer die Originaldatenbank. Keine Installation, Verknüpfung oder Autostart gefunden | Risiko eines versehentlichen Starts |
| Personendaten unverschlüsselt | Original, Entwicklungskopie, Phase-0-Kopien im Projektordner, zwei Exporte im Download-Ordner | offen |
| Laufwerksverschlüsselung | ohne Administratorrechte nicht prüfbar; Anzeichen sprechen für „nicht aktiv“ | als unverschlüsselt behandeln |
| Sicherungen | drei verschlüsselte Archive auf D:, Prüfsummen stimmen; D: steckt im selben PC | keine externe Kopie |
| Passphrase | Verwahrort, Vertretung und Verantwortliche nicht festgelegt | Sicherungen sind ohne sie wertlos |
| Temporäre Dateien | rund 2.100 Datenbankdateien, etwa 755 MB, ganz überwiegend aus Testläufen | Inhalt nicht geprüft |
| Seed-Datei | Namen im Stand und in der Historie des privaten Repositorys | Echtheit nicht bestätigt |

### Maßnahmen in dieser Reihenfolge

**Keine Datei wird gelöscht, bevor ihre Bedeutung geklärt ist und eine geprüfte Sicherung vorliegt.** Jede Maßnahme, die Dateien oder Systemeinstellungen ändert, braucht einen eigenen Auftrag.

**Sofort, vor weiterer Entwicklung (kritisch)**
1. K-1: aktuelle verschlüsselte Sicherung auf einen externen Datenträger, getrennt vom PC aufbewahren, Prüfsumme und Entschlüsselung prüfen.
2. K-2: Passphrase getrennt von den Datenträgern verwahren, Vertretung benennen.
3. K-3: Keine Release-EXE und keinen Installer starten; entwickeln nur über das Startskript; `DIENSTPLAN_TEST_DB` nicht setzen. Prüfwert der Originaldatenbank mit dem Referenzstand der Sicherung vergleichen (nur die Datei lesen). Stimmt er, ist der Vorgang vom 05.12. ohne Datenänderung abgeschlossen; weicht er ab, vor allem Weiteren den Unterschied an Kopien klären.

**Vor externem Testbetrieb (hoch)**
4. Verschlüsselungsstatus mit Administratorrechten prüfen; nach K-1 die Laufwerke verschlüsseln und den Wiederherstellungsschlüssel getrennt verwahren. Das betrifft den ganzen PC.
5. Exporte und Phase-0-Kopien nach Klärung löschen oder verschlüsselt ablegen.
6. Temporäre Verzeichnisse stichprobenartig prüfen, dann gezielt nur die des Dienstplans löschen, nie den ganzen Temp-Ordner.
7. Release-EXE und Installer entfernen (neu erzeugbar).
8. Blockaden 1, 2 und 5 sowie die lesende Bestandsaufnahme auf dem Server.

**Vor Produktivbetrieb (mittel)**
9. Blockaden 3 und 4, Seed-Datei bestätigen oder ersetzen, Wiederherstellung unmittelbar vor dem Start (F18).

**Später (niedrig)**
10. Tests räumen selbst auf; Release-Builds technisch absichern; ältere Sicherungen testweise zurückspielen.

## 10. Freigabestatus

**Phase 1:** Abgeschlossen und dokumentiert.

**Wiederherstellungstest Stufe 1:** Bestanden.

**Wiederherstellungstest Stufe 2, Lauf B:** Bestanden.

**Lauf A:** Bewusst ausgelassen.

**Architektur- und Dokumentationsprüfung:** Abgeschlossen am 06.12.2026.

**Phase 2:** Am 06.12.2026 ausdrücklich freigegeben und begonnen.

Freigegeben ist die Codeimplementierung von Phase 2. Commits brauchen jeweils eine ausdrückliche Zustimmung; zwei lokale Commits für die Schritte 1 bis 3 sind genehmigt. Es liegt keine Freigabe für Serveränderungen, Datenbankmigrationen, Pushes, Veröffentlichungen oder Änderungen an `main` vor.

## 11. Nächster geplanter Schritt

Phase 2 ist abgeschlossen ([Arbeitsbericht](phase-2-report.md), „Abschluss von Phase 2“). Phase 3 beginnt erst nach ausdrücklicher Freigabe; der Weg dorthin steht im Fahrplan. Umfang und Abnahmekriterien stehen im [Fahrplan](architecture/implementation-roadmap.md).

Technisch weiterhin offen, aber vom Projektverantwortlichen für den Beginn akzeptiert: die externe Kopie auf ein NAS (K-1) sowie die Verwahrung der Passphrase und eine Vertretung (K-2).

---

**Ende des Übergabedokuments – Stand 06.12.2026**
