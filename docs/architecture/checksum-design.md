# Prüfsummen: Analyse und objektbezogenes Konzept

Status: Konzept aus Phase 1. Der Anwendungscode ist unverändert.

Referenzimplementierung und Tests: [reference-tests/](reference-tests/)

```powershell
node --test docs/architecture/reference-tests/checksum-reference.test.mjs
```

## 1. Was es heute gibt

| Wert | Ort | Zweck | Schlüssel |
|---|---|---|---|
| `base_fingerprint` | Entwurf | „Haben sich die Ausgangsdaten geändert?“ | SHA-256, ohne |
| `fingerprint` | Freigabe | Datenstand zum Freigabezeitpunkt | SHA-256, ohne |
| `content_hash` | Freigabe | Inhalt der freigegebenen Dienste | SHA-256, ohne |
| `PlanningSettings::hash` | Teil von Prüfsumme und Entwurf | Einstellungsstand | SHA-256, ohne |

Quellen: `repository.rs` (`fingerprint`, `fingerprint_for_model`), `release.rs` (`content_hash`), `planning_settings.rs` (`hash`).

Der Entwurfs-Fingerprint ist eine **Aktualitätsprüfung**, kein Manipulationsschutz.

## 2. Algorithmus v1 (vollständig)

Ladefenster: Monat plus 7 Tage davor und danach. `␟` = Byte `0x1F`, `␞` = Byte `0x1E`.

**Basis (alle Modelle)**

| # | Inhalt | Format | Sortierung | Einschränkung heute |
|---|---|---|---|---|
| 1 | Fenster | `von..bis\n` | – | – |
| 2 | Dienste | `ma␟datum␟art␞` | ma, datum, art | nur Fenster |
| 3a | Positionen des Katalogs | `O` + `id\|code\|schicht\|farbe\|bedarf\|aktiv␞` | zusammen mit 3b, 3c: Art, Text | **keine** |
| 3b | Positionsbezug der Dienste | `P` + `ma\|datum\|position␞` | | nur Fenster |
| 3c | Schichtdefinitionen | `S` + `id\|name\|farbe\|beginn\|ende\|tage\|nacht\|aktiv␞` | | **keine** |
| 4 | Genehmigter Urlaub | `V`, dann `ma\|datum\|true/false␞` | ma, Beginn, ID | Fenster; Abschnitt fehlt, wenn leer |
| 5 | Bank-/Versicherungsfeiertage | `K`, dann `datum␞` | Datum | Fenster; fehlt, wenn leer |

**Modell 2:** `SHA-256( Basis-Hex ‖ Regelkennung ␞ [S‖Einstellungs-Hash ␞] Zeilen [H‖Feiertage] )`

- Regelkennung `POSITION_TARGET_RULE` (Konstante im Programm)
- Einstellungs-Hash nur, wenn die Einstellungen vom Standard abweichen
- `B` + `ma|position|erlaubt` und `M` + `id|aktiv|ausgeschlossen` – **alle** Zeilen
- Feiertage `datum|schlüssel␞` im Fenster

**Modell 3 (Übergang):** Basis, höchste Monatsstunden und erlaubte Schichttypen je Mitarbeiter. **Modell 1:** nur Basis.

**Freigabe-Inhalt:** Zeilen `ma|datum|kürzel|position`, binär sortiert, je mit `␞`.

## 3. Befunde

| Nr. | Befund | Folge |
|---|---|---|
| P1 | 3a, 3c, `B`, `M`, Einstellungen, Urlaub und Dienste sind nicht eingegrenzt | Jede Änderung in einem zweiten Objekt lässt Entwürfe des ersten veralten. **Mit dem unveränderten Rust-Code nachgewiesen** (Test „Befund“) |
| P2 | `mark_open_drafts_stale` (Katalogänderung) setzt **alle** offenen Entwürfe veraltet; `mark_applied` filtert nur nach Jahr und Monat | Auch ohne Prüfsumme würden Objekte sich beeinflussen; beide brauchen `site_id` |
| P3 | Nicht erfasst: Wünsche, Dienste vor dem Fenster (Fairness-Rückblick bis 36 Monate), Namen, Vertragsart (Modell 2), Positions-Schnappschüsse und Notizen der Dienste | Änderungen daran lassen Entwürfe nicht veralten. Die Notiz „Automatisch aus Freiwunsch“ wirkt auf die Planung, aber nicht auf die Prüfsumme |
| P4 | Trennzeichen `\|` wird nicht maskiert | Unterschiedliche Inhalte können denselben Wert ergeben (Test nachgewiesen) |
| P5 | Werte sind als SQLite-Text verkettet (`1`/`0`, in `V` dagegen `true`/`false`) und binär sortiert | Eine naive PostgreSQL-Abfrage (Booleans, andere Sortierung) bricht alle bestehenden Werte |
| P6 | Der Einstellungs-Hash entsteht aus der **neu serialisierten** Programmstruktur, nicht aus dem gespeicherten Text | Ein neues Einstellungsfeld ändert den Hash aller gespeicherten, abweichenden Einstellungen und lässt Entwürfe veralten |
| P7 | Keine Prüfsumme ist schlüsselgebunden; `content_hash` wird beim Lesen nicht nachgerechnet | Wer die Datenbank ändern kann, kann die Werte mitändern; Abweichungen im Abbild fallen nicht auf |
| P8 | `content_hash` deckt weder Mitarbeitername noch Freigebenden, Zeit oder Objekt ab | |

