# Updates: Einrichtung und Veröffentlichung

## So funktioniert es

```
OranjeDev/Dienstplan (privat)          OranjeDev/Dienstplan-Releases (öffentlich)
  Tag v1.2.3                             Release v1.2.3 (erst Entwurf)
    → GitHub Actions: testen,              dienstplan_1.2.3_x64-setup.exe
      bauen, signieren, prüfen    ──────►  dienstplan_1.2.3_x64-setup.exe.sig
                                           latest.json
                                                  ▲
                                      installierte Programme lesen hier
```

- Die App fragt `…/Dienstplan-Releases/releases/latest/download/latest.json` ab. Sie enthält **kein** Token.
- Jede Installationsdatei muss mit dem privaten Signaturschlüssel signiert sein. Die App prüft das mit dem öffentlichen Schlüssel aus `src-tauri/tauri.conf.json` und lehnt alles andere ab. Auch die Versionsnummer ist mitsigniert (`requireSignedVersion`), damit sich keine alte Datei als neue Version ausgeben lässt.
- Gesucht wird auf Knopfdruck und, abschaltbar, beim Programmstart. Installiert wird nur nach Bestätigung.
- Alles im Release-Repository ist **für jeden herunterladbar**.

## Einmalige Einrichtung

Die Befehle sind für PowerShell im Projektordner geschrieben.

### 1. Release-Repository anlegen

1. <https://github.com/new> öffnen: Owner `OranjeDev`, Name `Dienstplan-Releases`, **Public**.
2. **„Add a README file“ anhaken.** Ohne einen ersten Commit lässt sich dort kein Release anlegen.

In dieses Repository gehört nichts außer der README und den Releases.

### 2. Signaturschlüssel erzeugen

```powershell
New-Item -ItemType Directory -Force "$HOME\.tauri"
npm run tauri signer generate -- -w "$HOME\.tauri\dienstplan.key"
```

Beim Nachfragen ein **starkes Passwort** vergeben. Es entstehen:

| Datei | Inhalt | Wohin |
|---|---|---|
| `dienstplan.key` | **privater** Schlüssel | GitHub-Secret und Sicherungskopie, nie ins Repository |
| `dienstplan.key.pub` | öffentlicher Schlüssel | in `tauri.conf.json` |

**Sicher aufbewahren:** Schlüsseldatei und Passwort in einen Passwortmanager legen und zusätzlich auf einem getrennten, verschlüsselten Datenträger sichern. Nicht per E-Mail oder Chat verschicken.

- **Schlüssel oder Passwort verloren:** Installierte Programme nehmen keine Updates mehr an. Dann muss auf jedem Rechner ein neuer Installer mit neuem öffentlichem Schlüssel von Hand installiert werden.
- **Schlüssel in fremde Hände geraten:** Secret entfernen, neuen Schlüssel erzeugen, auf allen Rechnern von Hand neu installieren und den Zugriff auf GitHub-Konto und Token prüfen.

### 3. Öffentlichen Schlüssel eintragen

Den Inhalt von `dienstplan.key.pub` (eine lange Zeile) in `src-tauri/tauri.conf.json` unter `plugins.updater.pubkey` einfügen und committen.

```powershell
Get-Content "$HOME\.tauri\dienstplan.key.pub"
```

Solange das Feld leer ist, bricht der Release-Workflow ab, und die App kann kein Update installieren.

### 4. Token für das Release-Repository

<https://github.com/settings/personal-access-tokens/new> (Fine-grained token):

- **Resource owner:** `OranjeDev`
- **Expiration:** z. B. 1 Jahr, Termin im Kalender notieren
- **Repository access:** „Only select repositories“ → **nur** `Dienstplan-Releases`
- **Permissions → Repository → Contents:** „Read and write“ (Metadata „Read-only“ kommt automatisch dazu, sonst nichts)

### 5. Secrets im privaten Repository hinterlegen

```powershell
Get-Content -Raw "$HOME\.tauri\dienstplan.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo OranjeDev/Dienstplan
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo OranjeDev/Dienstplan   # fragt nach dem Wert
gh secret set RELEASES_REPO_TOKEN --repo OranjeDev/Dienstplan                  # fragt nach dem Wert
gh secret list --repo OranjeDev/Dienstplan
```

Alternativ: Repository → Settings → Secrets and variables → Actions.

Wer in `OranjeDev/Dienstplan` Workflows ändern und pushen darf, kann diese Secrets nutzen. Schreibrechte daher sparsam vergeben und das GitHub-Konto mit Zwei-Faktor-Anmeldung schützen.

## Neue Version veröffentlichen

1. **Version anheben**, überall gleich:
   - `npm version 1.2.3 --no-git-tag-version` (ändert `package.json` und `package-lock.json`)
   - `version` in `src-tauri/tauri.conf.json`
   - `version` in `src-tauri/Cargo.toml`, danach `cargo check --manifest-path src-tauri/Cargo.toml` (aktualisiert `Cargo.lock`)
2. **Release-Notizen** in `release-notes/v1.2.3.md` schreiben. Der Text ist **öffentlich** und erscheint in der App als reiner Text (Markdown wird nicht gestaltet). Keine Namen oder internen Details.
3. **Prüfen:** `node scripts/release/check-release.mjs v1.2.3`
4. Committen, nach `main` pushen, dann taggen:
   ```powershell
   git tag v1.2.3
   git push origin v1.2.3
   ```
