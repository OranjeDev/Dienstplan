// Testdaten für scheduleExport.test.ts (werden von der Anwendung nicht verwendet).
import type { ExportInput } from "../../src/lib/scheduleExport.ts"
import type { MonthView, ViewCell } from "../../src/types/schedule.ts"

const date = (day: number) => `2026-12-${String(day).padStart(2, "0")}`

function cell(employeeId: string, day: number, kind: ViewCell["kind"], label: string, extra: Partial<ViewCell> = {}): ViewCell {
  return {
    employeeId,
    date: date(day),
    kind,
    label,
    color: null,
    positionId: null,
    shiftName: null,
    startMin: null,
    durationMin: null,
    ...extra,
  }
}

const early = { positionId: "p-f1", shiftName: "Früh", startMin: 360, durationMin: 480 }
const night = { positionId: "p-n1", shiftName: "Nacht", color: "#3d3566", startMin: 1320, durationMin: 480 }

export function exportInput(): ExportInput {
  const position = (positionId: string, code: string, shiftName: string, color: string) => ({
    positionId,
    code,
    shiftName,
    color,
    active: true,
    days: [],
    required: 0,
    assigned: 0,
    open: 0,
    over: 0,
  })
  const total = (day: number, required: number, filled: number, over: number) => ({
    date: date(day),
    required,
    filled,
    open: required - filled,
    over,
  })
  const view: MonthView = {
    year: 2026,
    month: 12,
    days: Array.from({ length: 31 }, (_, index) => {
      const weekday = new Date(Date.UTC(2026, 11, index + 1)).getUTCDay()
      return {
        date: date(index + 1),
        day: index + 1,
        weekday: ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"][weekday],
        kind: weekday === 0 ? "sunday" : weekday === 6 ? "saturday" : "weekday",
        holiday: index + 1 === 25 ? "1. Weihnachtstag" : index + 1 === 26 ? "2. Weihnachtstag" : null,
        bankHoliday: index + 1 === 24 ? "Heiligabend" : null,
      }
    }),
    cells: [
      cell("e1", 1, "position", "F1", { ...early, color: "#f2c65f" }),
      cell("e1", 2, "position", "N1", night),
      cell("e1", 3, "free", "Frei"),
      cell("e1", 4, "vacation", "Urlaub"),
      cell("e1", 5, "sick", "Krank"),
      cell("e1", 8, "legacy", "Tag", { startMin: 480, durationMin: 450 }),
      cell("e2", 1, "position", "F1", { ...early, color: null }),
      cell("e2", 9, "other", "Sonderdienst"),
      cell("e3", 3, "vacationUncredited", "Urlaub"),
    ],
    wishes: [{ employeeId: "e1", date: date(10), priority: "Wichtig" }],
    plannedVacation: [{ employeeId: "e2", date: date(15) }],
    positions: [position("p-f1", "F1", "Früh", "#f2c65f"), position("p-n1", "N1", "Nacht", "#3d3566")],
    dayTotals: [total(1, 2, 2, 0), total(2, 2, 1, 0), total(3, 2, 2, 1)],
    hours: [
      {
        employeeId: "e1",
        monthlyTargetH: 176,
        absenceCreditH: 16,
        workedH: 23.5,
        totalH: 39.5,
        differenceH: -136.5,
        legacyEntries: 1,
        targetStatus: "Unterdeckung",
      },
      {
        employeeId: "e2",
        monthlyTargetH: 176,
        absenceCreditH: 0,
        workedH: 8,
        totalH: 8,
        differenceH: -168,
        legacyEntries: 0,
        targetStatus: "Unterdeckung",
      },
    ],
  }
  return {
    view,
    employees: [
      { id: "e1", name: "Łukasz Ährenfeld", inactive: false },
      { id: "e2", name: "Erika Muster", inactive: false },
      { id: "e3", name: "Max Ohnestunden", inactive: true },
    ],
    releaseStatus: "Nicht freigegeben (Arbeitsstand)",
    createdAt: new Date(2026, 11, 2, 9, 30),
  }
}
