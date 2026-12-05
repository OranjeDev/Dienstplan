# Prüfsummen: Analyse und objektbezogenes Konzept

Status: Konzept aus Phase 1; Abschnitt 4 an den [Entscheidungsbericht](phase-2-decision-record.md) angepasst (E.4, 05.12.2026). Der Anwendungscode ist unverändert. Die Abschnitte 1–3 beschreiben den heutigen Stand der lokalen App.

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

Die Befunde beschreiben die heutige lokale App. Wie der Server damit umgehen soll, steht in Abschnitt 4.

| Nr. | Befund | Folge |
|---|---|---|
| P1 | 3a, 3c, `B`, `M`, Einstellungen, Urlaub und Dienste sind nicht eingegrenzt | Jede Änderung in einem zweiten Objekt lässt Entwürfe des ersten veralten. **Mit dem unveränderten Rust-Code nachgewiesen** (Test „Befund“) |
| P2 | `mark_open_drafts_stale` (Katalogänderung) setzt **alle** offenen Entwürfe veraltet; `mark_applied` filtert nur nach Jahr und Monat | Auch ohne Prüfsumme würden Objekte sich beeinflussen; beide brauchen `site_id` |
| P3 | Nicht erfasst: Wünsche, Dienste vor dem Fenster (Fairness-Rückblick bis 36 Monate), Namen, Vertragsart (Modell 2), Positions-Schnappschüsse und Notizen der Dienste | Änderungen daran lassen Entwürfe nicht veralten. In der lokalen App wirkt die Notiz „Automatisch aus Freiwunsch“ auf die Planung, aber nicht auf die Prüfsumme. Im Server entscheidet stattdessen `origin` (4.4.1) |
| P4 | Trennzeichen `\|` wird nicht maskiert | Unterschiedliche Inhalte können denselben Wert ergeben (Test nachgewiesen) |
| P5 | Werte sind als SQLite-Text verkettet (`1`/`0`, in `V` dagegen `true`/`false`) und binär sortiert | Eine naive PostgreSQL-Abfrage (Booleans, andere Sortierung) bricht alle bestehenden Werte |
| P6 | Der Einstellungs-Hash entsteht aus der **neu serialisierten** Programmstruktur, nicht aus dem gespeicherten Text | Ein neues Einstellungsfeld ändert den Hash aller gespeicherten, abweichenden Einstellungen und lässt Entwürfe veralten |
| P7 | Keine Prüfsumme ist schlüsselgebunden; `content_hash` wird beim Lesen nicht nachgerechnet | Wer die Datenbank ändern kann, kann die Werte mitändern; Abweichungen im Abbild fallen nicht auf |
| P8 | `content_hash` deckt weder Mitarbeitername noch Freigebenden, Zeit oder Objekt ab | |

## 4. Konzept

Abschnitt 4 gibt für die genannten Punkte den Stand des [Entscheidungsberichts](phase-2-decision-record.md) wieder. **Weicht etwas ab, gilt der Bericht.** Nichts davon ist implementiert.

### 4.1 Eingrenzung (wichtigste Änderung)

Vor jeder Berechnung wird der Datenbestand auf **ein Objekt** und einen **Planungsmonat** eingegrenzt:

| Eingabe | Regel |
|---|---|
| Dienste und Positionsbezüge | alle mit `shifts.site_id` = Objekt im Ladefenster, unabhängig davon, ob die Zuordnung der Person zählt (D5) |
| Schichten, Positionen | `site_id` |
| Mitarbeiter | mit **zählender** Zuordnung zum Objekt (Abschnitt 4.1.1) |
| Berechtigungen | Positionen des Objekts, nur Mitarbeiter mit zählender Zuordnung |
| Urlaub | nur Mitarbeiter mit zählender Zuordnung |
| Einstellungen, Bundesland, Bankfeiertage | des Objekts |

