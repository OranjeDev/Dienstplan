// Hilfsfunktionen der Freigabe-Oberfläche (Phase 7 / Schritt 5). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import { groupFindings, isArchivedState, offersScheduleEdit, percentLabel, releaseVerdict, stateTone, STATE_LABEL } from "../../src/lib/releaseView.ts"
import type { ReleaseCheck, ReleaseFinding } from "../../src/types/release.ts"

const finding = (code: string, message: string): ReleaseFinding => ({
  level: "warning",
  code,
  message,
  employeeId: null,
  date: null,
})

const check = (blocking: number, warnings: number): ReleaseCheck =>
  ({
    canRelease: blocking === 0,
    blocking: Array.from({ length: blocking }, () => finding("x", "b")),
    warnings: Array.from({ length: warnings }, () => finding("y", "w")),
    infos: [],
  }) as unknown as ReleaseCheck

test("Statusnamen sind deutsch und vollständig", () => {
  assert.deepEqual(Object.keys(STATE_LABEL).sort(), [
    "entwurf",
    "freigegeben",
    "pruefbereit",
    "veraltet",
    "verworfen",
    "zurueckgezogen",
  ])
  assert.equal(STATE_LABEL.pruefbereit, "Prüfbereit")
  assert.equal(stateTone("freigegeben"), "ok")
  assert.equal(stateTone("veraltet"), "warn")
})

test("Urteil: blockierend verhindert, Warnungen nicht", () => {
  assert.match(releaseVerdict(check(2, 0)), /nicht möglich – 2 blockierende Fehler müssen/)
  assert.match(releaseVerdict(check(0, 3)), /möglich – 3 Warnung/)
  assert.match(releaseVerdict(check(0, 0)), /keine blockierenden Fehler und keine Warnungen/)
})

test("Gleiche Befunde werden gezählt zusammengefasst", () => {
  const grouped = groupFindings([finding("a", "x"), finding("a", "x"), finding("a", "y"), finding("b", "x")])
  assert.deepEqual(
    grouped.map((g) => [g.code, g.message, g.count]),
    [
      ["a", "x", 2],
      ["a", "y", 1],
      ["b", "x", 1],
    ],
  )
})

test("Prozentanzeige", () => {
  assert.equal(percentLabel(100), "100 %")
  assert.equal(percentLabel(97.5), "97,5 %")
})

test("Archivierte Zustände zeigen nur einen Statushinweis", () => {
  assert.equal(isArchivedState("zurueckgezogen"), true)
  assert.equal(isArchivedState("verworfen"), true)
  assert.equal(isArchivedState("pruefbereit"), false)
  assert.match(releaseVerdict(check(1, 0)), /1 blockierender Fehler muss/)
})

test("Bearbeiten im Dienstplan: nach Zurückziehen ja, bei Freigabe nie", () => {
  const history = [{}] as Parameters<typeof offersScheduleEdit>[0]["history"]
  assert.equal(offersScheduleEdit({ locked: false, history }), true)
  assert.equal(offersScheduleEdit({ locked: true, history }), false)
  assert.equal(offersScheduleEdit({ locked: false, history: [] }), false)
})
