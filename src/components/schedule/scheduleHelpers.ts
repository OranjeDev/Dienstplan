import type { CellKind, MonthView, ViewCell, ViewWish } from "../../types/schedule"

/** Schlüssel „Mitarbeiter|Datum“ für schnelle Zellzugriffe. */
export const cellKey = (employeeId: string, date: string) => `${employeeId}|${date}`

/** Einmalige Indizes über die Monatsdaten (keine Suche je Zelle). */
export function indexMonthView(view: MonthView) {
  const cells = new Map<string, ViewCell>()
  for (const cell of view.cells) cells.set(cellKey(cell.employeeId, cell.date), cell)
  const wishes = new Map<string, ViewWish>()
  for (const wish of view.wishes) wishes.set(cellKey(wish.employeeId, wish.date), wish)
  const planned = new Set((view.plannedVacation ?? []).map((item) => cellKey(item.employeeId, item.date)))
  return { cells, wishes, planned }
}

/** Kurzbeschriftung für schmale Zellen; Positionen zeigen ihr Kürzel. */
export function cellShortLabel(cell: ViewCell): string {
  switch (cell.kind) {
    case "free":
      return "frei"
    case "vacation":
      return "Url"
    case "vacationUncredited":
      return "Url"
    case "sick":
      return "Krk"
    default:
      return cell.label
  }
}

export const CELL_KIND_LABEL: Record<CellKind, string> = {
  position: "Position",
  legacy: "Altdienst ohne Position",
  free: "Frei",
  vacation: "Urlaub (genehmigt, zählt 8 h)",
  vacationUncredited: "Urlaub (genehmigt, kein Urlaubstag – ohne Gutschrift)",
  sick: "Krank",
  other: "Sonstiger Eintrag",
}

/** Lesbare Schriftfarbe (dunkel/hell) für eine Hintergrundfarbe #rrggbb. */
export function readableTextColor(hex: string): string {
  const value = /^#([0-9a-f]{6})$/i.exec(hex)?.[1]
  if (!value) return "var(--sched-cell-text)"
  const channel = (offset: number) => {
    const c = parseInt(value.slice(offset, offset + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  const luminance = 0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)
  return luminance > 0.36 ? "#24211e" : "#ffffff"
}

/** „06:00“ aus Minuten ab Mitternacht. */
export function formatMinutes(minutes: number) {
  const normalized = ((minutes % 1440) + 1440) % 1440
  return `${String(Math.floor(normalized / 60)).padStart(2, "0")}:${String(normalized % 60).padStart(2, "0")}`
}

/** „06:00–14:00 (8 h)“ aus historischen Zeiten eines Dienstes. */
export function cellTimeLabel(cell: ViewCell): string {
  if (cell.startMin == null || cell.durationMin == null) return ""
  const end = cell.startMin + cell.durationMin
  const nextDay = end >= 1440 ? " (+1)" : ""
  return `${formatMinutes(cell.startMin)}–${formatMinutes(end)}${nextDay} · ${formatHours(cell.durationMin / 60)} h`
}

export function formatHours(hours: number) {
  return hours.toLocaleString("de-DE", { maximumFractionDigits: 2 })
}

/** „Mo, 07.12.2026“ */
export function formatLongDate(isoDate: string) {
  return new Date(`${isoDate}T12:00:00`).toLocaleDateString("de-DE", {
    weekday: "short",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  })
}

/** „07.12.“ */
export function formatShortDate(isoDate: string) {
  const [, month, day] = isoDate.split("-")
  return `${day}.${month}.`
}

/** Montag der Woche eines ISO-Datums (lokal, ohne Zeitzonenverschiebung). */
export function weekStartOf(isoDate: string) {
  const date = new Date(`${isoDate}T12:00:00`)
  date.setDate(date.getDate() - ((date.getDay() + 6) % 7))
  return toIsoDate(date)
}

export function toIsoDate(date: Date) {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`
}

export function addDays(isoDate: string, days: number) {
  const date = new Date(`${isoDate}T12:00:00`)
  date.setDate(date.getDate() + days)
  return toIsoDate(date)
}

/** CSS-Klasse und Kurztext zur Stundenlage gegenüber dem Monatsziel. */
export function targetStatusClass(status: string) {
  switch (status) {
    case "Unterdeckung":
      return "under"
    case "Soll erreicht":
      return "reached"
    case "Überschreitung":
      return "over"
    default:
      return "none"
  }
}
