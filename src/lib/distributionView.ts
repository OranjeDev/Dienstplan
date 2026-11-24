/**
 * Darstellung der Verteilungsübersicht (Phase 7, Schritt 1). Reine Funktionen
 * ohne Abhängigkeiten, damit sie ohne Oberfläche testbar sind.
 */

export type DeviationLevel = "ok" | "mild" | "high" | "none"

/** Abweichung vom fairen Anteil: bis 1 Dienst unauffällig, bis 2 leicht, darüber deutlich. */
export function deviationLevel(actual: number, expected: number | null | undefined): DeviationLevel {
  if (expected == null) return "none"
  const deviation = Math.abs(actual - expected)
  if (deviation <= 1) return "ok"
  if (deviation <= 2) return "mild"
  return "high"
}

const number = (value: number, digits = 1) =>
  value.toLocaleString("de-DE", { minimumFractionDigits: 0, maximumFractionDigits: digits })

/** „3 (Soll 3,4)“ bzw. „–“ außerhalb der Vergleichsgruppe. */
export function countWithExpected(actual: number, expected: number | null | undefined): string {
  if (expected == null) return actual > 0 ? String(actual) : "–"
  return `${actual} (Soll ${number(expected)})`
}

/** „120–152 h · Ø 140,5 h“ */
export function spreadLabel(
  spread: { members: number; min: number; max: number; mean: number },
  unit: string,
): string {
  if (spread.members === 0) return "keine Vergleichsgruppe"
  const lo = number(spread.min)
  const hi = number(spread.max)
  const range = lo === hi ? `${lo}` : `${lo}–${hi}`
  return `${range} ${unit} · Ø ${number(spread.mean)} ${unit}`.replace(/\s+/g, " ")
}

/** „5 von 14 verglichen“ */
export function groupLabel(members: number, plannable: number): string {
  return `${members} von ${plannable} verglichen`
}

/** Dienste je Position, nur berechtigte: „LF 3 · IK1F 2“ */
export function positionSummary(
  positions: { code: string; count: number; permitted: boolean }[],
): string {
  const parts = positions.filter((p) => p.permitted || p.count > 0).map((p) => `${p.code} ${p.count}`)
  return parts.length > 0 ? parts.join(" · ") : "–"
}
