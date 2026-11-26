# Sicherheitsarchitektur – Phase 7 / Schritt 6

**Status: Architektur mit verbindlichen Entscheidungen D1 bis D9 und der Entscheidungsrunde 2 (Abschnitt 14.3), mit nachgewiesenem SQLCipher-Machbarkeitstest (Abschnitt 16). Im Dienstplan-Projekt ist nichts implementiert; die Implementierung ist nicht freigegeben.** Dieses Dokument ist das Ergebnis der
technischen Vorprüfung auf Stand `fc9e4ae`. Es ändert keinen Quellcode, keine Abhängigkeit und keine
Datenbank. Jede Aussage ist gekennzeichnet:

- **[V]** verifiziert: am Code, an den Dateien oder an den lokal vorhandenen Crate-Quellen geprüft.
- **[P]** geplant: begründeter Entwurf, noch nicht gebaut oder getestet.
- **[O]** offen: braucht eine Entscheidung oder einen Machbarkeitstest, bevor gebaut wird.

Gliederung: 1 Ausgangslage · 2 Schutzziele und Grenzen · 3 SQLite-Verschlüsselung · 4 Schlüsselmodell ·
5 Wiederherstellungsschlüssel · 6 Benutzer, Rollen, Sitzungen · 7 Rechtematrix aller Commands ·
8 Freigabehistorie · 9 Migration · 10 Backup und Wiederherstellung · 11 Angriffe und Gegenmaßnahmen ·
12 Tests · 13 Risiken und Hindernisse · 14 Entscheidungen und offene Punkte · 15 Umsetzungsreihenfolge ·
16 Ergebnisse des SQLCipher-Machbarkeitstests.

---

## 1. Ausgangslage (verifizierte Fakten)

