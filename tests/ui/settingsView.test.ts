// Hilfsfunktionen der Einstellungsseite. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  eligibilityHint,
  freeDaysLabel,
  fromForm,
  liveMaxDemand,
  sameSettings,
  toForm,
} from "../../src/lib/settingsView.ts"
import type { PlanningSettings, PlanningSettingsOverview, PositionSettingsRow } from "../../src/types/settings.ts"

const defaults: PlanningSettings = {
  dutyTargetFebruary: { min: 20, max: 21 },
  dutyTargetOtherMonths: { min: 25, max: 26 },
  maxMonthlyHours: 184,
  minMonthlyHours: 173,
  staffing: [],
}

const row = (positionId: string, overrides: Partial<PositionSettingsRow> = {}): PositionSettingsRow => ({
  positionId,
  code: positionId.toUpperCase(),
  name: "",
  shiftName: "Früh",
  workdaysLabel: "Mo–So",
  runsOn: { weekday: true, saturday: true, sunday: true },
  plannable: true,
  catalogDemand: 1,
  eligibleActive: 5,
  eligiblePlannable: 5,
  maxDailyDemand: 1,
  hint: null,
  ...overrides,
})

const overview = (settings: PlanningSettings, positions = [row("lf"), row("ik3")]): PlanningSettingsOverview => ({
  settings,
  defaults,
  isDefault: sameSettings(settings, defaults),
  hash: "x",
  positions,
  holidaysConfigured: true,
  maxStaffing: 50,
})

test("Standardwerte laufen unverändert durch das Formular", () => {
  const view = overview(defaults)
  const form = toForm(view)
  assert.equal(form.staffing.lf.weekday, "")
  assert.deepEqual(fromForm(form, view.positions, 50), defaults)
  assert.ok(sameSettings(fromForm(form, view.positions, 50), defaults))
})

test("Abweichende Besetzung wird übernommen, leere Felder bleiben Katalogbedarf", () => {
  const view = overview(defaults)
  const form = toForm(view)
  form.staffing.lf.saturday = "2"
  form.staffing.lf.holiday = "0"
  const settings = fromForm(form, view.positions, 50)
  assert.deepEqual(settings.staffing, [{ positionId: "lf", weekday: null, saturday: 2, sunday: null, holiday: 0 }])
  assert.ok(!sameSettings(settings, defaults))
  // Rundweg über die Übersicht
  assert.deepEqual(toForm(overview(settings)).staffing.lf, { weekday: "", saturday: "2", sunday: "", holiday: "0" })
})

test("Ungültige Eingaben ergeben verständliche Fehler", () => {
  const view = overview(defaults)
  const bad = (patch: (form: ReturnType<typeof toForm>) => void) => {
    const form = toForm(view)
    patch(form)
    return () => fromForm(form, view.positions, 50)
  }
  assert.throws(bad((f) => { f.febMin = "22" }), /Februar: Die untere Grenze/)
  assert.throws(bad((f) => { f.febMax = "30" }), /0 bis 29/)
  assert.throws(bad((f) => { f.otherMax = "abc" }), /ganze Zahl/)
  assert.throws(bad((f) => { f.maxHours = "5" }), /8 bis 400/)
  assert.throws(bad((f) => { f.staffing.lf.weekday = "51" }), /LF, Mo–Fr: erlaubt sind 0 bis 50/)
  assert.throws(bad((f) => { f.staffing.lf.weekday = "1.5" }), /ganze Zahl/)
  const form = toForm(view)
  form.maxHours = "190,5"
  assert.equal(fromForm(form, view.positions, 50).maxMonthlyHours, 190.5)
})

test("Mindeststunden laufen durch das Formular und werden geprüft", () => {
  const view = overview(defaults)
  const form = toForm(view)
  assert.equal(form.minHours, "173")
  // Unverändertes Formular gilt nicht als Änderung (Speichern bleibt aus).
  assert.ok(sameSettings(fromForm(form, view.positions, 50), view.settings))
  form.minHours = "160,5"
  const settings = fromForm(form, view.positions, 50)
  assert.equal(settings.minMonthlyHours, 160.5)
  assert.ok(!sameSettings(settings, defaults))
  assert.equal(toForm(overview(settings)).minHours, "160.5")
  form.minHours = "0"
  assert.equal(fromForm(form, view.positions, 50).minMonthlyHours, 0, "0 = keine Vorgabe")
  const bad = (patch: (form: ReturnType<typeof toForm>) => void) => {
    const f = toForm(view)
    patch(f)
    return () => fromForm(f, view.positions, 50)
  }
  assert.throws(bad((f) => { f.minHours = "" }), /Mindeststunden: erlaubt sind 0 bis 400/)
  assert.throws(bad((f) => { f.minHours = "-1" }), /Mindeststunden: erlaubt sind 0 bis 400/)
  assert.throws(bad((f) => { f.minHours = "190" }), /nicht höher sein als die Stundenobergrenze/)
})

test("Vergleich ignoriert Reihenfolge und leere Einträge", () => {
  const a: PlanningSettings = {
    ...defaults,
    staffing: [
      { positionId: "b", weekday: 1, saturday: null, sunday: null, holiday: null },
      { positionId: "a", weekday: null, saturday: 2, sunday: null, holiday: null },
      { positionId: "c", weekday: null, saturday: null, sunday: null, holiday: null },
    ],
  }
  const b: PlanningSettings = { ...defaults, staffing: [a.staffing[1], a.staffing[0]] }
  assert.ok(sameSettings(a, b))
})

test("Tagesbedarf berücksichtigt nur Arbeitstage der Schicht", () => {
  const weekdays = row("ik3", { runsOn: { weekday: true, saturday: false, sunday: false } })
  const values = { weekday: "", saturday: "4", sunday: "4", holiday: "" }
  assert.equal(liveMaxDemand(weekdays, values, true), 1, "Samstag/Sonntag laufen nicht")
  assert.equal(liveMaxDemand(weekdays, { ...values, holiday: "3" }, true), 3)
  assert.equal(liveMaxDemand(weekdays, { ...values, holiday: "3" }, false), 1, "ohne Bundesland keine Feiertage")
  assert.equal(liveMaxDemand(row("x", { plannable: false }), values, true), 0)
})

test("Hinweise bei wenigen Berechtigten sind abgestuft", () => {
  assert.equal(eligibilityHint(5, 5, 0), null)
  assert.match(eligibilityHint(0, 0, 1) ?? "", /Kein aktiver/)
  assert.match(eligibilityHint(2, 0, 1) ?? "", /automatisch planbar/)
  assert.match(eligibilityHint(1, 1, 2) ?? "", /nicht erreichbar/)
  assert.match(eligibilityHint(3, 3, 2) ?? "", /offen bleiben/)
  assert.equal(eligibilityHint(2, 2, 1), null)
})

test("Freie Kalendertage aus dem Zielbereich", () => {
  assert.equal(freeDaysLabel(25, 26, 31), "5–6")
  assert.equal(freeDaysLabel(25, 26, 30), "4–5")
  assert.equal(freeDaysLabel(20, 21, 28), "7–8")
  assert.equal(freeDaysLabel(20, 20, 29), "9")
})
