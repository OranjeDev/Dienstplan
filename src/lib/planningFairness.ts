// Anzeigehilfen für Mindeststunden, freie Tage und die monatsübergreifende
// Sonntags-/Feiertagsfairness. Alle Werte stammen unverändert aus dem Backend.
// Ausführen der Tests: npm run test:ui

export const FREE_STATUS_BELOW = "zu wenige freie Tage"
export const FREE_STATUS_WITHIN = "im Zielbereich"
export const FREE_STATUS_ABOVE = "mehr freie Tage als vorgesehen"

/** Zahl mit höchstens einer Nachkommastelle und deutschem Komma. */
export function decimal(value: number): string {
  const rounded = Math.round(value * 10) / 10
  return rounded.toLocaleString("de-DE", { maximumFractionDigits: 1 })
}

/** CSS-Klasse (wie beim Soll-Status): zu wenige freie Tage = viel Arbeit. */
export function freeDaysClass(status: string | undefined): "over" | "reached" | "under" | "" {
  switch (status) {
    case FREE_STATUS_BELOW:
      return "over"
    case FREE_STATUS_WITHIN:
      return "reached"
    case FREE_STATUS_ABOVE:
      return "under"
    default:
      return ""
  }
}

/** „8 in 12 Mon.“ – Dienste der Vormonate; „–“ ohne Rückblick. */
export function historyText(count: number | null, months: number | null): string {
  if (count === null) return "–"
  return months ? `${count} in ${months} Mon.` : `${count}`
}

/** Rückstand (positiv) / Vorsprung (negativ) gegenüber dem Team. */
export function carryText(carry: number): string {
  if (Math.abs(carry) < 0.05) return "ausgeglichen"
  return carry > 0 ? `${decimal(carry)} Rückstand` : `${decimal(-carry)} Vorsprung`
}

/** Erwarteter Anteil im Monat („–“, wenn nicht vergleichbar). */
export function expectedText(expected: number | null): string {
  return expected === null ? "–" : `≈ ${decimal(expected)}`
}
