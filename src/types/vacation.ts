// Urlaubs- und Feiertagsverwaltung (Phase 7, Schritt 3).
// Spiegelt `scheduler::vacation_repository` / `vacation` / `holidays` (serde camelCase).

export type HolidayOptions = {
  augsburgPeaceFestival: boolean
  bavariaAssumption: boolean
  corpusChristiRegional: boolean
}

export type HolidaySettings = {
  /** Kürzel des Bundeslandes; null = nicht festgelegt (dann gibt es keine Feiertage) */
  state: string | null
  stateName: string | null
  options: HolidayOptions
}

export type Holiday = {
  date: string
  name: string
  key: string
  regional: boolean
}

export type SpecialDay = {
  id: string
  date: string
  name: string
  note: string
}

export type VacationStatus = "planned" | "approved" | "cancelled"

export type DayReason =
  | { kind: "counted" }
  | { kind: "notWorkday" }
  | { kind: "holidayOnWorkday"; name: string }
  | { kind: "holidayOnFreeDay"; name: string }

export type DayDecision = {
  date: string
  counted: boolean
  reason: DayReason
  explanation: string
}

export type VacationCalculation = {
  days: DayDecision[]
  counted: number
  calendarDays: number
}

export type VacationEntry = {
  id: string
  employeeId: string
  start: string
  end: string
  status: VacationStatus
  note: string
}

export type VacationBalance = {
  year: number
  entitlement: number | null
  carryOver: number | null
  taken: number
  approvedUpcoming: number
  planned: number
  remaining: number | null
}

export type EntryView = {
  entry: VacationEntry
  /** Gezählte Urlaubstage im betrachteten Jahr; null, wenn nicht berechenbar */
  counted: number | null
  storedCounted: number | null
  days: DayDecision[]
  error: string | null
}

export type EmployeeVacation = {
  employeeId: string
  name: string
  active: boolean
  contractType: string
  weeklyHours: number
  /** Bitmaske der Arbeitstage (Bit 0 = Montag); 0 = nicht festgelegt */
  workWeek: number
  workWeekLabel: string
  workWeekSet: boolean
  balance: VacationBalance
  entries: EntryView[]
  /** Fehlende Stammdaten aktiver Mitarbeiter: workWeek | entitlement | carryOver */
  missing?: string[]
}

export type VacationIssue = {
  employeeId: string
  message: string
}

export type VacationOverview = {
  year: number
  settings: HolidaySettings
  holidays: Holiday[]
  specialDays: SpecialDay[]
  employees: EmployeeVacation[]
  issues: VacationIssue[]
}

export type VacationPreview = {
  calculation: VacationCalculation
  workWeekLabel: string
  holidaysConfigured: boolean
  overlaps: VacationEntry[]
  conflicts: string[]
}

export type EntryInput = {
  id: string
  employeeId: string
  start: string
  end: string
  status: VacationStatus
  note: string
}