| Thema | Befund |
| --- | --- |
| Stack [V] | Tauri 2, Rust (rustc/cargo 1.100.0), `rusqlite 0.37` mit Feature `bundled`, `libsqlite3-sys 0.35.0`. Weitere Krypto-relevante Abhängigkeiten: nur `sha2` und `rand` (ohne OS-Zufall-Feature). Keine Argon2-, AEAD-, DPAPI- oder Zeroize-Bibliothek. |
| Datenbank [V] | `%APPDATA%\de.dienstplan.app\dienstplan.db`, 737 280 Byte, Klartext (Kopf `SQLite format 3`), `journal_mode = delete` (also **kein** WAL/SHM), `user_version = 4`, 16 Tabellen. Mitarbeiter 16, Dienste 38, Freigaben 0. |
| **Baseline der echten Datenbank** [V] | Datei `%APPDATA%\de.dienstplan.app\dienstplan.db`, 737 280 Byte, zuletzt geändert 25.11.2026 03:32:12 (+01:00). **SHA-256: `fe73d5c74b1bf6dad5d23d75b202d7d5832918d4bc0441adf00495fbdc33eec1`**, MD5: `1b27b66544274308b68e0ce6b6b8a77b`. Maßgeblich ist der **SHA-256**. |
| Zuordnung des Präfixes `1b27b665…` [V] | Das bisher genannte Präfix `1b27b665…` ist der **Anfang des MD5-Hashes** dieser Datei (der SHA-256 beginnt mit `fe73d5c7…`). In der Entscheidungsrunde 2 wurde es „SHA-256-Präfix“ genannt; das war eine Falschbezeichnung. Beide Werte wurden durch reine Dateiberechnung (kein SQLite-Zugriff) am selben Stand ermittelt und gehören zur selben Datei. Mit „Baseline“ ist ab hier der SHA-256 gemeint. |
| Herkunft der Änderung um 03:32 [V/Angabe] | Nach Ihrer Bestätigung entstand die Änderung durch die reguläre Nutzung der App, nicht durch den SQLCipher-Machbarkeitstest. Größe und Änderungszeitpunkt der Datei sind seit der letzten Prüfung unverändert (737 280 Byte, 03:32:12). |
| Backups in `backups\` [V] | Drei Klartext-Dateien, **nur dateibasiert** gehasht (Erstmessung, siehe unten). Alle Werte: SHA-256 / MD5 / Größe / Änderungszeitpunkt. |
| Backup `dienstplan-v0-20261123-015510.db` | SHA-256 `d1a5920dd9a1cb269a28641f17cbc1664b0c84c2e102078bef829752ea14979b` · MD5 `896f95b278a21cfee8aa69c982b6b005` · 53 248 Byte · 23.11.2026 01:55:10 |
| Backup `dienstplan-v1-20261123-034441.db` | SHA-256 `a3700b20f566a975187312361e7c01d32a984591743f483d9a24c679cf99d07c` · MD5 `a4de1adda73cfd07e60732b7a3807689` · 90 112 Byte · 23.11.2026 03:44:41 |
| Backup `dienstplan-v2-20261125-015252.db` | SHA-256 `48142bc3c43a34c6a427caab2b9c765441eb3834b9ee98b6bbae1a26f463e245` · MD5 `2e7510098a1a8c8ff1d88a1292754e27` · 327 680 Byte · 25.11.2026 01:52:52 |
| Grenzen der Aussage über die Backups | Die Hashes der Backups wurden **erstmals** berechnet. Für sie liegt kein früherer Hash vor, ein Hashvergleich mit einem früheren Stand ist daher **nicht möglich**. Belegt ist nur, dass Größe und Änderungszeitpunkt mit den zuvor gelisteten Werten übereinstimmen. Frühere Prüfsummen der Datenbank sind kein Teil dieser Baseline und werden hier nicht aufgeführt. |
| Verbindungsaufbau [V] | `Connection::open` kommt in Produktivcode nur zweimal vor: `initialize_database` (`database.rs:59`) und `open_connection` (`database.rs:117`). **44** Aufrufstellen laufen durch `open_connection`. Jeder Command öffnet eine eigene Verbindung. Es gibt kein Tauri-`State`/`manage` und keinen Verbindungspool. |
| Commands [V] | 53 `#[tauri::command]` (davon `greet`, ein Überbleibsel der Vorlage). Keiner prüft eine Identität oder Rolle. |
| Freigabe heute [V] | `approve_*_release_command` und `withdraw_release_command` nehmen `approver` bzw. den Namen als **vom Frontend gelieferten Text** (`release.rs` `clean_actor`). Das ist Selbstauskunft, kein Nachweis. `ReleasePanel.tsx` merkt sich den Namen in `localStorage`. |
| Freigabehistorie [V] | `schedule_releases`/`_items`/`_events` mit Triggern: kein Löschen, `UPDATE` nur für den Übergang `freigegeben → zurückgezogen` (Trigger `trg_releases_only_withdraw` prüft `approved_by` u. a.). |
| Backups heute [V] | `migrations::backup_database` legt vor einer Migration mit `VACUUM INTO` eine **unverschlüsselte** Kopie in `backups\` an. Dort liegen aktuell drei Klartext-Dateien mit echten Daten (`dienstplan-v0…`, `-v1…`, `-v2…`). Es gibt keinen Wiederherstellungs-Command und keine Oberfläche dafür. |
| Logging [V] | Es gibt kein Logging (`println!`/`log` kommt im Produktivcode nicht vor). Das erleichtert „keine Schlüssel in Logs“, muss aber so bleiben. |
| Tauri-Konfiguration [V] | `csp: null` (keine Content-Security-Policy). `capabilities/default.json`: `core:default`, `opener:default`. Release-Profil: `panic = "abort"`, `strip`, `lto`. Der Test-Override `DIENSTPLAN_DB_PATH` gilt nur bei `debug_assertions`, im Release ist er wirkungslos. |
| Windows-Toolchain [V] | Visual Studio 2022 Community vorhanden. **Nicht** vorhanden: Strawberry Perl, NASM, OpenSSL-Installation, `OPENSSL_DIR`, `VCPKG_ROOT`. Es gibt nur das Perl von Git for Windows (Cygwin-Build `x86_64-cygwin`), kein natives Windows-Perl. |
| SQLCipher in rusqlite [V] | `rusqlite 0.37` bietet `bundled-sqlcipher` und `bundled-sqlcipher-vendored-openssl`. `libsqlite3-sys 0.35.0` (`build.rs`): ohne `OPENSSL_DIR` bricht der Build unter Windows mit `bundled-sqlcipher` mit einer Fehlermeldung ab; nur `…-vendored-openssl` baut OpenSSL selbst (über `openssl-sys/vendored`). |
| SQLCipher-Build [V] | Inzwischen nachgewiesen: SQLCipher 4.6.1 baut unter Windows mit vorgebautem OpenSSL 3.6.5 aus vcpkg, auch im Tauri-Release-Build (Abschnitt 16). Offen bleibt die VC++-Laufzeit der EXE (O1). |

---

## 2. Schutzziele und ausdrückliche Grenzen

**Geschützt werden soll** [P]:

1. Die Datenbankdatei, ihre Backups und Exporte sind ohne Schlüssel unlesbar (Diebstahl der Datei, Backup auf USB-Stick, Cloud-Sync des Profilordners).
2. Fachliche Aktionen sind nur mit gültiger Anmeldung und passender Rolle möglich, **serverseitig im Rust-Backend**.
3. Freigaben sind einer echten angemeldeten Person zugeordnet und nachträglich nicht fälschbar.
4. Bei vergessenem Objektleiter-Passwort bleibt die Datenbank mit dem Wiederherstellungsschlüssel erreichbar, auch auf einem anderen PC.

**Nicht geschützt werden kann** (muss so dokumentiert und im Handbuch erklärt werden):

- Wer lokal Administrator ist oder als **derselbe Windows-Benutzer** angemeldet ist, kann das **Passwort** per Tastaturmitschnitt oder Speicherzugriff erlangen und im laufenden, entsperrten Programm auf alle Daten zugreifen. Die DPAPI-Schicht (Abschnitt 4.3) erschwert nur den Offline-Angriff auf eine gestohlene `keystore`-Datei. Nach D1 gibt es **keinen** Zugang ohne Passwort, aber auch keinen Schutz gegen Schadsoftware im selben Profil.
- Auf einem **entsperrten, laufenden** Rechner liegt der Schlüssel im Arbeitsspeicher. Speicherabbilder, Swap-Datei und Ruhezustand können ihn enthalten.
- Keylogger, Schadsoftware mit Benutzerrechten und manipulierte Programmdateien.
- Verlust von Passwort **und** Wiederherstellungsschlüssel bedeutet Datenverlust. Es gibt bewusst keine Hintertür.
- Die lokale Anwendung kann nicht verhindern, dass jemand mit Dateizugriff die Datenbank **löscht** oder durch eine alte Kopie ersetzt (Rollback). Verschlüsselung schützt Vertraulichkeit und Integrität der Seiten, nicht die Verfügbarkeit.

---

## 3. SQLite-Verschlüsselung

### 3.1 Technologie [P]

**SQLCipher 4** über `rusqlite` Feature **`bundled-sqlcipher`** (mit vorgebautem, statischem OpenSSL aus vcpkg, siehe 16.2/16.3) statt `bundled`. Das ursprünglich erwogene Feature `bundled-sqlcipher-vendored-openssl` wird nicht verwendet. **Die Konfiguration des Machbarkeitstests wird nicht ungeprüft in den Hauptzweig übernommen** (Entscheidung 5, siehe 14.3). Begründung:

- Etabliert und gepflegt, auditiert, Standard für verschlüsselte SQLite-Dateien. Keine selbst gebaute Kryptografie.
- Verschlüsselt jede Datenbankseite (Tabellen, Indizes, Freelist, Metadaten) mit AES-256-CBC, pro Seite eigener IV und HMAC-SHA512 zur Manipulationserkennung. Die Standard-KDF (PBKDF2-HMAC-SHA512, 256 000 Iterationen) entfällt, weil wir einen **rohen 256-Bit-Schlüssel** übergeben (`PRAGMA key = "x'<64 Hex>'"`). Der Schlüssel entsteht schon aus einer starken KDF bzw. dem Zufallsgenerator, eine zweite KDF wäre nur Rechenzeit.
- Der rusqlite-Treiber bleibt, die API (`Connection`, Transaktionen, `BEGIN IMMEDIATE`, Trigger, `PRAGMA`) bleibt gleich. Der Eingriff ist im Wesentlichen **ein Feature-Wechsel in `Cargo.toml` plus `PRAGMA key` nach jedem `Connection::open`**. Dank der zentralen Funktion `open_connection` ist die Zahl der Änderungsstellen klein. Das ist ein Argument für SQLCipher gegenüber einem Treiberwechsel.

### 3.2 Alternativen [O]

| Option | Bewertung |
| --- | --- |
| SQLCipher + vendored OpenSSL | Nicht gebaut. Würde ein natives Perl (und laut Dokumentation NASM) erfordern. Wurde nicht benötigt, siehe nächste Zeile. |
| **SQLCipher + vorgebautes statisches OpenSSL über vcpkg (getestet, empfohlen)** | **Nachgewiesen** (Abschnitt 16): `rusqlite` Feature `bundled-sqlcipher`, `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`, Zusatzbibliotheken `crypt32` u. a. im `build.rs`. Debug-, Release- und Tauri-Release-Build erfolgreich. |
| SQLite3 Multiple Ciphers | Gleichwertig etabliert, aber nicht in `rusqlite` integriert. Treiberwechsel mit höherem Aufwand und Risiko. Nur als Rückfall, falls beide SQLCipher-Wege scheitern. |
| Dateiverschlüsselung der ganzen `.db` (Entschlüsseln beim Start in eine Temp-Datei) | **Abgelehnt**: erzeugt Klartext auf der Platte, widerspricht der Vorgabe. |
| Eigene Feld-/Seitenverschlüsselung | **Abgelehnt** (keine eigene Kryptografie, unvollständiger Schutz). |

### 3.3 Hilfsdateien (WAL, SHM, Journal, Temp) [V im Spike, in der App noch zu testen]

- Die Datenbank läuft heute im Modus `delete` (Rollback-Journal, **kein** WAL/SHM) [V]. Das bleibt so. SQLCipher verschlüsselt auch die Journal-Seiten, und bei einer Nutzung von WAL würde es WAL-Seiten ebenfalls verschlüsseln. Das ist die dokumentierte Eigenschaft von SQLCipher. **Beweis liefert erst der Test**: nach Schreibvorgängen und einem erzwungenen Abbruch die Dateien `*-journal` (und ggf. `-wal`/`-shm`) byteweise auf bekannte Klartexte (Mitarbeiternamen, Tabellennamen, `SQLite format 3`) prüfen.
- Temporäre Auslagerungen von SQLite (Sortierungen, Indizes) werden von SQLCipher verschlüsselt. Zusätzlich `PRAGMA temp_store = MEMORY` setzen, damit keine temporären Dateien entstehen. Auch das wird getestet (Verzeichnis vor und nach Abfragen vergleichen).
- Speicherschutz [V]: `cipher_memory_security` meldet im getesteten Build **0 (aus)**. Ob ein Einschalten sinnvoll und kostengünstig ist, ist nicht gemessen (O-Liste 16.8). Schlüssel im eigenen Speicher werden zusätzlich per `zeroize` gelöscht.

### 3.4 Release-Build [V im Spike und in der Projektkopie, Installer offen]

Nachgewiesen (16.4, 16.7): Release-Build mit LTO, `codegen-units = 1`, `strip`, statische Bindung von OpenSSL, keine OpenSSL-DLL. **Noch zu prüfen** (O1, O6, O7): Installer (MSI/NSIS) mit mitgeliefertem VC++-Redistributable, Start und Öffnen einer verschlüsselten Datenbank auf einem **sauberen** System, reproduzierbarer Build. Der Release-Build der Projektkopie dauerte 8 min 2 s (vorher 5–7 Minuten).

---

## 4. Schlüsselmodell

### 4.1 Schlüssel (nach Entscheidung D1, Variante B)

| Name | Beschreibung |
| --- | --- |
| **DEK** (Database Encryption Key) | 256 Bit, einmalig bei der Ersteinrichtung aus dem Betriebssystem-Zufallsgenerator (`getrandom`/`OsRng`). Verschlüsselt die Datenbank (`PRAGMA key`). Wird **nie** im Klartext gespeichert. Es gibt keine Ableitung aus Passwörtern: Passwortwechsel ändern die DEK nicht. |
| **KEK_pw(Benutzer)** | Je Benutzerkonto ein eigener Schlüssel aus dem **eigenen** Passwort: `Argon2id(Passwort, Salt_Benutzer)`. Das Passwort entsperrt damit kryptografisch die DEK (D1). |
| **KEK_rec** | Schlüssel aus dem Wiederherstellungsschlüssel (256 Bit Zufall): `HKDF-SHA256`. Argon2 ist nicht nötig, der Eingang hat bereits volle Entropie. |
| **DPAPI-Schicht** | Ergänzende Windows-Bindung der Passworthüllen (siehe 4.3). Sie ersetzt **nie** die Passworteingabe. |

### 4.2 Schlüsselhüllen (Envelopes) [P]

Die DEK liegt in mehreren **Hüllen**: je eine AEAD-Verschlüsselung (AES-256-GCM oder XChaCha20-Poly1305, beides RustCrypto) der DEK mit einem anderen KEK. Die Hüllen müssen **vor** dem Öffnen der Datenbank lesbar sein und liegen deshalb **nicht in der Datenbank**, sondern in einer kleinen Datei `dienstplan.keystore` neben der Datenbank (JSON mit Versionsnummer):

```
keystore.json  { version, db_file, recovery_key_id: <Fingerabdruck>, created, rotated,
  users: [ { user_id, username, role,
             kdf: {argon2id: m,t,p,salt},
             envelope: DPAPI( AEAD(DEK; KEK_pw) )    // Windows: DPAPI-Schicht; sonst nur AEAD
           }, ... ],                                  // höchstens zwei Einträge
  recovery: { salt, nonce, ciphertext, tag }          // unabhängig von Passwörtern, ohne DPAPI
}
```

Eigenschaften:

- **Passwortprüfung = Entschlüsselung.** Es gibt keinen separaten, umgehbaren Prüfwert: Nur wer das richtige Passwort kennt, erhält die DEK, und nur mit der DEK öffnet sich die Datenbank (D1). Vor der Anmeldung wird die Datenbank nicht geöffnet. Die Benutzerliste der Anmeldeseite stammt aus dem Keystore (Benutzername und Rolle sind dort nicht geheim). Rolle, Aktivstatus, Zeitstempel und Historie stehen zusätzlich in der verschlüsselten Datenbank.
- Eine Hülle entschlüsselt nur mit ihrem eigenen KEK. Wer eine Hülle ändert (Passwortwechsel, Rotation), schreibt `keystore` atomar neu (temporäre Datei → `fsync` → Umbenennen). Dadurch ist der alte Passwortzugang sofort ungültig (Test 23).
- **Deaktivieren eines Kontos entfernt dessen Hülle.** Das Konto kann die Datenbank dann auch kryptografisch nicht mehr öffnen, die Datenbankzeile bleibt für die Historie bestehen.
- **Passwort-Reset des Dienstplanverantwortlichen:** Der angemeldete Objektleiter hält die DEK im Speicher und erzeugt eine neue Hülle aus einem Einmalpasswort (Flag `must_change_password` in der Datenbank).
- Argon2id-Parameter [P]: Speicher 64 MiB, 3 Durchläufe, Parallelität 1, Salt 16 Byte, 32 Byte Ausgabe. Sie stehen **pro Hülle** in der Datei, damit sie später erhöht werden können. Vor der Festlegung ist die Laufzeit auf der Zielhardware zu messen (Ziel: rund 0,5 bis 1 s je Anmeldung).
- Schlüsselmaterial im Speicher: eigener Typ `Secret` mit `zeroize` beim Verwerfen, ohne `Debug`-Ausgabe der Werte, ohne `Serialize`, ohne `Clone`. Nach Abmeldung oder Inaktivitätsablauf (D9) wird die DEK aus dem Speicher gelöscht; die nächste Anmeldung braucht wieder das Passwort.
- **Fehlversuchszähler** können nicht in der Datenbank liegen (sie ist vor der Anmeldung zu). Sie stehen im Keystore bzw. im Arbeitsspeicher. Wer die Datei austauscht, setzt sie zurück. Die eigentliche Bremse gegen Raten ist deshalb die Rechenkosten von Argon2id plus ein starkes Passwort, nicht die Verzögerung (siehe Abschnitt 11).

### 4.3 DPAPI als ergänzende Schicht [P/O]

- **Rolle nach D1:** DPAPI **ergänzt**, sie ersetzt nie die Passwortprüfung. Jede Passworthülle wird zusätzlich mit DPAPI umhüllt. Zum Öffnen braucht man dann **beides**: das Windows-Benutzerprofil, in dem eingerichtet wurde, **und** das Passwort. Die Wiederherstellungshülle bekommt **keine** DPAPI-Schicht, damit sie auf anderen PCs funktioniert.
- **Nutzen:** Eine gestohlene `keystore`-Datei lässt sich nicht offline per Passwortraten angreifen, solange der Angreifer das Windows-Profil nicht hat. Das ist eine zusätzliche Hürde, kein Ersatz für ein starkes Passwort.
- **Bedienung:** Es gibt keinen Start ohne Passwort. Der Benutzer gibt beim Programmstart nur sein Passwort ein, den Datenbankschlüssel nie.
- **Variante**: `CryptProtectData` im **Benutzerkontext** (nicht `CRYPTPROTECT_LOCAL_MACHINE`). Mit `CRYPTPROTECT_UI_FORBIDDEN` und einer anwendungsspezifischen Zusatzentropie (kein Geheimnis, trennt nur Anwendungen voneinander).
- **Anderer PC oder neues Profil:** Die DPAPI-Schicht ist dort nicht entschlüsselbar, die Passworthüllen sind dann unbrauchbar. Es gilt der Weg über den Wiederherstellungsschlüssel (5.3). Danach legt der Objektleiter ein neues Passwort fest (neue Hülle mit DPAPI-Schicht des neuen Profils) und setzt das Passwort des Dienstplanverantwortlichen neu.
- **Umsetzung**: Aufruf über `windows-sys` (Feature `Win32_Security_Cryptography`, die Crate liegt bereits transitiv im Lockfile, wäre aber eine neue **direkte** Abhängigkeit). Eine kleine, gekapselte `unsafe`-Funktion mit Test.
- **Plattformen** [P]: Unter Nicht-Windows gibt es zunächst **keine** DPAPI-Schicht. Die Passworthülle ist dort nur Argon2id + AEAD (kein unsicherer Ersatz, keine Datei mit Klartextschlüssel). Das wird als Einschränkung dokumentiert. macOS Keychain und Linux Secret Service sind spätere Erweiterungen.
- **Offen (O2):** Ob die DPAPI-Umhüllung bei einem Windows-Passwortreset durch einen Administrator oder bei Profilwechsel Hüllen unbrauchbar macht, ist dokumentiertes Verhalten und per Test mit einem simuliert beschädigten DPAPI-Blob abzusichern. Nicht an einem echten zweiten Windows-Profil geprüft.

### 4.4 Passwörter und Benutzer-Hashes [P]

- **Argon2id** mit individuellem Salt je Konto, Parameter wie oben. Nach D1 gibt es **keinen** in der Datenbank gespeicherten Passwort-Hash: Das Passwort wird nur zur Ableitung des Hüllenschlüssels (4.2) verwendet, die Prüfung ist das Entschlüsseln der Hülle (AEAD-Authentifizierung, zeitkonstant).
- Passwortregeln: **Mindestlänge 14 Zeichen** (Entscheidung O3), Obergrenze 128 (Schutz vor Rechenlast), kein leeres und kein reines Leerzeichen-Passwort, Bestätigungseingabe, Passwort ≠ Benutzername. Keine erzwungene Zusammensetzungsregel (NIST-Linie), dafür Prüfung gegen eine kleine fest eingebaute Liste häufiger Passwörter. Keine Standardpasswörter, keine Hintertür, kein fest codierter Zugang.
- **Keine Passwort- oder Schlüsselwerte werden protokolliert** (weder im Sicherheitsprotokoll noch in Logs, Fehlertexten oder Testausgaben). Dasselbe gilt für Wiederherstellungsschlüssel, Hüllen und DEK.
- Der Klartext verlässt den Aufruf nicht: Übergabe nur als Command-Argument, danach `zeroize`. Nirgends Speicherung, auch nicht in `localStorage` (der heutige `localStorage`-Eintrag des Freigabenamens entfällt).

---

## 5. Wiederherstellungsschlüssel

### 5.1 Erzeugung [P]

- Bei der Ersteinrichtung genau einmal: 256 Bit aus dem OS-Zufall. **Unabhängig** vom Passwort und von der DEK (die DEK entsteht getrennt).
- Darstellung für Menschen: Base32 ohne mehrdeutige Zeichen, in Vierergruppen, mit einer Prüfgruppe (Tippfehlererkennung, keine Sicherheitsfunktion). Größenordnung 52 Zeichen.
- Gespeichert wird **nur** die Hülle `recovery` (DEK, verschlüsselt mit KEK_rec) und ein Fingerabdruck (`SHA-256` des Schlüssels, gekürzt) als Kennung, damit die Oberfläche „Schlüssel Nr. x vom Datum y“ anzeigen kann. Der Schlüssel selbst steht nie in der Datenbank, nie in Logs, wird nie gesendet.

### 5.2 Anzeige bei der Einrichtung [P]

1. Anzeige **einmalig**, mit Erklärung („Ohne Passwort und ohne diesen Schlüssel sind die Daten verloren“).
2. Kopieren in die Zwischenablage (Hinweis: Die Zwischenablage ist nicht geschützt; Löschen nach 60 s als Bestmaßnahme).
3. Speichern in eine Datei: Datei im Klartext, mit deutlicher Risikowarnung im Dialog (Zielordner frei wählbar, nie im Datenordner der Anwendung vorbelegt). Eine zusätzlich passwortgeschützte Datei hat den Widerspruch, dass sie bei vergessenem Passwort nutzlos wäre. **D4 (entschieden):** Export nur auf ausdrückliche Aktion mit deutlicher Sicherheitswarnung, keine automatische ungeschützte Speicherung.
4. Bestätigung per Eingabe von drei zufällig abgefragten Gruppen des Schlüssels (nicht nur ein Häkchen). Erst danach wird die Einrichtung abgeschlossen. Die Schlüsselanzeige selbst bleibt nur im Arbeitsspeicher des Backends, das Frontend hält sie nur für die Dauer des Dialogs.

### 5.3 Wiederherstellung bei vergessenem Passwort [P]

1. Anmeldeseite → „Passwort vergessen (Objektleiter)“.
2. Eingabe des Wiederherstellungsschlüssels → HKDF → KEK_rec → Hülle `recovery` öffnen. Ein falscher Schlüssel scheitert an der AEAD-Authentifizierung (Test 20). Zusätzlich Verzögerung nach Fehlversuchen.
3. Mit der erhaltenen DEK wird die Datenbank geöffnet und geprüft.
4. Neues Objektleiter-Passwort festlegen: **neue** Passworthülle (Argon2id, mit DPAPI-Schicht des aktuellen Windows-Profils), alte Hülle wird überschrieben. Die DEK bleibt gleich. Das Passwort des Dienstplanverantwortlichen muss danach vom Objektleiter neu vergeben werden, wenn dessen Hülle auf diesem Profil nicht mehr entschlüsselbar ist.
5. Ereignis im Sicherheitsprotokoll (Abschnitt 6.5). Der Wiederherstellungsschlüssel bleibt gültig und wird **nicht unbemerkt** ausgetauscht; eine Rotation ist eine eigene, bestätigte Aktion (5.4).
6. Das funktioniert auch bei verlorenem Windows-Profil und auf einem anderen PC, sofern Datenbank, `keystore` (oder Backup-Container, siehe 10) und Schlüssel vorhanden sind. Die DPAPI-Schicht der alten Passworthüllen ist dort unbrauchbar und wird durch eine neue Passworthülle des neuen Profils ersetzt.

### 5.4 Rotation [P]

Nur durch den Objektleiter, mit erneuter Passworteingabe und Bestätigung. Ablauf: neuen Schlüssel erzeugen, anzeigen, Bestätigung wie oben, erst dann Hülle atomar tauschen und das Ereignis protokollieren. **D5 (entschieden):** Die normale Rotation tauscht **nur die Hülle** `recovery` aus. Ein reiner Hüllentausch ändert die DEK nicht: Wer den alten Wiederherstellungsschlüssel **und** eine alte `keystore`- oder Backup-Kopie besitzt, kann die DEK weiter entschlüsseln. Wer das ausschließen will, führt zusätzlich die gesonderte Sicherheitsoperation **Rekey** aus (`PRAGMA rekey`, im Test nachgewiesen, siehe 16.5): vorher eigenes verschlüsseltes Backup, danach vollständige Integritätsprüfung (siehe 14.1, Folge O4). Alte Backups behalten ihre alte DEK und brauchen den alten Wiederherstellungsschlüssel. Das muss die Oberfläche deutlich sagen.

---

## 6. Benutzer, Rollen, Sitzungen

### 6.1 Konten [P]

Neue Tabelle `users` (Migration v5, **in der verschlüsselten Datenbank**):

`id`, `username` (eindeutig, ohne Berücksichtigung der Groß-/Kleinschreibung), `role` (`objektleiter` | `dienstplanverantwortlicher`), `active`, `must_change_password`, `created_at`, `last_login_at`, `password_changed_at`. **Kein Passwort-Hash und keine Fehlversuchszähler in der Datenbank** (nach D1 prüft die Passworthülle im Keystore das Passwort, Zähler stehen im Keystore bzw. im Arbeitsspeicher, siehe 4.2).

- Genau zwei Rollen (CHECK-Constraint). **Je Rolle höchstens ein aktives Konto** (partieller Unique-Index auf `role WHERE active = 1`) und höchstens zwei aktive Konten insgesamt. Der Objektleiter kann nie deaktiviert oder in der Rolle geändert werden (Trigger). Konten werden **nie gelöscht**, nur deaktiviert (Trigger), damit die Historie auf sie verweisen kann.
- Ersteinrichtung legt den Objektleiter an; nur der Objektleiter legt den Dienstplanverantwortlichen an. **D6 (entschieden)**: Ein deaktiviertes Dienstplanverantwortlichen-Konto darf durch ein neues Konto ersetzt werden; die alte Zeile bleibt inaktiv für die Historie bestehen.
- Passwort-Reset des Dienstplanverantwortlichen durch den Objektleiter: Der Objektleiter vergibt ein Einmalpasswort, `must_change_password = 1`. Der Dienstplanverantwortliche kann nur das eigene Passwort ändern (mit altem Passwort).

### 6.2 Anmeldung [P]

- Neue Commands `auth_status`, `setup_first_run`, `login`, `logout`, `change_own_password`, `recover_with_key` sind **die einzigen** ohne Sitzung aufrufbaren.
- Fehlermeldungen sind einheitlich („Benutzername oder Passwort falsch“), ohne zu verraten, ob der Name existiert. Bei unbekanntem Namen läuft die Argon2id-Ableitung trotzdem gegen eine Dummy-Hülle (Zeitgleichheit).
- Schutz gegen Raten [P]: Verzögerung wächst pro Fehlversuch (1, 2, 4 … bis 5 Minuten Obergrenze), Zähler im Keystore (die Datenbank ist vor der Anmeldung verschlossen, siehe 4.2) und zusätzlich ein globaler Zähler im Arbeitsspeicher; wegen der Umgehbarkeit ist die Bremse in erster Linie Argon2id (O3). **Keine** endgültige Sperre des Objektleiters (sonst Selbstaussperrung). Der Ausweg ist der Wiederherstellungsschlüssel.

### 6.3 Sitzung [P]

- Das Backend hält genau **eine** Sitzung im Arbeitsspeicher (Tauri `State<Mutex<Session>>`): zufällige 256-Bit-ID aus dem OS-Zufall, Benutzer-ID, Rolle, Anmeldezeit, `last_activity`. Es gibt nur ein Fenster und einen Prozess.
- **D2 (entschieden)**: Der Frontend-Code erhält **kein** Token. Begründung: Jeder JavaScript-Code im Webview könnte `invoke` ohnehin aufrufen, ein Token im JS-Speicher würde keinen Schutz bringen, wohl aber ein zusätzliches Leck. Die Rolle wird bei **jedem** Command aus der Backend-Sitzung gelesen, nie aus Parametern. Das Frontend bekommt nur Benutzername und Rolle zur Anzeige.
- Inaktivitätszeit: Standard 15 Minuten, einstellbar (5 bis 120) nur durch den Objektleiter, gespeichert in `app_settings`. Jeder erfolgreiche Command verlängert, ein Hintergrundtimer im Backend beendet die Sitzung. Abmeldung, Zeitablauf und Programmende verwerfen die Sitzung; die DEK wird aus dem Speicher gelöscht (`zeroize`), bis zur nächsten Anmeldung. Neustart verlangt immer eine neue Anmeldung.
- Nach Sitzungsende liefern alle Commands „Bitte erneut anmelden.“; das Frontend zeigt die Anmeldeseite.

### 6.4 Einheitliche Prüfung [P]

Jeder Command beginnt mit `let who = auth::require(&state, Capability::X)?;`. Die Zuordnung steht in **einer** Tabelle (Abschnitt 7). Ein Test liest die Liste in `generate_handler![…]` aus `lib.rs` und bricht ab, wenn ein Command nicht in der Rechtematrix steht oder dort ein nicht registrierter Command steht. So kann ein neuer Command nicht ohne Rollenentscheidung entstehen. Zusätzlich je Command ein Negativtest mit der falschen Rolle und ohne Sitzung.

### 6.5 Sicherheitsprotokoll [P]

Neue, nur anhängende Tabelle `security_events` (Trigger gegen Update/Delete, wie bei der Freigabehistorie): Zeit, Ereignisart (Einrichtung, Anmeldung ok/fehlgeschlagen, Abmeldung, Passwortänderung, Reset, Konto angelegt/deaktiviert, Wiederherstellung, Rotation, Backup, Rückspielung), Benutzer-ID und Benutzername zum Zeitpunkt, Rolle. **Nie** Passwörter, Schlüssel oder Hashes.

---

## 7. Rechtematrix aller 53 Commands

Legende: **OL** = Objektleiter, **DV** = Dienstplanverantwortlicher. ✓ erlaubt, ✗ abgewiesen, – ohne Sitzung zulässig.

### 7.1 Fachliche Commands (bestehend)

| Bereich | Commands | OL | DV |
| --- | --- | --- | --- |
| Mitarbeiter | `get_employees`, `create_employee`, `update_employee`, `delete_employee` (inkl. Aktivieren/Deaktivieren über `update`) | ✓ | ✓ |
| Wünsche/Frei | `get_free_requests`, `create_free_request`, `update_free_request`, `delete_free_request` | ✓ | ✓ |
| Dienste | `get_shifts`, `create_shift`, `update_shift`, `delete_shift` | ✓ | ✓ |
| Schichten und Positionen | `get_catalog_overview`, `create/update/delete_shift_definition`, `set_shift_definition_active`, `create/update/delete_position`, `set_position_active` | ✓ | ✓ |
| Berechtigungen | `get_permission_matrix`, `set_position_permission`, `set_position_permissions` | ✓ | ✓ |
| Urlaub/Feiertage | `get_vacation_overview`, `set_holiday_settings`, `set_employee_work_week`, `set_vacation_entitlement`, `preview_vacation`, `create/update/cancel_vacation_entry`, `add/delete_special_day` | ✓ | ✓ |
| Generator/Entwürfe | `check_planning_feasibility`, `generate_schedule_draft`, `list/get_schedule_draft(s)`, `update_draft_assignment`, `update_position_draft`, `validate/revalidate_schedule_draft`, `discard/delete_schedule_draft` | ✓ | ✓ |
| Entwurf übernehmen | `apply_schedule_draft` (inoffizieller Arbeitsstand, **keine** Freigabe) | ✓ | ✓ |
| Monatsansicht/Qualität | `get_month_schedule` (Qualitätsanalyse ist Teil der Entwurfsansicht) | ✓ | ✓ |
| Freigabehistorie lesen | `get_month_releases` | ✓ | ✓ |
| Freigabeprüfung (nur lesend) | `check_draft_release`, `check_plan_release` | ✓ | ✓ (D3) |
| **Freigabe erteilen** | `approve_draft_release`, `approve_plan_release` (Korrekturversion) | ✓ | **✗** |
| **Freigabe zurückziehen** | `withdraw_release` | ✓ | **✗** |

Die Freigabeprüfung (`check_*`) ändert nichts. Nach **D3** dürfen beide Rollen Prüfung und Prüfbericht lesen; nur der Objektleiter gibt frei oder zieht zurück.

### 7.2 Neue Commands (Entwurf)

| Command | OL | DV | Hinweis |
| --- | --- | --- | --- |
| `auth_status`, `login`, `recover_with_key`, `setup_first_run` | – | – | Nur im passenden Zustand (Einrichtung nur ohne Konten). |
| `logout`, `change_own_password`, `session_info` | ✓ | ✓ | Nur das eigene Konto. |
| `list_users`, `create_user` (nur Rolle DV), `set_user_active`, `reset_user_password` | ✓ | ✗ | Der OL-Reset läuft nur über den Wiederherstellungsschlüssel. |
| `get_security_settings`, `set_session_timeout` | ✓ | ✗ | |
| `recovery_key_status`, `rotate_recovery_key` | ✓ | ✗ | Mit Passwort-Wiederholung. |
| `create_backup`, `restore_backup`, `list_backups` | ✓ | ✗ | Wartungssperre, Sicherheitsbackup, Protokoll. |
| `get_security_events` | ✓ | ✗ | |
| `greet` | wird **entfernt** | | Demo-Code der Vorlage. |

### 7.3 Freigabe und Identität [P]

`approve_*` und `withdraw_release` verlieren den Parameter `approver`. Die Benutzeridentität (ID, Name, Rolle) stammt **ausschließlich** aus der Backend-Sitzung. Die ausdrückliche Bestätigung (`confirmed`) bleibt als Schutz vor Fehlbedienung, sie ist aber kein Berechtigungsnachweis mehr. Zusätzlich wird bei Freigabe und Zurückziehen die Rolle **innerhalb der Transaktion** erneut aus der Datenbank gelesen (Konto noch aktiv, Rolle noch OL), damit eine zwischenzeitliche Deaktivierung wirkt.

---

## 8. Freigabehistorie [P]

Migration v5 ergänzt die Tabelle `schedule_releases` nur um **neue, nullable Spalten**; keine bestehende Zeile wird verändert:

- `approved_by_user_id`, `approved_by_username`, `approved_by_role`, `withdrawn_by_user_id`, `withdrawn_by_username`, `withdrawn_by_role`, `identity_verified INTEGER NOT NULL DEFAULT 0`.
- Neue Freigaben schreiben `identity_verified = 1`, Benutzername und Rolle **als Wert zum Zeitpunkt der Aktion** (nicht als Verweis, damit Umbenennung oder Deaktivierung nichts verfälscht).
- Bestehende Zeilen (heute in der echten Datenbank keine; in Testkopien möglich) behalten `approved_by` unverändert und erhalten `identity_verified = 0`. Die Oberfläche zeigt dort „Historischer Eintrag – ursprüngliche Identität nicht verifiziert“ und nie einen Benutzerkonto-Eindruck.
- Der Trigger `trg_releases_only_withdraw` wird so ersetzt, dass auch die neuen Freigabe-Spalten unveränderlich sind und die Rücknahme-Spalten nur gesetzt werden können, wenn `identity_verified = 1` bzw. weiterhin nur beim Übergang `freigegeben → zurückgezogen`.
- Ereignisse (`schedule_release_events`) erhalten dieselben Identitätsspalten.
- `ReleasePanel`: Namensfeld und `localStorage`-Eintrag entfallen; angezeigt wird „Freigabe als <Name> (Objektleiter)“, dazu die Bestätigungs-Checkbox.

---

## 9. Migration der bestehenden Datenbank

Ziel: Klartext-`dienstplan.db` → verschlüsselte Datenbank, **ohne** Datenverlust, **ohne** Löschung des Originals, **ohne** neue Klartextkopie.

### 9.1 Ablauf [P]

Auslöser: Start der Anwendung ohne `dienstplan.keystore`, aber mit Klartext-Datenbank → Einrichtungsassistent.

1. **Vorprüfung** (nur lesend am Original): `PRAGMA integrity_check`, `foreign_key_check`, `user_version`, Tabellen- und Zeilenzahlen merken, **SHA-256 des Originals** merken.
2. Objektleiter-Konto wählen (Name, Passwort); DEK und Wiederherstellungsschlüssel erzeugen; Schlüsselanzeige und Bestätigung (5.2). Bis hierher ist nichts auf der Platte verändert.
3. Zieldatei `dienstplan.encrypted.db` **neben** dem Original anlegen und mit SQLCipher `ATTACH … KEY` + `sqlcipher_export` füllen (Transaktion, Original nur lesend geöffnet). Das Original bleibt so, wie es ist, und dient als Rückfallebene.
4. Migration v5 (Benutzer-, Protokoll- und Identitätsspalten) **auf der neuen Datei** ausführen, Objektleiter dort eintragen.
5. **Verifikation**: Datei schließen, mit Schlüssel neu öffnen; `integrity_check`, `foreign_key_check`; gleiche Tabellenliste, gleiche Zeilenzahl je Tabelle, gleicher Inhaltshash über alle Tabellen (sortiert, außer den neuen), gleiche Schema-Version; Test, dass das Öffnen **ohne** oder mit falschem Schlüssel scheitert; Byte-Scan der Datei auf Klartext (`SQLite format 3`, Mitarbeiternamen).
6. Erst dann wird `dienstplan.keystore` **atomar** geschrieben (Temp-Datei → Umbenennen). Es verweist auf `dienstplan.encrypted.db`. Das Vorhandensein des Keystores ist der einzige „Aktiv“-Schalter. Davor gilt: ein Abbruch, Absturz oder Stromausfall hinterlässt das Original unverändert und beim nächsten Start startet der Assistent neu (halbfertige `*.encrypted.db`-Dateien werden verworfen).
7. Anschließend normale Anmeldung als Objektleiter (Test, dass Daten sichtbar sind).
8. Das Original wird **nicht** gelöscht (siehe 9.2), sein SHA-256 wird zum Abschluss erneut geprüft und im Bericht genannt (unverändert).

### 9.2 Zielkonflikt der Vorgabe, entschieden mit D7

Die Vorgabe verlangt zugleich „keine automatische Löschung der alten Datenbank“ und „keine unverschlüsselte Datenkopie durch den Wechsel“. Das Original **bleibt** zwangsläufig als Klartext liegen, und es gibt zusätzlich die drei Klartext-Backups in `backups\`. Vorschlag:

- Die Anwendung löscht nie selbst.
- Nach erfolgreicher Migration zeigt der Objektleiter-Bereich einen **Warnhinweis „Unverschlüsselte Altdateien vorhanden“** mit Liste (Pfad, Größe, Datum) und einer bewusst bestätigten Aktion „Alt-Dateien sicher entfernen“ (Überschreiben und Löschen). Auf SSDs ist Überschreiben **nicht garantiert**; das wird dort so gesagt. Die Alternative ist Verschlüsseln der Altbackups und Löschen der Originale durch Sie selbst.
- Bis dahin gilt: Vertraulichkeit ist erst nach Entfernen dieser Altdateien gegeben. Das muss im Bericht und in der Oberfläche stehen.

### 9.3 Fehlerfälle [P]

| Fehler | Verhalten |
| --- | --- |
| Originalbeschädigt (`integrity_check`) | Abbruch vor jeder Änderung, Meldung, nichts angelegt. |
| Export oder Migration v5 schlägt fehl, Verifikation schlägt fehl | Neue Datei wird verworfen, kein Keystore, Original unverändert, verständliche Meldung, Neustart des Assistenten möglich. |
| Plattenspeicher voll, Abbruch mittendrin | Kein Keystore → nicht aktiv. Beim Neustart Aufräumen der unvollständigen Datei. |
| Fehler beim Schreiben des Keystores | Atomares Umbenennen; entweder alter oder neuer Zustand. |

### 9.4 Entwicklungsmodus [P]

`DIENSTPLAN_DB_PATH` (nur Debug) bleibt; Keystore liegt dann neben der angegebenen Datei. Für die Live-Tests wird weiterhin ausschließlich eine **Kopie** der echten Datenbank verwendet (Hash der echten Datenbank vorher und nachher, wie bisher).

---

## 10. Backup und Wiederherstellung

### 10.1 Backup-Format [P]

- Bestehender Mechanismus (`VACUUM INTO` ohne Schlüssel, Klartext) wird **ersetzt**. Auch das automatische Backup vor einer Schema-Migration wird verschlüsselt.
- Ein Backup ist **eine Datei** `dienstplan-backup-<Zeit>.dpbak`: Kopf (Magic, Version, JSON mit Zeitpunkt, `user_version`, SHA-256 des Datenbankteils, **Hülle `recovery`** und die KDF-Daten) + die verschlüsselte SQLCipher-Datei. Der Datenbankteil entsteht aus der aktiven Datenbank per SQLCipher-Export mit **demselben** Schlüssel; zu bestätigen, ob `VACUUM INTO` bei SQLCipher denselben Schlüssel verwendet (sonst `sqlcipher_export`).
- Warum die Wiederherstellungshülle im Backup liegt: ohne sie wäre ein Backup auf einem anderen PC nutzlos, weil weder `keystore` noch das Windows-Profil (DPAPI-Schicht) mitkommen. Mit der Hülle genügt **Backup + Wiederherstellungsschlüssel** (Schlüssel und Datei getrennt aufbewahrbar). Die Hülle ist für sich wertlos ohne den Schlüssel.
- Die Passworthülle ist **nicht** im Backup (sie würde einen Offline-Angriff aufs Passwort ermöglichen, wenn das Backup in falsche Hände gerät), nur die Wiederherstellungshülle, deren Eingang 256 Bit Zufall ist.

### 10.2 Rückspielen [P]

1. Datei wählen (Objektleiter, auf frischem PC im Assistenten: „Aus Backup wiederherstellen“).
2. Format, Version und SHA-256 prüfen, Schlüssel eingeben, Hülle öffnen (Test 20 bei falschem Schlüssel, Test für manipulierte Datei: HMAC/AEAD-Fehler → Abbruch).
3. Entschlüsselte Kopie nur **im Arbeitsspeicher oder verschlüsselt** öffnen: `integrity_check`, `foreign_key_check`, `user_version` prüfbar und ≤ eigene Programmversion (zu neue Backups werden abgewiesen).
4. **Wartungssperre**: neue Commands warten, laufende werden beendet, alle Verbindungen geschlossen (heute je Command eine eigene Verbindung; dafür kommt ein `RwLock` im State).
5. **Sicherheitsbackup** der aktiven Datenbank (verschlüsselt). Dann atomarer Austausch (Umbenennen), Neuöffnen, Prüfung; bei Fehler Rückkehr zum Sicherheitsbackup.
6. Protokollereignis (alte und neue Prüfsumme). Danach Anmeldung. Nach D1 gibt es **keine Passwort-Hashes** im Backup und die Passworthüllen sind nicht im Backup-Container (10.1). Nach dem Rückspielen auf einen anderen PC oder ein anderes Profil wird daher **immer** zuerst mit dem Wiederherstellungsschlüssel entsperrt; der Objektleiter vergibt danach ein neues Passwort (neue Passworthülle), und das Passwort des Dienstplanverantwortlichen wird vom Objektleiter neu gesetzt (5.3).

### 10.3 Anderer Windows-PC [P/O]

Die DPAPI-Schicht der Passworthüllen ist dort wertlos, das ist beabsichtigt; der Pfad „Backup + Wiederherstellungsschlüssel“ braucht sie nicht. Test 37 wird mit einem temporären Datenverzeichnis ohne gültige DPAPI-Schicht und mit einem neuen Keystore simuliert. Ein **echter** zweiter Windows-Benutzer ist nur manuell prüfbar (ein weiteres lokales Konto müsste angelegt werden); das erledige ich nicht ohne Ihre Zustimmung und weise es als „soweit technisch möglich“ aus.

---

## 11. Angriffe und Gegenmaßnahmen

| Angriff | Maßnahme [P] | Rest |
| --- | --- | --- |
| Datei gestohlen / Backup verloren | SQLCipher, rohe 256-Bit-DEK, verschlüsselte Backups | Altdateien (9.2) bis zur Entfernung im Klartext |
| Raten des Passworts | Argon2id, wachsende Verzögerung, kein Hinweis auf Kontoexistenz | Offline-Angriff auf die Passworthülle nur möglich, wenn `keystore` **und** das Windows-Profil (DPAPI) erlangt werden. Fehlversuchszähler außerhalb der Datenbank sind umgehbar (4.2, O3): Schutz = Argon2id + Passwortstärke (Mindestlänge 14, Entscheidung O3). |
| Sitzungsfälschung | Sitzung nur im Backend, kein Token im JS | JS-Code im Webview kann Commands der angemeldeten Sitzung nutzen (XSS). Gegenmittel: CSP setzen (**heute `null`**), kein fremder Inhalt, keine `eval`-Nutzung. **D8 (entschieden):** restriktive CSP wird im Umsetzungsschritt gesetzt und **im tatsächlichen Tauri-Fenster geprüft** (O5, 14.3). |
| Direkte Commands | Prüfung in jedem Command, Test der Matrix | |
| Rechteausweitung | Rolle nur aus der Backend-Sitzung, Rolle in der Transaktion neu geprüft, Rollen- und Konten-Trigger | |
| Manipulierte Freigabehistorie | Trigger, SQLCipher-HMAC je Seite, Identitätsspalten unveränderlich | Mit Schlüssel (also nach erfolgreicher Anmeldung bzw. mit dem Wiederherstellungsschlüssel) kann die Datenbank offline verändert werden. |
| Falscher Wiederherstellungsschlüssel / manipuliertes Backup | AEAD-Authentifizierung, SHA-256, `integrity_check`, Verzögerung | |
| Schlüssel in Logs, Fehlern, Crashdumps | Kein Logging, `Secret`-Typ ohne `Debug`, einheitliche Fehlertexte, `zeroize`, Release `panic = abort` | Ein Speicherabbild des laufenden Prozesses kann Schlüssel enthalten. |
| Temporäre Dateien | `temp_store = MEMORY`, Test auf Dateien | |
| Zwischenablage | Löschen nach 60 s | Kann von anderen Programmen gelesen werden. |
| Zurückspielen einer alten Datenbank (Rollback) | Nur bewusst über Rückspielung mit Protokoll | Dateiersatz von außen nicht erkennbar |

---

## 12. Tests [P]

Die 45 Tests der Aufgabenstellung bleiben verbindlich. Konkrete Umsetzung:

- **Rust** (neue Module `auth`, `keystore`, `crypto`, `security_tests`): Konten, Rollen, Matrix-Vollständigkeitstest (Handler-Liste gegen Matrix), Negativtests je Command, Freigabe mit Sitzungsidentität, Passwort nicht im Klartext und nicht in Datenbank, Keystore oder Testausgaben auffindbar (Datei- und Datenbankscan), Falsch-/Richtig-Schlüssel, Wiederherstellung, Rotation, alter Passwortzugang tot, Migration mit **Kopie einer realen Datenbank** (nicht der echten), Fehlerinjektion in jedem Schritt (Original unverändert), Neustart/Wiederöffnen, Backup und Rückspielung, manipuliertes Backup, Byte-Scans (Hauptdatei, Journal, Temp), Log-Test (Schlüssel erscheinen in keinem Fehlertext).
- **Bestehende Tests**: Sie nutzen unverschlüsselte Temp-Datenbanken. Es wird ein Testschlüssel-Hilfsweg eingeführt, sodass alle bestehenden Regressionen (Modell 2/3, Urlaub, Feiertage, Generator, Qualität, Freigabe) auch **verschlüsselt** laufen. Mindestens die Freigabe- und Migrationstests laufen in beiden Modi.
- **Frontend**: Anmeldeseite, Rollenanzeige, ausgeblendete Bereiche (reine Logik in `npm run test:ui`); die eigentliche Absicherung bleibt im Backend.
- **Live-Test**: nur mit Kopie der echten Datenbank; Release-Build (`tauri build`) starten und Anmeldung, Backup, Rückspielung prüfen; Byte-Scan der Dateien.

---

## 13. Risiken und technische Hindernisse

| # | Hindernis / Risiko | Einschätzung |
| --- | --- | --- |
| **H1** | ~~SQLCipher-Build unter Windows~~ **Gelöst (Abschnitt 16).** vcpkg bringt Perl und NASM selbst mit. Verbleibend: kurzer Pfad, vcpkg und Umgebungsvariablen als Build-Voraussetzung (O6). | Nachgewiesen im Debug-, Release- und Tauri-Release-Build der Projektkopie. |
| H2 | Build-Umgebung und CI müssen die Werkzeuge reproduzierbar haben. | Dokumentation der Voraussetzungen im Repository. |
| H3 | Neue direkte Abhängigkeiten nötig: `argon2`, ein AEAD (`aes-gcm` oder `chacha20poly1305`), `hkdf`, `zeroize`, `getrandom` (bzw. `rand` mit `os_rng`), `windows-sys` (DPAPI, nur Windows), ein Base32-Kodierer (z. B. `data-encoding`), ggf. `subtle`. Alles etablierte RustCrypto-/Standardbibliotheken, ohne eigene Kryptografie. | Versionen werden am Lockfile festgemacht; Lizenzen und Pflegezustand vor Aufnahme prüfen. |
| H4 | Der Datenbankzugriff wird zustandsbehaftet (Schlüssel im State, Wartungssperre). | 44 Aufrufstellen laufen durch `open_connection`; Änderung dort zentral, aber alle 53 Commands bekommen die Berechtigungsprüfung. Größter Teil der Arbeit. |
| H5 | `rekey`, `sqlcipher_export`, `VACUUM INTO` verhalten sich mit SQLCipher in Details unterschiedlich. | Per Test klären, vor dem Entwurf des Backup-Formats. |
| H6 | Neue Passwort-/Sitzungslogik kann sich selbst aussperren. | Wiederherstellungsschlüssel, nie permanente Sperre, Sicherheitsbackup vor jeder riskanten Aktion. |
| H7 | Dev-Workflow: Live-Tests treiben die App per CDP ohne Anmeldung. | Die Testhilfen müssen sich anmelden (Testkonto in der Kopie). Kein Bypass im Release. |
| H9 | VC++-Redistributable muss auf Zielrechnern vorhanden sein (O1, Entscheidung 2). | Über den Installer bereitgestellt (14.3); Wirkung auf einem sauberen System **nicht getestet**. |
| H8 | Windows-DPAPI-Schicht wird bei Profilverlust, Passwortreset durch Administrator oder Domänenwechsel ungültig. | Gewollt; die Wiederherstellungshülle (ohne DPAPI) fängt das ab (O2). |

---

## 14. Verbindliche Entscheidungen D1 bis D9 und verbleibende offene Punkte

### 14.1 Entschieden (verbindlich, von Ihnen vorgegeben)

| ID | Entscheidung | Auswirkung auf dieses Dokument |
| --- | --- | --- |
| **D1** | **Variante B:** Das Benutzerpasswort entsperrt kryptografisch den Datenbankschlüssel. DPAPI darf ergänzen, umgeht aber nie die Passwortprüfung. | Abschnitte 4.1 bis 4.3 und 6.2 neu gefasst: je Konto eine Passworthülle, Passwortprüfung = Entschlüsselung, DPAPI nur als zusätzliche Schicht um die Passworthüllen. |
| **D2** | Sitzung ausschließlich im Rust-Backend, kein Token im Frontend. | Abschnitt 6.3 unverändert gültig. |
| **D3** | Beide Rollen dürfen Freigabeprüfung und Prüfbericht lesen. Nur der Objektleiter gibt frei oder zieht zurück. | Abschnitt 7: `check_*` für beide Rollen. |
| **D4** | Wiederherstellungsschlüssel: einmalige Anzeige, Kopierfunktion, optionaler Klartextexport mit deutlicher Warnung, keine automatische ungeschützte Speicherung. | Abschnitt 5.2: Export nur auf ausdrückliche Aktion, Zielordner frei gewählt, nie vorbelegt. |
| **D5** | Normale Rotation tauscht nur die Schlüsselhülle aus. Ein SQLCipher-**Rekey** ist eine gesonderte Sicherheitsoperation mit eigenem Backup und vollständiger Integritätsprüfung. | Abschnitt 5.4 angepasst, siehe unten (Folge O4). |
| **D6** | Der Objektleiter darf einen deaktivierten Dienstplanverantwortlichen durch ein neues Konto ersetzen. Historische Freigaben bleiben unverändert. | Abschnitt 6.1: alte Zeile bleibt inaktiv bestehen. |
| **D7** | Keine automatische Löschung alter Klartextdateien. Klartextdatenbanken und -backups müssen in einer späteren Oberfläche sichtbar werden; Entfernung nur durch ausdrückliche Benutzeraktion mit Warnung. | Abschnitt 9.2. |
| **D8** | Restriktive Content Security Policy, bestehende Tauri-Funktionalität muss weiterlaufen. | Abschnitt 11 und Umsetzungsschritt 6; **nicht** im Machbarkeitstest geprüft (O5). |
| **D9** | 15 Minuten Inaktivität als Standard, vom Objektleiter einstellbar. | Abschnitt 6.3. |

Anpassung zu D5: Die Rotation des Wiederherstellungsschlüssels ändert nur die Hülle `recovery`. Wer zusätzlich die Datenbank neu verschlüsseln will (`PRAGMA rekey`, nachgewiesen funktionsfähig, siehe 16.5), führt eine **eigene** Operation aus: vorher verschlüsseltes Backup, danach `integrity_check`, `foreign_key_check`, Zeilen- und Hashvergleich, Protokollereignis. Ein Rekey ändert die DEK; **alle** Passworthüllen werden damit ungültig, außer der des angemeldeten Objektleiters, dessen Passwort der Vorgang kennt. Der Dienstplanverantwortliche erhält danach ein neues Einmalpasswort.

### 14.2 Weiterhin offen

| ID | Offener Punkt | Stand |
| --- | --- | --- |
| **O1** | **Visual-C++-Laufzeit.** Die mit SQLCipher gebaute EXE importiert zusätzlich `VCRUNTIME140.dll` und `VCRUNTIME140_1.dll` (16.6). Auf einem frischen Windows ohne installiertes VC++-Redistributable kann sie nicht starten. Möglichkeiten waren (a) statische CRT (`+crt-static`) oder (b) Redistributable über den Installer. | **Entschieden: (b)** (14.3, Entscheidung 2). Weder die Installer-Einbindung noch die Ausführung auf einem sauberen System sind geprüft; (a) bleibt ungetesteter Rückfall. |
| **O2** | Verhalten der DPAPI-Schicht bei Profilwechsel/Administrator-Passwortreset. | Per Test mit beschädigtem Blob abzusichern, nicht an einem echten zweiten Profil geprüft. |
| **O3** | Fehlversuchszähler außerhalb der Datenbank sind umgehbar (siehe 4.2). | **Entschieden:** Mindestlänge 14 Zeichen (14.3, Entscheidung 3). Umgehbarkeit der Zähler bleibt bestehen und ist dokumentiert. |
| **O4** | Rekey macht die Hülle des Dienstplanverantwortlichen ungültig (siehe oben). | Verhalten festgelegt, Bedienung in der Oberfläche noch zu entwerfen. |
| **O5** | CSP (D8) wurde nicht mit dem Tauri-Fenster getestet. | **Entschieden:** im tatsächlichen Tauri-Fenster prüfen (14.3, Entscheidung 4). Noch **nicht** geprüft; bekannte Anforderung: Tauri nutzt `ipc:`/`http://ipc.localhost`-Verbindungen, das Frontend nutzt Inline-Stile (zu klären). |
| **O6** | Build-Voraussetzungen auf Entwickler- und CI-Rechnern (vcpkg, kurzer Pfad, Triplet, Umgebungsvariablen). | **Entschieden:** wird separat geprüft (14.3, Entscheidung 5), siehe 16.2/16.3. Noch **nicht** reproduzierbar belegt. |
| **O7** | Verschlüsselte Datenbank im **echten Tauri-Fenster** (Start, Anmeldung, Neustart) und Installer. | **Entschieden:** Installer und echter Fensterbetrieb werden separat geprüft (14.3, Entscheidung 5). Noch **nicht** geprüft; die Release-EXE wurde bewusst nicht gestartet (fester Pfad der echten Datenbank). |

