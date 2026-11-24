import { useMemo, useState } from "react"
import type { MonthView } from "../../types/schedule"
import type { MatrixEmployee } from "./MonthMatrix"
import { addDays, formatHours, formatShortDate, targetStatusClass, weekStartOf } from "./scheduleHelpers"

const WORKTIME_WARNING_RATIO = 0.9

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
  /** Datum, dessen Woche zuerst angezeigt wird (heute oder Monatsanfang). */
  referenceDate: string
}

function weekStatus(hours: number, target: number) {
  if (target <= 0) return "unknown"
  if (hours > target) return "over"
  if (hours / target >= WORKTIME_WARNING_RATIO) return "warning"
  return "ok"
}

/**
 * Wochenarbeitszeit (tatsächliche Dienstdauer) je Mitarbeiter. Vergleichswert
 * sind die Wochenstunden laut Mitarbeiterprofil – nur zur Orientierung; das
 * verbindliche Planungsziel ist das Monatsziel (176 h) in „Soll / Ist“.
 */
export function WeeklyHoursBar({ view, employees, referenceDate }: Props) {
  const weeks = useMemo(() => {
    const starts: string[] = []
    for (const day of view.days) {
      const start = weekStartOf(day.date)
      if (!starts.includes(start)) starts.push(start)
    }
    return starts
  }, [view])
  const preferred = weekStartOf(referenceDate)
  const [selected, setSelected] = useState<string | null>(null)
  const week = selected && weeks.includes(selected) ? selected : weeks.includes(preferred) ? preferred : weeks[0]
  const index = weeks.indexOf(week)

  const hoursByEmployee = useMemo(() => {
    const map = new Map<string, number>()
    for (const item of view.weekHours) if (item.weekStart === week) map.set(item.employeeId, item.hours)
    return map
  }, [view, week])
  const weeklyTarget = useMemo(() => new Map(view.hours.map((h) => [h.employeeId, h.weeklyHours])), [view])

  return (
    <section className="sched-weekly">
      <div className="sched-weekly-head">
        <button type="button" className="sched-mini-button" disabled={index <= 0} onClick={() => setSelected(weeks[index - 1])} aria-label="Vorherige Woche">
          ‹
        </button>
        <span>
          Arbeitszeit · Woche {formatShortDate(week)} – {formatShortDate(addDays(week, 6))}
        </span>
        <small className="sched-weekly-note">Vergleich: Wochenstunden laut Profil (nur Information, Planungsziel ist das Monatsziel)</small>
        <button
          type="button"
          className="sched-mini-button"
          disabled={index >= weeks.length - 1}
          onClick={() => setSelected(weeks[index + 1])}
          aria-label="Nächste Woche"
        >
          ›
        </button>
      </div>
      <div className="sched-weekly-items">
        {employees.map((employee) => {
          const hours = hoursByEmployee.get(employee.id) ?? 0
          const target = weeklyTarget.get(employee.id) ?? 0
          return (
            <div
              key={employee.id}
              className={`sched-weekly-item sched-status-${weekStatus(hours, target)}`}
              title="Tatsächliche Stunden dieser Woche / Wochenstunden laut Profil (Information)"
            >
              <span>{employee.name}</span>
              <strong>{target > 0 ? `${formatHours(hours)} / ${formatHours(target)} h` : "—"}</strong>
            </div>
          )
        })}
      </div>
    </section>
  )
}

/** Soll/Ist im Monat: Werte unverändert aus der Validierung (Monatsziel 176 h). */
function HoursSummary({ view, employees }: Omit<Props, "referenceDate">) {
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
