// PDF-Layout des Dienstplans (A4). `pdfmake` wird erst beim Export geladen und
// bettet die Schrift ein – Umlaute und Sonderzeichen in Namen bleiben erhalten.

import type { Content, TDocumentDefinitions, TableCell } from "pdfmake/build/pdfmake.js"
import { personalSummary, type MonthExport, type PersonalExport } from "./scheduleExport.ts"

const BORDER = "#cfc7ba"
const MUTED = "#6f665a"
const HEAD_FILL = "#f8f5ee"
const A4_LANDSCAPE_WIDTH = 841.89

const format = (value: number) => value.toLocaleString("de-DE", { maximumFractionDigits: 2 })
const signed = (value: number) => (value > 0 ? "+" : "") + format(value)
const optional = (value: string | null) => value ?? undefined

/** Dünnes Raster mit wählbarem Innenabstand. */
const grid = (horizontal: number, vertical: number) => ({
  hLineWidth: () => 0.5,
  vLineWidth: () => 0.5,
  hLineColor: () => BORDER,
  vLineColor: () => BORDER,
  paddingLeft: () => horizontal,
  paddingRight: () => horizontal,
  paddingTop: () => vertical,
  paddingBottom: () => vertical,
})

/** Schmale Tageszellen: lange Kürzel kleiner setzen, sehr lange kürzen. */
export function fitLabel(label: string): { text: string; fontSize: number } {
  const text = label.length > 7 ? `${label.slice(0, 6)}…` : label
  return { text, fontSize: text.length <= 3 ? 7.5 : text.length <= 5 ? 6.5 : 5 }
}

const frame = (title: string, data: { status: string; created: string }) => ({
  info: { title, creator: "Dienstplan" },
  footer: (page: number, pages: number): Content => ({
    margin: [24, 6, 24, 0],
    fontSize: 7,
    color: MUTED,
    columns: [
      { text: `${data.status} · ${data.created}` },
      { text: `Seite ${page} von ${pages}`, alignment: "right", width: 80 },
    ],
  }),
})

const heading = (title: string, subtitle: string): Content[] => [
  { text: title, fontSize: 15, bold: true },
  { text: subtitle, fontSize: 8, color: MUTED, margin: [0, 1, 0, 8] },
]

function legendBlock(data: MonthExport): Content[] {
  const blocks: Content[] = []
  if (data.legend.length > 0) {
    const columnCount = 3
    const perColumn = Math.ceil(data.legend.length / columnCount)
    blocks.push(
      { text: "Legende", bold: true, fontSize: 8, margin: [0, 0, 0, 3] },
      {
        columnGap: 10,
        columns: Array.from({ length: columnCount }, (_, column): Content => {
          const items = data.legend.slice(column * perColumn, (column + 1) * perColumn)
          if (items.length === 0) return { text: "", width: "*" }
          return {
            width: "*",
            layout: grid(3, 1.5),
            table: {
              widths: ["auto", "*"],
              body: items.map((item): TableCell[] => [
                {
                  text: item.label,
                  fillColor: optional(item.fill),
                  color: optional(item.color),
                  bold: true,
                  alignment: "center",
                  fontSize: 7,
                },
                { text: item.text, fontSize: 7 },
              ]),
            },
          }
        }),
      },
    )
  }
  if (data.holidays.length > 0) {
    blocks.push({ text: `Feiertage: ${data.holidays.join(" · ")}`, fontSize: 7, color: MUTED, margin: [0, 5, 0, 0] })
  }
  return blocks
}