### 14.3 Entscheidungsrunde 2 (bestätigt, verbindlich)

| Nr. | Entscheidung | Festlegung im Dokument | Prüfstatus |
| --- | --- | --- | --- |
| 1 | **Datenbank-Baseline:** Die bestätigte Ausgangsbasis ist die in Abschnitt 1 dokumentierte Datei mit **SHA-256 `fe73d5c7…eec1`** (vollständiger Wert dort). Das früher genannte Präfix `1b27b665…` ist der Anfang des **MD5**, nicht des SHA-256. Die Änderung um 03:32 Uhr entstand nach Ihrer Bestätigung durch die reguläre Nutzung der App, nicht durch den SQLCipher-Test. | Abschnitt 1 (Zeilen „Baseline der echten Datenbank“ bis „Grenzen der Aussage über die Backups“) | **Verifiziert** durch dateibasierte Hashberechnung (MD5 und SHA-256). Keine SQLite-Verbindung geöffnet. |
| 2 | **O1 – C-Runtime:** Das VC++-Redistributable wird über den Installer bereitgestellt. | O1 (14.2), H9, 3.4, 16.7 | **Nicht getestet**: Einbindung in den Tauri-Installer (MSI/NSIS), Version des Redistributables (muss mindestens dem verwendeten MSVC-Toolset 14.44 entsprechen), Installation und Start auf einem **sauberen** Windows. Muss separat getestet werden. |
| 3 | **O3 – Passwortlänge:** Mindestens **14 Zeichen**. Argon2id bleibt das Verfahren zur Schlüsselableitung (mit D1 vereinbar: es leitet den Hüllenschlüssel ab, es gibt keinen separaten Passwort-Hash). Keine Passwort- oder Schlüsselwerte protokollieren. | 4.4, 11, O3 (14.2) | Regel festgelegt, noch nicht implementiert und nicht getestet. |
| 4 | **O5 – CSP:** Die restriktive CSP aus D8 wird im **tatsächlichen Tauri-Fenster** geprüft. Funktionalität und Sicherheit werden gemeinsam getestet. | 11, O5 (14.2) | **Nicht getestet.** Abnahme: alle bestehenden Funktionen laufen (IPC-Commands, Darstellung, Dialoge), keine CSP-Verstöße in der Konsole, im Debug- und im Release-Fenster, an einer Datenbankkopie. |
| 5 | **O6/O7 – Build und Installer:** Build-Voraussetzungen, reproduzierbarer Build und Installer werden separat geprüft. **Kein ungeprüftes Übernehmen der Spike-Konfiguration** (`build.rs`-Zusatzbibliotheken, Umgebungsvariablen, vcpkg-Triplet, kurzer Pfad) in den Hauptzweig. | 3.1, 16, O6/O7 (14.2) | **Nicht geprüft.** Die Spike-Konfiguration ist ein Nachweis der Machbarkeit, kein freigegebener Build. |
| 6 | **Aufräumen:** Noch nichts löschen. Scratchpad (`%LOCALAPPDATA%\Temp\spk`, rund 3,6 GB), vcpkg-Cache (`%LOCALAPPDATA%\vcpkg\archives`, 45 MB) und Cargo-Cache bleiben zunächst erhalten. | 16.9 | In dieser Runde wurde nichts gelöscht. |

