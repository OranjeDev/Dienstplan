// Exportmodell des Dienstplans (testbar ohne Oberfläche): bereitet die
// vorhandene Monatsansicht (`MonthView`) für Excel und PDF auf. Keine eigene
// Stunden- oder Besetzungsberechnung – alle Summen stammen aus dem Backend.
//
// Exportiert wird der eingetragene Dienstplan. Planungshinweise (Wunschfrei,
// vorgemerkter Urlaub) haben keine Wirkung auf den Plan und bleiben außen vor.

import type { MonthReleases } from "../types/release"
import type { MonthView, ViewCell, ViewDay } from "../types/schedule"
import {
  CELL_KIND_LABEL,
  cellKey,
  cellShortLabel,
  cellTimeLabel,
  formatMinutes,
  formatShortDate,
  indexMonthView,
  readableTextColor,
} from "../components/schedule/scheduleHelpers.ts"

export type ExportFormat = "xlsx" | "pdf"
export type ExportScope = "month" | "employee"

/** Zeilen wie in der Matrix (sortiert, inkl. inaktiver mit Einträgen). */
export type ExportEmployee = { id: string; name: string; inactive: boolean }

export type ExportInput = {
  view: MonthView
  employees: ExportEmployee[]
  releaseStatus: string
  createdAt: Date
}

/** Farben als #rrggbb; null = keine Füllung bzw. Standardschrift. */
export type Tone = { fill: string | null; color: string | null }

export type ExportDay = Tone & {
  iso: string
  day: number
  weekday: string
  holiday: string | null
  bankHoliday: string | null
  /** Spaltentönung leerer Zellen (Wochenende/Feiertag) */
  tint: string | null
}

export type ExportCell = Tone & { label: string }

export type ExportHours = {
  target: number
  worked: number
  credit: number
  total: number
  difference: number
  status: string
}

export type MonthExport = {
  title: string
  period: string
  status: string
  created: string
  days: ExportDay[]
  rows: { name: string; cells: ExportCell[]; hours: ExportHours | null }[]
  coverage: ExportCell[]
  legend: (Tone & { label: string; text: string })[]
  holidays: string[]
}

export type PersonalRow = Tone & {
  iso: string
  weekday: string
  /** Kürzel bzw. Eintragstyp; leer = kein Eintrag */
  label: string
  shift: string
  start: string
  end: string
  hours: number | null
  remark: string
  tint: string | null
}

export type PersonalExport = {
  title: string
  employee: string
  period: string
  status: string
  created: string
  rows: PersonalRow[]
  hours: ExportHours | null
  counts: { label: string; value: number }[]
}

// Entspricht den Tokens in MonthSchedule.css (helles Schema, druckgeeignet).
const DAY_TONE: Record<ViewDay["kind"], { fill: string; color: string; tint: string | null }> = {
  weekday: { fill: "#dcefd9", color: "#22502b", tint: null },
  saturday: { fill: "#fbf3d2", color: "#6a5110", tint: "#fdf8e6" },
  sunday: { fill: "#f9e3e0", color: "#8a2b22", tint: "#fcefed" },
}
const HOLIDAY_TONE = { fill: "#d9483b", color: "#ffffff", tint: "#fbdcd8" }
const NEUTRAL_TONE: Tone = { fill: "#e7e4de", color: "#24211e" }
const EMPTY_TONE: Tone = { fill: null, color: null }
const KIND_TONE: Record<Exclude<ViewCell["kind"], "position">, Tone> = {
  legacy: { fill: "#f4f2ee", color: "#6f665a" },
  other: { fill: "#f4f2ee", color: "#6f665a" },
  free: { fill: "#f1eee8", color: "#6f665a" },
  vacation: { fill: "#bfe3c4", color: "#1d4d27" },
  vacationUncredited: { fill: "#bfe3c4", color: "#1d4d27" },
  sick: { fill: "#f3dcef", color: "#7a2d6c" },
}
/** Ausgeschriebene Abwesenheiten (Legende und persönlicher Plan). */
const ABSENCE_LABEL: Partial<Record<ViewCell["kind"], string>> = {
  free: "Frei",
  vacation: "Urlaub",
  vacationUncredited: "Urlaub",
  sick: "Krank",
}

const isHex = (value: string | null): value is string => /^#[0-9a-f]{6}$/i.test(value ?? "")

