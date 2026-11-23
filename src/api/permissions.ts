import { invoke } from "@tauri-apps/api/core"
import type { PermissionMatrix, PositionPermission } from "../types/catalog"

export function getPermissionMatrix() {
  return invoke<PermissionMatrix>("get_permission_matrix_command")
}

/** Eine Berechtigung setzen (Ja/Nein); liefert die aktualisierte Matrix. */
export function setPermission(permission: PositionPermission) {
  return invoke<PermissionMatrix>("set_position_permission_command", { permission })
}

/** Mehrere Berechtigungen setzen – ganz oder gar nicht. */
export function setPermissions(permissions: PositionPermission[]) {
  return invoke<PermissionMatrix>("set_position_permissions_command", { permissions })
}