Weiterhin offen und ungeprüft nach Runde 2: **O2** (DPAPI-Verhalten bei Profilwechsel), **O4** (Bedienung nach Rekey) sowie alle in 16.8 genannten Punkte. Keiner der Punkte aus 14.3 ist bisher umgesetzt oder an einem sauberen System getestet.

---

## 15. Vorgeschlagene Umsetzungsreihenfolge (nach Ihrer Freigabe)

1. ~~Machbarkeitstest SQLCipher auf Windows~~ **erledigt, Ergebnis in Abschnitt 16.** Vor der Umsetzung zusätzlich getrennt prüfen (Entscheidung 5): reproduzierbarer Build und Installer mit VC++-Redistributable (O1, O6, O7); die Spike-Konfiguration wird nicht ungeprüft übernommen.
2. Abhängigkeiten festlegen, Treiberwechsel, `open_connection` mit Schlüssel, Testhilfen. Alle bestehenden Tests verschlüsselt grün.
3. Schlüsselhüllen (`keystore`, je Konto eine Passworthülle, Wiederherstellungshülle, DPAPI als Zusatzschicht), Argon2id, Wiederherstellungsschlüssel.
4. Migration v5, Benutzerverwaltung, Sitzung, Rechtematrix für alle Commands, Freigabeidentität.
5. Migration der Klartextdatenbank (nur an Kopien), Backup/Rückspielung.
6. Oberfläche: Einrichtung, Anmeldung, Benutzerverwaltung, Sicherheitsbereich; restriktive CSP, geprüft im echten Tauri-Fenster (O5).
7. Gesamttests, Release-Build, Live-Test an der Kopie, Byte-Scans, Abschlussbericht, Commit `feat(security): add local authentication and encrypted database`.

