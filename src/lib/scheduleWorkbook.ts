// Beschreibung der Excel-Arbeitsmappe (gerendert in src-tauri/src/export.rs).

import { personalSummary, type ExportHours, type MonthExport, type PersonalExport } from "./scheduleExport.ts"

export type SheetCell = {
  text?: string
  number?: number
  /** ISO-Datum – wird als echtes Excel-Datum geschrieben */
  date?: string
  fill?: string
  color?: string
  bold?: boolean
  size?: number
  align?: "left" | "center" | "right"
  border?: boolean
  wrap?: boolean
  numFormat?: string
}

export type SheetSpec = {
  name: string
  landscape: boolean
  /** Spaltenbreiten in Zeichen */
  columns: number[]
  rows: { height?: number; cells: SheetCell[] }[]
  freezeRows: number
  freezeCols: number
  /** Druck: wiederholte Kopfzeilen [erste, letzte], 0-basiert */
  repeatRows: [number, number]
  footer: string
}

export type WorkbookSpec = { title: string; sheets: SheetSpec[] }

const MUTED = "#6f665a"
const HEAD: SheetCell = { fill: "#f8f5ee", bold: true, border: true }
const HOURS_FORMAT = "0.00"
const DIFFERENCE_FORMAT = "+0.00;-0.00;0.00"

const optional = (value: string | null) => value ?? undefined

const titleRows = (title: string, subtitle: string): SheetSpec["rows"] => [
  { height: 24, cells: [{ text: title, bold: true, size: 16 }] },
  { cells: [{ text: subtitle, color: MUTED }] },
  { cells: [] },
]

/** Spaltenbreite nach längstem Inhalt, begrenzt auf [min, max]. */
export const fitWidth = (texts: string[], min: number, max: number) =>
  Math.min(max, Math.max(min, ...texts.map((text) => text.length + 2)))

function hourCells(hours: ExportHours | null): SheetCell[] {
  if (!hours) return Array.from({ length: 6 }, () => ({ border: true }))
  const value = (number: number): SheetCell => ({ number, numFormat: HOURS_FORMAT, border: true })
  return [
    hours.target > 0 ? value(hours.target) : { text: "–", align: "right", border: true },
    value(hours.worked),
    value(hours.credit),
    { ...value(hours.total), bold: true },
    { number: hours.difference, numFormat: DIFFERENCE_FORMAT, border: true },
    { text: hours.status, border: true },
  ]
}

export function monthWorkbook(data: MonthExport): WorkbookSpec {
  const heading = `${data.title} ${data.period}`
  const subtitle = `${data.status} · ${data.created}`
  const footer = `${heading} – ${data.status}`
  const nameWidth = fitWidth(
    data.rows.map((row) => row.name),
    18,
    34,
  )
  const dayWidth = fitWidth(
    [...data.rows.flatMap((row) => row.cells), ...data.coverage].map((cell) => cell.label),
    5.5,
    14,
  )
  const dayHead = (content: (day: MonthExport["days"][number]) => SheetCell) =>
    data.days.map((day): SheetCell => ({
      ...content(day),
      fill: optional(day.fill),
      color: optional(day.color),
      bold: true,
      align: "center",
      border: true,
    }))

  const plan: SheetSpec = {
    name: "Dienstplan",
    landscape: true,
    columns: [nameWidth, ...data.days.map(() => dayWidth), 10, 10],
    freezeRows: 5,
    freezeCols: 1,
    repeatRows: [3, 4],
    footer,
    rows: [
      ...titleRows(heading, subtitle),
      {
        cells: [
          { ...HEAD },
          ...dayHead((day) => ({ text: day.weekday })),
          { ...HEAD, text: "Gesamt", align: "center" },
          { ...HEAD, text: "Differenz", align: "center" },
        ],
      },
      {
        cells: [
          { ...HEAD, text: "Mitarbeiter" },
          ...dayHead((day) => ({ number: day.day, numFormat: "0" })),
          { ...HEAD, text: "Std.", align: "center" },
          { ...HEAD, text: "Std.", align: "center" },
        ],
      },
      ...data.rows.map((row) => ({
        height: 20,
        cells: [
          { text: row.name, bold: true, border: true },
          ...row.cells.map((cell, index): SheetCell => ({
            text: cell.label,
            fill: optional(cell.fill ?? data.days[index].tint),
            color: optional(cell.color),
            bold: true,
            align: "center",
            border: true,
          })),
          ...(row.hours
            ? [
                { number: row.hours.total, numFormat: HOURS_FORMAT, border: true },
                { number: row.hours.difference, numFormat: DIFFERENCE_FORMAT, border: true },
              ]
            : [{ border: true }, { border: true }]),
        ],
      })),
      {
        cells: [
          { ...HEAD, text: "Besetzt / Bedarf" },
          ...data.coverage.map((item): SheetCell => ({
            text: item.label,
            fill: optional(item.fill),
            color: optional(item.color),
            bold: true,
            align: "center",
            border: true,
          })),
        ],
      },
    ],
  }

  const hours: SheetSpec = {
    name: "Stunden",
    landscape: false,
    columns: [nameWidth, 12, 12, 12, 12, 12, 18],
    freezeRows: 4,
    freezeCols: 1,
    repeatRows: [3, 3],
    footer,
    rows: [
      ...titleRows(`Soll / Ist ${data.period}`, subtitle),
      {
        cells: ["Mitarbeiter", "Monatsziel", "Gearbeitet", "Gutschrift", "Gesamt", "Differenz", "Status"].map(
          (text, index): SheetCell => ({ ...HEAD, text, align: index > 0 && index < 6 ? "right" : "left" }),
        ),
      },
      ...data.rows.map((row) => ({ cells: [{ text: row.name, border: true }, ...hourCells(row.hours)] })),
    ],
  }

  const legend: SheetSpec = {
    name: "Legende",
    landscape: false,
    columns: [
      fitWidth(
        data.legend.map((item) => item.label),
        12,
        24,
      ),
      60,
    ],
    freezeRows: 4,
    freezeCols: 0,
    repeatRows: [3, 3],
    footer,
    rows: [
      ...titleRows(`Legende ${data.period}`, subtitle),
      { cells: [{ ...HEAD, text: "Kürzel" }, { ...HEAD, text: "Bedeutung" }] },
      ...data.legend.map((item) => ({
        cells: [
          {
            text: item.label,
            fill: optional(item.fill),
            color: optional(item.color),
            bold: true,
            align: "center",
            border: true,
          } satisfies SheetCell,
          { text: item.text, border: true, wrap: true },
        ],
      })),
      ...(data.holidays.length > 0
        ? [{ cells: [] }, { cells: [{ text: "Feiertage", bold: true }] }, ...data.holidays.map((text) => ({ cells: [{ text }] }))]
        : []),
    ],
  }

  return { title: heading, sheets: [plan, hours, legend] }
}

