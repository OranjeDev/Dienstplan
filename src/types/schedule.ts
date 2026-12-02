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
  /** Bank-/Versicherungsfeiertag: Besetzung wie am Sonntag. */
  bankHoliday?: string | null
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
  monthlyTargetH: number
  absenceCreditH: number
  workedH: number
  totalH: number
  differenceH: number
  legacyEntries: number
  /** „Unterdeckung“ | „Soll erreicht“ | „Überschreitung“ | „kein Planungsziel“ */
  targetStatus: string
  /** Weiche Mindeststunden (Einstellung, Standard 173 h); 0 = keine Vorgabe/inaktiv. */
  minTotalH?: number
  /** Fehlstunden bis zu den Mindeststunden (0 = erreicht). */
  minShortfallH?: number
  /** Ursache der Fehlstunden; leer ohne Fehlstunden. */
  minShortfallReason?: string
  freeDays?: FreeDays
  freeDaysPerWeek?: number
  /** „zu wenige freie Tage“ | „im Zielbereich“ | „mehr freie Tage als vorgesehen“ | „kein Bezugszeitraum“ | "" */
  freeDaysStatus?: string
}

/** Freie Tage im Monat; Urlaub/Krank zählen weder als frei noch zum Bezugszeitraum. */
export type FreeDays = {
  referenceDays: number
  freeDays: number
  workDays: number
  excludedDays: number
}

/** Sonntags-/Feiertagsdienste: Monat, Vormonate und fairer (korrigierter) Anteil. */
export type FairnessRow = {
  employeeId: string
  sundays: number
  sundaysExpected: number | null
  sundaysHistory: number | null
  sundaysCarry: number
  holidays: number
  holidaysExpected: number | null
  holidaysHistory: number | null
  holidaysCarry: number
  monthsHistory: number | null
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
  /** Vorgemerkter Urlaub – nur Anzeige, keine feste Abwesenheit */
  plannedVacation?: { employeeId: string; date: string }[]
  /** Zielbereich freie Tage je Woche (Einstellung) */
  freeDaysRange?: { min: number; max: number }
  fairness?: FairnessRow[]
  /** Fehlende Historie oder Einstellung für die Sonntags-/Feiertagsfairness */
  fairnessNotes?: string[]
  /** Widersprüche zwischen den Planungseinstellungen in diesem Monat */
  ruleConflicts?: string[]
}