5. Unter *Actions → Release* warten, bis der Lauf grün ist.
6. In `Dienstplan-Releases` → *Releases* den **Entwurf** prüfen (drei Dateien) und **„Publish release“** wählen, mit „Set as the latest release“, **nicht** als „Pre-release“. Erst jetzt sehen die installierten Programme die Version.

Die Release-Beschreibung auf GitHub nachträglich zu ändern, ändert **nicht** den Text in der App; der steht in `latest.json`.

**Lauf fehlgeschlagen?** Ursache beheben. Wurde noch nichts veröffentlicht, das Tag löschen (`git push origin :refs/tags/v1.2.3` und `git tag -d v1.2.3`), ggf. auch den Entwurf, und neu taggen. Eine bereits veröffentlichte Version nie ersetzen, sondern eine höhere Nummer vergeben.

**Fehlerhafte Version veröffentlicht?** Ältere Versionen werden nicht als Update angeboten. Den Fehler in einer höheren Version beheben. Das fehlerhafte Release kann man auf „Pre-release“ setzen, damit es nicht weiter verteilt wird.

## Erstinstallation und Probelauf

Die erste Version muss auf jedem Rechner von Hand installiert werden: `…-setup.exe` aus dem Release-Repository herunterladen und ausführen. Installiert wird pro Windows-Benutzer, ohne Administratorrechte.

Windows SmartScreen warnt wahrscheinlich vor einem „unbekannten Herausgeber“, weil der Installer keine Windows-Codesignatur hat. Die Updater-Signatur ist davon unabhängig.

**Vor der Verteilung auf mehrere Rechner** den ganzen Weg einmal durchspielen:

1. Version 0.1.0 veröffentlichen und installieren.
2. Testdaten anlegen und die automatische Suche einmal umschalten.
3. Version 0.1.1 veröffentlichen.
4. In der App unter *Einstellungen → Updates* suchen und installieren.
5. Kontrollieren: neue Version angezeigt, Daten und Einstellung unverändert.

## Daten beim Update

| Was | Ort |
|---|---|
| Programm | `%LOCALAPPDATA%\dienstplan` |
| Datenbank und Sicherungen | `%APPDATA%\de.dienstplan.app` |
| Oberflächeneinstellungen | `%LOCALAPPDATA%\de.dienstplan.app` |

- Ein Update ersetzt nur das Programm. Braucht die neue Version ein neues Datenbankschema, wird beim ersten Start vorher eine Sicherung unter `backups` angelegt.
- Die Kennung `de.dienstplan.app` und der Produktname dürfen **nicht** geändert werden, sonst findet die App ihre Daten nicht wieder.
- Beim **manuellen** Deinstallieren gibt es das Kästchen „Anwendungsdaten löschen“. Angehakt löscht es die Datenbank samt Sicherungen. Beim Update passiert das nie.
- `npm run tauri dev` und das installierte Programm nutzen **dieselbe Datenbank**. Für Entwicklung mit Testdaten `DIENSTPLAN_DB_PATH` auf eine andere Datei setzen.
- Jede Installation hat ihre eigene Datenbank; Updates gleichen keine Daten zwischen Rechnern ab.

## Mitarbeiterdaten in Releases

Neue Installationen starten ohne Mitarbeiter. Der Release-Workflow durchsucht den entpackten Installer, die EXE, das Frontend und `latest.json` nach den Namen aus `src/data/employees.seed.json` und bricht bei einem Treffer ab.

- Die Datei bleibt im **privaten** Repository und dient nur noch als Prüfliste. Neue Personen dort ergänzen, wenn sie mitgeprüft werden sollen; Namen, die nur in der Datenbank stehen, kennt die Prüfung nicht.
- Keine Namen in Code, Oberflächentexte oder Release-Notizen schreiben.
- Ein Nachname, der zufällig auch ein Wort im Programm ist, kann einen Fehlalarm auslösen. Der Workflow nennt dann die Datei, nicht den Namen.
- Nur Installer aus dem Workflow veröffentlichen. Lokal gebaute Dateien können Pfade mit deinem Windows-Benutzernamen enthalten.

## Fehlermeldungen in der App

| Meldung | Häufige Ursache |
|---|---|
| Keine Update-Informationen gefunden | Noch kein veröffentlichtes Release, oder es ist noch ein Entwurf |
| Update-Server nicht erreichbar | Kein Internet, Proxy oder Firewall blockiert `github.com` |
| Signatur konnte nicht bestätigt werden | Mit anderem Schlüssel signiert oder Datei verändert. **Nicht umgehen**, Ursache klären |
| Entwicklungsmodus (Hinweis) | In `tauri dev` sind Installation und automatische Suche abgeschaltet |

## Lokal bauen

`npm run tauri build` erzeugt einen unsignierten Installer ohne Update-Artefakte und braucht keinen Schlüssel. Signierte Artefakte entstehen nur mit `--config src-tauri/tauri.release.conf.json` (so macht es der Workflow).

## Wartung

- `tauri-plugin-updater` ist in `Cargo.toml` und `package.json` auf `~2.12` festgelegt, passend zu Tauri 2.11.6. Neuere Plugin-Versionen verlangen Tauri 2.12; beides dann gemeinsam anheben.
- GitHub Actions in privaten Repositories verbrauchen das Minutenkontingent des Kontos; Windows-Läufe zählen dabei höher als Linux-Läufe.
