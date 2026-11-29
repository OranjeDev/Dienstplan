// Spiegel der Rust-Typen aus src-tauri/src/scheduler (serde camelCase).
import type { SettingsSnapshot } from "./settings"

export type ShiftKind = "Früh" | "Tag" | "Spät" | "Nacht"
export type PlanStatus = "Complete" | "Incomplete" | "Invalid"
export type Severity = "Error" | "Warning" | "Info"
export type WishPriority = "Normal" | "Wichtig" | "Fest"
export type DraftLifecycle = "Entwurf" | "Übernommen" | "Verworfen"

export type Conflict = {
  code: string
  severity: Severity
  employeeId: string | null
  date: string | null
  shift: ShiftKind | null
  message: string
}

export type Assignment = {
  employeeId: string
  date: string
  shift: ShiftKind
  source: "generiert" | "manuell"
}

export type EmployeeTarget = {
  employeeId: string
  weekdays: number
  monthlyTargetH: number
  absenceDays: number
  absenceCreditH: number
  fixedWorkH: number
  fixedWorkShifts: number
  remainingTargetH: number
  capH: number
  maxTotalH: number
  fixedOverCap: boolean
}

export type EmployeeStats = {
  employeeId: string
  name: string
  plannable: boolean
  excluded: boolean
  exclusionNote: string
  target: EmployeeTarget
  draftShifts: number
  draftHours: number
  totalHours: number
  deviationHours: number
  targetStatus: string
  /** Früh, Tag, Spät, Nacht */
  perShift: [number, number, number, number]
  weekendsWorked: number
  longestNightBlock: number
}

export type PlanSummary = {
  activeEmployees: number
  excludedEmployees: number
  plannableEmployees: number
  requiredSlots: number
  filledSlots: number
  fixedSlots: number
  draftSlots: number
  openSlots: number
  errors: number
  warnings: number
  infos: number
}

export type DayCoverage = {
  date: string
  assigned: [number, number, number, number]
  required: [number, number, number, number]
}

export type OpenSlot = {
  date: string
  shift: ShiftKind
  required: number
  assigned: number
  missing: number
}

export type WishOutcome = {
  wishId: string
  employeeId: string
  date: string
  priority: WishPriority
  fulfilled: boolean
  violatedBy: string | null
  shift: ShiftKind | null
}

export type PlanReport = {
  status: PlanStatus
  year: number
  month: number
  summary: PlanSummary
  employees: EmployeeStats[]
  coverage: DayCoverage[]
  openSlots: OpenSlot[]
  wishes: WishOutcome[]
  conflicts: Conflict[]
}

export type SlotDiagnosis = {
  date: string
  shift: ShiftKind
  missing: number
  reasons: [string, number][]
  message: string
}

export type ShiftFigures = {
  shift: ShiftKind
  demandPerDay: number
  eligibleEmployees: number
  requiredSlots: number
  fixedSlots: number
  openSlots: number
}

export type FeasibilityReport = {
  year: number
  month: number
  daysInMonth: number
  weekdays: number
  activeEmployees: number
  inactiveEmployees: number
  excluded: { employeeId: string; name: string; note: string }[]
  plannableEmployees: number
  shifts: ShiftFigures[]
  requiredSlots: number
  fixedSlots: number
  openSlots: number
  distributableHours: number
  remainingTargetHours: number
  capHours: number
  absenceDays: number
  absenceCreditHours: number
  blockedDays: number
  fixedWorkHours: number
  guaranteedGaps: { date: string; shift: ShiftKind; open: number; candidates: number }[]
  looksFeasible: boolean
  conflicts: Conflict[]
}

export type DraftReport = {
  plan: PlanReport
  unfilled: SlotDiagnosis[]
  feasibility: FeasibilityReport | null
  /** Positionsbasierter Bericht (nur Planungsmodell 2) */
  position?: PositionPlanReport | null
  /** Begründungen offener Positionen (nur Planungsmodell 2) */
  positionUnfilled?: PositionSlotDiagnosis[]
  /** Verteilungsübersicht (nur Planungsmodell 2; ältere Entwürfe ohne) */
  distribution?: DistributionReport | null
  /** Qualitäts- und Belastungsanalyse (nur Planungsmodell 2; ältere Entwürfe ohne) */
  quality?: QualityReport | null
}

/** Planungsmodelle: 1 = alt (gesperrt), 2 = positionsbasiert, 3 = Übergang (Schichttypen) */
export const PLANNING_MODEL_POSITIONS = 2
export const PLANNING_MODEL_TRANSITIONAL = 3

