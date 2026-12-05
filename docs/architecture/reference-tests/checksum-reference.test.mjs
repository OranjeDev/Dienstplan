// Referenztests zum Prüfsummenkonzept. Ausführen im Projektordner:
//
//   node --test docs/architecture/reference-tests/checksum-reference.test.mjs
//
// Optional gegen eine KOPIE der SQLite-Datenbank (nur lesend):
//
//   $env:REFERENCE_DB = "backups\phase-0\dienstplan-v7-<Zeitstempel>.db"
//
// Benötigt Node 22.13 oder neuer, keine zusätzlichen Pakete.

import test from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import {
  contentHashV1,
  crossSiteConflicts,
  fingerprintV1,
  fingerprintV2,
  scope,
  sealRelease,
  settingsHash,
  window,
} from "./checksum-reference.mjs"

const fx = JSON.parse(readFileSync(new URL("./fixtures.json", import.meta.url), "utf8"))
const { year, month, siteA: a, siteB: b } = fx

/**
 * Mit dem unveränderten Rust-Code (Commit 8431873 plus nicht committeter
 * Stand vom 05.12.2026) gegen eine SQLite-Datenbank mit diesen Daten berechnet.
 */
const RUST = {
  plain: "6546d7afbb3f2bfd15d39a532f3fb2658f631b97ea9ce3f97104b298ff6f5b22",
  full: "4bb38ea78d34c69e7a515fbf038861d833200adf1164f59390a9ff85e238da7a",
  fullPlusSiteB: "9926098c8d9ae6fce6efc7d3407157b7c73aa3205865b1fbb86c8b69ebc3fc5f",
}

const clone = (value) => JSON.parse(JSON.stringify(value))
const tag = (rows, site_id) => rows.map((row) => ({ ...row, site_id }))

/** Zentraler Bestand mit zwei Objekten. */
function central() {
  return clone({
    sites: [
      { id: "A", bankHolidays: a.bankHolidays, holidays: a.holidays, settingsHash: settingsHash(a.settings) },
      { id: "B", bankHolidays: [], holidays: a.holidays, settingsHash: null },
    ],
    employees: [...a.employees, ...b.employees],
    assignments: [
      ...a.employees.map((e) => ({ employee_id: e.id, site_id: "A" })),
      ...b.employees.map((e) => ({ employee_id: e.id, site_id: "B" })),
    ],
    shiftDefinitions: [...tag(a.shiftDefinitions, "A"), ...tag(b.shiftDefinitions, "B")],
    positions: [...tag(a.positions, "A"), ...tag(b.positions, "B")],
    permissions: [...a.permissions, ...b.permissions],
    shifts: [...tag(a.shifts, "A"), ...tag(b.shifts, "B")],
    vacationDays: a.vacationDays,
  })
}

const both = (data) => ({
  a1: fingerprintV1(scope(data, "A"), year, month),
  b1: fingerprintV1(scope(data, "B"), year, month),
  a2: fingerprintV2(scope(data, "A"), year, month),
  b2: fingerprintV2(scope(data, "B"), year, month),
})

/** Nur A darf sich ändern. */
function onlyA(mutate) {
  const before = both(central())
  const data = central()
  mutate(data)
  const after = both(data)
  assert.notEqual(after.a1, before.a1)
  assert.notEqual(after.a2, before.a2)
  assert.equal(after.b1, before.b1)
  assert.equal(after.b2, before.b2)
}

function unchanged(mutate, site) {
  const before = both(central())
  const data = central()
  mutate(data)
  const after = both(data)
  assert.equal(after[`${site}1`], before[`${site}1`])
  assert.equal(after[`${site}2`], before[`${site}2`])
}

const emptyExtras = { vacationDays: [], bankHolidays: [], holidays: [], settingsHash: null }
const fullA = () => ({ ...a, settingsHash: settingsHash(a.settings) })

test("v1 entspricht byte-genau dem Rust-Code", () => {
  assert.equal(fingerprintV1({ ...a, ...emptyExtras }, year, month), RUST.plain)
  assert.equal(fingerprintV1(fullA(), year, month), RUST.full)
})

test("Befund: ohne Objekteingrenzung ändert Objekt B die Prüfsumme von A", () => {
  const data = fullA()
  for (const key of ["shiftDefinitions", "positions", "employees", "permissions", "shifts"]) {
    data[key] = [...a[key], ...b[key]]
  }
  const combined = fingerprintV1(data, year, month)
  assert.equal(combined, RUST.fullPlusSiteB)
  assert.notEqual(combined, RUST.full)
})

