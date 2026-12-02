import { useMemo } from "react"
import { decimal, freeDaysClass } from "../../lib/planningFairness"
import type { MonthView } from "../../types/schedule"
import type { MatrixEmployee } from "./MonthMatrix"
import { formatHours, targetStatusClass } from "./scheduleHelpers"

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
}

/**
 * Soll/Ist im Monat: Werte unverändert aus der Validierung (Monatsziel 176 h,
 * Mindeststunden laut Einstellung, freie Tage je Woche).
 */
function HoursSummary({ view, employees }: Props) {
  const hours = useMemo(() => new Map(view.hours.map((h) => [h.employeeId, h])), [view])
  const range = view.freeDaysRange
  const minHours = view.hours.find((item) => (item.minTotalH ?? 0) > 0)?.minTotalH ?? 0
  const conflicts = view.ruleConflicts ?? []

  return (
    <section className="sched-panel">
      <h2>Soll / Ist im Monat</h2>
      {conflicts.length > 0 && (
        <ul className="sched-notes" role="status">
          {conflicts.map((text) => (
            <li key={text}>Einstellungen widersprechen sich: {text}</li>
          ))}
        </ul>
      )}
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
              <th className="num">Mindestens</th>
              <th className="num">Fehlt</th>
              <th>Ursache</th>
              <th className="num" title="Durchschnitt freier Tage je Woche; Urlaub/Krank zählen nicht">
                Frei/Woche
              </th>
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
                  <td className="num">{item.minTotalH ? `${formatHours(item.minTotalH)} h` : "—"}</td>
                  <td className={`num ${item.minShortfallH ? "sched-text-missing" : ""}`}>
                    {item.minTotalH ? (item.minShortfallH ? `${formatHours(item.minShortfallH)} h` : "0") : "—"}
                  </td>
                  <td>{item.minShortfallReason || ""}</td>
                  <td
                    className="num"
                    title={
                      item.freeDays
                        ? `${item.freeDays.freeDays} freie Tage in ${item.freeDays.referenceDays} Bezugstagen` +
                          (item.freeDays.excludedDays > 0 ? ` (${item.freeDays.excludedDays} Tage Urlaub/Krank nicht gezählt)` : "") +
                          (item.freeDaysStatus ? ` – ${item.freeDaysStatus}` : "")
                        : undefined
                    }
                  >
                    {item.freeDays && item.freeDays.referenceDays > 0 ? (
                      <span className={item.freeDaysStatus ? `sched-target-${freeDaysClass(item.freeDaysStatus)}` : undefined}>
                        {decimal(item.freeDaysPerWeek ?? 0)}
                      </span>
                    ) : (
                      "—"
                    )}
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
      <p className="sched-muted">
        Monatsziel einheitlich 176 h je aktivem Mitarbeiter (unabhängig von der Monatslänge). Urlaub und
        Krank werden mit je 8 h gutgeschrieben. Gesamt = Gearbeitet + Gutschrift; Differenz = Gesamt − 176 h.
        Unterdeckung ist kein Regelverstoß.
        {minHours > 0 &&
          ` Mindestens ${formatHours(minHours)} h (weiche Untergrenze): Es werden keine Dienste über den Bedarf hinaus geplant; „Fehlt“ und „Ursache“ zeigen, warum sie nicht erreicht wird.`}
        {range &&
          ` Freie Tage: Ziel ${decimal(range.min)}–${decimal(range.max)} je Woche im Monatsdurchschnitt; Urlaub und Krankheit zählen weder als frei noch zum Bezugszeitraum.`}
      </p>
    </section>
  )
}

export default HoursSummary
