// Excel-/PDF-Export des Dienstplans. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import {
  buildMonthExport,
  buildPersonalExport,
  exportFileName,
  personalSummary,
  releaseStatusText,
} from "../../src/lib/scheduleExport.ts"
import { fitLabel, monthPdf, personalPdf, renderPdf } from "../../src/lib/schedulePdf.ts"
import { fitWidth, monthWorkbook, personalWorkbook } from "../../src/lib/scheduleWorkbook.ts"
import type { MonthReleases } from "../../src/types/release.ts"
import { exportInput } from "./scheduleExportFixture.ts"

test("Monatsexport enthält alle Mitarbeiter und jeden Kalendertag in Matrixreihenfolge", () => {
  const input = exportInput()
  const data = buildMonthExport(input)
  assert.equal(data.period, "Dezember 2026")
  assert.equal(data.days.length, 31)
  assert.deepEqual(
    data.rows.map((row) => row.name),
    ["Łukasz Ährenfeld", "Erika Muster", "Max Ohnestunden (inaktiv)"],
  )
  for (const row of data.rows) assert.equal(row.cells.length, 31)
  // Jede Zelle der Ansicht erscheint genau einmal.
  const filled = data.rows.flatMap((row) => row.cells).filter((cell) => cell.label !== "")
  assert.equal(filled.length, input.view.cells.length)
})