test("Fall 1: zwei Objekte mit eigenen Dienstplänen", () => {
  const sums = both(central())
  assert.notEqual(sums.a1, sums.b1)
  assert.notEqual(sums.a2, sums.b2)
  // Mit Eingrenzung bleibt der bisherige Wert von A trotz Objekt B gültig.
  assert.equal(sums.a1, RUST.full)
})

test("Fälle 2 und 3: Dienständerung in A, B bleibt unverändert", () => {
  onlyA((d) => (d.shifts.find((s) => s.id === "sh-a-1").shift_date = "2027-01-05"))
  onlyA((d) => d.shifts.push({ id: "neu", site_id: "A", employee_id: "1", shift_date: "2027-01-20", shift_type: "AF", position_id: "pos-a-1" }))
  onlyA((d) => (d.shifts = d.shifts.filter((s) => s.id !== "sh-a-2")))
})

test("Fall 4: Mitarbeiterzuordnungen", () => {
  // Zuordnung in A entfällt oder Mitarbeiter wird inaktiv: A ändert sich.
  onlyA((d) => (d.assignments = d.assignments.filter((x) => !(x.site_id === "A" && x.employee_id === "1"))))
  onlyA((d) => (d.employees.find((e) => e.id === "1").active = 0))
  onlyA((d) => (d.permissions.find((p) => p.employee_id === "10" && p.position_id === "pos-a-1").allowed = 1))
  // Neuer Mitarbeiter in B oder gemeinsame Zuordnung zu B: A bleibt gleich.
  unchanged((d) => {
    d.employees.push({ id: "b-8", active: 1, exclude_from_auto_planning: 0 })
    d.assignments.push({ employee_id: "b-8", site_id: "B" })
  }, "a")
  unchanged((d) => d.assignments.push({ employee_id: "1", site_id: "B" }), "a")
})

test("Fall 4: Doppelbelegung gemeinsamer Mitarbeiter wird getrennt erkannt", () => {
  const data = central()
  data.assignments.push({ employee_id: "1", site_id: "B" })
  const before = both(data)
  data.shifts.push({ id: "b-neu", site_id: "B", employee_id: "1", shift_date: "2027-01-21", shift_type: "BS", position_id: "pos-b-1" })
  assert.equal(both(data).a1, before.a1, "Entwürfe von A veralten nicht durch B")
  const conflicts = crossSiteConflicts(data, "A", [
    { employee_id: "1", shift_date: "2027-01-21" },
    { employee_id: "1", shift_date: "2027-01-22" },
  ])
  assert.deepEqual(conflicts, [{ employee_id: "1", shift_date: "2027-01-21" }])
})

test("Fall 5: Schicht- und Positionsdefinitionen", () => {
  onlyA((d) => (d.shiftDefinitions.find((x) => x.id === "sd-a-frueh").start_min = 330))
  onlyA((d) => (d.shiftDefinitions.find((x) => x.id === "sd-a-frueh").name = "Frühdienst"))
  onlyA((d) => (d.positions.find((x) => x.id === "pos-a-1").demand = 2))
  unchanged((d) => (d.positions.find((x) => x.id === "pos-b-1").demand = 5), "a")
  unchanged((d) => (d.shiftDefinitions.find((x) => x.id === "sd-b-spaet").end_min = 1380), "a")
})

test("Fall 6: Datentypen und Sortierung müssen wie in SQLite bleiben", () => {
  const typed = fullA()
  typed.employees = typed.employees.map((e) => ({ ...e, active: Boolean(e.active) }))
  assert.notEqual(fingerprintV1(typed, year, month), RUST.full, "true/false statt 1/0 bricht v1")
  // Zeilenreihenfolge der Datenbank darf dagegen keine Rolle spielen.
  const reversed = fullA()
  for (const key of ["shifts", "employees", "permissions", "positions", "shiftDefinitions"]) {
    reversed[key] = [...reversed[key]].reverse()
  }
  assert.equal(fingerprintV1(reversed, year, month), RUST.full)
})

