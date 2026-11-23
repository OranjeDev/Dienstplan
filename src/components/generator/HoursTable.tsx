import type { EmployeeStats } from "../../types/planning"
import { formatHours, formatSignedHours } from "./format"

type Props = {
  stats: EmployeeStats[]
  onFocusEmployee: (employeeId: string) => void
}

function statusClass(status: string) {
  switch (status) {
    case "im Soll":
      return "ok"
    case "über Soll":
      return "warning"
    case "über Obergrenze":
      return "error"
    default:
      return "under"
  }
}

function HoursTable({ stats, onFocusEmployee }: Props) {
  const sorted = [...stats].sort((a, b) => {
    if (a.plannable !== b.plannable) return a.plannable ? -1 : 1
    return a.name.localeCompare(b.name, "de")
  })

  return (
    <section className="gen-card">
      <div className="gen-card-head">
        <h2>Arbeitsstunden je Mitarbeiter</h2>
        <span className="gen-muted">Soll = Wochenstunden / 5 × Werktage · Urlaub/Krank je 8 h</span>
      </div>
      <div className="gen-table-scroll">
        <table className="gen-table">
          <thead>
            <tr>
              <th>Mitarbeiter</th>
              <th title="Monatssoll">Soll</th>
              <th title="Gutschrift Urlaub/Krankheit">U/K</th>
              <th title="Bereits fixierte Dienste">Fixiert</th>
              <th title="Dienste aus dem Entwurf">Entwurf</th>
              <th>Gesamt</th>
              <th>Abweichung</th>
              <th title="Abweichung des Monatssolls vom Orientierungswert 176 h">Soll vs. 176 h</th>
              <th title="Obergrenze Soll + 8 h">Max.</th>
              <th>F</th>
              <th>T</th>
              <th>S</th>
              <th>N</th>
              <th title="Gearbeitete Wochenenden">WE</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {sorted.map((row) => (
              <tr key={row.employeeId} className={row.plannable ? undefined : "row-muted"}>
                <td>
                  <button type="button" className="gen-link" onClick={() => onFocusEmployee(row.employeeId)}>
                    {row.name}
                  </button>
                  {row.excluded && (
                    <small className="gen-excluded-badge" title={row.exclusionNote}>
                      ausgeschlossen{row.exclusionNote ? `: ${row.exclusionNote}` : ""}
                    </small>
                  )}
                </td>
                <td>{formatHours(row.target.monthlyTargetH)}</td>
                <td>{row.target.absenceCreditH > 0 ? formatHours(row.target.absenceCreditH) : "—"}</td>
                <td>{row.target.fixedWorkH > 0 ? formatHours(row.target.fixedWorkH) : "—"}</td>
                <td>{formatHours(row.draftHours)}</td>
                <td>
                  <strong>{formatHours(row.totalHours)}</strong>
                </td>
                <td className={`dev-${statusClass(row.targetStatus)}`}>{formatSignedHours(row.deviationHours)}</td>
                <td className="gen-muted">{formatSignedHours(row.target.orientationDeltaH)}</td>
                <td className="gen-muted">{formatHours(row.target.maxTotalH)}</td>
                <td>{row.perShift[0]}</td>
                <td>{row.perShift[1]}</td>
                <td>{row.perShift[2]}</td>
                <td>{row.perShift[3]}</td>
                <td>{row.weekendsWorked}</td>
                <td>
                  <span className={`gen-tag target-${statusClass(row.targetStatus)}`}>
                    {row.plannable ? row.targetStatus : "nicht planbar"}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}

export default HoursTable