export function personalWorkbook(data: PersonalExport): WorkbookSpec {
  const heading = `${data.title} ${data.period}`
  const head = ["Datum", "Tag", "Dienst", "Schicht", "Beginn", "Ende", "Stunden", "Bemerkung"]
  const width = (pick: (row: PersonalExport["rows"][number]) => string, min: number, max: number) =>
    fitWidth(data.rows.map(pick), min, max)

  return {
    title: `${heading} – ${data.employee}`,
    sheets: [
      {
        name: "Dienstplan",
        landscape: false,
        columns: [12, 6, width((row) => row.label, 12, 24), width((row) => row.shift, 16, 28), 9, 12, 10, width((row) => row.remark, 22, 50)],
        freezeRows: 5,
        freezeCols: 0,
        repeatRows: [4, 4],
        footer: `${data.employee} – ${data.period} – ${data.status}`,
        rows: [
          { height: 24, cells: [{ text: data.employee, bold: true, size: 16 }] },
          { cells: [{ text: heading, bold: true }] },
          { cells: [{ text: `${data.status} · ${data.created}`, color: MUTED }] },
          { cells: [] },
          {
            cells: head.map((text): SheetCell => ({
              ...HEAD,
              text,
              align: text === "Schicht" || text === "Bemerkung" ? "left" : "center",
            })),
          },
          ...data.rows.map((row) => {
            const base: SheetCell = { fill: optional(row.tint), border: true }
            const centered: SheetCell = { ...base, align: "center" }
            return {
              height: 18,
              cells: [
                { ...centered, date: row.iso },
                { ...centered, text: row.weekday },
                { ...centered, text: row.label, fill: optional(row.fill ?? row.tint), color: optional(row.color), bold: true },
                { ...base, text: row.shift },
                { ...centered, text: row.start },
                { ...centered, text: row.end },
                row.hours === null ? base : { ...centered, number: row.hours, numFormat: HOURS_FORMAT },
                { ...base, text: row.remark, wrap: true },
              ],
            }
          }),
          { cells: [] },
          { cells: [{ text: "Zusammenfassung", bold: true }] },
          // Beschriftung läuft über die Spalten A–C, der Wert steht in Spalte D.
          ...personalSummary(data).map(({ label, value, kind }) => ({
            cells: [
              { text: kind === "count" ? label : `${label} (Std.)` },
              {},
              {},
              {
                number: value,
                numFormat: kind === "count" ? "0" : kind === "hours" ? HOURS_FORMAT : DIFFERENCE_FORMAT,
                align: "left",
              } satisfies SheetCell,
            ],
          })),
        ],
      },
    ],
  }
}