## 4. Konzept

### 4.1 Eingrenzung (wichtigste Änderung)

Vor jeder Berechnung wird der Datenbestand auf **ein Objekt** eingegrenzt:

| Eingabe | Regel |
|---|---|
| Dienste | `shifts.site_id` |
| Schichten, Positionen | `site_id` |
| Mitarbeiter | mit **zählender** Zuordnung zum Objekt (Abschnitt 4.1.1) |
| Berechtigungen | Positionen des Objekts, nur Mitarbeiter mit zählender Zuordnung |
| Urlaub | nur Mitarbeiter mit zählender Zuordnung |
| Einstellungen, Bundesland, Bankfeiertage | des Objekts |

Die Eingrenzung ändert **nicht** das Format. Für das migrierte Objekt umfasst sie den gesamten bisherigen Bestand, also entsteht dieselbe Bytefolge. Die Referenztests belegen das: Bei zwei Objekten ergibt die eingegrenzte v1-Berechnung für Objekt A exakt den Wert, den der heutige Rust-Code für A allein liefert.

#### 4.1.1 Zählende Objektzuordnungen (Entscheidung K3)

**Verbindliche Entscheidung:**

> „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“

Eine Zuordnung, die diese Bedingung erfüllt, heißt hier **zählend**. Zuordnungen werden nicht gelöscht, sondern beendet (`ended_at`) oder befristet (`valid_from`, `valid_to`). Ohne diese Regel bliebe ein Entwurf „aktuell“, obwohl jemand das Objekt verlassen hat.

Nichts davon ist implementiert. Das Referenzmodell `scope()` und die Referenztests setzen die Entscheidung **noch nicht** um: Sie berücksichtigen jede Zuordnung. Das ist vor Phase 3 nachzuholen.

#### 4.1.2 Offene Detailfragen zur technischen Umsetzung von K3

Die Entscheidung selbst steht fest. Die folgenden Punkte legt ihr Wortlaut nicht fest; sie sind **[offen]** und vor der Umsetzung zu klären.

| Nr. | Frage |
|---|---|
| K3-D1 | Woran ist eine **aktive** Zuordnung technisch zu erkennen (etwa `ended_at` leer), und auf welchen Zeitpunkt bezieht sich das? |
| K3-D2 | Wie wirkt ein **global inaktiver** Mitarbeiter mit nicht beendeter Zuordnung? Heute geht er mit `aktiv = 0` in v1 ein. Fiele er weg, änderten sich bestehende v1-Werte, sofern es solche Mitarbeiter im Bestand gibt. |
| K3-D3 | Was ist der **jeweilige Planungszeitraum**: der Kalendermonat oder das Ladefenster (Abschnitt 1, Monat plus 7 Tage davor und danach)? |
| K3-D4 | Wann ist eine Zuordnung **im Zeitraum gültig**: wenn sie ihn ganz abdeckt oder schon bei einzelnen Tagen? Wie zählt ein leeres `valid_from` oder `valid_to`? |
| K3-D5 | Bleiben vorhandene Dienste eines Objekts (`shifts.site_id`) Teil der Prüfsumme, wenn die Zuordnung der Person nicht zählt? |
| K3-D6 | Die Gültigkeitsdaten stehen nicht in der v1-Bytefolge. Soll v2 sie zusätzlich kodieren, und sollen Übernahme und Freigabe die Gültigkeit je Diensttag prüfen? |

**Unabhängig davon vorgesehen:** Übernommene und verworfene Entwürfe werden nicht neu bewertet (Abschnitt 4.3). Beim Import erhalten alle Zuordnungen weder `ended_at` noch Befristung. Ob damit alle v1-Werte gleich bleiben, hängt auch von K3-D2 ab.

### 4.2 Gemeinsam eingesetzte Mitarbeiter

Zwei Ziele stehen hier gegeneinander: Objekte sollen sich nicht beeinflussen, aber niemand darf doppelt oder ohne Ruhezeit eingeplant werden.

**[Vorschlag]**
- Dienste anderer Objekte gehen **nicht** in die Prüfsumme ein.
- Generator und Prüfung erhalten sie als anonyme feste Belegung (Zeitraum, Stunden, Nachtkennzeichen), damit Ruhezeiten und Höchststunden stimmen.
- Übernahme und Freigabe prüfen diese Belegung **in derselben Transaktion** erneut. Ein Konflikt blockiert mit klarer Meldung, macht den Entwurf aber nicht für alle veraltet.

