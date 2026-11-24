// Hilfsfunktionen der Urlaubsplanung (Phase 7 / Schritt 3). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  FEDERAL_STATES,
  formatDays,
  isWorkday,
  parseDays,
  summarizeDays,
  toggleWorkday,
  workdayCount,
} from "../../src/lib/vacationView.ts"
import type { DayDecision } from "../../src/types/vacation.ts"

test("Arbeitswoche als Bitmaske (Bit 0 = Montag)", () => {
  const monToFri = 0b001_1111
  assert.equal(workdayCount(monToFri), 5)
  assert.equal(isWorkday(monToFri, 4), true)
  assert.equal(isWorkday(monToFri, 5), false)
  const sixDay = toggleWorkday(monToFri, 5)
  assert.equal(sixDay, 0b011_1111)
  assert.equal(workdayCount(sixDay), 6)
  assert.equal(toggleWorkday(sixDay, 5), monToFri)
  assert.equal(workdayCount(0), 0)
})

test("16 Bundesländer mit eindeutigen Kürzeln", () => {
  assert.equal(FEDERAL_STATES.length, 16)
  assert.equal(new Set(FEDERAL_STATES.map((s) => s.code)).size, 16)
})

test("Tage parsen: Komma, leer, ungültig", () => {
  assert.equal(parseDays("25"), 25)
  assert.equal(parseDays("12,5"), 12.5)
  assert.equal(parseDays(""), null)
  assert.equal(parseDays("abc"), undefined)
  assert.equal(parseDays("-3"), undefined)
  assert.equal(parseDays("400"), undefined)
  assert.equal(formatDays(null), "–")
})

test("Tageszusammenfassung trennt gezählte und nicht gezählte Tage", () => {
  const day = (counted: boolean, kind: DayDecision["reason"]["kind"]): DayDecision => ({
    date: "2026-01-01",
    counted,
    reason: kind === "holidayOnWorkday" || kind === "holidayOnFreeDay" ? { kind, name: "X" } : ({ kind } as never),
    explanation: "",
  })
  const summary = summarizeDays([
    day(true, "counted"),
    day(true, "counted"),
    day(false, "holidayOnWorkday"),
    day(false, "notWorkday"),
    day(false, "holidayOnFreeDay"),
  ])
  assert.deepEqual(summary, { counted: 2, holidayOnWorkday: 1, notWorkday: 1, holidayOnFreeDay: 1, total: 5 })
})
