// Anzeige von Mindeststunden, freien Tagen und Sonntags-/Feiertagsfairness. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import {
  FREE_STATUS_ABOVE,
  FREE_STATUS_BELOW,
  FREE_STATUS_WITHIN,
  carryText,
  decimal,
  expectedText,
  freeDaysClass,
  historyText,
} from "../../src/lib/planningFairness.ts"

test("Status freier Tage nutzt dieselben Texte wie das Backend", () => {
  const backend = readFileSync("src-tauri/src/scheduler/free_days.rs", "utf8")
  for (const status of [FREE_STATUS_BELOW, FREE_STATUS_WITHIN, FREE_STATUS_ABOVE]) {
    assert.ok(backend.includes(`"${status}"`), status)
  }
  assert.equal(freeDaysClass(FREE_STATUS_BELOW), "over")
  assert.equal(freeDaysClass(FREE_STATUS_WITHIN), "reached")
  assert.equal(freeDaysClass(FREE_STATUS_ABOVE), "under")
  assert.equal(freeDaysClass("kein Bezugszeitraum"), "")
  assert.equal(freeDaysClass(undefined), "")
})

test("Zahlen, Vormonate und Ausgleich sind verständlich formatiert", () => {
  assert.equal(decimal(1.75), "1,8")
  assert.equal(decimal(2), "2")
  assert.equal(historyText(null, null), "–")
  assert.equal(historyText(8, 12), "8 in 12 Mon.")
  assert.equal(historyText(0, 0), "0")
  assert.equal(carryText(2.4), "2,4 Rückstand")
  assert.equal(carryText(-1), "1 Vorsprung")
  assert.equal(carryText(0.01), "ausgeglichen")
  assert.equal(expectedText(null), "–")
  assert.equal(expectedText(2.66), "≈ 2,7")
})

test("Monatsansicht zeigt Mindeststunden, Ursache, freie Tage und Sonntage/Feiertage", () => {
  const hours = readFileSync("src/components/schedule/HoursSummary.tsx", "utf8")
  for (const field of ["minShortfallH", "minShortfallReason", "freeDaysPerWeek", "ruleConflicts"]) {
    assert.ok(hours.includes(field), field)
  }
  const fairness = readFileSync("src/components/schedule/FairnessSummary.tsx", "utf8")
  for (const field of ["sundaysHistory", "holidaysHistory", "fairnessNotes", "sundaysExpected"]) {
    assert.ok(fairness.includes(field), field)
  }
  assert.match(readFileSync("src/App.tsx", "utf8"), /<FairnessSummary view=\{monthView\}/)
})
