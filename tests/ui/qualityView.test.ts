// Darstellung der Qualitätsanalyse (Phase 7, Schritt 2). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  deviationText,
  groupSequence,
  levelClass,
  levelLabel,
  recoveryLabel,
  rmsText,
  splitFindings,
  teamHeadline,
} from "../../src/lib/qualityView.ts"

test("Einordnung und Klassen", () => {
  assert.equal(levelLabel("balanced"), "ausgewogen")
  assert.equal(levelLabel("slight"), "leicht ungleich")
  assert.equal(levelLabel("clear"), "deutlich ungleich")
  assert.equal(levelLabel(null), "nicht vergleichbar")
  assert.equal(levelClass("clear"), "q-clear")
  assert.equal(levelClass(null), "q-none")
})

test("nicht vergleichbare Mitarbeiter werden als „–“ dargestellt", () => {
  assert.equal(deviationText(null), "–")
  assert.equal(deviationText(undefined), "–")
})

test("Ist, fairer Anteil und Abweichung", () => {
  assert.equal(deviationText({ actual: 3, expected: 2.4, deviation: 0.6, level: "balanced" }), "3 (Soll 2,4 · +0,6)")
  assert.equal(deviationText({ actual: 1, expected: 4.25, deviation: -3.25, level: "clear" }), "1 (Soll 4,3 · −3,3)")
  assert.equal(deviationText({ actual: 2, expected: 2, deviation: 0, level: "balanced" }), "2 (Soll 2 · ±0)")
})

test("typische Abweichung", () => {
  assert.equal(rmsText(0.7071), "±0,7 Dienste")
  assert.equal(rmsText(0), "±0 Dienste")
})

test("Dienstfolgen: Auffälligkeiten stehen vor weniger günstigen Folgen", () => {
  const entry = (kind: string, notable: boolean, date: string) => ({ kind, notable, date, message: `${kind} ${date}` })
  const groups = groupSequence([
    entry("shiftChange", false, "2026-12-03"),
    entry("shiftChange", false, "2026-12-04"),
    entry("shiftChange", false, "2026-12-05"),
    entry("singleNight", true, "2026-12-07"),
    entry("positionChange", false, "2026-12-08"),
    entry("thirdNight", true, "2026-12-09"),
    entry("thirdNight", true, "2026-12-19"),
  ])
  assert.deepEqual(
    groups.map((g) => [g.kind, g.notable, g.entries.length]),
    [
      ["thirdNight", true, 2],
      ["singleNight", true, 1],
      ["shiftChange", false, 3],
      ["positionChange", false, 1],
    ],
  )
  assert.equal(groups[0].label, "Dritte Nacht in Folge")
  assert.deepEqual(groupSequence([]), [])
})

test("Befunde werden strikt nach Klasse getrennt", () => {
  const split = splitFindings([
    { class: "violation" as const, message: "a" },
    { class: "notable" as const, message: "b" },
    { class: "deviation" as const, message: "c" },
    { class: "notice" as const, message: "d" },
    { class: "violation" as const, message: "e" },
  ])
  assert.deepEqual(split.violations.map((f) => f.message), ["a", "e"])
  assert.deepEqual(split.notable.map((f) => f.message), ["b"])
  assert.deepEqual(split.deviations.map((f) => f.message), ["c"])
  assert.deepEqual(split.notices.map((f) => f.message), ["d"])
})

test("Nachtblock-Erholung", () => {
  assert.equal(recoveryLabel("violation"), "Regelverletzung")
  assert.equal(recoveryLabel("minimum"), "Mindestpause")
  assert.equal(recoveryLabel("comfortable"), "ausreichend")
})

test("Gesamtaussage kommt nur aus den Zählern", () => {
  assert.equal(
    teamHeadline({ status: "Complete", violations: 0, openPositions: 0, flaggedEmployees: 0 }),
    "vollständig besetzt · keine Regelverletzung",
  )
  assert.equal(
    teamHeadline({ status: "Incomplete", violations: 0, openPositions: 3, flaggedEmployees: 2 }),
    "3 offene Positionen · keine Regelverletzung · 2 Mitarbeiter mit deutlicher Abweichung",
  )
  assert.equal(
    teamHeadline({ status: "Invalid", violations: 1, openPositions: 0, flaggedEmployees: 0 }),
    "1 Regelverletzung – der Plan ist ungültig",
  )
})