Es wird **nichts** im Dienstplan-Projekt umgesetzt, bis Sie die Implementierung ausdrücklich freigeben. Die Punkte O1, O3, O5, O6 und O7 sind entschieden (14.3), ihre Prüfung steht aus; O2 und O4 sind offen.

---

## 16. Ergebnisse des SQLCipher-Machbarkeitstests

**Gesamtergebnis: SQLCipher ist unter Windows mit dem bestehenden rusqlite-Stack baubar und funktioniert im Debug- und im Release-Build, auch innerhalb des Tauri-2-Projekts.** Es gibt eine ungeklärte Bedingung für die Auslieferung (O1, Visual-C++-Laufzeit; entschieden: Bereitstellung über den Installer, ungetestet) und mehrere nicht geprüfte Punkte (16.8). Die Spike-Konfiguration wird nicht ungeprüft in den Hauptzweig übernommen (14.3, Entscheidung 5).

Alles wurde in einem Wegwerfordner (`%LOCALAPPDATA%\Temp\spk`) außerhalb des Repositories gebaut und ausgeführt. Das Dienstplan-Repository wurde nicht verändert (`Cargo.toml`, `Cargo.lock`, Quellcode, `git status` unverändert bis auf dieses Dokument und die schon vorher lokal geänderte `.vscode/extensions.json`). Die Kopie des Projekts im Wegwerfordner enthält die zwei Änderungen aus 16.3.

