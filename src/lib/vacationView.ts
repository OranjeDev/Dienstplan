// Reine Hilfsfunktionen der Urlaubsplanung (testbar ohne Oberfläche).

import type { DayDecision, VacationStatus } from "../types/vacation"

export const FEDERAL_STATES: { code: string; name: string }[] = [
  { code: "BW", name: "Baden-Württemberg" },
  { code: "BY", name: "Bayern" },
  { code: "BE", name: "Berlin" },
  { code: "BB", name: "Brandenburg" },
  { code: "HB", name: "Bremen" },
  { code: "HH", name: "Hamburg" },
  { code: "HE", name: "Hessen" },
  { code: "MV", name: "Mecklenburg-Vorpommern" },
  { code: "NI", name: "Niedersachsen" },
  { code: "NW", name: "Nordrhein-Westfalen" },
  { code: "RP", name: "Rheinland-Pfalz" },
  { code: "SL", name: "Saarland" },
  { code: "SN", name: "Sachsen" },
  { code: "ST", name: "Sachsen-Anhalt" },
  { code: "SH", name: "Schleswig-Holstein" },
  { code: "TH", name: "Thüringen" },
]

/** Wochentage in der Reihenfolge der Bitmaske (Bit 0 = Montag). */
export const WEEKDAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] as const

export const isWorkday = (mask: number, weekdayIndex: number) => (mask & (1 << weekdayIndex)) !== 0

export const toggleWorkday = (mask: number, weekdayIndex: number) => mask ^ (1 << weekdayIndex)

export const workdayCount = (mask: number) => WEEKDAYS.reduce((n, _, i) => n + (isWorkday(mask, i) ? 1 : 0), 0)

export const STATUS_LABEL: Record<VacationStatus, string> = {
  planned: "vorgemerkt",
  approved: "genehmigt",
  cancelled: "storniert",
}

/** Darstellung von Tagen: 25 → „25“, 12.5 → „12,5“. */
export const formatDays = (value: number | null | undefined) =>
  value == null ? "–" : value.toLocaleString("de-DE", { maximumFractionDigits: 2 })

/** Eingabe „12,5“ / „12.5“ / „“ → Zahl oder null; ungültig → undefined. */
export function parseDays(text: string): number | null | undefined {
  const trimmed = text.trim().replace(",", ".")
  if (trimmed === "") return null
  if (!/^\d+(\.\d{1,2})?$/.test(trimmed)) return undefined
  const value = Number(trimmed)
  return value >= 0 && value <= 366 ? value : undefined
}

/** Gezählte und nicht gezählte Tage einer Berechnung getrennt zusammenfassen. */
export function summarizeDays(days: DayDecision[]) {
  const counted = days.filter((day) => day.counted).length
  const holidayOnWorkday = days.filter((day) => day.reason.kind === "holidayOnWorkday").length
  const notWorkday = days.filter((day) => day.reason.kind === "notWorkday").length
  const holidayOnFreeDay = days.filter((day) => day.reason.kind === "holidayOnFreeDay").length
  return { counted, holidayOnWorkday, notWorkday, holidayOnFreeDay, total: days.length }
}