Die Eingrenzung ändert **nicht** das Format von v1. Für das migrierte Objekt umfasst sie den gesamten bisherigen Bestand, also entsteht dieselbe Bytefolge. Die Referenztests belegen das für die Eingrenzung nach Objekt, noch nicht nach Zuordnungszeiträumen: Bei zwei Objekten ergibt die eingegrenzte v1-Berechnung für Objekt A exakt den Wert, den der heutige Rust-Code für A allein liefert.

Auch das ausdrückliche Veralten ist auf das Objekt begrenzt: Änderungen an Zuordnungen, Katalog und Objekteinstellungen lassen nur offene Entwürfe **dieses** Objekts veralten (D6 Regel 3, B1, B14; behebt P2).

#### 4.1.1 Zählende Objektzuordnungen (K3, umgesetzt nach D1–D6)

**Verbindliche Entscheidung:**

> „Nur aktive und im jeweiligen Planungszeitraum gültige Objektzuordnungen fließen in die Prüfsumme ein.“

Eine Zuordnung, die diese Bedingung erfüllt, heißt hier **zählend**.

**Zuordnung und Zuordnungszeitraum** (D1): `employee_site_assignments` ist die dauerhafte Verbindung Person–Objekt. Die Gültigkeit steht in `employee_site_assignment_periods`, mit einem oder mehreren Zeiträumen je Zuordnung.

| Begriff | Bedingung am Zeitraum |
|---|---|
| **aktiv** | nicht storniert: `revoked_at IS NULL` |
| **im Planungszeitraum gültig** (D4) | `[valid_from, valid_to]` enthält mindestens einen Kalendertag des Planungsmonats; beide Grenzen zählen mit, leer bedeutet unbegrenzt |
| **an einem Tag d gültig** | aktiv und `COALESCE(valid_from, '-infinity') <= d <= COALESCE(valid_to, 'infinity')` |

- **Zählend** ⇔ es gibt einen Zeitraum mit `revoked_at IS NULL` und `COALESCE(valid_from, '-infinity') <= period_end` und `COALESCE(valid_to, 'infinity') >= period_start`.
- **Planungszeitraum** ist der Kalendermonat des Entwurfs bzw. der Freigabe, nicht das Ladefenster (D3). Das Ladefenster bleibt ein reiner Lesebereich.
- `ended_at` ist nur ein Abschlussvermerk. Es geht in **keine** dieser Bedingungen ein und ersetzt nie die zeitliche Prüfung. Eine spätere Beendigung macht früher rechtmäßig geleistete Dienste nicht ungültig.
- „Aktiv“ bezieht sich auf die Zuordnung, nicht auf `employees.active` (D2). Global inaktive Mitarbeiter mit zählender Zuordnung bleiben mit `aktiv = 0` enthalten.
- Eine Person geht in die Abschnitte `M`, `B` und `V` genau einmal ein, auch wenn mehrere Zeiträume den Monat berühren.
- Maßgeblich ist der Datenstand der Transaktion, die die Prüfsumme berechnet. Die Uhrzeit wird nicht ausgewertet.

**Prüfung je Tag** (D6 Regel 2): Übernahme und Freigabe prüfen **jeden** Eintrag des Monats im Entwurf bzw. Plan dieses Objekts (Arbeitsdienst, „Frei“, „Urlaub“, „Krank“) gegen die Gültigkeit am Tag. Ein Verstoß blockiert (`ASSIGNMENT_NOT_VALID_ON_DAY`). Der Generator plant außerhalb der Gültigkeit nicht ein, die manuelle Bearbeitung weist solche Einträge sofort ab.

