import { useState } from "react"
import type { Conflict, Severity, SlotDiagnosis } from "../../types/planning"
import { SEVERITY_TEXT, formatDay } from "./format"

type Props = {
  conflicts: Conflict[]
  unfilled: SlotDiagnosis[]
  onFocus: (employeeId: string | null, date: string | null) => void
}

const ORDER: Severity[] = ["Error", "Warning", "Info"]

function ConflictList({ conflicts, unfilled, onFocus }: Props) {
  const [open, setOpen] = useState<Record<Severity, boolean>>({ Error: true, Warning: true, Info: false })

  // Offene Plätze werden separat mit Begründung gezeigt.
  const grouped = ORDER.map((severity) => ({
    severity,
    items: conflicts.filter((conflict) => conflict.severity === severity && conflict.code !== "UNFILLED_SLOT"),
  }))

  return (
    <section className="gen-card gen-conflicts">
      <div className="gen-card-head">
        <h2>Prüfbericht</h2>
        <span className="gen-muted">Unabhängige Validierung</span>
      </div>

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
