# Lokaler Betrieb ohne Anmeldung

Die Anwendung ist für eine einzelne lokale Planungsperson ausgelegt. Sie startet
direkt in der Dienstplanansicht; es gibt keine Anmeldung, Registrierung,
Sitzungsverwaltung oder NFC-/Chipkartenerkennung.

## Zugriff und Vertrauensgrenze

- Tauri-Commands zur Planung sind ohne Benutzerkonto und Sitzung aufrufbar.
- Der Zugriffsschutz liegt außerhalb der Anwendung beim Betriebssystemkonto und
  dem lokalen Zugriff auf das Gerät. Die App unterscheidet keine Personen und
  kann Aktionen nicht einer angemeldeten Identität zuordnen.
- Freigaben bleiben ausdrücklich bestätigungspflichtig. Neue Freigaben und
  Rücknahmen werden als „Lokale Planung“ dokumentiert und nicht als persönlich
  verifizierte Identität ausgewiesen. Bereits gespeicherte Freigaben und ihre
  Identitätsangaben bleiben unverändert.
- Die Startprüfung der SQLite-Datenbank bleibt erhalten: eine fehlende oder
  beschädigte bestehende Datenbank wird nicht automatisch ersetzt.

## Datenbank und zurückgelassene Authentifizierungsdaten

Diese Umstellung ändert weder bestehende Daten noch das SQLite-Schema und führt
keine neue Migration ein. Mitarbeiter, Dienste, Freiwünsche, Urlaub,
Berechtigungen und Freigabehistorie bleiben erhalten.

Die bisherigen Tabellen für Konten und Karten (`users`,
`card_credentials`) sowie vorhandene Schlüsseldateien werden nicht gelöscht.
Die App liest diese Tabellen und Schlüsseldateien nicht für Anmeldung oder
Kartenerkennung. Die Start-Sicherheitsprüfung berücksichtigt lediglich, ob
solche Dateien neben einer fehlenden Datenbank liegen, damit sie nicht
versehentlich eine neue leere Datenbank anlegt. Die bestehenden Migrationen
bleiben unverändert; eine Installation mit ausstehenden Schemamigrationen kann
daher weiterhin die schon vorhandene Migrationslogik ausführen.