**Änderungen an Zuordnungen:**
- Jede Änderung an einer Zuordnung oder einem Zeitraum (Anlegen, Gültigkeit, Befristen, Beenden, Reaktivieren, Stornieren, Ausschluss, Stammobjekt) lässt die offenen Entwürfe dieses Objekts in derselben Transaktion **ausdrücklich** veralten, auch v1-Entwürfe (D6 Regel 3). Das ist nötig, weil v1 keine Gültigkeitsdaten enthält.
- Die Schutzregeln (D6 Regel 4: vorhandene Einträge, freigegebene Monate, rückwirkende Grenzen, Stornieren, Befugnisse, offene Wünsche) und die Gleichzeitigkeit (D6 Regel 5: SERIALIZABLE, feste Sperrreihenfolge) stehen vollständig im Bericht und werden hier nicht wiederholt.

Das Referenzmodell `scope()` und die Referenztests setzen die zählende Zuordnung **noch nicht** um: Sie berücksichtigen jede Zuordnung. Die Umstellung auf Zeiträume ist für Phase 3 vorgesehen (Bericht E.1).

#### 4.1.2 Detailfragen zu K3 (entschieden)

Die früher offenen Punkte sind entschieden. Begründungen, verworfene Alternativen und Tests stehen im Bericht, Abschnitt B.1.

| Nr. | Frage | Entscheidung |
|---|---|---|
| K3-D1 | Woran ist eine aktive Zuordnung erkennbar, und auf welchen Zeitpunkt bezieht sich das? | nicht storniert (`revoked_at` leer); Datenstand der berechnenden Transaktion |
| K3-D2 | Wie wirkt ein global inaktiver Mitarbeiter? | bleibt bei zählender Zuordnung enthalten, mit `aktiv = 0` |
| K3-D3 | Was ist der jeweilige Planungszeitraum? | der Kalendermonat |
| K3-D4 | Wann ist eine Zuordnung im Zeitraum gültig? | schon bei einem Kalendertag; leere Grenzen sind unbegrenzt |
| K3-D5 | Bleiben Dienste enthalten, wenn die Zuordnung nicht zählt? | ja |
| K3-D6 | Soll v2 die Gültigkeit kodieren und je Tag geprüft werden? | beides: Abschnitt `Z` in v2 (4.4) und Prüfung je Tag (4.1.1) |

**Unabhängig davon:** Übernommene und verworfene Entwürfe werden nicht neu bewertet (Abschnitt 4.3). Beim Import erhält jede Person, auch eine inaktive, eine Zuordnung mit genau einem Zeitraum, bei dem `valid_from`, `valid_to`, `ended_at` und `revoked_at` leer sind. Damit zählen alle in jedem Monat, und die v1-Bytefolge bleibt gleich. Ein leeres `valid_from` entsteht später nur durch eine dokumentierte Importkorrektur (Bericht B.5 KA11).

### 4.2 Gemeinsam eingesetzte Mitarbeiter

Zwei Ziele stehen hier gegeneinander: Objekte sollen sich nicht beeinflussen, aber niemand darf doppelt oder ohne Ruhezeit eingeplant werden. Entschieden ist (F1, F4, F5):

- Dienste anderer Objekte gehen **nicht** in die Prüfsumme ein.
- Generator und Prüfung erhalten sie als **anonyme feste Belegung** mit Datum, Beginn, Dauer und Nachtkennzeichen, ohne Objekt, Position, Art oder Notiz. „Urlaub“ und „Krank“ anderer Objekte erscheinen als „abwesend“ ohne Art, „Frei“ als „anderweitig belegt“.
- Je Person und Kalendertag gibt es objektübergreifend genau einen produktiven Eintrag, auch „Frei“.
- Übernahme und Freigabe prüfen diese Belegung in **derselben SERIALIZABLE-Transaktion** erneut, unter Sperre der Mitarbeiterzeile. Ein Konflikt blockiert mit einer Meldung ohne fremden Objektnamen und lässt den Entwurf **nicht** veralten.
- Ruhezeit, Nachtblöcke, Arbeitstage am Stück, Dienste je ISO-Woche und Höchststunden im Monat gelten objektübergreifend, Fairness je Objekt. Maßgeblich ist der Höchstwert des Stammobjekts. Er geht nicht in die Prüfsumme anderer Objekte ein und wird bei Übernahme und Freigabe erneut geprüft.

