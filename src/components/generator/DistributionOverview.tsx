import type { DistributionReport, EmployeeDistribution } from "../../types/planning"
import { countWithExpected, deviationLevel, groupLabel, positionSummary, spreadLabel } from "../../lib/distributionView"
import { formatHours, formatSignedHours } from "./format"

type Props = {
  distribution: DistributionReport
  onFocusEmployee: (employeeId: string) => void
}

const LEVEL_CLASS = { ok: "dist-ok", mild: "dist-mild", high: "dist-high", none: "" } as const

function Cell({
  actual,
  expected,
  inGroup,
  reason,
}: {
  actual: number
  expected: number | null
  inGroup: boolean
  reason: string
}) {
  const level = inGroup ? deviationLevel(actual, expected) : "none"
  return (
    <td
      className={LEVEL_CLASS[level]}
      title={inGroup ? `Fairer Anteil nach Verfügbarkeit: ${expected?.toLocaleString("de-DE", { maximumFractionDigits: 1 })}` : reason}
    >
      {inGroup ? countWithExpected(actual, expected) : <span className="gen-muted">–</span>}
    </td>
  )
}

function rowTitle(row: EmployeeDistribution) {
  const e = row.events
  return `Dienstwechsel: ${e.shiftChanges} Schicht, ${e.nightDayChanges} Nacht↔Tag, ${e.positionChanges} Position · Rückwärtsrotation ${e.backwardRotations} · einzelne Nächte ${e.singleNights}`
}

/**
 * Verteilungsübersicht des Prüfberichts (Modell 2): Stunden, Nacht, Samstag,
 * Sonntag und Positionen je Mitarbeiter mit fairem Anteil. Mitarbeiter ohne
 * Berechtigung bzw. Verfügbarkeit werden in der jeweiligen Gruppe nicht
 * verglichen und deutlich so gekennzeichnet – eine Gleichverteilung wird nicht
 * vorgetäuscht.
 */
function DistributionOverview({ distribution, onFocusEmployee }: Props) {
  const { summary, employees, notes } = distribution
  const plannable = summary.plannableEmployees
  const sorted = [...employees].sort((a, b) => a.name.localeCompare(b.name, "de"))
  const cards: { title: string; spread: string; group: string }[] = [
    { title: "Gesamtstunden", spread: spreadLabel(summary.hours, "h"), group: groupLabel(summary.hours.members, plannable) },
    { title: "Nachtdienste", spread: spreadLabel(summary.nights, "Dienste"), group: groupLabel(summary.nights.members, plannable) },
    { title: "Samstage", spread: spreadLabel(summary.saturdays, "Dienste"), group: groupLabel(summary.saturdays.members, plannable) },
    { title: "Sonntage", spread: spreadLabel(summary.sundays, "Dienste"), group: groupLabel(summary.sundays.members, plannable) },
  ]
  const e = summary.events

  return (
    <section className="gen-card">
      <div className="gen-card-head">
        <h2>Verteilung im Team</h2>
        <span className="gen-muted">fairer Anteil nach Berechtigung und Verfügbarkeit – keine reine Gleichverteilung</span>
      </div>

      <div className="dist-cards">
        {cards.map((card) => (
          <div key={card.title} className="dist-card">
            <strong>{card.title}</strong>
            <span>{card.spread}</span>
            <small className="gen-muted">{card.group}</small>
          </div>
        ))}
        <div className="dist-card" title="Ungünstige Dienstfolgen im Monat (weiches Ziel, kein Regelverstoß)">
          <strong>Dienstfolgen</strong>
          <span>
            {e.shiftChanges + e.nightDayChanges} Schichtwechsel · {e.positionChanges} Positionswechsel
          </span>
          <small className="gen-muted">
            {e.nightDayChanges} davon Nacht↔Tag · {e.backwardRotations} Rückwärtsrotationen
          </small>
        </div>
      </div>

      <div className="gen-table-scroll">
        <table className="gen-table">
          <thead>
            <tr>
              <th>Mitarbeiter</th>
              <th title="Gesamtstunden inkl. Gutschrift und fester Dienste">Stunden</th>
              <th title="Differenz zum Monatsziel (176 h)">Ziel</th>
              <th title="Nachtdienste (Soll = fairer Anteil)">Nacht</th>
              <th>Samstag</th>
              <th>Sonntag</th>
              <th title="Dienste je Position; nur berechtigte Positionen">Positionen</th>
              <th title="Schicht- und Positionswechsel">Wechsel</th>
            </tr>
          </thead>
          <tbody>
            {sorted.map((row) => (
              <tr key={row.employeeId} className={row.plannable ? undefined : "row-muted"} title={rowTitle(row)}>
                <td>
                  <button type="button" className="gen-link" onClick={() => onFocusEmployee(row.employeeId)}>
                    {row.name}
                  </button>
                  {!row.inHoursGroup && row.plannable && (
                    <small className="gen-excluded-badge" title="Keine Einsatzberechtigung – nicht in der Stundenverteilung verglichen">
                      ohne Berechtigung
                    </small>
                  )}
                </td>
                <td>
                  <strong>{formatHours(row.totalHours)}</strong>
                </td>
                <td className="gen-muted">{formatSignedHours(row.differenceH)}</td>
                <Cell actual={row.nights} expected={row.nightsExpected} inGroup={row.inNightGroup} reason="Keine Nachtberechtigung bzw. nicht verfügbar – nicht verglichen" />
                <Cell actual={row.saturdays} expected={row.saturdaysExpected} inGroup={row.inSaturdayGroup} reason="Keine Position mit Samstagsbedarf berechtigt bzw. nicht verfügbar – nicht verglichen" />
                <Cell actual={row.sundays} expected={row.sundaysExpected} inGroup={row.inSundayGroup} reason="Keine Position mit Sonntagsbedarf berechtigt bzw. nicht verfügbar – nicht verglichen" />
                <td className="gen-muted">{positionSummary(row.positions)}</td>
                <td className="gen-muted">{row.events.shiftChanges + row.events.nightDayChanges + row.events.positionChanges}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {summary.positions.length > 0 && (
        <div className="gen-table-scroll">
          <table className="gen-table gen-compact">
            <thead>
              <tr>
                <th>Position</th>
                <th>Berechtigte</th>
                <th>Dienste</th>
                <th>je Mitarbeiter (min–max)</th>
              </tr>
            </thead>
            <tbody>
              {summary.positions.map((position) => (
                <tr key={position.positionId}>
                  <td>{position.code}</td>
                  <td>{position.pool}</td>
                  <td>{position.total}</td>
                  <td>{position.min === position.max ? position.min : `${position.min}–${position.max}`}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <ul className="dist-notes">
        {notes.map((note) => (
          <li key={note} className="gen-muted">
            {note}
          </li>
        ))}
      </ul>
    </section>
  )
}

export default DistributionOverview