### 16.1 Build-Umgebung [V]

| Komponente | Version / Fundort |
| --- | --- |
| Betriebssystem | Windows 11 Home 10.0.26300 |
| Rust | rustc/cargo 1.100.0, Ziel `x86_64-pc-windows-msvc` |
| C/C++-Compiler | Visual Studio 2022 Community, MSVC 14.44.35207 |
| vcpkg | frischer Klon von `microsoft/vcpkg` im Wegwerfordner, Werkzeugversion 2026-10-29 |
| OpenSSL | **3.6.5** (Port `openssl 3.6.5#2`), Triplet **`x64-windows-static-md`** (statische Bibliotheken, dynamische CRT, passend zum Rust-Standard) |
| Von vcpkg selbst mitgebrachte Werkzeuge | CMake 4.4.5, Ninja 1.13.2, **eigenes** Perl, NASM, jom, MSYS2, 7-Zip, PowerShell Core, alle **innerhalb** `vcpkg\downloads\tools` |
| Systemweit installiert | **Nichts.** Kein Strawberry Perl, kein NASM, kein OpenSSL, keine Änderung an PATH oder Umgebungsvariablen (Variablen nur je Prozess gesetzt). |

Hinweis zur Werkzeugkette: Das auf dieser Maschine vorhandene Cygwin-Perl von Git wurde **nicht** benötigt, weil vcpkg sein eigenes Perl mitbringt. Der in 13/H1 befürchtete Weg über Strawberry Perl und NASM war nicht nötig.

### 16.2 OpenSSL-Build über vcpkg [V]

- Erster Versuch **scheiterte** nach 12 s in der CMake-Konfiguration: `cl.exe` brach bei `/showIncludes` mit `C1083: Cannot open compiler generated file: ''` ab. Ursache: Der Arbeitsordner des Sitzungs-Scratchpads ist so lang, dass die Windows-Pfadgrenze überschritten wird. Mit OpenSSL oder SQLCipher hatte das nichts zu tun.
- Zweiter Versuch im **kurzen Pfad** (`C:\Users\balle\AppData\Local\Temp\spk`, vcpkg-Pfad 44 Zeichen): **erfolgreich**, Dauer 8 Minuten. Ergebnis: `libcrypto.lib` und `libssl.lib` (statisch, Release und Debug) und Header unter `installed\x64-windows-static-md`.
- **Folgerung für den Build:** Der Projektpfad und das vcpkg-Verzeichnis müssen kurz sein. Das gilt für Entwickler- und CI-Rechner (O6).

### 16.3 rusqlite-Feature, Abhängigkeiten und nötige Zusätze [V]

- Cargo-Feature: **`rusqlite = { version = "0.37", features = ["bundled-sqlcipher"] }`** statt `["bundled"]`. Aufgelöst wurden `rusqlite 0.37.0`, `libsqlite3-sys 0.35.0`, `cc 1.11.3`, `hashlink 0.10.0` (im Spike) bzw. dieselben im Projekt. **`openssl-sys` wird nicht benötigt**, weil das vorgebaute OpenSSL über `OPENSSL_LIB_DIR` und `OPENSSL_INCLUDE_DIR` gefunden wird (`libsqlite3-sys` `build.rs`). Das Feature `bundled-sqlcipher-vendored-openssl` wurde bewusst nicht verwendet.
- Umgebungsvariablen beim Bauen: `OPENSSL_LIB_DIR=<vcpkg>\installed\x64-windows-static-md\lib`, `OPENSSL_INCLUDE_DIR=<vcpkg>\installed\x64-windows-static-md\include`.
- **Zusätzlich erforderlich:** Der erste Linkversuch scheiterte mit 27 ungelösten Symbolen (`CryptDestroyKey`, `CertOpenStore` u. a. aus `libcrypto.lib`). `libsqlite3-sys` bindet die Windows-Systembibliotheken nicht mit ein. Lösung: im `build.rs` des eigenen Crates `cargo:rustc-link-lib=dylib=` für `crypt32` (nachweislich nötig) sowie vorsorglich `advapi32`, `ws2_32`, `user32`, `gdi32`, `bcrypt`. Im Dienstplan-Projekt heißt das: **`src-tauri/build.rs` bekommt diese Zeilen** zusätzlich zu `tauri_build::build()`.
- Alle übrigen Abhängigkeiten des Projekts blieben unverändert.