test("Fall 7: Wiederherstellung aus einer Sicherung", () => {
  const original = central()
  const backup = JSON.stringify(original)
  original.shifts = []
  const restored = JSON.parse(backup)
  restored.shifts.reverse()
  assert.deepEqual(both(restored), both(central()))
  restored.shifts.find((s) => s.id === "sh-a-1").shift_type = "AN"
  assert.notEqual(both(restored).a1, both(central()).a1)
  assert.notEqual(both(restored).a2, both(central()).a2)
})

test("v2: Trennzeichen in Feldinhalten erzeugen keine Kollision", () => {
  const w = window(year, month)
  const make = (positions) => ({ siteId: "A", shifts: [], shiftDefinitions: [], positions, employees: [], permissions: [], ...emptyExtras })
  const left = make([{ id: "p", code: "X|Y", shift_id: "Z", color: null, demand: 1, active: 1 }])
  const right = make([{ id: "p", code: "X", shift_id: "Y|Z", color: null, demand: 1, active: 1 }])
  assert.equal(w.start, "2026-12-25")
  assert.equal(fingerprintV1(left, year, month), fingerprintV1(right, year, month), "bekannte Schwäche von v1")
  assert.notEqual(fingerprintV2(left, year, month), fingerprintV2(right, year, month))
})

test("Freigaben: Inhaltsprüfsumme und Siegel erkennen Manipulationen", () => {
  const items = [
    { employee_id: "1", employee_name: "Test Person", date: "2027-01-04", label: "AF", position_id: "pos-a-1" },
    { employee_id: "10", employee_name: "Test Person", date: "2027-01-04", label: "AN", position_id: "pos-a-2" },
  ]
  const release = { id: "r1", site_id: "A", year, month, version: 1, approved_by_user_id: "u1", approved_at: "2027-01-01T10:00:00Z" }
  const key = "nur-fuer-den-test"
  const seal = sealRelease(key, release, items)
  assert.equal(sealRelease(key, release, [...items].reverse()), seal)
  assert.equal(contentHashV1([...items].reverse()), contentHashV1(items))

  const renamed = clone(items)
  renamed[0].employee_name = "Andere Person"
  assert.equal(contentHashV1(renamed), contentHashV1(items), "v1 deckt den Namen nicht ab")
  assert.notEqual(sealRelease(key, release, renamed), seal)
  assert.notEqual(sealRelease(key, { ...release, approved_by_user_id: "u2" }, items), seal)
  assert.notEqual(sealRelease(key, { ...release, site_id: "B" }, items), seal)
  assert.notEqual(sealRelease("anderer-Schluessel", release, items), seal)
})

const referenceDb = process.env.REFERENCE_DB

test("Fall 6: gespeicherter Januar-Entwurf der bisherigen SQLite-Datenbank", { skip: !referenceDb && "REFERENCE_DB nicht gesetzt" }, async () => {
  const { DatabaseSync } = await import("node:sqlite")
  const db = new DatabaseSync(referenceDb, { readOnly: true })
  const all = (sql) => db.prepare(sql).all()
  const setting = (key) => db.prepare("SELECT value FROM app_settings WHERE key = ?").get(key)?.value
  const draft = db.prepare("SELECT base_fingerprint f FROM schedule_drafts WHERE plan_year = 2027 AND plan_month = 1 AND status = 'Entwurf' AND planning_model = 2").get()
  assert.ok(draft, "kein offener Januar-Entwurf in dieser Datenbank")
  // Feiertage und Sondertage sind hier für genau dieses Fenster und diesen
  // Referenzstand festgehalten (Bundesland NW).
  assert.equal(setting("holiday_state"), "NW")
  assert.equal(all("SELECT id FROM vacation_entries").length, 0)
  const data = {
    shifts: all("SELECT employee_id, shift_date, shift_type, position_id FROM shifts"),
    shiftDefinitions: all("SELECT id, name, color, start_min, end_min, workdays, night_rules, active FROM shift_definitions"),
    positions: all("SELECT id, code, shift_id, color, demand, active FROM positions"),
    employees: all("SELECT id, active, exclude_from_auto_planning FROM employees"),
    permissions: all("SELECT employee_id, position_id, allowed FROM employee_position_permissions"),
    vacationDays: [],
    bankHolidays: ["2026-12-31"],
    holidays: a.holidays,
    settingsHash: settingsHash(JSON.parse(setting("planning_settings_model2"))),
  }
  db.close()
  assert.equal(fingerprintV1(data, 2027, 1), draft.f)
})
