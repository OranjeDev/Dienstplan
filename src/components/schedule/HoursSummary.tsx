import { useMemo } from "react"
import type { MonthView } from "../../types/schedule"
import type { MatrixEmployee } from "./MonthMatrix"
import { formatHours, targetStatusClass } from "./scheduleHelpers"

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
}

/** Soll/Ist im Monat: Werte unverändert aus der Validierung (Monatsziel 176 h). */
function HoursSummary({ view, employees }: Props) {
  const hours = useMemo(() => new Map(view.hours.map((h) => [h.employeeId, h])), [view])

  return (
    <section className="sched-panel">
      <h2>Soll / Ist im Monat</h2>
      <div className="sched-table-wrap">
        <table className="sched-summary-table">
          <thead>
            <tr>
              <th>Mitarbeiter</th>
              <th className="num">Monatsziel</th>
              <th className="num">Gearbeitet</th>
              <th className="num">Gutschrift</th>
              <th className="num">Gesamt</th>
              <th className="num">Differenz</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {employees.map((employee) => {
              const item = hours.get(employee.id)
              if (!item) return null
              const diff = item.differenceH
              return (
                <tr key={employee.id} className={employee.inactive ? "sched-row-inactive" : undefined}>
                  <td>
                    {employee.name}
                    {item.legacyEntries > 0 && (
                      <small className="sched-muted" title="Altdienste ohne Position zählen zu den Stunden, nicht zur Besetzung">
                        {" "}
                        · {item.legacyEntries} Altdienst{item.legacyEntries === 1 ? "" : "e"}
                      </small>
                    )}
                  </td>
                  <td className="num">{item.monthlyTargetH > 0 ? `${formatHours(item.monthlyTargetH)} h` : "—"}</td>
                  <td className="num">{formatHours(item.workedH)}</td>
                  <td className="num">{formatHours(item.absenceCreditH)}</td>
                  <td className="num">{formatHours(item.totalH)}</td>
                  <td className={`num ${diff > 0 ? "sched-text-over" : diff < 0 ? "sched-text-missing" : ""}`}>
                    {diff > 0 ? "+" : ""}
                    {formatHours(diff)}
                  </td>
                  <td>
                    <span className={`sched-target-${targetStatusClass(item.targetStatus)}`}>{item.targetStatus}</span>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
      <p className="sched-muted">
        Monatsziel einheitlich 176 h je aktivem Mitarbeiter (unabhängig von Monatslänge und Wochenstunden). Urlaub und
        Krank werden mit je 8 h gutgeschrieben. Gesamt = Gearbeitet + Gutschrift; Differenz = Gesamt − 176 h.
        Unterdeckung ist kein Regelverstoß.
      </p>
    </section>
  )
}

export default HoursSummary
