import type { PositionEmployeeStats } from "../../types/planning"
import { targetStatusClass } from "../schedule/scheduleHelpers"
import { formatHours, formatSignedHours } from "./format"

type Props = {
  stats: PositionEmployeeStats[]
  onFocusEmployee: (employeeId: string) => void
}

/** Optik je Stundenlage (bestehende Generator-Tags). */
const TAG: Record<string, string> = {
  under: "under",
  reached: "ok",
  over: "warning",
  none: "under",
}

/**
 * Stundenlage im positionsbasierten Modell (Schritt 8): Monatsziel 176 h je
 * aktivem Mitarbeiter. Alle Werte stammen aus der unabhängigen Validierung –
 * dieselben wie in der normalen Monatsansicht.
 */
function PositionHoursTable({ stats, onFocusEmployee }: Props) {
  const sorted = [...stats].sort((a, b) => {
    if (a.plannable !== b.plannable) return a.plannable ? -1 : 1
    return a.name.localeCompare(b.name, "de")
  })
  const count = (status: string) => stats.filter((row) => row.targetStatus === status).length

  return (
    <section className="gen-card">
      <div className="gen-card-head">
        <h2>Stundenlage je Mitarbeiter</h2>
        <span className="gen-muted">
          Monatsziel 176 h je aktivem Mitarbeiter · Urlaub/Krank je 8 h · Unterdeckung {count("Unterdeckung")} · Soll
          erreicht {count("Soll erreicht")} · Überschreitung {count("Überschreitung")}
        </span>
      </div>
      <div className="gen-table-scroll">
        <table className="gen-table">
          <thead>
            <tr>
              <th>Mitarbeiter</th>
              <th title="Monatsziel">Soll</th>
              <th title="Fixierte Dienste und Entwurfsdienste (tatsächliche Dauer)">Gearbeitet</th>
              <th title="Urlaub und Krankheit je 8 h">Gutschrift</th>
              <th>Gesamt</th>
              <th>Differenz</th>
              <th title="Weiche Mindeststunden aus den Einstellungen (gearbeitet + Gutschrift)">Min.</th>
              <th title="Harte Stundenobergrenze aus den Einstellungen">Max.</th>
              <th title="Dienste je Position">Positionen</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {sorted.map((row) => {
              const status = targetStatusClass(row.targetStatus)
              return (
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
                  <td>{row.target.monthlyTargetH > 0 ? formatHours(row.target.monthlyTargetH) : "—"}</td>
                  <td>{formatHours(row.target.fixedWorkH + row.draftHours)}</td>
                  <td>{row.target.absenceCreditH > 0 ? formatHours(row.target.absenceCreditH) : "—"}</td>
                  <td>
                    <strong>{formatHours(row.totalHours)}</strong>
                  </td>
                  <td className={`dev-${TAG[status]}`}>{formatSignedHours(row.deviationHours)}</td>
                  <td className={row.minShortfallH > 0 ? "dev-under" : "gen-muted"} title={row.minShortfallH > 0 ? `Es fehlen ${formatHours(row.minShortfallH)}` : undefined}>
                    {row.minTotalH > 0 ? formatHours(row.minTotalH) : "—"}
                    {row.minShortfallH > 0 && ` (−${formatHours(row.minShortfallH)})`}
                  </td>
                  <td className="gen-muted">{row.target.maxTotalH > 0 ? formatHours(row.target.maxTotalH) : "—"}</td>
                  <td className="gen-muted">
                    {Object.entries(row.perPosition)
                      .map(([code, n]) => `${code} ${n}`)
                      .join(" · ") || "—"}
                  </td>
                  <td>
                    <span className={`gen-tag target-${TAG[status]}`}>
                      {row.targetStatus}
                      {!row.plannable && row.target.monthlyTargetH > 0 ? " · nicht planbar" : ""}
                    </span>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
      <p className="gen-muted">
        Unterdeckung ist kein Regelverstoß: Der Generator besetzt nur tatsächlich benötigte Positionen und verteilt sie
        möglichst gleichmäßig. Fehlende Stunden bis 176 h werden hier ausgewiesen, nicht durch zusätzliche Dienste
        ausgeglichen.
      </p>
    </section>
  )
}

export default PositionHoursTable
