# Ausführungsbericht zur Freigabe der Punkte 1–5

Stand: 05.12.2026 · Grundlage: Ihre Freigabe zu Abschnitt 6.5 der [Abschlussprüfung](phase-1-final-review.md) · **Phase 2 wurde nicht freigegeben und nicht begonnen.** Der zweite Durchlauf steht in Abschnitt 10, der dritte in Abschnitt 11.

| Punkt | Maßnahme | Ergebnis |
|---|---|---|
| 1 | Branch und Commit | erledigt |
| 2 | Push in das private Repository | erledigt |
| 3 | Verschlüsselte Sicherung auf D: | erledigt |
| 4 | Entwicklungsdatenbank | erledigt, mit einer wichtigen Einschränkung (Abschnitt 8, O1) |
| 5 | Korrekturen K1–K11 | erledigt; Commit im zweiten Durchlauf (Abschnitt 10) |

## 1. Branch und Commit

| | |
|---|---|
| Branch | `backup/phase1-approved` |
| Commit | `9b1712eb527e0131da701277baa9979c568a8cce` |
| Basis | `8431873` (`main`) |
| Umfang | 40 Dateien; `backups/` nicht enthalten |
| Autor | `OranjeDev` mit GitHub-Noreply-Adresse |

**Prüfung vor dem Commit:** keine Datenbank-, Schlüssel- oder Archivdateien; die Mustersuche nach privaten Schlüsseln, Tokens, Passwortzuweisungen, Verbindungszeichenfolgen und persönlichen E-Mail-Adressen blieb ohne Treffer; `pubkey` ist leer. Die Namensprüfung ergab drei Fehlalarme (ein Funktionsname zweimal, der Domainname einmal). Es war eine Mustersuche, kein spezialisiertes Prüfwerkzeug.

**Zwei Abweichungen im Ablauf:**
- Der erste Commit-Versuch scheiterte, weil auf diesem Rechner keine Git-Identität eingerichtet ist. Der nachfolgende Push lief dennoch und legte den Branch zunächst auf dem unveränderten Stand `8431873` an. Der Commit wurde danach erstellt und regulär nachgeschoben (Fast-Forward).
- Die Identität habe ich nur für diesen einen Befehl übergeben, so wie in 39 der letzten 43 Commits verwendet. Die Git-Konfiguration ist unverändert.

Die Testsuiten der Anwendung wurden nicht erneut ausgeführt: Der Quellcode ist seit dem Testlauf in Phase 0 unverändert (Manifestvergleich).

## 2. Push und Remote-Status

| Prüfung | Ergebnis |
|---|---|
| Repository `OranjeDev/Dienstplan` | `PRIVATE` |
| Remote-Branch | `9b1712e…` = lokaler Commit |
| `main` lokal und remote | unverändert `8431873` |
| Tags, Releases | keine Tags; kein Release erstellt |
| Pull Request | keiner erstellt |
| Workflow-Läufe | keine |

## 3. Sicherung auf D:

D: ist eine eigene physische Festplatte (SATA), getrennt vom Systemlaufwerk (NVMe).

