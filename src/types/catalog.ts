// Phase 6: Schicht- und Positionskatalog.
// Spiegel von src-tauri/src/scheduler/catalog.rs (serde camelCase).

/** Arbeitstage als Bitmaske: Bit 0 = Montag … Bit 6 = Sonntag. */
export type Workdays = number

export const WORKDAYS_ALL: Workdays = 0b111_1111
export const WORKDAYS_MONDAY_TO_FRIDAY: Workdays = 0b001_1111
export const WEEKDAY_LABELS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] as const

export type ShiftDefinition = {
  id: string
  name: string
  /** `#rrggbb` */
  color: string
  /** Minuten ab Mitternacht */
  startMin: number
  /** Minuten ab Mitternacht; `endMin <= startMin` = endet am Folgetag */
  endMin: number
  workdays: Workdays
  nightRules: boolean
  active: boolean
  sortOrder: number
}

export type Position = {
  id: string
  code: string
  name: string
  shiftId: string
  /** `null` = Farbe der Schicht */
  color: string | null
  demand: number
  active: boolean
  sortOrder: number
}

export type PositionPermission = {
  employeeId: string
  positionId: string
  allowed: boolean
}

export type PlanningCatalog = {
  shifts: ShiftDefinition[]
  positions: Position[]
}

/** Feste Abwesenheitsarten – keine Schichten (E15). */
export const ABSENCE_TYPES = ["Frei", "Urlaub", "Krank"] as const

export function crossesMidnight(shift: ShiftDefinition) {
  return shift.endMin <= shift.startMin
}

export function shiftDurationMin(shift: ShiftDefinition) {
  return crossesMidnight(shift) ? shift.endMin + 1440 - shift.startMin : shift.endMin - shift.startMin
}

/** Positionsfarbe hat Vorrang, sonst Schichtfarbe (E5). */
export function effectiveColor(position: Position, shift: ShiftDefinition | undefined) {
  return position.color || shift?.color || "#e7e4de"
}

export function formatTime(minutes: number) {
  const value = ((minutes % 1440) + 1440) % 1440
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`
}

export function workdaysLabel(workdays: Workdays) {
  const mask = workdays & WORKDAYS_ALL
  if (mask === WORKDAYS_ALL) return "Mo–So"
  if (mask === WORKDAYS_MONDAY_TO_FRIDAY) return "Mo–Fr"
  if (mask === 0) return "keine"
  return WEEKDAY_LABELS.filter((_, index) => mask & (1 << index)).join(", ")
}

// ---------------------------------------------------------------------------
// Verwaltungsoberfläche (Phase 6, Schritt 3)
// ---------------------------------------------------------------------------

export type PositionDependencies = {
  shifts: number
  draftAssignments: number
  permissions: number
}

/** Schicht mit berechneten Werten aus dem Backend. */
export type ShiftOverview = ShiftDefinition & {
  durationMin: number
  crossesMidnight: boolean
  /** Summe der Bedarfe der aktiven Positionen */
  demand: number
  positionCount: number
  workdaysLabel: string
}

export type PositionOverview = Position & {
  /** Positionsfarbe, sonst Schichtfarbe */
  effectiveColor: string
  inheritsColor: boolean
  /** Position und Schicht aktiv */
  plannable: boolean
  dependencies: PositionDependencies
}

export type CatalogOverview = {
  shifts: ShiftOverview[]
  positions: PositionOverview[]
}

/** Eingabe einer Position (Bedarf mit Vorzeichen, Prüfung im Backend). */
export type PositionInput = {
  id: string
  code: string
  name: string
  shiftId: string
  color: string | null
  demand: number
  active: boolean
  sortOrder: number
}
