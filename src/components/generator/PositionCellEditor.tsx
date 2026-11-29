import { useState } from "react"
import type { DraftDetail, PositionDraftChange } from "../../types/planning"
import { formatDay } from "./format"
import {
  isPermitted,
  plannablePositionGroups,
  positionById,
  shiftById,
  shiftRunsOn,
  shiftTimeLabel,
  type PositionContext,
} from "./positionHelpers"

export type PositionEditTarget =
  | { kind: "cell"; employeeId: string; date: string }
  | { kind: "open"; date: string; positionId: string }

type Props = {
  target: PositionEditTarget
  detail: DraftDetail
  context: PositionContext
  busy: boolean
  error: string
  onApply: (changes: PositionDraftChange[]) => void
  onClose: () => void
}

/**
 * Bearbeitung positionsbasierter Entwürfe. Die Auswahl hier ist nur eine
 * Vorprüfung; jede Änderung wird vor dem Speichern unabhängig validiert und
 * bei neuen Regelverstößen abgewiesen.
 */
function PositionCellEditor({ target, detail, context, busy, error, onApply, onClose }: Props) {
  const [handoverTo, setHandoverTo] = useState("")
  const assignments = detail.positionAssignments ?? []
  const date = target.date

  const busyOn = (employeeId: string) =>
    assignments.some((a) => a.employeeId === employeeId && a.date === date) ||
    detail.fixed.some((cell) => cell.employeeId === employeeId && cell.date === date)

  /** Mitarbeiter, die eine Position an diesem Tag übernehmen könnten (Vorprüfung). */
  const candidatesFor = (positionId: string, except?: string) =>
    detail.employees.filter(
      (employee) =>
        employee.id !== except &&
        employee.active &&
        !employee.excluded &&
        isPermitted(context, employee.id, positionId) &&
        !busyOn(employee.id),
    )

  const header = (eyebrow: string, title: string) => (
    <>
      <div className="gen-modal-eyebrow">{eyebrow}</div>
      <h2>{title}</h2>
    </>
  )

  let body: React.ReactNode
  if (target.kind === "open") {
    const position = positionById(context, target.positionId)
    const shift = position ? shiftById(context, position.shiftId) : undefined
    const candidates = candidatesFor(target.positionId)
    body = (
      <>
        {header("OFFENE POSITION BESETZEN", position?.code ?? "Position")}
        <dl className="gen-facts">
          <dt>Position</dt>
          <dd>
            {position?.code}
            {position?.name && position.name !== position.code ? ` – ${position.name}` : ""}
          </dd>
          <dt>Schicht</dt>
          <dd>{shift?.name ?? "—"}</dd>
          <dt>Dienstzeit</dt>
          <dd>{shiftTimeLabel(shift)}</dd>
          <dt>Tag</dt>
          <dd>{formatDay(date)}</dd>
        </dl>
        <div className="gen-field-title">Mitarbeiter auswählen (berechtigt und an diesem Tag frei)</div>
        {candidates.length === 0 ? (
          <p className="gen-muted">Kein berechtigter Mitarbeiter ist an diesem Tag frei.</p>
        ) : (
          <div className="gen-employee-options">
            {candidates.map((employee) => (
              <button
                key={employee.id}
                type="button"
                className="secondary-button"
                disabled={busy}
                onClick={() => onApply([{ employeeId: employee.id, date, positionId: target.positionId }])}
              >
                {employee.name}
              </button>
            ))}
          </div>
        )}
      </>
    )
  } else {
    const employee = detail.employees.find((item) => item.id === target.employeeId)
    const current = assignments.find((a) => a.employeeId === target.employeeId && a.date === date)
    const currentPosition = current ? positionById(context, current.positionId) : undefined
    const currentShift = currentPosition ? shiftById(context, currentPosition.shiftId) : undefined
    const handoverCandidates = current ? candidatesFor(current.positionId, target.employeeId) : []
    body = (
      <>
        {header("POSITIONSENTWURF BEARBEITEN", employee?.name ?? target.employeeId)}
        <dl className="gen-facts">
          <dt>Mitarbeiter</dt>
          <dd>{employee?.name}</dd>
          <dt>Tag</dt>
          <dd>{formatDay(date)}</dd>
          <dt>Aktueller Dienst</dt>
          <dd>
            {current && currentPosition
              ? `Position ${currentPosition.code} · Schicht ${currentShift?.name ?? "?"} · ${shiftTimeLabel(currentShift)} (${current.source})`
              : "kein Dienst"}
          </dd>
        </dl>

        <div className="gen-field-title">Position zuweisen</div>
        {plannablePositionGroups(context).map(({ shift, positions }) => (
          <div key={shift.id} className="gen-pos-group">
            <div className="gen-pos-group-head">
              <span className="gen-coverage-dot" style={{ background: shift.color }} />
              {shift.name} · {shiftTimeLabel(shift)}
            </div>
            <div className="gen-pos-options">
              {positions.map((position) => {
                const permitted = isPermitted(context, target.employeeId, position.id)
                const runs = shiftRunsOn(shift, date, detail.bankHolidays?.some((day) => day.date === date))
                const isCurrent = current?.positionId === position.id
                const reason = !permitted ? "keine Berechtigung" : !runs ? "an diesem Tag nicht vorgesehen" : ""
                return (
                  <button
                    key={position.id}
                    type="button"
                    className={`gen-pos-option ${isCurrent ? "active" : ""}`}
                    style={{ background: position.effectiveColor }}
                    disabled={busy || isCurrent || !permitted || !runs}
                    title={reason || `Position ${position.code} · ${shift.name} · ${shiftTimeLabel(shift)}`}
                    onClick={() => onApply([{ employeeId: target.employeeId, date, positionId: position.id }])}
                  >
                    <strong>{position.code}</strong>
                    <small>{reason || (position.name && position.name !== position.code ? position.name : shift.name)}</small>
                  </button>
                )
              })}
            </div>
          </div>
        ))}

        {current && (
          <div className="gen-handover">
            <div className="gen-field-title">Position an anderen Mitarbeiter übergeben</div>
            <div className="gen-handover-row">
              <select value={handoverTo} onChange={(event) => setHandoverTo(event.target.value)} disabled={busy}>
                <option value="">Mitarbeiter wählen …</option>
                {handoverCandidates.map((candidate) => (
                  <option key={candidate.id} value={candidate.id}>
                    {candidate.name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="secondary-button"
                disabled={busy || !handoverTo}
                onClick={() =>
                  onApply([
                    { employeeId: target.employeeId, date, positionId: null },
                    { employeeId: handoverTo, date, positionId: current.positionId },
                  ])
                }
              >
                Übergeben
              </button>
            </div>
            {handoverCandidates.length === 0 && (
              <small className="gen-muted">Kein anderer berechtigter Mitarbeiter ist an diesem Tag frei.</small>
            )}
          </div>
        )}
      </>
    )
  }

  return (
    <div className="gen-modal-backdrop" role="presentation" onMouseDown={(e) => e.currentTarget === e.target && !busy && onClose()}>
      <section className="gen-modal gen-position-modal" role="dialog" aria-modal="true" aria-label="Positionsentwurf bearbeiten">
        {body}
        <p className="gen-hint">
          Jede Änderung wird vor dem Speichern unabhängig geprüft. Änderungen, die eine harte Regel verletzen würden
          (Berechtigung, Arbeitstage, Ruhezeit, Nachtregeln, Folgetage, Stundenobergrenze), werden abgewiesen.
        </p>
        {error && <div className="gen-callout error"><span>{error}</span></div>}
        <div className="gen-modal-actions">
          {target.kind === "cell" && assignments.some((a) => a.employeeId === target.employeeId && a.date === date) && (
            <button
              className="gen-danger-button"
              type="button"
              disabled={busy}
              onClick={() => onApply([{ employeeId: target.employeeId, date, positionId: null }])}
            >
              Dienst entfernen
            </button>
          )}
          <button className="secondary-button" type="button" disabled={busy} onClick={onClose}>
            Schließen
          </button>
        </div>
      </section>
    </div>
  )
}

export default PositionCellEditor