Genehmigter Urlaub und die globale Aktivität eines Mitarbeiters sind Eingaben jedes Objekts, in dem seine Zuordnung zählt.

Offene Abwesenheitshinweise (B5) gehören nicht zu den Eingaben von v2 (4.4). Sie werden nur bei der **Freigabe** geprüft: Steht am betroffenen Tag ein Arbeitsdienst, blockiert ein offener Hinweis die Freigabe (`ABSENCE_NOTICE_OPEN`). Die Entwurfsübernahme prüft diese Hinweise nicht, und der Generator berücksichtigt sie nicht (B5, Bericht D.9).

### 4.3 Historische Werte

- Jeder gespeicherte Wert bekommt `fingerprint_algorithm = 1` und bleibt **unverändert**.
- Offene v1-Entwürfe werden weiter mit v1 geprüft.
- „Erneut prüfen“ stellt einen Entwurf bewusst auf v2 um; alter und neuer Wert kommen ins Änderungsprotokoll. Das Kennzeichen „aus Wunsch“ stammt dabei aus `origin` (4.4).
- v2 wird zusammen mit `origin` eingeführt (Phase 3). Neue Entwürfe und Freigaben nutzen v2, sobald v2 freigegeben ist. Der v1-Code bleibt als eingefrorenes Modul zum Nachprüfen erhalten.
- Eine künftige Änderung der Definition ist eine neue Version (v3), nie eine Umdeutung von v2.
- Übernommene und verworfene Entwürfe werden nicht neu bewertet.
- Referenzstand: Januar 2027 stimmt überein und ist der Pflichttest. Dezember 2026 weicht nach der Übernahme erwartungsgemäß ab. Februar 2027 (verworfen) weicht ab; Ursache nicht untersucht.

**Voraussetzungen, damit v1 nach der Migration gültig bleibt:** alle Mitarbeiter einschließlich inaktiver dem Objekt zugeordnet, mit dem Importzeitraum aus 4.1.2; IDs unverändert; Einstellungen, Bundesland und Bankfeiertage übernommen; Kodierung `1`/`0` und binäre Sortierung; Regelkennung und Einstellungsstruktur unverändert, solange v1-Entwürfe offen sind.

### 4.4 v2

**Inhalt** (F17):
- Kennung `dienstplan:basis`, Version 2
- Objekt-ID, Jahr, Monat, Planungsmodell, Regelkennung, Einstellungs-Hash
- alle fachlichen Eingaben von v1, eingegrenzt nach D1–D5
- Abschnitt `Z` (D6): je zählendem Zeitraum `employee_id`, `valid_from` und `valid_to` (jeweils mit eigenem Leer-Kennzeichen) sowie `is_home` und `exclude_from_auto_planning`. Sortierung binär nach `employee_id`, dann `valid_from` (leer zuerst), dann `valid_to` (leer zuletzt). `ended_at` wird nicht kodiert, stornierte Zeiträume erscheinen nicht.
- je Eintrag das Kennzeichen „aus Wunsch“ = `origin = 'freiwunsch'` (`1`/`0`)

**Kodierung:**
- Jeder Wert längenpräfixiert (behebt P4), jeder Abschnitt benannt, auch wenn er leer ist
- Berechnung ausschließlich im Rust-Code aus typisierten Werten, nie durch Verkettung in SQL
- Der Einstellungs-Hash entsteht aus dem **gespeicherten JSON-Text** (`site_settings.value` als `text` mit `CHECK (value IS JSON)`), nicht aus der neu serialisierten Struktur (behebt P6 für v2). Ohne Zeile geht ein festes Kennzeichen „Vorgabe“ ein.

**Nicht in v2:** Wünsche, Positions-Schnappschüsse, Namen, Notizen und der Fairness-Rückblick vor dem Ladefenster. Damit ist die frühere offene Frage zu P3 entschieden.

