// Darstellung der Verteilungsübersicht (Phase 7, Schritt 1). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  countWithExpected,
  deviationLevel,
  groupLabel,
  positionSummary,
  spreadLabel,
} from "../../src/lib/distributionView.ts"

test("Abweichung vom fairen Anteil wird abgestuft", () => {
  assert.equal(deviationLevel(3, 3.4), "ok")
  assert.equal(deviationLevel(5, 3), "mild")
  assert.equal(deviationLevel(8, 3), "high")
  assert.equal(deviationLevel(0, 2.9), "high")
  assert.equal(deviationLevel(1, 2.9), "mild")
})

test("außerhalb der Vergleichsgruppe wird nichts bewertet", () => {
  assert.equal(deviationLevel(4, null), "none")
  assert.equal(deviationLevel(0, undefined), "none")
  assert.equal(countWithExpected(0, null), "–")
  assert.equal(countWithExpected(2, null), "2")
})

test("Anzahl mit fairem Anteil", () => {
  assert.equal(countWithExpected(3, 3.4), "3 (Soll 3,4)")
  assert.equal(countWithExpected(0, 0), "0 (Soll 0)")
})

test("Spannweite und Gruppengröße", () => {
  assert.equal(spreadLabel({ members: 14, min: 120, max: 152, mean: 140.5 }, "h"), "120–152 h · Ø 140,5 h")
  assert.equal(spreadLabel({ members: 3, min: 4, max: 4, mean: 4 }, "Dienste"), "4 Dienste · Ø 4 Dienste")
  assert.equal(spreadLabel({ members: 0, min: 0, max: 0, mean: 0 }, "h"), "keine Vergleichsgruppe")
  assert.equal(groupLabel(6, 14), "6 von 14 verglichen")
})

test("Positionsübersicht zeigt nur berechtigte oder tatsächlich geleistete Positionen", () => {
  assert.equal(
    positionSummary([
      { code: "LF", count: 3, permitted: true },
      { code: "LN", count: 0, permitted: false },
      { code: "ANL", count: 0, permitted: true },
      { code: "ALT", count: 1, permitted: false },
    ]),
    "LF 3 · ANL 0 · ALT 1",
  )
  assert.equal(positionSummary([{ code: "LN", count: 0, permitted: false }]), "–")
})
