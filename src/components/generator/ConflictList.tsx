import { useState } from "react"
import type { Conflict, PositionSlotDiagnosis, Severity, SlotDiagnosis } from "../../types/planning"
import { SEVERITY_TEXT, formatDay } from "./format"

type Props = {
  conflicts: Conflict[]
  unfilled: SlotDiagnosis[]
  /** Offene Positionen (Planungsmodell 2); ersetzt `unfilled`, wenn gesetzt. */
  openPositions?: PositionSlotDiagnosis[]
  /** Offene Position manuell besetzen (nur bei bearbeitbaren Entwürfen). */
  onFillPosition?: (date: string, positionId: string) => void
  onFocus: (employeeId: string | null, date: string | null) => void
}

const ORDER: Severity[] = ["Error", "Warning", "Info"]

function ConflictList({ conflicts, unfilled, openPositions, onFillPosition, onFocus }: Props) {
  const [open, setOpen] = useState<Record<Severity, boolean>>({ Error: true, Warning: true, Info: false })

  // Offene Plätze werden separat mit Begründung gezeigt.
  const grouped = ORDER.map((severity) => ({
    severity,
    items: conflicts.filter(
      (conflict) =>
        conflict.severity === severity && conflict.code !== "UNFILLED_SLOT" && conflict.code !== "UNFILLED_POSITION",
    ),
  }))

  return (
    <section className="gen-card gen-conflicts">
      <div className="gen-card-head">
        <h2>Prüfbericht</h2>
        <span className="gen-muted">Unabhängige Validierung</span>
      </div>

      {openPositions ? (
        <div className="gen-conflict-group">
          <div className={`gen-conflict-title ${openPositions.length > 0 ? "sev-warning" : "sev-ok"}`}>
            <strong>Offene Positionen</strong>
            <span>{openPositions.reduce((sum, slot) => sum + slot.missing, 0)}</span>
          </div>
          {openPositions.length === 0 ? (
            <p className="gen-muted">Alle benötigten Positionen sind besetzt.</p>
          ) : (
            <ul className="gen-plain-list">
              {openPositions.slice(0, 80).map((slot) => (
                <li key={`${slot.date}-${slot.positionId}`} className="sev-warning">
                  <button type="button" className="gen-link" onClick={() => onFocus(null, slot.date)}>
                    {formatDay(slot.date)} · Position {slot.code}: {slot.missing} offen
                  </button>
                  <small> – {slot.message}</small>
                  {onFillPosition && (
                    <button type="button" className="gen-inline-action" onClick={() => onFillPosition(slot.date, slot.positionId)}>
                      Besetzen
                    </button>
                  )}
                </li>
              ))}
              {openPositions.length > 80 && <li className="gen-muted">… {openPositions.length - 80} weitere</li>}
            </ul>
          )}
        </div>
      ) : (
      <div className="gen-conflict-group">
        <div className={`gen-conflict-title ${unfilled.length > 0 ? "sev-warning" : "sev-ok"}`}>
          <strong>Offene Besetzungen</strong>
          <span>{unfilled.reduce((sum, slot) => sum + slot.missing, 0)}</span>
        </div>
        {unfilled.length === 0 ? (
          <p className="gen-muted">Alle benötigten Schichtplätze sind besetzt.</p>
        ) : (
          <ul className="gen-plain-list">
            {unfilled.slice(0, 60).map((slot) => (
              <li key={`${slot.date}-${slot.shift}`} className="sev-warning">
                <button type="button" className="gen-link" onClick={() => onFocus(null, slot.date)}>
                  {formatDay(slot.date)} · {slot.shift}: {slot.missing} offen
                </button>
                <small> – {slot.message}</small>
              </li>
            ))}
            {unfilled.length > 60 && <li className="gen-muted">… {unfilled.length - 60} weitere</li>}
          </ul>
        )}
      </div>
      )}

      {grouped.map(({ severity, items }) => (
        <div className="gen-conflict-group" key={severity}>
          <button
            type="button"
            className={`gen-conflict-title sev-${severity.toLowerCase()}`}
            onClick={() => setOpen((current) => ({ ...current, [severity]: !current[severity] }))}
            aria-expanded={open[severity]}
          >
            <strong>
              {open[severity] ? "▾" : "▸"} {SEVERITY_TEXT[severity]}
            </strong>
            <span>{items.length}</span>
          </button>
          {open[severity] &&
            (items.length === 0 ? (
              <p className="gen-muted">Keine Einträge.</p>
            ) : (
              <ul className="gen-plain-list">
                {items.map((conflict, index) => (
                  <li key={`${conflict.code}-${index}`} className={`sev-${severity.toLowerCase()}`}>
                    {conflict.employeeId || conflict.date ? (
                      <button
                        type="button"
                        className="gen-link"
                        onClick={() => onFocus(conflict.employeeId, conflict.date)}
                      >
                        {conflict.message}
                      </button>
                    ) : (
                      conflict.message
                    )}
                  </li>
                ))}
              </ul>
            ))}
        </div>
      ))}
    </section>
  )
}

export default ConflictList
