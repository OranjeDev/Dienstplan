import {
  groupPositionsByShift,
  isAllowed,
  visiblePositions,
  type PermissionMatrix,
} from "../../types/catalog"
import { saveStateLabel, type SaveState } from "./usePermissionMatrix"

type Props = {
  employeeId: string
  matrix: PermissionMatrix | null
  loadError: string
  saveState: SaveState
  isPending: (employeeId: string, positionId: string) => boolean
  onToggle: (employeeId: string, positionId: string, allowed: boolean) => void
}

/** Abschnitt „Einsatzberechtigungen“ im Mitarbeiterformular. */
function EmployeePermissions({ employeeId, matrix, loadError, saveState, isPending, onToggle }: Props) {
  if (loadError) {
    return <div className="perm-section perm-error">Einsatzberechtigungen konnten nicht geladen werden: {loadError}</div>
  }
  if (!matrix) {
    return <div className="perm-section">Einsatzberechtigungen werden geladen …</div>
  }

  const groups = groupPositionsByShift(visiblePositions(matrix, employeeId))
  const summary = matrix.summaries.find((item) => item.employeeId === employeeId)

  return (
    <div className="perm-section">
      <div className="field-title perm-title">
        <span>Einsatzberechtigungen</span>
        <span className="perm-count">{summary?.count ?? 0} Position(en)</span>
      </div>
      <small className="perm-hint">
        Entscheidet über die positionsbasierte Planung. Das Dienstprofil oben bleibt nur zur Information gespeichert.
      </small>

      {groups.length === 0 && <small className="perm-hint">Keine aktiven Positionen vorhanden.</small>}

      {groups.map((group) => (
        <div key={group.shiftId} className="perm-group" style={{ borderLeftColor: group.shiftColor }}>
          <div className="perm-group-name">{group.shiftName}</div>
          {group.positions.map((position) => {
            const allowed = isAllowed(matrix, employeeId, position.id)
            const pending = isPending(employeeId, position.id)
            // Inaktive Positionen: nur „Nein“ setzen möglich (E7).
            const disabled = pending || (!position.assignable && !allowed)
            return (
              <label key={position.id} className={`check-row perm-row ${position.assignable ? "" : "inactive"}`}>
                <span>
                  <span className="perm-code" style={{ background: position.effectiveColor }}>
                    {position.code}
                  </span>
                  {position.name && position.name !== position.code && <span className="perm-name">{position.name}</span>}
                  {!position.assignable && <em className="perm-inactive">inaktiv</em>}
                </span>
                <span className="perm-toggle">
                  <span className={allowed ? "perm-yes" : "perm-no"}>{pending ? "…" : allowed ? "Ja" : "Nein"}</span>
                  <input
                    type="checkbox"
                    checked={allowed}
                    disabled={disabled}
                    onChange={(event) => onToggle(employeeId, position.id, event.target.checked)}
                    aria-label={`${position.code} ${allowed ? "erlaubt" : "nicht erlaubt"}`}
                  />
                </span>
              </label>
            )
          })}
        </div>
      ))}

      <small className={`perm-status ${saveState.kind}`}>{saveStateLabel(saveState)}</small>
    </div>
  )
}

export default EmployeePermissions