export type PositionSlotDiagnosis = {
  date: string
  positionId: string
  code: string
  missing: number
  reasons: [string, number][]
  message: string
}

/** Manuelle Änderung eines positionsbasierten Entwurfs; `positionId = null` entfernt den Dienst. */
export type PositionDraftChange = {
  employeeId: string
  date: string
  positionId: string | null
}

export type DraftSummary = {
  id: string
  year: number
  month: number
  status: DraftLifecycle
  title: string
  seed: number
  generatorVersion: string
  isStale: boolean
  staleSince: string | null
  validatedAt: string | null
  createdAt: string
  updatedAt: string
  appliedAt: string | null
  planStatus: PlanStatus | null
  openSlots: number
  errors: number
  draftSlots: number
  /** 1 = altes Modell (gesperrt), 2 = positionsbasiert */
  planningModel: number
}

export type DraftEmployee = {
  id: string
  name: string
  active: boolean
  plannable: boolean
  excluded: boolean
  exclusionNote: string
  allowed: ShiftKind[]
}

export type FixedCell = {
  employeeId: string
  date: string
  label: string
  autoFromWish: boolean
}

export type DraftDetail = {
  draft: DraftSummary
  employees: DraftEmployee[]
  fixed: FixedCell[]
  assignments: Assignment[]
  report: DraftReport
  /** Entwurfsdienste mit Position (nur Planungsmodell 2) */
  positionAssignments?: PositionAssignment[]
  /** Freiwünsche des Monats (live geladen) – Grundlage der 🌴-Markierung. */
  wishes: { id: string; employeeId: string; date: string; priority: WishPriority }[]
  /** Einstellungsschnappschuss (nur Modell 2; fehlt bei älteren Entwürfen). */
  settingsSnapshot?: SettingsSnapshot | null
  /** Bank-/Versicherungsfeiertage rund um den Monat. */
  bankHolidays?: { date: string; name: string }[]
}

export type ApplyOutcome =
  | "applied"
  | "baseChanged"
  | "stale"
  | "invalid"
  | "incompleteNotAcknowledged"
  | "collision"
  | "notDraft"
  | "legacyModel"
  | "monthLocked"

export type ApplyResult = {
  outcome: ApplyOutcome
  inserted: number
  message: string
  report: PlanReport | null
}

export type GenerationProgress = {
  phase: string
  percent: number
  message: string
}

// ---------------------------------------------------------------------------
// Positionsbasiertes Planungsmodell (Modell 2) – Spiegel von position_validate.rs
// ---------------------------------------------------------------------------

export type PositionAssignment = {
  employeeId: string
  date: string
  /** leer = Entwurfsdienst ohne Position (wird als unbekannte Position gewertet) */
  positionId: string
  source: "generiert" | "manuell"
}

export type PositionCoverage = {
  date: string
  positionId: string
  code: string
  shiftId: string
  required: number
  assigned: number
}

export type PositionEmployeeStats = {
  employeeId: string
  name: string
  plannable: boolean
  excluded: boolean
  exclusionNote: string
  target: EmployeeTarget
  draftShifts: number
  draftHours: number
  totalHours: number
  deviationHours: number
  targetStatus: string
  /** Dienste je Positionskürzel */
  perPosition: Record<string, number>
  /** Fixierte Arbeitsdienste ohne Position (Altdienste) */
  legacyEntries: number
  /** Weiche Mindeststunden (Einstellungen, Standard 173 h); 0 für inaktive. */
  minTotalH: number
  /** Fehlstunden bis zu den Mindeststunden; 0 = erreicht. */
  minShortfallH: number
}

export type PositionPlanReport = {
  status: PlanStatus
  year: number
  month: number
  summary: PlanSummary
  employees: PositionEmployeeStats[]
  coverage: PositionCoverage[]
  wishes: WishOutcome[]
  conflicts: Conflict[]
}

// ---------------------------------------------------------------------------
// Verteilungsübersicht (Phase 7, Schritt 1)
// ---------------------------------------------------------------------------

export type SequenceEvents = {
  shiftChanges: number
  nightDayChanges: number
  positionChanges: number
  backwardRotations: number
  singleNights: number
  thirdNights: number
  isolatedWork: number
  isolatedFree: number
  sixthDays: number
  splitWeekends: number
}

export type PositionCount = {
  positionId: string
  code: string
  count: number
  /** Ausdrückliche Berechtigung vorhanden */
  permitted: boolean
  /** Fairer Anteil unter den Berechtigten; null, wenn nicht berechtigt */
  expected: number | null
}

