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

// ---------------------------------------------------------------------------
// Einsatzberechtigungen und Matrix (Phase 6, Schritt 4)
// ---------------------------------------------------------------------------

export type MatrixEmployee = {
  id: string
  name: string
  active: boolean
  excluded: boolean
  /** Altes Schichtprofil – nur Anzeige, ohne Einfluss auf Positionsberechtigungen */
  shiftProfile: string
}

export type MatrixPosition = {
  id: string
  code: string
  name: string
  shiftId: string
  shiftName: string
  shiftColor: string
  effectiveColor: string
  /** Position und Schicht aktiv – nur dann darf neu freigegeben werden */
  assignable: boolean
  /** Schicht der Position aktiv (Kennzeichnung der Gruppe) */
  shiftActive: boolean
}

/** Schicht in der Matrix – auch ohne Positionen */
export type MatrixShift = {
  id: string
  name: string
  color: string
  active: boolean
  startMin: number
  endMin: number
  /** Alle Positionen der Schicht (aktiv und inaktiv) */
  positionCount: number
  /** Davon planbar (Position und Schicht aktiv) */
  plannablePositionCount: number
}

export type EmployeePermissionSummary = {
  employeeId: string
  /** Anzahl gültiger Berechtigungen (nur aktive Positionen) */
  count: number
  codes: string[]
}

export type PermissionMatrix = {
  employees: MatrixEmployee[]
  positions: MatrixPosition[]
  /** Alle Schichten in Anzeigereihenfolge (auch ohne Positionen) */
  shifts: MatrixShift[]
  /** Nur „Ja“-Einträge; fehlende Kombination = „Nein“ */
  allowed: PositionPermission[]
  summaries: EmployeePermissionSummary[]
}

/** Gruppiert Spalten nach Schicht (Reihenfolge wie geliefert). */
export function groupPositionsByShift(positions: MatrixPosition[]) {
  const groups: { shiftId: string; shiftName: string; shiftColor: string; positions: MatrixPosition[] }[] = []
  for (const position of positions) {
    let group = groups.find((item) => item.shiftId === position.shiftId)
    if (!group) {
      group = { shiftId: position.shiftId, shiftName: position.shiftName, shiftColor: position.shiftColor, positions: [] }
      groups.push(group)
    }
    group.positions.push(position)
  }
  return groups
}

export type MatrixGroup = {
  shiftId: string
  shiftName: string
  shiftColor: string
  active: boolean
  /** Alle Positionen der Schicht laut Katalog (für den Hinweis bei leeren Gruppen) */
  positionCount: number
  /** Sichtbare Spalten; leer = Schicht ohne aktive Position */
  positions: MatrixPosition[]
}

/**
 * Spaltengruppen der Matrix aus dem aktuellen Katalog: jede aktive Schicht
 * erscheint – auch ohne Position (Hinweis statt stillem Fehlen) –, inaktive
 * Schichten nur, solange für ihre Positionen noch Berechtigungen gespeichert
 * sind (gekennzeichnet).
 */
export function matrixGroups(matrix: PermissionMatrix, columns: MatrixPosition[]): MatrixGroup[] {
  const columnsByShift = groupPositionsByShift(columns)
  const groups: MatrixGroup[] = []
  for (const shift of matrix.shifts) {
    const own = columnsByShift.find((group) => group.shiftId === shift.id)
    if (own) {
      groups.push({ ...own, active: shift.active, positionCount: shift.positionCount })
    } else if (shift.active) {
      groups.push({
        shiftId: shift.id,
        shiftName: shift.name,
        shiftColor: shift.color,
        active: true,
        positionCount: shift.positionCount,
        positions: [],
      })
    }
  }
  return groups
}

export function isAllowed(matrix: PermissionMatrix, employeeId: string, positionId: string) {
  return matrix.allowed.some((item) => item.employeeId === employeeId && item.positionId === positionId)
}

/**
 * Sichtbare Spalten: aktive Positionen sowie inaktive Positionen, für die
 * noch Berechtigungen gespeichert sind (gekennzeichnet).
 */
export function visiblePositions(matrix: PermissionMatrix, employeeId?: string) {
  return matrix.positions.filter(
    (position) =>
      position.assignable ||
      matrix.allowed.some(
        (item) => item.positionId === position.id && (employeeId === undefined || item.employeeId === employeeId),
      ),
  )
}