export function monthPdf(data: MonthExport): TDocumentDefinitions {
  const margin = 24
  const padding = 1
  const nameWidth = 98
  const hoursWidth = 29
  const days = data.days.length
  // Nutzbreite abzüglich Namen, Stunden, Rasterlinien und Innenabständen.
  const free =
    A4_LANDSCAPE_WIDTH - 2 * margin - nameWidth - 2 * hoursWidth - (days + 4) * 0.5 - (days + 3) * 2 * padding
  const dayWidth = Math.floor((free / days) * 100) / 100
  const head = { bold: true, fillColor: HEAD_FILL, fontSize: 7 }
  const dayHead = (text: (day: MonthExport["days"][number]) => string) =>
    data.days.map((day): TableCell => ({
      text: text(day),
      fillColor: optional(day.fill),
      color: optional(day.color),
      bold: true,
      fontSize: 7,
      alignment: "center",
    }))
  const dayCell = (cell: MonthExport["coverage"][number], tint: string | null) => ({
    ...fitLabel(cell.label),
    fillColor: optional(cell.fill ?? tint),
    color: optional(cell.color),
    bold: true,
    alignment: "center" as const,
    noWrap: true,
  })
  const bankRow = data.days.some((day) => day.bankHoliday)

  return {
    ...frame(`${data.title} ${data.period}`, data),
    pageSize: "A4",
    pageOrientation: "landscape",
    pageMargins: [margin, 24, margin, 30],
    content: [
      ...heading(`${data.title} ${data.period}`, data.status),
      {
        layout: grid(padding, 2.6),
        table: {
          headerRows: 2,
          dontBreakRows: true,
          widths: [nameWidth, ...data.days.map(() => dayWidth), hoursWidth, hoursWidth],
          body: [
            [
              { ...head, text: "Mitarbeiter", rowSpan: 2, margin: [1, 6, 0, 0] },
              ...dayHead((day) => day.weekday),
              { ...head, text: "Std.", rowSpan: 2, alignment: "center", margin: [0, 6, 0, 0] },
              { ...head, text: "Diff.", rowSpan: 2, alignment: "center", margin: [0, 6, 0, 0] },
            ],
            ["", ...dayHead((day) => `${day.day}.${bankRow && day.bankHoliday ? "\nB/V" : ""}`), "", ""],
            ...data.rows.map((row): TableCell[] => [
              { text: row.name, bold: true, fontSize: 7.5, margin: [1, 0, 0, 0] },
              ...row.cells.map((cell, index) => dayCell(cell, data.days[index].tint)),
              { text: row.hours ? format(row.hours.total) : "", fontSize: 7, alignment: "right", noWrap: true },
              { text: row.hours ? signed(row.hours.difference) : "", fontSize: 7, alignment: "right", noWrap: true },
            ]),
            [
              { ...head, text: "Besetzt / Bedarf", margin: [1, 0, 0, 0] },
              // Überbesetzung („+1“) in eigener Zeile, damit die Schrift lesbar bleibt.
              ...data.coverage.map((cell): TableCell => {
                const [base, over] = cell.label.split("+")
                return { ...dayCell({ ...cell, label: base }, null), ...(over ? { text: `${base}
+${over}`, noWrap: false } : {}) }
              }),
              { ...head, text: "" },
              { ...head, text: "" },
            ],
          ],
        },
      },
      { unbreakable: true, margin: [0, 10, 0, 0], stack: legendBlock(data) },
    ],
  }
}

export function personalPdf(data: PersonalExport): TDocumentDefinitions {
  const summary = personalSummary(data).map(({ label, value, kind }) => ({
    label,
    value: kind === "count" ? format(value) : `${kind === "hours" ? format(value) : signed(value)} h`,
  }))
  const head = ["Datum", "Tag", "Dienst", "Schicht", "Beginn", "Ende", "Std.", "Bemerkung"]

  return {
    ...frame(`${data.title} ${data.period} – ${data.employee}`, data),
    pageSize: "A4",
    pageMargins: [32, 28, 32, 34],
    content: [
      ...heading(data.employee, `${data.title} · ${data.period} · ${data.status}`),
      {
        layout: grid(4, 2.6),
        table: {
          headerRows: 1,
          dontBreakRows: true,
          widths: [50, 18, 58, 88, 32, 50, 26, "*"],
          body: [
            head.map((text): TableCell => ({
              text,
              bold: true,
              fontSize: 8,
              fillColor: HEAD_FILL,
              alignment: text === "Schicht" || text === "Bemerkung" ? "left" : "center",
            })),
            ...data.rows.map((row): TableCell[] => {
              const base = { fontSize: 8.5, fillColor: optional(row.tint) }
              const centered = { ...base, alignment: "center" as const }
              const [year, month, day] = row.iso.split("-")
              return [
                { ...centered, text: `${day}.${month}.${year}` },
                { ...centered, text: row.weekday },
                {
                  ...centered,
                  text: row.label,
                  bold: true,
                  fillColor: optional(row.fill ?? row.tint),
                  color: optional(row.color),
                },
                { ...base, text: row.shift },
                { ...centered, text: row.start },
                { ...centered, text: row.end },
                { ...centered, text: row.hours === null ? "" : format(row.hours) },
                { ...base, text: row.remark, fontSize: 7 },
              ]
            }),
          ],
        },
      },
      {
        unbreakable: true,
        margin: [0, 10, 0, 0],
        layout: grid(2, 3),
        table: {
          widths: summary.map(() => "*"),
          body: [
            summary.map(({ label }): TableCell => ({
              text: label,
              fontSize: 7,
              color: MUTED,
              alignment: "center",
              fillColor: HEAD_FILL,
            })),
            summary.map(({ value }): TableCell => ({ text: value, fontSize: 8.5, bold: true, alignment: "center" })),
          ],
        },
      },
    ],
  }
}

export async function renderPdf(definition: TDocumentDefinitions): Promise<Uint8Array> {
  const [{ default: pdfMake }, { default: fonts }] = await Promise.all([
    import("pdfmake/build/pdfmake.js"),
    import("pdfmake/build/vfs_fonts.js"),
  ])
  pdfMake.addVirtualFileSystem(fonts)
  // Der Export lädt niemals externe Inhalte nach.
  pdfMake.setUrlAccessPolicy(() => false)
  return new Uint8Array(await pdfMake.createPdf(definition).getBuffer())
}