test("Zellen zeigen Kürzel, Abwesenheit und Katalogfarbe; ungültige Farben bleiben neutral", () => {
  const [first, second] = buildMonthExport(exportInput()).rows
  assert.deepEqual(first.cells[0], { label: "F1", fill: "#f2c65f", color: "#24211e" })
  assert.equal(first.cells[1].label, "N1")
  assert.equal(first.cells[2].label, "frei")
  assert.equal(first.cells[3].label, "Url")
  assert.equal(first.cells[4].label, "Krk")
  assert.deepEqual(first.cells[6], { label: "", fill: null, color: null })
  // Ohne Katalogfarbe: neutrale Füllung statt CSS-Variable.
  assert.equal(second.cells[0].fill, "#e7e4de")
  assert.match(second.cells[0].color ?? "", /^#/)
})

test("Stunden und Besetzung kommen unverändert aus der Monatsansicht", () => {
  const data = buildMonthExport(exportInput())
  assert.deepEqual(data.rows[0].hours, {
    target: 176,
    worked: 23.5,
    credit: 16,
    total: 39.5,
    difference: -136.5,
    status: "Unterdeckung",
  })
  assert.equal(data.rows[2].hours, null)
  assert.equal(data.coverage[0].label, "2/2")
  assert.equal(data.coverage[1].label, "1/2")
  assert.equal(data.coverage[2].label, "2/2+1")
  assert.equal(data.coverage[3].label, "–")
})

test("Legende nennt nur vorkommende Einträge ohne Duplikate, Positionen zuerst", () => {
  const { legend, holidays } = buildMonthExport(exportInput())
  assert.deepEqual(
    legend.map((item) => item.label),
    ["F1", "N1", "Tag", "Sonderdienst", "frei", "Url", "Krk"],
  )
  assert.match(legend[1].text, /Nacht · 22:00–06:00 \(\+1\)/)
  assert.ok(holidays.includes("25.12. 1. Weihnachtstag"))
  assert.ok(holidays.some((text) => text.startsWith("24.12. Heiligabend") && text.includes("B/V")))
})

test("Wunschfrei und vorgemerkter Urlaub erscheinen nicht im Export", () => {
  const input = exportInput()
  assert.ok(input.view.wishes.length > 0 && input.view.plannedVacation!.length > 0)
  const text = JSON.stringify([
    buildMonthExport(input),
    ...input.employees.map((employee) => buildPersonalExport(input, employee.id)),
  ])
  assert.doesNotMatch(text, /Wunsch|vorm|🌴/)
})

test("Persönlicher Plan enthält ausschließlich den ausgewählten Mitarbeiter", () => {
  const data = buildPersonalExport(exportInput(), "e1")
  assert.equal(data.employee, "Łukasz Ährenfeld")
  assert.equal(data.rows.length, 31)
  assert.doesNotMatch(JSON.stringify([data, personalWorkbook(data), personalPdf(data)]), /Muster|Ohnestunden/)

  const [early, night, free] = data.rows
  assert.deepEqual([early.label, early.shift, early.start, early.end, early.hours], ["F1", "Früh", "06:00", "14:00", 8])
  assert.deepEqual([night.start, night.end, night.hours], ["22:00", "06:00 (+1)", 8])
  assert.deepEqual([free.label, free.start, free.hours], ["Frei", "", null])
  assert.match(data.rows[24].remark, /Feiertag: 1\. Weihnachtstag/)
  assert.deepEqual(
    data.counts.map((item) => item.value),
    [3, 1, 1, 1],
  )
})

test("Unbekannter Mitarbeiter ergibt einen verständlichen Fehler", () => {
  assert.throws(() => buildPersonalExport(exportInput(), "fehlt"), /nicht vorhanden/)
})

test("Zusammenfassung ohne Stundenwerte bleibt auf Zähler beschränkt", () => {
  assert.equal(personalSummary(buildPersonalExport(exportInput(), "e3")).length, 4)
  assert.deepEqual(
    personalSummary(buildPersonalExport(exportInput(), "e1")).map((item) => item.label),
    ["Dienste", "Frei", "Urlaub", "Krank", "Monatsziel", "Gearbeitet", "Gutschrift", "Gesamt", "Differenz"],
  )
})

test("Freigabestatus benennt Version, Abweichungen und fehlende Information", () => {
  assert.match(releaseStatusText(null), /nicht ermittelbar/)
  const info = { active: null, impact: [], history: [] } as unknown as MonthReleases
  assert.match(releaseStatusText(info), /^Nicht freigegeben/)
  const released = { ...info, active: { version: 3 }, impact: [] } as unknown as MonthReleases
  assert.equal(releaseStatusText(released), "Freigegeben – Version 3")
  const changed = { ...released, impact: [{}, {}] } as unknown as MonthReleases
  assert.match(releaseStatusText(changed), /2 Abweichung/)
})

test("Dateinamen sind sprechend und ohne unzulässige Zeichen", () => {
  const month = { year: 2026, month: 3 }
  assert.equal(exportFileName(month, "pdf"), "Dienstplan_2026-03.pdf")
  assert.equal(exportFileName(month, "xlsx", "Łukasz Ährenfeld"), "Dienstplan_2026-03_Łukasz_Ährenfeld.xlsx")
  assert.equal(exportFileName(month, "pdf", "../A:B\u0007 Dr. C"), "Dienstplan_2026-03_A_B_Dr_C.pdf")
})

test("Excel-Monatsplan: vollständige Zeilen, passende Breiten, echte Zahlen", () => {
  const data = buildMonthExport(exportInput())
  const { sheets } = monthWorkbook(data)
  assert.deepEqual(
    sheets.map((sheet) => sheet.name),
    ["Dienstplan", "Stunden", "Legende"],
  )
  const [plan, hours] = sheets
  assert.equal(plan.landscape, true)
  assert.equal(plan.columns.length, 1 + 31 + 2)
  assert.equal(plan.rows.length, 5 + data.rows.length + 1)
  for (const row of plan.rows.slice(3, -1)) assert.equal(row.cells.length, plan.columns.length)
  assert.ok(plan.columns[0] >= "Max Ohnestunden (inaktiv)".length)
  assert.equal(plan.rows[5].cells[32].number, 39.5)
  assert.equal(hours.rows[4].cells[5].number, -136.5)
  assert.equal(fitWidth(["abc"], 6, 10), 6)
  assert.equal(fitWidth(["x".repeat(50)], 6, 10), 10)
})

test("Excel-Personenplan: Datums- und Zahlenzellen, eine Zeile je Tag", () => {
  const [sheet] = personalWorkbook(buildPersonalExport(exportInput(), "e1")).sheets
  const first = sheet.rows[5].cells
  assert.equal(first.length, sheet.columns.length)
  assert.equal(first[0].date, "2026-12-01")
  assert.equal(first[6].number, 8)
  assert.equal(sheet.rows.filter((row) => row.cells[0]?.date).length, 31)
})

test("PDF: Monatsübersicht A4 quer mit wiederholtem Kopf, Breite passt auf die Seite", () => {
  const definition = monthPdf(buildMonthExport(exportInput()))
  assert.equal(definition.pageSize, "A4")
  assert.equal(definition.pageOrientation, "landscape")
  const table = definition.content.find((item) => item.table)!.table!
  assert.equal(table.headerRows, 2)
  assert.equal(table.body.length, 2 + 3 + 1)
  for (const row of table.body) assert.equal(row.length, 34)
  const widths = table.widths as number[]
  const total = widths.reduce((sum, width) => sum + width, 0) + widths.length * 2 + (widths.length + 1) * 0.5
  assert.ok(total <= 841.89 - 48, `Tabelle zu breit: ${total}`)
  // Überbesetzung steht in eigener Zeile und darf umbrechen.
  const over = table.body[5][3] as { text: string; noWrap?: boolean }
  assert.equal(over.text, "2/2\n+1")
  assert.equal(over.noWrap, false)
  assert.deepEqual(fitLabel("Sonderdienst"), { text: "Sonder…", fontSize: 5 })
})

test("PDF-Dateien werden erzeugt und haben die erwartete Seitenzahl", async () => {
  const pages = (bytes: Uint8Array) => {
    const text = Buffer.from(bytes).toString("latin1")
    assert.ok(text.startsWith("%PDF-"))
    return text.match(/\/Type \/Page\b(?!s)/g)?.length
  }
  const input = exportInput()
  assert.equal(pages(await renderPdf(monthPdf(buildMonthExport(input)))), 1)
  assert.equal(pages(await renderPdf(personalPdf(buildPersonalExport(input, "e1")))), 1)

  // Viele Mitarbeiter: Umbruch auf weitere Seiten statt Abschneiden.
  const employees = Array.from({ length: 60 }, (_, index) => ({ id: `x${index}`, name: `Person ${index}`, inactive: false }))
  assert.ok(pages(await renderPdf(monthPdf(buildMonthExport({ ...input, employees }))))! >= 2)
})

test("Export bleibt lesend und ist an die vorhandene Ansicht angebunden", () => {
  const dialog = readFileSync("src/components/schedule/ExportDialog.tsx", "utf8")
  assert.doesNotMatch(dialog, /create_|update_|delete_|fixture/i)
  const backend = readFileSync("src-tauri/src/export.rs", "utf8")
  assert.doesNotMatch(backend, /rusqlite|open_connection/)
  const entrypoint = readFileSync("src-tauri/src/lib.rs", "utf8")
  assert.match(entrypoint, /export::save_schedule_xlsx_command/)
  assert.match(entrypoint, /export::save_schedule_pdf_command/)
})