**Lieferung vor Phase 3** (keine offene Entscheidung, F17): Die bytegenaue v2-Spezifikation (Abschnittsfolge, Kodierung, Sortierung, Eingaben von `wishes_hash`) mit Testvektoren wird zusammen mit dem SQL nach K11 zur Prüfung vorgelegt.

#### 4.4.1 Herkunft eines Diensteintrags (F17)

Maßgeblich ist **allein** `shifts.origin`. Im Server wird die Notiz weder in der Prüfsumme noch im Generator noch in der Anzeige-Logik ausgewertet. Sie ist nicht planungswirksam.

- Werte: `manuell`, `entwurf` (Übernahme), `freiwunsch` (Wunschannahme, nur bei Art „Frei“), `krankmeldung`, `import`.
- Nur der Server setzt `origin`. Ein vom Client gesendeter Wert wird ignoriert bzw. abgewiesen.
- Bei Änderung von Art, Person oder Datum bestimmt der Server `origin` neu. Eine reine Notizänderung lässt es unverändert.
- Die Datenzugriffsschicht leitet das Generator-Merkmal `auto_from_wish` aus `origin = 'freiwunsch'` ab.
- In die Prüfsumme geht nur das Kennzeichen „aus Wunsch“ ein, nicht der übrige Wert von `origin`. Entwurfsdienste tragen kein solches Kennzeichen.

**Einzige Ausnahme, einmalig beim Import:** `origin = 'freiwunsch'` wird gesetzt, wenn die Art „Frei“ ist und die Notiz bytegenau mit `Automatisch aus Freiwunsch` beginnt, sonst `import`. Der Importbericht listet die Auffälligkeiten. Die **lokale** App behält ihre Notizerkennung bis zur Umstellung; für den Server gilt sie nicht.

#### 4.4.2 Wünsche (F9, F17)

- In Generator und Prüfung gehen nur Wünsche „Frei“ des Objekts mit Status `bestand`, `eingereicht` oder `angenommen` mit ihrer Priorität ein, **nie** `abgelehnt` oder `zurueckgezogen`.
- Wünsche sind nicht Teil von v2. Der Entwurf speichert getrennt `wishes_hash` über die in den Generator eingehenden Wünsche des Objekts im Monat (Person, Datum, Priorität, Status). Weicht er ab, erscheint nur ein Hinweis; der Entwurf veraltet dadurch nicht.
- Übernahme und Freigabe prüfen gegen die **aktuellen** Wünsche. Ein Entwurfsdienst an einem „Fest“-Tag blockiert die Übernahme.
- Im Server gibt es **keine** automatische Umwandlung von Wünschen beim Programmstart. Aus einem Wunsch entsteht ein „Frei“ nur durch eine ausdrückliche Handlung: die Annahme (bei „Wichtig“ und „Fest“) oder die Sammelaktion für importierte Wünsche (F9).

### 4.5 Manipulationsschutz

Getrennt von der Aktualitätsprüfung:

- **Siegel je Freigabe** (verpflichtend): HMAC-SHA-256 über Kopfdaten (Objekt, Monat, Version, Freigebender, Zeit, Vorgängersiegel) und alle Positionen. Schlüssel außerhalb der Datenbank, mit Schlüssel-ID für Wechsel. Die Siegelschlüssel gehören in das getrennt verschlüsselte Schlüsselpaket; alte bleiben darin, solange Siegel mit ihnen existieren (F18).
- Siegel und `content_hash` werden beim Anzeigen und in einem täglichen Prüflauf nachgerechnet, soweit der Inhalt noch vorhanden ist. Bei gelöschtem Inhalt prüft der Lauf: Felder leer (`withdraw_reason` darf aus einer späteren Rücknahme stammen), Siegel und Löschvermerk vorhanden. Nach der Wiederöffnung eines Archivmonats erhält die neue Freigabe wie jede andere Siegel, Prüfsumme und Vorgängersiegel (Bericht B.5 KA13).
- **Verkettetes Änderungsprotokoll** (`prev_hash`, `entry_hash`), siehe 4.6.
- Datenbankrechte und Trigger verhindern Änderungen an Abbildern. Einzige Ausnahme ist das Löschen nach Fristablauf, siehe unten.
- Historische Freigaben erhalten **kein** nachträgliches Siegel, das Echtheit vortäuschen würde, sondern ein ausdrücklich so bezeichnetes **Importsiegel** (`seal_kind = 'import'`), das nur Unverändertheit seit dem Import belegt (Bericht B.5 KA6).

