import type { CatalogOverview, PermissionMatrix, PositionOverview, ShiftOverview } from "../../types/catalog"
import { formatTime } from "../../types/catalog"

/** Katalog und Berechtigungen für positionsbasierte Entwürfe. */
export type PositionContext = {
  catalog: CatalogOverview
  matrix: PermissionMatrix
}

export function positionById(context: PositionContext, id: string): PositionOverview | undefined {
  return context.catalog.positions.find((position) => position.id === id)
}

export function shiftById(context: PositionContext, id: string): ShiftOverview | undefined {
  return context.catalog.shifts.find((shift) => shift.id === id)
}

/** Findet die Schicht am ISO-Datum statt (Arbeitstage-Bitmaske, Bit 0 = Montag)? */
export function shiftRunsOn(shift: ShiftOverview, isoDate: string, isBankHoliday = false) {
  // Bank-/Versicherungsfeiertage gelten wie ein Sonntag (JS-Wochentag 0).
  const jsDay = isBankHoliday ? 0 : new Date(`${isoDate}T12:00:00`).getDay()
  const bit = 1 << ((jsDay + 6) % 7)
  return shift.active && (shift.workdays & bit) !== 0
}

export function isPermitted(context: PositionContext, employeeId: string, positionId: string) {
  return context.matrix.allowed.some((item) => item.employeeId === employeeId && item.positionId === positionId)
}

/** „06:00–14:00“ bzw. „22:00–06:00 (+1)“ */
export function shiftTimeLabel(shift: ShiftOverview | undefined) {
  if (!shift) return "—"
  return `${formatTime(shift.startMin)}–${formatTime(shift.endMin)}${shift.endMin <= shift.startMin ? " (+1)" : ""}`
}

/** Planbare Positionen nach Schicht gruppiert (Reihenfolge des Katalogs). */
export function plannablePositionGroups(context: PositionContext) {
  const groups: { shift: ShiftOverview; positions: PositionOverview[] }[] = []
  for (const position of context.catalog.positions) {
    if (!position.plannable) continue
    const shift = shiftById(context, position.shiftId)
    if (!shift) continue
    let group = groups.find((item) => item.shift.id === shift.id)
    if (!group) {
      group = { shift, positions: [] }
      groups.push(group)
    }
    group.positions.push(position)
  }
  return groups
}