function cellTone(cell: ViewCell): Tone {
  if (cell.kind !== "position") return KIND_TONE[cell.kind]
  return isHex(cell.color) ? { fill: cell.color, color: readableTextColor(cell.color) } : NEUTRAL_TONE
}

export function monthLabel(year: number, month: number) {
  return new Date(year, month - 1, 1).toLocaleDateString("de-DE", { month: "long", year: "numeric" })
}

const createdLabel = (date: Date) =>
  `Erstellt am ${date.toLocaleString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" })}`

/** Freigabestatus für Kopf- und Fußzeile; null = konnte nicht geladen werden. */
export function releaseStatusText(info: MonthReleases | null): string {
  if (!info) return "Freigabestatus nicht ermittelbar"
  if (!info.active) return "Nicht freigegeben (Arbeitsstand)"
  const changes = info.impact.length
  return `Freigegeben – Version ${info.active.version}${changes > 0 ? ` (${changes} Abweichung(en) seit der Freigabe)` : ""}`
}

/** „Dienstplan_2026-12_Erika_Muster.pdf“ – ohne unzulässige Dateinamenzeichen. */
export function exportFileName(view: Pick<MonthView, "year" | "month">, format: ExportFormat, employeeName = "") {
  const base = `Dienstplan_${view.year}-${String(view.month).padStart(2, "0")}`
  const person = employeeName
    .replace(/[\\/:*?"<>|\p{Cc}.]/gu, " ")
    .trim()
    .replace(/\s+/g, "_")
  return `${base}${person ? `_${person}` : ""}.${format}`
}

function exportDays(view: MonthView): ExportDay[] {
  return view.days.map((day) => ({
    iso: day.date,
    day: day.day,
    weekday: day.weekday,
    holiday: day.holiday ?? null,
    bankHoliday: day.bankHoliday ?? null,
    ...(day.holiday ? HOLIDAY_TONE : DAY_TONE[day.kind]),
  }))
}

function hoursOf(view: MonthView, employeeId: string): ExportHours | null {
  const item = view.hours.find((entry) => entry.employeeId === employeeId)
  if (!item) return null
  return {
    target: item.monthlyTargetH,
    worked: item.workedH,
    credit: item.absenceCreditH,
    total: item.totalH,
    difference: item.differenceH,
    status: item.targetStatus,
  }
}

/** Legende nur mit den im Monat tatsächlich vorkommenden Einträgen. */
function buildLegend(view: MonthView, cells: ViewCell[]): MonthExport["legend"] {
  const order = new Map(view.positions.map((row, index) => [row.positionId, index]))
  const kinds = Object.keys(KIND_TONE)
  const rank = (cell: ViewCell) =>
    cell.kind === "position" ? (order.get(cell.positionId ?? "") ?? order.size) : order.size + 1 + kinds.indexOf(cell.kind)
  const entries = new Map<string, MonthExport["legend"][number]>()
  for (const cell of [...cells].sort((a, b) => rank(a) - rank(b))) {
    const label = cellShortLabel(cell)
    const text =
      cell.kind === "position" || cell.kind === "legacy"
        ? [cell.kind === "legacy" ? CELL_KIND_LABEL.legacy : cell.shiftName, cellTimeLabel(cell)].filter(Boolean).join(" · ")
        : (ABSENCE_LABEL[cell.kind] ?? CELL_KIND_LABEL[cell.kind])
    const key = `${label}|${text}`
    if (!entries.has(key)) entries.set(key, { label, text, ...cellTone(cell) })
  }
  return [...entries.values()]
}

/** Besetzungszeile mit derselben Farbgebung wie die Matrix. */
function buildCoverage(view: MonthView): ExportCell[] {
  const totals = new Map(view.dayTotals.map((total) => [total.date, total]))
  return view.days.map((day) => {
    const total = totals.get(day.date)
    if (!total || (total.required === 0 && total.over === 0)) return { label: "–", ...EMPTY_TONE }
    const base = total.required > 0 ? `${total.filled}/${total.required}` : "–"
    const label = total.over > 0 ? `${base}+${total.over}` : base
    if (total.open > 0) return { label, fill: "#fbe3e0", color: "#a23b31" }
    if (total.over > 0) return { label, fill: "#e2ebf8", color: "#2f5591" }
    return { label, fill: "#e5f3e7", color: "#2d6a3a" }
  })
}

export function buildMonthExport({ view, employees, releaseStatus, createdAt }: ExportInput): MonthExport {
  const { cells } = indexMonthView(view)
  const shown = new Set(employees.map((employee) => employee.id))
  return {
    title: "Dienstplan",
    period: monthLabel(view.year, view.month),
    status: releaseStatus,
    created: createdLabel(createdAt),
    days: exportDays(view),
    rows: employees.map((employee) => ({
      name: employee.name + (employee.inactive ? " (inaktiv)" : ""),
      cells: view.days.map((day) => {
        const cell = cells.get(cellKey(employee.id, day.date))
        return cell ? { label: cellShortLabel(cell), ...cellTone(cell) } : { label: "", ...EMPTY_TONE }
      }),
      hours: hoursOf(view, employee.id),
    })),
    coverage: buildCoverage(view),
    legend: buildLegend(
      view,
      view.cells.filter((cell) => shown.has(cell.employeeId)),
    ),
    holidays: view.days.flatMap((day) => {
      if (day.holiday) return [`${formatShortDate(day.date)} ${day.holiday}`]
      if (day.bankHoliday) return [`${formatShortDate(day.date)} ${day.bankHoliday} (Bank-/Versicherungsfeiertag, B/V)`]
      return []
    }),
  }
}

export function buildPersonalExport(
  { view, employees, releaseStatus, createdAt }: ExportInput,
  employeeId: string,
): PersonalExport {
  const employee = employees.find((item) => item.id === employeeId)
  if (!employee) throw new Error("Der ausgewählte Mitarbeiter ist in diesem Monat nicht vorhanden.")
  const { cells } = indexMonthView(view)
  const own = view.days.map((day) => cells.get(cellKey(employeeId, day.date)))
  const count = (...kinds: ViewCell["kind"][]) => own.filter((cell) => cell && kinds.includes(cell.kind)).length

  return {
    title: "Persönlicher Dienstplan",
    employee: employee.name + (employee.inactive ? " (inaktiv)" : ""),
    period: monthLabel(view.year, view.month),
    status: releaseStatus,
    created: createdLabel(createdAt),
    rows: exportDays(view).map((day, index) => {
      const cell = own[index]
      const remark = [
        day.holiday
          ? `Feiertag: ${day.holiday}`
          : day.bankHoliday
            ? `Bank-/Versicherungsfeiertag: ${day.bankHoliday}`
            : "",
        cell?.kind === "legacy" ? CELL_KIND_LABEL.legacy : "",
        cell?.kind === "vacationUncredited" ? "ohne Gutschrift" : "",
      ]
      const row: PersonalRow = {
        iso: day.iso,
        weekday: day.weekday,
        label: cell ? (ABSENCE_LABEL[cell.kind] ?? cell.label) : "",
        shift: cell?.shiftName ?? "",
        start: "",
        end: "",
        hours: null,
        remark: remark.filter(Boolean).join(" · "),
        tint: day.tint,
        ...(cell ? cellTone(cell) : EMPTY_TONE),
      }
      if (cell && cell.startMin !== null && cell.durationMin !== null) {
        const end = cell.startMin + cell.durationMin
        row.start = formatMinutes(cell.startMin)
        row.end = formatMinutes(end) + (end >= 1440 ? " (+1)" : "")
        row.hours = cell.durationMin / 60
      }
      return row
    }),
    hours: hoursOf(view, employeeId),
    counts: [
      { label: "Dienste", value: count("position", "legacy") },
      { label: "Frei", value: count("free") },
      { label: "Urlaub", value: count("vacation", "vacationUncredited") },
      { label: "Krank", value: count("sick") },
    ],
  }
}

/** Kennzahlen unter dem persönlichen Plan (Excel und PDF). */
export function personalSummary(data: PersonalExport): { label: string; value: number; kind: "count" | "hours" | "difference" }[] {
  const counts = data.counts.map((item) => ({ ...item, kind: "count" as const }))
  if (!data.hours) return counts
  const { target, worked, credit, total, difference } = data.hours
  return [
    ...counts,
    ...(target > 0 ? [{ label: "Monatsziel", value: target, kind: "hours" as const }] : []),
    { label: "Gearbeitet", value: worked, kind: "hours" },
    { label: "Gutschrift", value: credit, kind: "hours" },
    { label: "Gesamt", value: total, kind: "hours" },
    { label: "Differenz", value: difference, kind: "difference" },
  ]
}