**Löschfähige Protokollkette** (F14 Nr. 6):
- Die Kette sichert einen **Hash des Inhalts**, nicht den Inhalt selbst.
- Inhalte können nach Ablauf der Löschfristen gelöscht werden, ohne dass die Kette ihre Prüfbarkeit verliert. Nach dem Löschen eines Inhalts muss die Kette weiter prüfbar sein.
- Protokolleinträge zu Krankeinträgen sind Gesundheitsdaten; Zugriff nur nach B9.

**Löschen trotz unveränderlicher Freigaben** (F14 Nr. 14): Nach Fristablauf werden Positionen und Ereignisse **ganzer** Freigabemonate gelöscht. Kopfzeile und Siegel bleiben und werden als „Inhalt gelöscht“ gekennzeichnet; `check_json`, `content_hash`, `fingerprint` und `withdraw_reason` werden geleert, weil die ungesalzenen Werte das Erraten von „Krank“ erlauben (Bericht B.5 KA6). Das darf nur die Datenbankrolle `dienstplan_retention`, die die Anwendung nicht verwendet; jeder Lauf wird protokolliert. Eine anderswo vorhandene Kopie lässt sich mit dem Siegelschlüssel weiterhin prüfen. Der v1-Algorithmus bleibt unverändert.

Die Löschfristen selbst sind **blockiert** (Bericht Abschnitt F, Blockade 3). Bis dahin wird nichts gelöscht.

**Grenze:** Wer Root auf dem Server hat und den Schlüssel lesen kann, kann fälschen. Eine gesonderte Ablage der Siegel außerhalb des Servers gibt es nicht; die externen Sicherungen und die Anker der Protokollketten (4.6) zeigen nachträgliche Änderungen am früheren Stand.

### 4.6 Verkettetes Änderungsprotokoll (Bericht B.5 KA1–KA4, KA10)

**Ketten:** `site:<site_id>` je Objekt und `global`. Der Kopf jeder Kette (`head_seq`, `head_hash`) steht in `audit_chains`. `chain_seq` beginnt bei 1 und ist lückenlos. Geschrieben wird nur unter der Schreibsperre ([concurrency-design.md](concurrency-design.md) 4).

**Kodierung, Version 1** (verbindlich):
- SHA-256. Ganze Zahlen vorzeichenlos in Big-Endian, `occurred_at` als 8 Byte Mikrosekunden seit 1970-01-01 UTC. Die Anwendung setzt den Zeitpunkt mit genau dieser Genauigkeit.
- Text als UTF-8, ohne Unicode-Normalisierung. UUIDs klein geschrieben mit Bindestrichen.
- `lp(x)` = Länge in Bytes als 4 Byte, dann die Bytes.
- `feld(x)` = ein Byte `00` für `NULL`; sonst `01` und `lp(x)`. Ein leerer Text ist `01 00000000`. Wahrheitswerte sind ein Byte `00` oder `01` als Feldinhalt.
- `before`, `after`: genau die gespeicherten Bytes der Textspalten (kein `jsonb`).

