import type { FeasibilityReport } from "../../types/planning"
import { formatDay, formatHours, monthLabel } from "./format"

type Props = {
  report: FeasibilityReport
  title?: string
}

function FeasibilityPanel({ report, title = "Machbarkeitsprüfung" }: Props) {
  const warnings = report.conflicts.filter((conflict) => conflict.severity !== "Info")
  const infos = report.conflicts.filter((conflict) => conflict.severity === "Info")

  return (
    <section className="gen-card gen-feasibility">
      <div className="gen-card-head">
        <h2>
          {title} · {monthLabel(report.year, report.month)}
        </h2>
        <span className={`gen-tag ${report.looksFeasible ? "status-complete" : "status-incomplete"}`}>
          {report.looksFeasible ? "Kein Engpass erkannt" : "Engpässe erkannt"}
        </span>
      </div>

      <div className="gen-feasibility-grid">
        <div>
          <span className="gen-label">Personal</span>
          <strong>{report.plannableEmployees} planbar</strong>
          <small>
            {report.activeEmployees} aktiv · {report.excluded.length} ausgeschlossen ·{" "}
            {report.inactiveEmployees} inaktiv
            {report.zeroHourEmployees > 0 ? ` · ${report.zeroHourEmployees} mit 0 h` : ""}
          </small>
        </div>
        <div>
          <span className="gen-label">Schichtplätze</span>
          <strong>{report.openSlots} offen</strong>
          <small>
            {report.requiredSlots} benötigt · {report.fixedSlots} fixiert
          </small>
        </div>
        <div>
          <span className="gen-label">Verteilbare Stunden</span>
          <strong>{formatHours(report.distributableHours)}</strong>
          <small>
            Restsoll {formatHours(report.remainingTargetHours)} · Obergrenzen {formatHours(report.capHours)}
          </small>
        </div>
        <div>
          <span className="gen-label">Abwesenheit & Sperren</span>
          <strong>{report.absenceDays} Tage U/K</strong>
          <small>
            {formatHours(report.absenceCreditHours)} Gutschrift · {report.blockedDays} Frei/Fest-Tage
          </small>
        </div>
      </div>

      <table className="gen-table gen-compact">
        <thead>
          <tr>
            <th>Schicht</th>
            <th>Bedarf/Tag</th>
            <th>Berechtigte</th>
            <th>Benötigt</th>
            <th>Fixiert</th>
            <th>Offen</th>
          </tr>
        </thead>
        <tbody>
          {report.shifts.map((shift) => (
            <tr key={shift.shift} className={shift.eligibleEmployees === 0 ? "row-alert" : undefined}>
              <td>{shift.shift}</td>
              <td>{shift.demandPerDay}</td>
              <td>{shift.eligibleEmployees}</td>
              <td>{shift.requiredSlots}</td>
              <td>{shift.fixedSlots}</td>
              <td>{shift.openSlots}</td>
            </tr>
          ))}
        </tbody>
      </table>

      {report.guaranteedGaps.length > 0 && (
        <div className="gen-callout warning">
          <strong>{report.guaranteedGaps.length} Schichtplätze sind sicher nicht vollständig besetzbar:</strong>
          <span>
            {report.guaranteedGaps
              .slice(0, 8)
              .map((gap) => `${formatDay(gap.date)} ${gap.shift} (${gap.candidates}/${gap.open})`)
              .join(" · ")}
            {report.guaranteedGaps.length > 8 ? ` · … ${report.guaranteedGaps.length - 8} weitere` : ""}
          </span>
        </div>
      )}

      {(warnings.length > 0 || infos.length > 0) && (
        <ul className="gen-plain-list">
          {[...warnings, ...infos].slice(0, 12).map((conflict, index) => (
            <li key={`${conflict.code}-${index}`} className={`sev-${conflict.severity.toLowerCase()}`}>
              {conflict.message}
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

export default FeasibilityPanel