| Datei in `D:\Dienstplan-Backups\` | Größe | SHA-256 |
|---|---:|---|
| `dienstplan-vollsicherung-20261205-015910.tar.gz.gpg` | 7.469.404 Byte | `65200a62e1fd9fcd18a0d37d2b238923f179dbebc1960f6093d42974572c362a` |
| `dienstplan-vollsicherung-20261205-015910.tar.gz.gpg.sha256` | 118 Byte | Prüfsummendatei |
| `sichern.sh` (Sichern und Prüfen, ohne Geheimnisse) | 4,5 KB | `5123bff08ab3a03e057f57645c8e40774c7741eae91efee8ce6883aa411afdc3` |
| `WIEDERHERSTELLUNG.txt` | 1,6 KB | `5449cc6dfb73bdca3d9c0f0f11da2f05289b9979c47bea87073ed80d3b28703e` |

**Inhalt der verschlüsselten Datei:** das Projekt einschließlich `.git` und `backups/phase-0` (ohne die neu erzeugbaren Ordner `node_modules`, `dist`, `src-tauri/target`), die SQLite-Originaldatenbank und ein Prüfsummenverzeichnis. Auf D: liegt keine unverschlüsselte Kopie der Datenbank.

**Zeitpunkt:** nach Punkt 2, **vor** den Punkten 4 und 5. Die Korrekturen und dieser Bericht sind nicht enthalten.

**Wiederherstellung:** siehe `WIEDERHERSTELLUNG.txt`. Kurzprüfung:

```powershell
& "C:\Program Files\Git\bin\bash.exe" D:\Dienstplan-Backups\sichern.sh --pruefen /d/Dienstplan-Backups/dienstplan-vollsicherung-20261205-015910.tar.gz.gpg
```

## 4. Verschlüsselung und Integrität

**Verfahren:** GnuPG 2.4.9, symmetrisch, AES-256, Schlüsselableitung mit SHA-512. Die Daten wurden direkt verschlüsselt nach D: geschrieben.

**Schlüsselverwahrung:** Die Passphrase haben Sie in einem GnuPG-Fenster eingegeben. Sie stand weder im Chat noch in einer Datei oder Befehlszeile, und die Zwischenspeicherung war abgeschaltet. **Ihre sichere Verwahrung außerhalb dieses PCs liegt bei Ihnen und wurde nicht geprüft. Ohne sie ist die Sicherung verloren.**

| Prüfung an der echten Sicherung | Ergebnis |
|---|---|
| Prüfsumme der verschlüsselten Datei | OK |
| Entschlüsseln und Entpacken in einen temporären Ordner (danach gelöscht) | erfolgreich |
| Dateien laut Verzeichnis | 431 von 431 identisch |
| Datenbank `integrity_check` / Fremdschlüssel / Version | `ok` / 0 Fehler / 7 |
| Datenbank-Prüfsumme in der Sicherung | gleich dem Original |
| `git fsck`, HEAD | in Ordnung, `9b1712e` |

Vorher mit erfundenen Daten getestet: kein Klartext in der Ausgabedatei; eine falsche Passphrase wird abgewiesen.

Nicht getestet: Wiederherstellung auf einem anderen Rechner und Zurückspielen in die laufende Anwendung.

## 5. Entwicklungsdatenbank

| | |
|---|---|
| Entwicklungsdatenbank | `%LOCALAPPDATA%\Dienstplan-Dev\dienstplan-dev.db` |
| SHA-256 bei Einrichtung | `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c` (bytegleiche Kopie) |
| Größe, Prüfung | 1.261.568 Byte, `integrity_check` ok, Version 7 |
| `DIENSTPLAN_DB_PATH` | als Benutzervariable auf diese Datei gesetzt |
| Startskript | `…\Dienstplan-Dev\dienstplan-dev.ps1` |
| App-Kennung für Entwicklung | `…\Dienstplan-Dev\tauri.dev.conf.json` (`de.dienstplan.app.dev`) |

**Start der Entwicklungs-App:**

```powershell
pwsh -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Dienstplan-Dev\dienstplan-dev.ps1"
```

Das Skript bricht ab, wenn die Variable fehlt, die Datei nicht existiert oder auf das Original zeigt. Durch die abweichende App-Kennung kann ein Start über das Skript auch ohne Variable nicht auf die Originaldatenbank zurückfallen.

**Nachweis am tatsächlichen Startverhalten:** Der einzige automatische Schreibvorgang beim Start ist die Übernahme von „Frei“-Wünschen. Im aktuellen Bestand gibt es keinen solchen Wunsch. Deshalb wurde in einer Wegwerfkopie ein Test-Wunsch für 2030 angelegt:

| Lauf | Ergebnis |
|---|---|
| Entwicklungs-App mit Variable auf die Wegwerfkopie | App legte den „Frei“-Dienst **in der Kopie** an |
| Vollständige Kette: Benutzervariable → Startskript → App | ebenso, mit zweitem Test-Wunsch |
| Originaldatenbank | unverändert |
| Datenbank unter der Entwicklungs-Kennung | keine angelegt |

Die Wegwerfkopie wurde gelöscht. Die endgültige Entwicklungsdatenbank wurde danach frisch vom Original kopiert und enthält keine Testeinträge. Ein erster Skripttest scheiterte am `npm`-Wrapper unter PowerShell; das Skript ruft jetzt `npm.cmd` auf.

Keine Migration, keine Schemaänderung.

**Weitere Spuren auf diesem Rechner:** die Benutzervariable, der Ordner `Dienstplan-Dev`, Browserdaten unter der Entwicklungs-Kennung und ein Entwicklungsbuild in `src-tauri\target\debug`. Eine Update-Suche führt die App im Entwicklungsmodus laut Code nicht aus.

## 6. Originaldatenbank unverändert

`%APPDATA%\de.dienstplan.app\dienstplan.db`

| Zeitpunkt | SHA-256 (Anfang) | Letzte Änderung |
|---|---|---|
| vor der Sicherung | `3488f3d8d01abdfb…` | 02.12.2026 04:44:45 |
| nach der Sicherung | `3488f3d8d01abdfb…` | – |
| vor Einrichtung der Entwicklungsdatenbank | `3488f3d8d01abdfb…` | 02.12.2026 04:44:45 |
| nach beiden Startnachweisen | `3488f3d8d01abdfb…` | 02.12.2026 04:44:45 |
| nach allen Arbeiten | `3488f3d8d01abdfb…` | – |

Vollständiger Wert: `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c`

## 7. Bearbeitungsnachweis K1–K11

Nur Dokumentation geändert (9 Dateien unter `docs\`, dazu dieser Bericht). Keine Entscheidung F1–F18 oder B1–B16 wurde getroffen. K1–K11 bezeichnen hier die Korrekturen der Abschlussprüfung, nicht die gleich benannten Befunde im Gleichzeitigkeitskonzept.

| Nr. | Korrektur | Wo eingearbeitet | Noch offen |
|---|---|---|---|
| K1 | Widerspruch beim Automatik-Ausschluss beseitigt: DV „–“ in Tabelle und Befehlszuordnung; eigene Befugnis `employee.autoexclude` | [Matrix](architecture/role-permission-matrix.md) 3, 9 | B2 |
| K2 | Matrix neu gefasst; Ergänzungen und Einschränkungen mit „NEU – ENTSCHEIDUNG ERFORDERLICH“ | [Matrix](architecture/role-permission-matrix.md) 2–10; [Bericht](phase-1-architecture-report.md) 4 | B1–B16, F1–F9 |
| K3 | **Entschieden:** „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Der frühere Vorschlag (Überschneidung mit dem Ladefenster) ist ersetzt. | [Prüfsummen](architecture/checksum-design.md) 4.1, 4.1.1, 4.1.2; [Datenmodell](architecture/database-schema.md) 5; [Migration](architecture/migration-strategy.md) Schritt 4; Fahrplan, Architekturbericht, Abschlussprüfung | Detailfragen K3-D1 bis D6; Referenztests |
| K4 | Tatsächlicher Stand der Trennung, im Code nachgeprüft | [Zielarchitektur](architecture/target-architecture.md) 2; [Fahrplan](architecture/implementation-roadmap.md) Phase 2; [Bericht](phase-1-architecture-report.md) 1, 2 | – |
| K5 | Abhängigkeiten der Phasen berichtigt | [Fahrplan](architecture/implementation-roadmap.md); [Bericht](phase-1-architecture-report.md) 9, 11 | – |
| K6 | Grenzen der Netztrennung, drei Möglichkeiten | [Zielarchitektur](architecture/target-architecture.md) 5; [Sicherheit](architecture/security-concept.md) 8 | F11, Bestandsaufnahme |
| K7 | Grenzen bei gemeinsamer Datenbankinstanz | [Datenmodell](architecture/database-schema.md) 11; [Zielarchitektur](architecture/target-architecture.md) 5; [Sicherheit](architecture/security-concept.md) 8 | F11 |
| K8 | Zertifikate und Client-IP | [Sicherheit](architecture/security-concept.md) 8.1 | F10, DNS-Anbieter |
| K9 | Entscheidungen in eigener Sache; historische Pläne | [Matrix](architecture/role-permission-matrix.md) 6, 8; [Sicherheit](architecture/security-concept.md) 4 | B11, B12 |
| K10 | `bosch.bz` ausschließlich Dienstplan; CSRF- und HSTS-Begründung angepasst | [Sicherheit](architecture/security-concept.md) 5; [Zielarchitektur](architecture/target-architecture.md) 5 | – |
| K11 | Datenmodell als unvollständig gekennzeichnet; vollständiges SQL vor Phase 3. **Das SQL selbst wurde nicht erstellt** | [Datenmodell](architecture/database-schema.md) Kopf; [Fahrplan](architecture/implementation-roadmap.md) Phase 3 | SQL-Entwurf |

Zusätzlich, damit kein neuer Widerspruch entsteht: ein Nachtrag im Kopf der Abschlussprüfung, die überholte Risikozeile im Architekturbericht und der Hinweis zu `DIENSTPLAN_DB_PATH` im Fahrplan.

Die Referenztests (unverändert) bestehen weiterhin: 12 von 12.

## 8. Offene und nicht durchführbare Punkte

| Nr. | Punkt | Bedeutung und Empfehlung |
|---|---|---|
| **O1** | **Schutz der Originaldatenbank ist nicht absolut.** `DIENSTPLAN_DB_PATH` wirkt nur in Entwicklungsbuilds ([database.rs](../src-tauri/src/database.rs), Zeile 67). Release-Builds, auch `src-tauri\target\release\dienstplan.exe`, öffnen **immer** das Original. | Ihre Forderung „niemals“ ist ohne Codeänderung oder Sperren des Originals nicht erfüllbar; beides habe ich nicht getan. Zum Entwickeln ausschließlich das Startskript verwenden. |
| O1a | Bereits geöffnete Terminals und VS Code kennen die neue Variable noch nicht. Ein direktes `npm run tauri dev` dort träfe das Original. | VS Code neu starten. |
| O2 | K1–K11 und der Bericht wurden im zweiten Durchlauf committet, gepusht und gesichert. Der danach ergänzte Nachtrag ist Gegenstand des dritten Durchlaufs. | Siehe Abschnitte 10 und 11. |
| O3 | Der Arbeitsordner steht auf `backup/phase1-approved`. `main` enthält die Update-Funktion **nicht**. | Beim Wechsel nach `main` verschwinden diese Dateien aus dem Arbeitsordner (bleiben im Branch erhalten). Nichts zusammengeführt. |
| O4 | Die Sicherung steht im selben Rechner. | Schützt nicht gegen Diebstahl, Brand oder Schadsoftware. Datei zusätzlich außer Haus aufbewahren; sie ist verschlüsselt. |
| O5 | Entwicklungsdatenbank und `backups\phase-0` auf C: sind **unverschlüsselt** und enthalten Personendaten. | Datenträgerverschlüsselung prüfen; alte Kopien nach Ihrer Entscheidung löschen. |
| O6 | Im Entwicklungsmodus meldet die Übernahme der Freiwünsche einen `UNIQUE`-Fehler, vermutlich weil sie zweimal parallel läuft. | Bestehendes Verhalten, nicht geändert; passt zu den dokumentierten Wettläufen. |
| O7 | CI ist für diesen Branch nicht gelaufen (läuft nur für `main` und Pull Requests). | In Phase 2 klären. |
| O8 | K3 ist entschieden, aber nicht umgesetzt: Referenzmodell und Referenztests berücksichtigen jede Zuordnung. | Detailfragen K3-D1 bis D6 vor Phase 3 klären. |
| O9 | F1–F18 und B1–B16 sind unentschieden. | Siehe [Abschlussprüfung](phase-1-final-review.md) 6.2. |

## 9. Bestätigung (erster Durchlauf)

Phase 2 wurde **nicht** begonnen, auch nicht teilweise. Es gab keine Änderung am Quellcode, an der Planungslogik, an Datenbankstruktur oder Update-Konfiguration, keine Migration, keine Installation, keine Serververbindung, keine Änderung an Docker, DNS, Caddy oder RoadPilot, keine Änderung an `main`, keinen Merge, keinen Tag, kein Release und keine Veröffentlichung.

**Ich habe angehalten und warte auf Ihre nächste ausdrückliche Freigabe.**

## 10. Zweiter Durchlauf (05.12.2026)

Die Abschnitte 1–9 beschreiben den ersten Durchlauf. Danach haben Sie die Entscheidung zu K3 klargestellt und den zweiten Commit, den Push und eine neue Sicherung freigegeben.

**K3, verbindlich:** „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“ Nur dokumentiert, nicht implementiert.

**Prüfung vor dem zweiten Commit:** 10 Dateien, ausschließlich Markdown unter `docs`; 67 relative Links gültig; Mustersuche nach Schlüsseln, Tokens, Passwörtern, Verbindungszeichenfolgen und privaten E-Mail-Adressen ohne Treffer (kein spezialisiertes Prüfwerkzeug). Die Referenztests wurden in diesem Durchlauf nicht erneut ausgeführt.

### 10.1 Zweiter Commit und Push

| Prüfung | Ergebnis |
|---|---|
| Commit | `b0984572a794f18d32d7176346afc462efa4d5d3` (10 Dateien, nur Dokumentation) |
| Push | ausschließlich `backup/phase1-approved`, Fast-Forward `9b1712e..b098457` |
| Lokaler und entfernter Branch | identisch |
| `main` lokal und remote | unverändert `8431873` |
| Repository | `PRIVATE` |
| Pull Requests, Releases, Workflow-Läufe des Branches | keine |

Die Git-Identität wurde wie im ersten Durchlauf nur für diesen Befehl übergeben.

Auf GitHub liegt außerdem der ältere Branch `wip/phase3-generator` (`e9895a3`, 26.11.2026). Er wurde nicht verändert.

### 10.2 Neue verschlüsselte Sicherung

| Datei in `D:\Dienstplan-Backups\` | Größe | SHA-256 |
|---|---:|---|
| `dienstplan-vollsicherung-20261205-033141.tar.gz.gpg` | 7.546.224 Byte | `8de65e3cec3065293e2aca21254a85d09c4a703c0fb6b4bcdd3880751c295bfe` |

Dazu die Prüfsummendatei mit der Endung `.sha256`. Die erste Sicherung wurde nicht überschrieben; ihre Prüfsumme stimmt weiterhin.

**Verfahren:** wie in Abschnitt 4. Der Dateikopf wurde nachgeprüft: symmetrisch, AES-256, Schlüsselableitung mit SHA-512. Die Passphrase wurde im GnuPG-Fenster eingegeben und weder gespeichert noch ausgegeben.

| Prüfung an der neuen Sicherung | Ergebnis |
|---|---|
| Prüfsumme der verschlüsselten Datei | OK |
| Entschlüsseln und Entpacken in einen temporären Ordner | erfolgreich |
| Dateien laut Verzeichnis, Prüfsummenvergleich | 446 von 446 identisch (445 Projektdateien und die Datenbank) |
| Unabhängige Zählung im Projektordner nach der Sicherung | 445 Dateien plus Datenbank = 446 |
| Datenbank `integrity_check` / Fremdschlüssel / Version | `ok` / 0 Fehler / 7 |
| Datenbank-Prüfsumme in der Sicherung | gleich dem Original |
| `git fsck`, HEAD in der Sicherung | in Ordnung, `b098457` |
| Temporäre Ordner und GnuPG-Prozesse danach | keine gefunden |

Der Vergleich läuft gegen das beim Sichern erstellte Prüfsummenverzeichnis. Nicht getestet: Wiederherstellung auf einem anderen Rechner und Zurückspielen in die laufende Anwendung.

### 10.3 Originaldatenbank

Unverändert vor dem Commit, während und nach der Sicherung: SHA-256 `3488f3d8d01abdfb24607752a35b1443dcd15c7946902285cea7587a00f4255c`, 1.261.568 Byte, letzte Änderung 02.12.2026 04:44:45.

### 10.4 Offen

- Die Abschnitte 10.1–10.4 entstanden **nach** dem zweiten Commit `b098457` und nach der zweiten Sicherung. In beiden sind sie nicht enthalten. Sie sollen im dritten Durchlauf (Abschnitt 11) committet, gepusht und gesichert werden.
- Detailfragen K3-D1 bis D6 ([Prüfsummen](architecture/checksum-design.md) 4.1.2).
- Entscheidungen F1–F18 und B1–B16.
- Die Punkte O1 und O3–O9 aus Abschnitt 8 gelten weiter.

Es gab keine Änderung an Code, Prüfsummenimplementierung, Datenbankschema, Server, Docker, Caddy, DNS oder RoadPilot, keinen Merge, keinen Pull Request, keinen Tag und kein Release. **Phase 2 ist gesperrt und wurde nicht begonnen.**

## 11. Dritter Durchlauf (05.12.2026)

**Stand dieses Abschnitts: vor dem dritten Commit.** Er beschreibt den freigegebenen Ablauf und die Vorprüfung, **keine** Ergebnisse von Commit, Push oder Sicherung.

**Freigabe (Variante A):** Dritter Commit ausschließlich mit diesem Bericht, Push ausschließlich nach `backup/phase1-approved`, dritte verschlüsselte Sicherung mit vollständiger Prüfung. Die Ergebnisse stehen in einem getrennten Protokoll, weil ein Bericht weder die ID seines eigenen Commits noch das Ergebnis einer späteren Sicherung enthalten kann.

### 11.1 Vorprüfung

| Prüfung | Ergebnis |
|---|---|
| Branch, HEAD und Remote-Branch | `backup/phase1-approved`, beide `b0984572a794f18d32d7176346afc462efa4d5d3` |
| `main` lokal und remote | `8431873` |
| Lokale Änderungen | nur dieser Bericht; keine unbekannten Dateien |
| Originaldatenbank | SHA-256 `3488f3d8d01abdfb…`, unverändert |
| Vorhandene Sicherungen | beide Prüfsummen OK |

### 11.2 Geplante Schritte

1. Commit und Push.
2. Neue AES-256-Sicherung unter `D:\Dienstplan-Backups\`; vorhandene Sicherungen bleiben erhalten. Die Passphrase geben nur Sie ein.
3. Prüfung durch Entschlüsseln, Dateivergleich, Datenbank- und Git-Prüfung sowie Abgleich dieses Berichts zwischen Arbeitsordner, Commit und Sicherung.

### 11.3 Wo die Ergebnisse stehen

In `D:\Dienstplan-Backups\protokoll-<Zeitstempel>.txt`, mit dem Zeitstempel der zugehörigen Sicherung. Das Protokoll liegt weder in Git noch in der verschlüsselten Sicherung und enthält keine Geheimnisse. **Fehlt es, gilt der dritte Durchlauf nicht als nachgewiesen.** Dieser Bericht wird nach dem Commit nicht mehr geändert.

Unverändert offen: D1–D6 zu K3, F1–F18, B1–B16. **Phase 2 ist gesperrt.**