### 16.4 Debug- und Release-Ergebnis [V]

| Test | Ergebnis |
| --- | --- |
| Spike, Debug-Build | erfolgreich, 10 s (nach dem Linker-Zusatz). Compilerwarnungen: in den ausgegebenen Zeilen **keine**; ein vollständiges Warnungsprotokoll habe ich nicht ausgewertet. |
| Spike, Release-Build (LTO, `codegen-units = 1`, `panic = "abort"`, `strip`) | erfolgreich, 39 s, EXE 6,1 MB. Alle Funktionstests liefen identisch zum Debug-Build. |
| **Dienstplan-Kopie, Release-Build** (`cargo build --release`, Tauri 2) | **erfolgreich**, 8 min 2 s, `dienstplan.exe` 12,17 MB. Zum Vergleich die vorhandene frühere Release-EXE (Stand 25.11. 00:47, anderer Quellstand): 7,80 MB. Der Größenzuwachs entsteht durch das statisch gelinkte OpenSSL (`libcrypto.lib`). |
| **Dienstplan-Kopie, `cargo test`** | **326 bestanden, 0 fehlgeschlagen, 6 ignoriert** (88 s), also dasselbe Ergebnis wie mit dem bisherigen `bundled`. SQLCipher ohne `PRAGMA key` verhält sich wie normales SQLite, die bestehenden Tests bleiben also gültig. **Mit Schlüssel** wurden die Dienstplan-Tests noch nicht ausgeführt. |
| `tauri build` (Installer MSI/NSIS) | **nicht ausgeführt.** Auswirkungen auf den Installer nicht geprüft. |
| Start der Release-EXE | **nicht ausgeführt**, bewusst: Die Release-EXE verwendet fest den Pfad der echten Datenbank (der Test-Override gilt nur im Debug-Build). |

### 16.5 Verschlüsselungstest [V]

Verwendet: temporäre Testdatenbank, roher 256-Bit-Testschlüssel (`PRAGMA key = "x'<64 Hex>'"`, kein echter Schlüssel). Im Debug- **und** im Release-Build identisch:

| Prüfung | Ergebnis |
| --- | --- |
| SQLCipher-Version | **4.6.1 community**, SQLite-Kern **3.46.1** (die SQLCipher-Variante bringt ihre eigene SQLite-Basis mit; ein Versionsvergleich mit dem bisherigen `bundled`-Zweig wurde nicht gemessen) |
| Standardparameter | Seitengröße 4096, `HMAC_SHA512`, `PBKDF2_HMAC_SHA512`, `kdf_iter` 256 000 (bei rohem Schlüssel wird die KDF nicht wirksam) |
| Datei untersucht | Datei beginnt **nicht** mit `SQLite format 3`, Testname und Tabellenname **nicht** im Klartext auffindbar (Byte-Scan) |
| Schließen, mit richtigem Schlüssel neu öffnen | Daten vollständig lesbar, `PRAGMA integrity_check` = ok |
| Falscher Schlüssel | **abgewiesen** (`file is not a database`) |
| Ohne Schlüssel | **abgewiesen** (`file is not a database`) |
| Fremdschlüssel/Trigger/Daten über `sqlcipher_export` (Klartext → verschlüsselt) | Daten, Trigger und Fremdschlüssel übernommen; die Zieldatei enthält keinen Klartext. **`user_version` wird nicht mitkopiert** und muss nach dem Export ausdrücklich gesetzt werden (`PRAGMA enc.user_version = …`), sonst beginnt die Datei bei 0. Für die Migration (9.1) verbindlich. |
| `VACUUM INTO` aus verschlüsselter Datenbank | Ergebnis ist **verschlüsselt** und mit demselben Schlüssel lesbar. Das bestehende Backup-Verfahren würde also bei SQLCipher verschlüsselte Backups erzeugen (Rest siehe 10). |
| `PRAGMA rekey` | funktioniert: danach alter Schlüssel abgewiesen, neuer lesbar |
| Parallelzugriff | Während ein Schreiber `BEGIN IMMEDIATE` hält, wird ein zweiter Schreiber abgewiesen (wie bisher, wichtig für die Freigabe-Transaktion) |

Hinweis: SQLCipher schreibt bei falschem Schlüssel Zeilen wie `ERROR CORE sqlcipher_page_cipher: hmac check failed for pgno=1` auf **stderr**. Sie enthalten keinen Schlüssel, nur Seitennummern. Ob sich das mit `PRAGMA cipher_log_level` unterdrücken lässt, ist **nicht geprüft**.

### 16.6 WAL, Journal, temporäre Dateien, Abbruch [V]

| Prüfung | Ergebnis |
| --- | --- |
| Standardmodus | `journal_mode = delete` (wie die App heute), kein WAL/SHM |
| Rollback-Journal während einer Transaktion | `test.db-journal` (4616 B): kein Klartextkopf, kein Testname |
| WAL-Modus (nur untersucht; die App bleibt bei `delete`) | `-wal` (4152 B) und `-shm` (32 768 B): kein Klartext, kein Testname. Die WAL-Seiten sind also ebenfalls verschlüsselt. |
| **Programmabbruch** mitten in einer Transaktion (`abort`, Exitcode 0xC0000409) | `crash.db` (8192 B) und `crash.db-journal` (4616 B) bleiben liegen, **beide ohne Klartext**. Beim Wiederöffnen sind die Daten unversehrt (alter Wert, `integrity_check` = ok). Das Journal war danach noch vorhanden (es war kein gültiges „heißes“ Journal); es bleibt verschlüsselt liegen, bis der nächste Schreibvorgang es entfernt. |
| Große Sortierung (200 000 Zeilen, kleiner Cache) | **0** neue `etilqs_*`-Dateien im Temp-Ordner. SQLCipher/SQLite wurden mit `SQLITE_TEMP_STORE=2` gebaut (`build.rs` von `libsqlite3-sys`, geprüft), temporäre Daten bleiben also standardmäßig im Speicher. `PRAGMA temp_store` meldet trotzdem `0` (Standard) — in der App wird `temp_store = MEMORY` zusätzlich ausdrücklich gesetzt. |
| Gesamtscan aller entstandenen Dateien (außer der absichtlichen Klartext-Kontrolldatei) | **keine** Klartexttreffer auf Testname oder SQLite-Kopf |
| `cipher_memory_security` | meldet **0 (aus)**. Die frühere Annahme in 3.3 („Standard an“) war **falsch**. Ob das Einschalten (`PRAGMA cipher_memory_security = ON`) Kosten oder Nebenwirkungen hat, ist **nicht gemessen**. |

### 16.7 Windows-Runtime-Abhängigkeiten der Release-EXE [V]

Mit `dumpbin /dependents` an `dienstplan.exe` (SQLCipher-Build, Kopie) geprüft:

- **Keine OpenSSL-DLL.** OpenSSL ist statisch eingebunden, weder `libcrypto*.dll` noch `libssl*.dll` werden geladen, keine zusätzliche DLL im Release-Ordner (außer dem Rust-Artefakt `dienstplan_lib.dll` des `cdylib`-Crate-Typs, das die EXE nicht lädt).
- Gegenüber der früheren Release-EXE neu importiert: `CRYPT32.dll`, `WS2_32.dll`, `USER32.dll`, `KERNEL32.dll`, `api-ms-win-crt-environment-l1-1-0.dll`, `api-ms-win-crt-filesystem-l1-1-0.dll` und **`VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`**. Bis auf die letzten beiden gehören sie zum Betriebssystem (Windows 10/11).
- **Befund (O1):** `VCRUNTIME140*.dll` stammen aus der dynamischen CRT (`/MD`) des C-Codes von OpenSSL/SQLCipher. Sie sind **kein** Bestandteil von Windows, sondern des „Microsoft Visual C++ Redistributable 2015–2022 (x64)“. Auf einem Windows ohne dieses Paket startet die EXE vermutlich nicht. **Nicht an einem sauberen System geprüft.** Lösungen siehe 14.2 (O1). Der Windows-Installer von Tauri (MSI/NSIS) wurde nicht gebaut; ob er das Redistributable mitbringt, ist nicht geprüft.

### 16.8 Nicht geprüft (ausdrücklich keine Annahme als Tatsache)

- Anwendung mit Schlüssel (`PRAGMA key` in `open_connection`), Migration einer Klartext-Datenbank-**Kopie**, Dienstplan-Testsuite verschlüsselt.
- Start der Release-EXE und des Installers, Verhalten auf einem System ohne VC++-Redistributable, `+crt-static`-Variante.
- Argon2id-Laufzeit auf der Zielhardware, DPAPI, AEAD-Hüllen, Backup-Container.
- Ein echtes zweites Windows-Benutzerprofil.
- CSP im Tauri-Fenster.
- Gegenüberstellung der SQLite-Versionen (3.46.1 in SQLCipher gegenüber dem bisherigen `bundled`).
- `cipher_log_level`, `cipher_memory_security`-Kosten.

### 16.9 Bekannte Einschränkungen und Sicherheitsgrenzen aus dem Test

- SQLCipher-Verschlüsselung schützt die **Dateien** (Datenbank, Journal, WAL, Backups). Sie schützt nicht den Arbeitsspeicher eines laufenden, entsperrten Programms.
- Der Wechsel erzeugt ohne weitere Maßnahmen **keinen** Klartext (Export in neue Datei, Journale verschlüsselt). Das **bestehende** Klartext-Original und die Klartext-Backups bleiben dagegen bis zur ausdrücklichen Benutzeraktion (D7) bestehen.
- Der Build ist abhängig von vcpkg, kurzem Pfad und Umgebungsvariablen (O6). Ein Build ohne diese Voraussetzungen scheitert mit einer Fehlermeldung, er erzeugt keine unverschlüsselte Datenbank.
- Die Testumgebung (vcpkg-Klon, Build-Ausgaben, Testdatenbanken mit Fantasiedaten) liegt im Wegwerfordner `%LOCALAPPDATA%\Temp\spk` (rund 3,6 GB). Außerhalb davon entstanden: ein vcpkg-Binärcache (45 MB, `%LOCALAPPDATA%\vcpkg\archives`) und zusätzliche Crate-Dateien im Cargo-Cache (`%USERPROFILE%\.cargo\registry`). Nichts davon wurde gelöscht; nach Entscheidung 6 (14.3) bleibt es zunächst erhalten.

---

## 17. Stand der Implementierung – Phase 1 (lokale Benutzerverwaltung und Anmeldung)

**Umgesetzt und getestet [V]**