export type EmployeeDistribution = {
  employeeId: string
  name: string
  active: boolean
  plannable: boolean
  totalHours: number
  differenceH: number
  shifts: number
  nights: number
  saturdays: number
  sundays: number
  /** Dienste an gesetzlichen Feiertagen (eigene Kategorie; zählt zusätzlich zu Samstag/Sonntag) – fehlt in älteren Entwürfen */
  holidays?: number
  /** Fairer Anteil; null, wenn der Mitarbeiter nicht zur Vergleichsgruppe gehört */
  nightsExpected: number | null
  saturdaysExpected: number | null
  sundaysExpected: number | null
  holidaysExpected?: number | null
  inHolidayGroup?: boolean
  inHoursGroup: boolean
  inNightGroup: boolean
  inSaturdayGroup: boolean
  inSundayGroup: boolean
  positions: PositionCount[]
  events: SequenceEvents
}

export type Spread = {
  members: number
  min: number
  max: number
  mean: number
  range: number
  total: number
}

export type PositionSpread = {
  positionId: string
  code: string
  pool: number
  total: number
  min: number
  max: number
}

export type DistributionSummary = {
  hours: Spread
  nights: Spread
  saturdays: Spread
  sundays: Spread
  holidays?: Spread
  /** Feiertage im Planungsmonat */
  holidayCount?: number
  positions: PositionSpread[]
  events: SequenceEvents
  ergonomicCost: number
  costs: { hours: number; nights: number; saturdays: number; sundays: number; holidays?: number; positions: number }
  plannableEmployees: number
}

export type DistributionReport = {
  employees: EmployeeDistribution[]
  summary: DistributionSummary
  notes: string[]
}

// ---------------------------------------------------------------------------
// Qualitäts- und Belastungsanalyse (Phase 7, Schritt 2)
// ---------------------------------------------------------------------------

export type QualityLevel = "balanced" | "slight" | "clear"

export type QualityDeviation = {
  actual: number
  expected: number
  deviation: number
  level: QualityLevel
}

export type HoursQuality = {
  workedH: number
  creditH: number
  totalH: number
  targetH: number
  differenceH: number
  status: string
  teamDeviation: QualityDeviation | null
}

export type PositionQuality = {
  code: string
  count: number
  permitted: boolean
  deviation: QualityDeviation | null
}

export type SequenceEventKind =
  | "shiftChange"
  | "nightDayChange"
  | "positionChange"
  | "backwardRotation"
  | "singleNight"
  | "thirdNight"
  | "isolatedWork"
  | "isolatedFree"
  | "sixthDay"
  | "splitWeekend"

export type SequenceEntry = {
  date: string
  kind: SequenceEventKind
  /** Ergonomische Auffälligkeit; sonst zulässige, weniger günstige Folge */
  notable: boolean
  message: string
}

export type EmployeeQuality = {
  employeeId: string
  name: string
  active: boolean
  plannable: boolean
  hours: HoursQuality
  nights: QualityDeviation | null
  saturdays: QualityDeviation | null
  sundays: QualityDeviation | null
  /** Feiertagsdienste; null/fehlt = nicht verglichen oder keine Feiertage im Monat */
  holidays?: QualityDeviation | null
  positions: PositionQuality[]
  positionsLevel: QualityLevel | null
  events: SequenceEvents
  sequence: SequenceEntry[]
}

export type Recovery = "violation" | "minimum" | "comfortable"

export type NightBlock = {
  employeeId: string
  name: string
  start: string
  end: string
  length: number
  freeDaysAfter: number
  followedByDuty: boolean
  requiredFreeDays: number
  recovery: Recovery
}

export type FindingClass = "violation" | "notable" | "deviation" | "notice"

export type Finding = {
  class: FindingClass
  employeeId: string | null
  employeeName: string | null
  date: string | null
  dimension: string | null
  message: string
}

export type DimensionQuality = {
  key: "hours" | "nights" | "saturdays" | "sundays" | "holidays" | "positions"
  members: number
  rmsDeviation: number
  level: QualityLevel
  flagged: number
}

export type TeamQuality = {
  status: PlanStatus
  violations: number
  warnings: number
  openPositions: number
  notable: number
  unfavourable: number
  flaggedEmployees: number
  dimensions: DimensionQuality[]
  /** Gesetzliche Feiertage im Planungsmonat (leer ohne Bundesland) */
  holidaysInMonth?: { date: string; name: string }[]
}

export type QualityReport = {
  team: TeamQuality
  employees: EmployeeQuality[]
  nightBlocks: NightBlock[]
  findings: Finding[]
  notes: string[]
}
