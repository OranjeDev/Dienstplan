// Positionsbasierte Monatsansicht (Phase 6, Schritt 7).
// Spiegelt `scheduler::schedule_view::MonthView` (serde camelCase).

import type { WishPriority } from "./planning"

export type DayKind = "weekday" | "saturday" | "sunday"

export type ViewDay = {
  /** ISO-Datum YYYY-MM-DD */
  date: string
  day: number
  /** „Mo“ … „So“ */
  weekday: string
  kind: DayKind
  /** Name des gesetzlichen Feiertags (auch an Samstag/Sonntag); sonst null */
  holiday?: string | null
}

export type CellKind = "position" | "legacy" | "free" | "vacation" | "vacationUncredited" | "sick" | "other"

export type ViewCell = {
  employeeId: string
  date: string
  kind: CellKind
  /** Positionskürzel bzw. Eintragstyp */
  label: string
  /** Positionsfarbe → Schichtfarbe; null = neutraler Fallback */
  color: string | null
  positionId: string | null
  shiftName: string | null
  startMin: number | null
  durationMin: number | null
}

export type ViewWish = {
  employeeId: string
  date: string
  priority: WishPriority
}

export type DayCoverage = {
  date: string
  required: number
  assigned: number
}

export type PositionCoverageRow = {
  positionId: string
  code: string
  shiftName: string
  color: string | null
  active: boolean
  days: DayCoverage[]
  required: number
  assigned: number
  open: number
  over: number
}

export type DayTotal = {
  date: string
  required: number
  filled: number
  open: number
  over: number
}

export type EmployeeHours = {
  employeeId: string
  /** Wochenstunden laut Profil – nur Information, kein Planungsziel */
  weeklyHours: number
  monthlyTargetH: number
  absenceCreditH: number
  workedH: number
  totalH: number
  differenceH: number
  legacyEntries: number
  /** „Unterdeckung“ | „Soll erreicht“ | „Überschreitung“ | „kein Planungsziel“ */
  targetStatus: string
}

export type WeekHours = {
  /** Montag der ISO-Woche */
  weekStart: string
  employeeId: string
  hours: number
}

export type MonthView = {
  year: number
  month: number
  days: ViewDay[]
  cells: ViewCell[]
  wishes: ViewWish[]
  positions: PositionCoverageRow[]
  dayTotals: DayTotal[]
  hours: EmployeeHours[]
  weekHours: WeekHours[]
  /** Vorgemerkter Urlaub – nur Anzeige, keine feste Abwesenheit */
  plannedVacation?: { employeeId: string; date: string }[]
}
