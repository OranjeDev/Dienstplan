import { SHIFT_COLORS, SHIFT_TIMES, WORK_SHIFTS } from "../../constants/shifts"
import type { Assignment, Conflict, DraftEmployee, ShiftKind } from "../../types/planning"
import { formatDay } from "./format"

type Props = {
  employee: DraftEmployee
  date: string
  current: Assignment | null
  conflicts: Conflict[]
  busy: boolean
  error: string
  onSelect: (shift: ShiftKind | null) => void
  onClose: () => void
}

function CellEditor({ employee, date, current, conflicts, busy, error, onSelect, onClose }: Props) {
  return (
    <div
      className="gen-modal-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.currentTarget === event.target && !busy) onClose()
      }}
    >
      <section className="gen-modal" role="dialog" aria-modal="true" aria-label="Entwurfsdienst bearbeiten">
        <div className="gen-modal-eyebrow">ENTWURF BEARBEITEN</div>
        <h2>{employee.name}</h2>
        <p className="gen-muted">{formatDay(date)} · aktuell: {current ? `${current.shift} (${current.source})` : "frei"}</p>

        {conflicts.length > 0 && (
          <ul className="gen-plain-list">
            {conflicts.map((conflict, index) => (
              <li key={index} className={`sev-${conflict.severity.toLowerCase()}`}>
                {conflict.message}
              </li>
            ))}
          </ul>
        )}

        <div className="gen-shift-options">
          {WORK_SHIFTS.map((shift) => {
            const allowed = employee.allowed.includes(shift)
            return (
              <button
                key={shift}
                type="button"
                className={`gen-shift-option ${current?.shift === shift ? "active" : ""} ${allowed ? "" : "not-allowed"}`}
                style={{ background: SHIFT_COLORS[shift] }}
                disabled={busy || current?.shift === shift}
                onClick={() => onSelect(shift)}
                title={allowed ? SHIFT_TIMES[shift] : "Keine Positionsfreigabe – der Entwurf wird dadurch ungültig"}
              >
                <strong>{shift}</strong>
                <small>{allowed ? SHIFT_TIMES[shift] : "keine Freigabe"}</small>
              </button>
            )
          })}
        </div>

        <p className="gen-hint">
          Jede Änderung wird sofort unabhängig geprüft. Regelverstöße durch manuelle Änderungen machen den
          Entwurf ungültig (Invalid).
        </p>

        {error && <div className="gen-callout error">{error}</div>}

        <div className="gen-modal-actions">
          {current && (
            <button className="gen-danger-button" type="button" disabled={busy} onClick={() => onSelect(null)}>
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

export default CellEditor
