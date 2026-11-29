// Hilfsfunktionen der Krankmeldung. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import { calendarDayCount, sicknessRangeError } from "../../src/lib/sicknessView.ts"

test("Zeitraum zählt Start- und Endtag sowie Wochenenden", () => {
  assert.equal(calendarDayCount("2026-12-07", "2026-12-07"), 1)
  assert.equal(calendarDayCount("2026-12-04", "2026-12-07"), 4)
  // Zeitumstellung und Jahreswechsel ändern die Tageszahl nicht.
  assert.equal(calendarDayCount("2026-03-28", "2026-03-30"), 3)
  assert.equal(calendarDayCount("2026-12-31", "2027-01-02"), 3)
})

test("fehlende oder vertauschte Daten sind ungültig", () => {
  assert.equal(sicknessRangeError("2026-12-07", "2026-12-07"), "")
  assert.notEqual(sicknessRangeError("2026-12-07", ""), "")
  assert.notEqual(sicknessRangeError("", "2026-12-07"), "")
  assert.match(sicknessRangeError("2026-12-08", "2026-12-07"), /vor dem ersten/)
})
