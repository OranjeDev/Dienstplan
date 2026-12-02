import { useMemo } from "react"
import { carryText, expectedText, historyText } from "../../lib/planningFairness"
import type { MonthView } from "../../types/schedule"
import type { MatrixEmployee } from "./MonthMatrix"

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
}

/**
 * Sonntags- und Feiertagsdienste im Monat und in den Vormonaten. Erwartet wird
 * der faire Anteil dieses Monats, korrigiert um Rückstand bzw. Vorsprung aus
 * dem Rückblick (gleiche Rechnung wie im Generator).
 */
function FairnessSummary({ view, employees }: Props) {
  const rows = useMemo(() => new Map((view.fairness ?? []).map((row) => [row.employeeId, row])), [view])
  const notes = view.fairnessNotes ?? []
  const hasHolidays = view.days.some((day) => day.holiday)

  return (
    <section className="sched-panel">
      <h2>Sonntage &amp; Feiertage</h2>
      {notes.length > 0 && (
        <ul className="sched-notes" role="status">
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
      <div className="sched-table-wrap">
        <table className="sched-summary-table">
          <thead>
            <tr>
              <th rowSpan={2}>Mitarbeiter</th>
              <th colSpan={3} className="sched-th-group">
                Sonntage
              </th>
              <th colSpan={3} className="sched-th-group">
                Feiertage
              </th>
            </tr>
            <tr>
              <th className="num">Monat</th>
              <th className="num">Erwartet</th>
              <th>Vormonate</th>
              <th className="num">Monat</th>
              <th className="num">Erwartet</th>
              <th>Vormonate</th>
            </tr>
          </thead>
          <tbody>
            {employees.map((employee) => {
              const row = rows.get(employee.id)
              if (!row) return null
              return (
                <tr key={employee.id}>
                  <td>{employee.name}</td>
                  <td className="num">{row.sundays}</td>
                  <td className="num">{expectedText(row.sundaysExpected)}</td>
                  <td title={row.sundaysHistory === null ? undefined : carryText(row.sundaysCarry)}>
                    {historyText(row.sundaysHistory, row.monthsHistory)}
                    {row.sundaysHistory !== null && <small className="sched-muted"> · {carryText(row.sundaysCarry)}</small>}
                  </td>
                  <td className="num">{hasHolidays ? row.holidays : "–"}</td>
                  <td className="num">{hasHolidays ? expectedText(row.holidaysExpected) : "–"}</td>
                  <td title={row.holidaysHistory === null ? undefined : carryText(row.holidaysCarry)}>
                    {historyText(row.holidaysHistory, row.monthsHistory)}
                    {row.holidaysHistory !== null && <small className="sched-muted"> · {carryText(row.holidaysCarry)}</small>}
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
      <p className="sched-muted">
        Sonntag = Kalendersonntag oder Bank-/Versicherungsfeiertag. Feiertage nach dem Kalender des eingestellten Bundeslands; ein
        Feiertag am Sonntag zählt in beiden Spalten (aber nur als ein Dienst). Vormonate = übernommene Dienste im Rückblick;
        „Rückstand“ erhöht, „Vorsprung“ senkt den erwarteten Anteil in diesem Monat.
      </p>
    </section>
  )
}

export default FairnessSummary
