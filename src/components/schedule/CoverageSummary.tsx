import type { MonthView } from "../../types/schedule"
import { readableTextColor } from "./scheduleHelpers"

/** Monatsübersicht je Position: Bedarf, besetzt, offen, überbesetzt. */
function CoverageSummary({ view }: { view: MonthView }) {
  if (view.positions.length === 0) {
    return (
      <section className="sched-panel">
        <h2>Besetzung je Position</h2>
        <p className="sched-muted">Keine aktiven Positionen im Katalog.</p>
      </section>
    )
  }

  const sum = view.positions
    .filter((row) => row.active)
    .reduce(
      (acc, row) => ({
        required: acc.required + row.required,
        assigned: acc.assigned + row.assigned,
        open: acc.open + row.open,
        over: acc.over + row.over,
      }),
      { required: 0, assigned: 0, open: 0, over: 0 },
    )

  return (
    <section className="sched-panel">
      <h2>Besetzung je Position</h2>
      <div className="sched-table-wrap">
        <table className="sched-summary-table">
          <thead>
            <tr>
              <th>Position</th>
              <th>Schicht</th>
              <th className="num">Bedarf</th>
              <th className="num">Besetzt</th>
              <th className="num">Offen</th>
              <th className="num">Über</th>
            </tr>
          </thead>
          <tbody>
            {view.positions.map((row) => (
              <tr key={row.positionId} className={row.active ? undefined : "sched-row-inactive"}>
                <td>
                  <span
                    className="sched-position-chip"
                    style={row.color ? { background: row.color, color: readableTextColor(row.color) } : undefined}
                  >
                    {row.code}
                  </span>
                  {!row.active && <small className="sched-muted"> inaktiv – zählt nicht</small>}
                </td>
                <td>{row.shiftName}</td>
                <td className="num">{row.required}</td>
                <td className="num">{row.assigned}</td>
                <td className={`num ${row.open > 0 ? "sched-text-missing" : ""}`}>{row.open}</td>
                <td className={`num ${row.over > 0 ? "sched-text-over" : ""}`}>{row.over}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th colSpan={2}>Summe aktive Positionen</th>
              <th className="num">{sum.required}</th>
              <th className="num">{sum.assigned}</th>
              <th className={`num ${sum.open > 0 ? "sched-text-missing" : ""}`}>{sum.open}</th>
              <th className={`num ${sum.over > 0 ? "sched-text-over" : ""}`}>{sum.over}</th>
            </tr>
          </tfoot>
        </table>
      </div>
      <p className="sched-muted">
        Bedarf nur an den Arbeitstagen aktiver Positionen. Altdienste ohne Position, Frei, Urlaub und Krank zählen
        nicht zur Besetzung.
      </p>
    </section>
  )
}

export default CoverageSummary