- Zwei Rollen (Objektleiter, Dienstplanverantwortlicher), je höchstens ein aktives Konto, höchstens zwei aktive Konten; Datenbank-Trigger und Keystore erzwingen das unabhängig voneinander. Konten werden nie gelöscht und nie reaktiviert; der Objektleiter kann nicht deaktiviert werden. Ein deaktivierter Dienstplanverantwortlicher wird durch ein **neues** Konto ersetzt, die alte Zeile bleibt als inaktive Zeile bestehen (D6).
- **D1, Variante B:** Je Konto eine Passworthülle im Keystore (`<datenbank>.keystore`): XChaCha20-Poly1305 um den zufälligen 256-Bit-Schlüssel, Hüllenschlüssel per Argon2id (64 MiB, 3 Durchläufe, Parallelität 1, 16 Byte Salz). Konto, Name und Rolle sind als zusätzliche authentifizierte Daten an die Hülle gebunden. **Die Passwortprüfung ist das Entschlüsseln der Hülle**, es gibt keinen Passwort-Hash. Mindestlänge 14 Zeichen. Wiederherstellungshülle per HKDF-SHA256 aus einem 256-Bit-Wiederherstellungsschlüssel (Base32, 14 Gruppen inkl. Prüfgruppe), Anzeige einmalig, Bestätigung durch Eingabe von drei zufällig abgefragten Gruppen, optionaler Klartextexport nur nach ausdrücklicher Risikobestätigung (D4).
- **D2:** Sitzung nur im Backend (`AuthState`), kein Token im Frontend. **D9:** 15 Minuten Inaktivität, Wert aus `app_settings.session_timeout_minutes` (1 bis 240), sonst 15.
- **Rechtematrix:** `security/access.rs` ordnet alle 52 bestehenden und 12 neuen Commands zu; ein Test liest die Handlerliste in `lib.rs` und den Quelltext jedes Commands und bricht ab, wenn ein Command fehlt, falsch geschützt ist oder die Prüfung nach dem ersten Datenbankzugriff steht. Freigeben, Zurückziehen, Benutzerverwaltung sind Objektleiter-only (D3: Prüfung und Prüfbericht für beide Rollen). Der Demo-Command `greet` ist entfernt.
- **Freigabe:** Die Identität kommt aus der Sitzung; `approver`/`actor` sind keine Parameter mehr. Die Transaktion prüft zusätzlich gegen die Datenbank, dass das Konto aktiv und Objektleiter ist. Migration v5 ergänzt nur nullable Identitätsspalten; Altfreigaben bleiben unverändert mit `identity_verified = 0` und der Kennzeichnung „Historischer Eintrag – ursprüngliche Identität nicht verifiziert“.
- Zusätzliche Schutzmaßnahmen: Wartezeit nach Fehlversuchen (1, 2, 4 … 300 s, im Keystore), gleiche Fehlermeldung für unbekannten Benutzer und falsches Passwort, Dummy-Ableitung bei unbekanntem Namen, unveränderliches Sicherheitsprotokoll ohne Geheimnisse, **keine Neueinrichtung, wenn Konten existieren, aber die Schlüsseldatei fehlt** (sonst könnte das Löschen der Datei einen neuen Objektleiter erzeugen).

**Bewusst nicht Teil von Phase 1 [offen]**

- SQLCipher ist **nicht** integriert, die Datenbank ist weiterhin Klartext. Der Datenbankschlüssel wird erzeugt und gesichert, aber noch nicht angewendet.
- Die Windows-DPAPI-Schicht um die Passworthüllen (4.3) fehlt (neue Abhängigkeit, Phase 2). Ohne sie ist eine kopierte `keystore`-Datei offline per Passwortraten angreifbar; der Schutz beruht auf Argon2id und der Mindestlänge.
- Backup/Rückspielung, Rotation des Wiederherstellungsschlüssels, Sicherheitsbereich der Oberfläche und die Einstellung des Timeouts durch den Objektleiter (nur lesen aus `app_settings`).
- Unverschlüsselte Altdateien (D7) und CSP (D8) sind nicht Teil dieser Phase.
- Im Debug-Build ist Argon2id wegen fehlender Optimierung langsam (mehrere Sekunden je Anmeldung); der Release-Build ist deutlich schneller.

---

## 18. Anmeldung per Mitarbeiter-Ausweis (ersetzt den Passwort-Login)

**Stand:** Auf ausdrückliche Vorgabe ersetzt die Ausweis-Anmeldung den Passwort-Login vollständig. Dieser Abschnitt **hebt die Abschnitte 4 bis 6, 7.2 und 17 insoweit auf**, als sie Passwörter, Einrichtung, Wiederherstellung und Benutzerverwaltung beschreiben.

### 18.1 Ablauf

- Der Leser (WaveID/pcProx) arbeitet wie eine Tastatur. Er muss nach der Kennung **Enter** senden.
- Erfasst wird nur auf dem Anmeldebildschirm: ausschließlich 0-9, A-Z, a-z, 4 bis 64 Zeichen, Abschluss mit Enter. Fehlerhafte oder zu lange Übertragungen werden komplett verworfen; Tastenkombinationen und gehaltene Tasten zählen nicht. Die Pause von 2 s verwirft nur Bruchstücke und ist keine Sicherheitsmaßnahme.
- Je Übertragung höchstens ein Anmeldeaufruf; das Backend legt unter einer Sperre höchstens eine Sitzung an.
- Die Oberfläche reicht die Kennung nur durch. Identität, Rolle und Berechtigungen bestimmt allein das Backend. Die Kennung wird nicht protokolliert, gespeichert oder zurückgegeben.
- Sitzung, Inaktivitäts-Timeout (Standard 15 Minuten) und die Rechteprüfung aller Commands sind unverändert.

### 18.2 Testmodus (nur lokale Entwicklung)

Im Testmodus meldet **jeder** gültig übertragene Ausweis als „Testmodus-Admin“ (Rolle Objektleiter) an. Sichtbarer Hinweis: **„TESTMODUS – beliebiger Ausweis meldet als Admin an“**.

**Aktivieren** (PowerShell, im Projektordner):

```powershell
$env:DIENSTPLAN_CARD_TEST_MODE = "1"
# empfohlen: gegen eine Kopie der Datenbank testen
$env:DIENSTPLAN_DB_PATH = "C:\Pfad\zu\einer\Testkopie.db"
npm run tauri dev
```

**Deaktivieren:** App beenden, dann `Remove-Item Env:DIENSTPLAN_CARD_TEST_MODE` (oder ein neues Terminal öffnen) und neu starten. Nur der genaue Wert `1` aktiviert; ohne Variable ist der Testmodus aus, auch beim Entwickeln.

**Achtung:** Ohne `DIENSTPLAN_DB_PATH` arbeitet auch die Entwicklungs-App mit der **echten** Datenbank. Im Testmodus hat dann jede Karte (oder jede passende Tastatureingabe) vollen Zugriff auf die echten Daten.

**Absicherung** (`security/test_mode.rs`, alle Bedingungen nötig): Debug-Build, Tauri-Entwicklungsmodus (`tauri::is_dev()`), Umgebungsvariable `= 1`. Release-Builds enthalten den Einschaltcode nicht; auch `tauri build --debug` schaltet den Testmodus aus. Der Nachweis „Testmodus aktiv“ ist ein nur in diesem Modul erzeugbarer Typ. Das Frontend hat keinen Schalter.

**Bewusste Einschränkung:** Im Testmodus sind **Freigabe und Zurückziehen gesperrt**. Freigaben sind unveränderliche Nachweise; es gibt keine echte Person. Der Testmodus schreibt auch sonst nichts über sich in die Datenbank.

### 18.3 Ohne Testmodus: noch niemand freigeschaltet

Außerhalb des Testmodus meldet nur eine **registrierte, aktive** Karte an (Abschnitt 19). Jede andere wird mit „Dieser Ausweis ist nicht freigeschaltet“ abgewiesen (Protokolleintrag ohne Kennung).

### 18.4 Folgen für Wiederherstellung und Verschlüsselung

- Die Passworthüllen waren die Grundlage von **D1** (Passwort entsperrt den Datenbankschlüssel). Eine Kartenkennung ist kurz, fest und kopierbar; sie taugt **nicht** als Schlüssel. D1 ist mit der Ausweis-Anmeldung nicht umsetzbar.
- `keystore`, `crypto` und `recovery_key` werden nur noch für den einmaligen Erstzugang gebraucht (Abschnitt 19.1): Er prüft die Passworthülle in `dienstplan.keystore` und erneuert die Wiederherstellungshülle. Die Einrichtungs- und Wiederherstellungsansicht ist entfernt, weil es kein Passwort mehr gibt.
- **Vor der SQLCipher-Integration** ist eine neue Entscheidung zum Datenbankschlüssel nötig, z. B. Schutz per Windows-DPAPI (Schutz an das Windows-Konto gebunden, unabhängig vom Ausweis) plus Wiederherstellungsschlüssel für den Gerätewechsel.

### 18.5 Sicherheitsgrenzen der Ausweis-Anmeldung

- Ein Tastatur-Leser ist **nicht von einer Tastatur unterscheidbar**: Wer die Kartennummer kennt, kann sie tippen.
- Viele Ausweise (insbesondere 125-kHz-Karten) sind leicht auslesbar und kopierbar. Es gibt keine PIN als zweiten Faktor (Vorgabe).
- Wer eine fremde Karte hält, ist diese Person. Verlorene Karten werden gesperrt (Abschnitt 19.3).

## 19. Registrierung der Objektleiter-Karte (Schema v6)

### 19.1 Erstzugang (einmalig)

Angeboten nur, wenn **keine** Objektleiter-Karte registriert ist, ein aktives Objektleiter-Konto besteht und der Testmodus aus ist.

1. Früheres Objektleiter-Passwort eingeben. Geprüft wird gegen die vorhandene Passworthülle in `<Datenbank>.keystore`. Fehlversuche bremsen exponentiell (höchstens 300 s) und werden protokolliert.
2. Neue Karte zweimal einlesen; beide Lesungen müssen exakt gleich sein.
3. Ein neuer 256-Bit-Wiederherstellungsschlüssel wird **einmal** angezeigt.
4. Drei zufällige Gruppen eingeben. **Erst jetzt** wird gespeichert: Karte, neue Wiederherstellungshülle (die alte gilt nicht mehr) und Protokolleinträge.

Der Vorgang verfällt nach 5 Minuten. Danach ist der Erstzugang geschlossen, auch wenn Karten später gesperrt werden. Es gibt keinen automatischen Erstkarten-Admin und keinen Karten-Notfallzugang. Das Passwort wird weder gespeichert noch protokolliert und für die weitere Anmeldung nicht gebraucht.

### 19.2 Speicherung

- Tabelle `card_credentials`: Konto, **HMAC-SHA-256** der Kennung, Schlüssel-ID, Status, Zeitpunkte, Urheber, Sperrgrund. Die Kennung selbst wird nie gespeichert.
- HMAC-Schlüssel: 32 zufällige Byte in `<Datenbank>.cardkey`, geschützt mit **Windows DPAPI** (Benutzerkontext). Die Datei wird nie überschrieben.
- Datenbankregeln: Kartenzeilen sind nicht löschbar; nur „aktiv → gesperrt“; höchstens zwei aktive Karten je Konto; die letzte Objektleiter-Karte kann nicht gesperrt werden.
- Die Migration v6 legt nur diese Tabelle an (vorher automatische Sicherung).

### 19.3 Verwaltung („Ausweise“, nur Objektleiter)

Zweitkarte anlernen, Karte ersetzen, Karte sperren – jeweils nach erneutem Vorhalten der **Karte, mit der man angemeldet ist**; neue Karten zweimal. Gesperrte Karten werden nie wieder angenommen. Wird die Karte der laufenden Sitzung ersetzt oder gesperrt, endet die Sitzung.

Verlorene Karte: mit der Zweitkarte anmelden und die verlorene sperren.

### 19.4 Fehlende oder beschädigte Dateien

Fehlt die Datenbank, obwohl Schlüsseldateien oder Sicherungen vorhanden sind, oder ist sie leer oder beschädigt, bleiben Anmeldung und Erstzugang gesperrt; nichts wird neu angelegt. Eine fehlende oder beschädigte Schlüsseldatei wird nicht ersetzt.

### 19.5 Grenzen und offene Punkte

- Der neue Wiederherstellungsschlüssel hat **noch keinen Anwendungsweg**: Sind alle Karten verloren, gibt es derzeit keinen Zugang. Er ist für die spätere Wiederherstellung und Verschlüsselung vorgesehen.
- `<Datenbank>.cardkey` ist an das Windows-Benutzerprofil gebunden. Profilverlust, anderer Rechner oder Verlust der Datei sperrt alle Karten aus.
- Eine frische Installation ohne Objektleiter-Konto kann keine Karte registrieren.
- Karten gibt es nur für den Objektleiter; Konten für Dienstplanverantwortliche werden nicht angelegt.
- Die Passwortbremse des Erstzugangs gilt nur bis zum Neustart; die Schutzwirkung gegen Offline-Angriffe kommt aus Argon2id.
- Die Datenbank ist unverschlüsselt. Wer unter dem Windows-Konto schreiben kann, kann auch Karten eintragen. Die Verschlüsselung ist ein eigenes Folgeprojekt; die Karte ist kein Datenbankschlüssel.