Genehmigter Urlaub und die globale Aktivität eines Mitarbeiters wirken in jedem seiner Objekte. Das ist gewollt.

### 4.3 Historische Werte

- Jeder gespeicherte Wert bekommt `fingerprint_algorithm = 1` und bleibt **unverändert**.
- Offene v1-Entwürfe werden weiter mit v1 geprüft.
- „Erneut prüfen“ stellt einen Entwurf bewusst auf v2 um; alter und neuer Wert kommen ins Änderungsprotokoll.
- Neue Entwürfe und Freigaben nutzen v2, sobald v2 freigegeben ist. Der v1-Code bleibt als eingefrorenes Modul zum Nachprüfen erhalten.
- Übernommene und verworfene Entwürfe werden nicht neu bewertet.
- Referenzstand: Januar 2027 stimmt überein und ist der Pflichttest. Dezember 2026 weicht nach der Übernahme erwartungsgemäß ab. Februar 2027 (verworfen) weicht ab; Ursache nicht untersucht.

**Voraussetzungen, damit v1 nach der Migration gültig bleibt:** alle Mitarbeiter einschließlich inaktiver dem Objekt zugeordnet (ohne `ended_at` und ohne Befristung); IDs unverändert; Einstellungen, Bundesland und Bankfeiertage übernommen; Kodierung `1`/`0` und binäre Sortierung; Regelkennung und Einstellungsstruktur unverändert, solange v1-Entwürfe offen sind.

### 4.4 v2

- Kennung `dienstplan:basis`, Version 2, **Objekt-ID**, Jahr, Monat, Regelkennung, Einstellungs-Hash
- Jeder Wert längenpräfigiert (behebt P4), jeder Abschnitt benannt, auch wenn leer
- Berechnung ausschließlich im Rust-Code aus typisierten Werten, nie durch Verkettung in SQL
- Gleiche fachliche Eingaben wie v1, damit sich das Verhalten nicht unbemerkt ändert

**[offen]** Sollen v2 zusätzlich Wünsche, Positions-Schnappschüsse und den Fairness-Rückblick erfassen (P3)? Das macht die Prüfung strenger, lässt aber häufiger Entwürfe veralten.

### 4.5 Manipulationsschutz

Getrennt von der Aktualitätsprüfung:

- **Siegel je Freigabe:** HMAC-SHA-256 über Kopfdaten (Objekt, Monat, Version, Freigebender, Zeit, Vorgängersiegel) und alle Positionen. Schlüssel außerhalb der Datenbank, mit Schlüssel-ID für Wechsel.
- Siegel und `content_hash` werden beim Anzeigen und in einem täglichen Prüflauf nachgerechnet.
- **Verkettetes Änderungsprotokoll** (`prev_hash`, `entry_hash`).
- Datenbankrechte und Trigger verhindern Änderungen an Abbildern.
- Historische Freigaben erhalten **kein** nachträgliches Siegel, das Echtheit vortäuschen würde. Möglich ist ein ausdrücklich so bezeichnetes „Importsiegel“, das nur Unverändertheit seit dem Import belegt.

**Grenze:** Wer Root auf dem Server hat und den Schlüssel lesen kann, kann fälschen. Dagegen hilft nur eine zusätzliche Ablage der Siegel außerhalb des Servers.

## 5. Referenztests

| Geforderter Fall | Test |
|---|---|
| 1 Zwei Objekte | „Fall 1“ |
| 2 Änderung in A | „Fälle 2 und 3“ |
| 3 B unverändert | „Fälle 2 und 3“ |
| 4 Mitarbeiterzuordnungen | zwei Tests „Fall 4“ |
| 5 Schichtdefinitionen | „Fall 5“ |
| 6 Historische SQLite-Entwürfe | zwei Tests „Fall 6“, einer davon optional gegen eine Datenbankkopie |
| 7 Wiederherstellung aus Sicherung | „Fall 7“ |

Stand 05.12.2026: **12 von 12 bestanden**, mit `REFERENCE_DB` auf die Phase-0-Sicherung (ohne diese Variable 11, einer übersprungen).

**Was die Tests belegen und was nicht:** Die Vergleichswerte in der Testdatei wurden mit dem unveränderten Rust-Code in einer Wegwerfkopie berechnet. Die Tests prüfen ein **Referenzmodell** in JavaScript, nicht den künftigen Server. Fall 7 simuliert die Wiederherstellung im Speicher; eine echte `pg_dump`-Rückspielung folgt mit PostgreSQL. Die Vergleichsdaten enthalten genau einen Urlaubszeitraum und einen Bankfeiertag; Modell 1 und 3 sind nicht nachgebildet. In der Umsetzungsphase werden dieselben Fälle und Daten als Rust-Tests gegen PostgreSQL übernommen.