```
payload_hash = SHA-256( lp("dp:audit:payload") || u16(hash_version) || salt[32]
  || feld(actor_user_id) || feld(actor_role) || feld(site_id) || feld(action)
  || feld(entity_type) || feld(entity_id) || feld(subject_employee_id)
  || feld(request_id) || feld(ip) || feld(is_retroactive) || feld(is_own_matter)
  || feld(reason) || feld(before) || feld(after) )

entry_hash = SHA-256( lp("dp:audit:entry") || u16(hash_version) || lp(chain_key)
  || u64(chain_seq) || i64(occurred_at_us) || payload_hash[32] || prev_hash[32] )
```

`prev_hash` ist bei `chain_seq = 1` 32 Nullbytes, sonst der `entry_hash` des Vorgängers. `id` und `content_deleted_at` gehen nicht ein.

**Beispiel der Eingabebytes** (erfundene Werte, von Hand kodiert; maschinell erzeugte Testvektoren mit Hashwerten folgen in Phase 3):

```
payload: 00000010 64703a61756469743a7061796c6f6164  0001  <salt 32 Byte>
  01 00000002 7537                        actor_user_id "u7"
  01 00000002 4f4c                        actor_role "OL"
  01 00000002 7331                        site_id "s1"
  01 0000000c 73686966742e757064617465    action "shift.update"
  01 00000005 7368696674                  entity_type "shift"
  01 00000002 6439                        entity_id "d9"
  01 00000001 33                          subject_employee_id "3"
  01 00000002 7231                        request_id "r1"
  00                                      ip NULL
  01 00000001 00                          is_retroactive false
  01 00000001 00                          is_own_matter false
  00                                      reason NULL
  01 00000007 7b2261223a317d              before {"a":1}
  01 00000007 7b2261223a327d              after  {"a":2}

entry: 0000000e 64703a61756469743a656e747279  0001
  00000007 736974653a7331                 chain_key "site:s1"
  0000000000000001                        chain_seq 1
  0006651728988000                        occurred_at 1800000000000000 µs
  <payload_hash 32 Byte>  <32 Nullbytes>
```

**Löschen und Prüfen:** Beim Löschen werden alle Inhaltsspalten und `salt` geleert; `payload_hash` bleibt. Der Löschvermerk `retention.audit_content` nennt die `chain_seq`. Eine Prüfung verlangt:
1. `entry_hash` jedes Eintrags stimmt, `prev_hash` passt zum Vorgänger, `chain_seq` ist lückenlos, der Kopf passt.
2. Für ungelöschte Einträge stimmt `payload_hash`.
3. Jeder gelöschte Eintrag steht in einem späteren Löschvermerk derselben Kette, und jeder dort genannte ist gelöscht.
4. Anker (Bericht B.5 KA10) passen zur Kette, außer nach `restore.performed`.

Das Salz wird mit dem Inhalt gelöscht, damit sich eine Angabe wie „Krank“ nicht aus `payload_hash` erraten lässt. Reste in Datenbankseiten, WAL und Sicherungen bleiben bis zu deren Ablauf. Gegen die Eigentümerrolle und Server-Root schützen nur die Anker, und nur rückwirkend.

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

**Was die Tests belegen und was nicht:** Die Vergleichswerte in der Testdatei wurden mit dem unveränderten Rust-Code in einer Wegwerfkopie berechnet. Die Tests prüfen ein **Referenzmodell** in JavaScript, nicht den künftigen Server. Fall 7 simuliert die Wiederherstellung im Speicher; eine echte `pg_dump`-Rückspielung folgt mit PostgreSQL. Die Vergleichsdaten enthalten genau einen Urlaubszeitraum und einen Bankfeiertag; Modell 1 und 3 sind nicht nachgebildet. v2, Zuordnungszeiträume, `origin`, `wishes_hash`, Siegel und Protokollkette werden **nicht** geprüft; ihre Tests stehen im Testplan ([implementation-roadmap.md](implementation-roadmap.md)). In der Umsetzungsphase werden dieselben Fälle und Daten als Rust-Tests gegen PostgreSQL übernommen.
