import { useMemo, useState } from "react"
import "./PermissionMatrixView.css"
import { isAllowed, matrixGroups, visiblePositions } from "../types/catalog"
import { saveStateLabel, usePermissionMatrix } from "./permissions/usePermissionMatrix"

type Props = {
  onBack: () => void
}

/** Dezente Schichtfarbe als Hintergrund (Hex + Alpha). */
function tint(color: string, alpha: string) {
  return /^#[0-9a-fA-F]{6}$/.test(color) ? `${color}${alpha}` : "transparent"
}

function PermissionMatrixView({ onBack }: Props) {
  const { matrix, loadError, toggle, isPending, saveState } = usePermissionMatrix()
  const [showInactive, setShowInactive] = useState(true)

  const columns = useMemo(() => (matrix ? visiblePositions(matrix) : []), [matrix])
  const groups = useMemo(() => (matrix ? matrixGroups(matrix, columns) : []), [matrix, columns])
  const employees = useMemo(
    () => (matrix ? matrix.employees.filter((employee) => showInactive || employee.active) : []),
    [matrix, showInactive],
  )

  return (
    <main className="employee-page perm-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">PERSONALVERWALTUNG</span>
          <h1>Berechtigungsmatrix</h1>
          <p>
            Einsatzberechtigungen je Mitarbeiter und Position. Ausschließlich diese Freigaben entscheiden über die
            positionsbasierte Planung; die alten Dienstprofile werden nur zur Information angezeigt. Nicht gesetzte
            Berechtigungen gelten als „Nein“.
          </p>
        </div>
        <div className="employee-page-actions">
          <button className="secondary-button" onClick={onBack}>
            ← Zurück
          </button>
        </div>
      </div>

      {loadError ? (
        <section className="empty-schedule">
          <div className="empty-icon">!</div>
          <h2>Berechtigungen konnten nicht geladen werden</h2>
          <p>{loadError}</p>
        </section>
      ) : !matrix ? (
        <section className="empty-schedule">
          <h2>Berechtigungen werden geladen …</h2>
        </section>
      ) : (
        <>
          <div className="perm-toolbar">
            <span className={`perm-status ${saveState.kind}`} role="status">
              {saveStateLabel(saveState)}
            </span>
            <label className="perm-filter">
              <input type="checkbox" checked={showInactive} onChange={(e) => setShowInactive(e.target.checked)} />
              Inaktive Mitarbeiter anzeigen
            </label>
          </div>

          {groups.length === 0 ? (
            <section className="empty-schedule">
              <h2>Keine aktiven Positionen</h2>
              <p>Lege unter „Schichten &amp; Positionen“ zuerst Positionen an.</p>
            </section>
          ) : (
            <section className="perm-card">
              <div className="perm-scroll">
                <table className="perm-matrix">
                  <thead>
                    <tr>
                      <th className="perm-sticky perm-corner" rowSpan={2}>
                        Mitarbeiter
                      </th>
                      {groups.map((group) => (
                        <th
                          key={group.shiftId}
                          colSpan={Math.max(1, group.positions.length)}
                          className="perm-group-head"
                          style={{ background: tint(group.shiftColor, "55"), borderBottomColor: group.shiftColor }}
                        >
                          {group.shiftName}
                          {!group.active && <em className="perm-inactive"> inaktiv</em>}
                        </th>
                      ))}
                      <th className="perm-total-head" rowSpan={2}>
                        Freigaben
                      </th>
                    </tr>
                    <tr>
                      {groups.flatMap((group) =>
                        group.positions.length === 0
                          ? [
                              <th
                                key={`empty-${group.shiftId}`}
                                className="perm-code-head perm-empty-head group-start"
                                style={{ background: tint(group.shiftColor, "22") }}
                                title="Positionen werden unter „Schichten & Positionen“ angelegt."
                              >
                                <em className="perm-inactive">
                                  {group.positionCount === 0 ? "keine Position" : "keine aktive Position"}
                                </em>
                              </th>,
                            ]
                          : group.positions.map((position, index) => (
                          <th
                            key={position.id}
                            className={`perm-code-head ${index === 0 ? "group-start" : ""}`}
                            style={{ background: tint(group.shiftColor, "22") }}
                            title={`${position.name || position.code} · ${group.shiftName}${position.assignable ? "" : " · inaktiv"}`}
                          >
                            <span className="perm-code" style={{ background: position.effectiveColor }}>
                              {position.code}
                            </span>
                            {!position.assignable && <em className="perm-inactive">inaktiv</em>}
                          </th>
                        )),
                      )}
                    </tr>
                  </thead>
                  <tbody>
                    {employees.map((employee) => {
                      const summary = matrix.summaries.find((item) => item.employeeId === employee.id)
                      return (
                        <tr key={employee.id} className={employee.active ? undefined : "inactive"}>
                          <th className="perm-sticky perm-employee" scope="row">
                            <strong>{employee.name}</strong>
                            <small>
                              {employee.shiftProfile}
                              {!employee.active && " · inaktiv"}
                              {employee.excluded && " · nicht auto-geplant"}
                            </small>
                          </th>
                          {groups.flatMap((group) =>
                            group.positions.length === 0
                              ? [
                                  <td
                                    key={`empty-${group.shiftId}`}
                                    className="group-start perm-empty-cell"
                                    style={{ background: tint(group.shiftColor, "10") }}
                                  >
                                    –
                                  </td>,
                                ]
                              : group.positions.map((position, index) => {
                              const allowed = isAllowed(matrix, employee.id, position.id)
                              const pending = isPending(employee.id, position.id)
                              const disabled = pending || (!position.assignable && !allowed)
                              return (
                                <td
                                  key={position.id}
                                  className={index === 0 ? "group-start" : undefined}
                                  style={{ background: tint(group.shiftColor, "10") }}
                                >
                                  <button
                                    type="button"
                                    className={`perm-cell ${allowed ? "yes" : "no"}`}
                                    disabled={disabled}
                                    onClick={() => void toggle(employee.id, position.id, !allowed)}
                                    aria-pressed={allowed}
                                    aria-label={`${employee.name}, ${position.code}: ${allowed ? "Ja" : "Nein"}`}
                                    title={
                                      !position.assignable && !allowed
                                        ? "Inaktive Position – keine neue Freigabe möglich"
                                        : `${employee.name} · ${position.code}: ${allowed ? "Ja" : "Nein"} (klicken zum Ändern)`
                                    }
                                  >
                                    {pending ? "…" : allowed ? "Ja" : "–"}
                                  </button>
                                </td>
                              )
                            }),
                          )}
                          <td className="perm-total" title={summary?.codes.join(", ") || "keine"}>
                            {summary?.count ?? 0}
                          </td>
                        </tr>
                      )
                    })}
                  </tbody>
                </table>
              </div>
            </section>
          )}

          <p className="gen-hint">
            „Ja“ = Einsatz auf der Position erlaubt, „–“ = nicht erlaubt. Inaktive Positionen werden nur angezeigt,
            solange für sie noch Berechtigungen gespeichert sind; sie können nicht neu freigegeben, aber auf „Nein“
            gesetzt werden. „Freigaben“ zählt nur aktive Positionen.
          </p>
        </>
      )}
    </main>
  )
}

export default PermissionMatrixView
