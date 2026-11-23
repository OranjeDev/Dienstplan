import { invoke } from "@tauri-apps/api/core"
import type { CatalogOverview, PositionInput, ShiftDefinition } from "../types/catalog"

export function getCatalogOverview() {
  return invoke<CatalogOverview>("get_catalog_overview_command")
}

export function createShift(shift: ShiftDefinition) {
  return invoke<CatalogOverview>("create_shift_definition_command", { shift })
}

export function updateShift(shift: ShiftDefinition) {
  return invoke<CatalogOverview>("update_shift_definition_command", { shift })
}

export function setShiftActive(shiftId: string, active: boolean) {
  return invoke<CatalogOverview>("set_shift_definition_active_command", { shiftId, active })
}

export function deleteShift(shiftId: string) {
  return invoke<CatalogOverview>("delete_shift_definition_command", { shiftId })
}

export function createPosition(position: PositionInput) {
  return invoke<CatalogOverview>("create_position_command", { position })
}

export function updatePosition(position: PositionInput) {
  return invoke<CatalogOverview>("update_position_command", { position })
}

export function setPositionActive(positionId: string, active: boolean) {
  return invoke<CatalogOverview>("set_position_active_command", { positionId, active })
}

export function deletePosition(positionId: string) {
  return invoke<CatalogOverview>("delete_position_command", { positionId })
}
