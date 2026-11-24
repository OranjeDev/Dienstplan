import { useState } from "react"
import type { DistributionReport, EmployeeQuality, PositionEmployeeStats, QualityReport } from "../../types/planning"
import {
  DIMENSION_LABEL,
  deviationText,
  groupSequence,
  levelClass,
  levelLabel,
  recoveryLabel,
  rmsText,
  splitFindings,
  teamHeadline,
} from "../../lib/qualityView"
import { spreadLabel } from "../../lib/distributionView"
import { formatDay } from "./format"
import PositionHoursTable from "./PositionHoursTable"
import "./QualityAnalysis.css"

type Props = {
  quality: QualityReport
  distribution: DistributionReport
  hoursStats: PositionEmployeeStats[]
  onFocusEmployee: (employeeId: string) => void
}

const FINDINGS_SHOWN = 8

function Chip({ tone, children, title }: { tone: "ok" | "warn" | "bad" | "info"; children: React.ReactNode; title?: string }) {
  return (
    <span className={`q-chip q-chip-${tone}`} title={title}>
      {children}
    </span>
  )
}

/** Zelle mit Ist, fairem Anteil und Abweichung; „–“ ohne Vergleichbarkeit. */
function DeviationCell({ deviation, reason }: { deviation: EmployeeQuality["nights"]; reason: string }) {
  if (!deviation) {
    return (
      <td className="q-none" title={reason}>
        –
      </td>
    )
  }
  return (
    <td className={levelClass(deviation.level)} title={`Einordnung: ${levelLabel(deviation.level)}`}>
      {deviationText(deviation)}
    </td>
  )
}

/**
 * Qualitäts- und Belastungsanalyse des Prüfberichts (Modell 2). Reine
 * Auswertung des vorhandenen Plans – es werden keine Dienste verändert.
 * Regelverletzungen (rot) sind strikt von ergonomischen Auffälligkeiten und
 * Abweichungen vom fairen Anteil (amber, keine Fehler) getrennt.
 */
function QualityAnalysis({ quality, distribution, hoursStats, onFocusEmployee }: Props) {
  const { team } = quality
  const { summary } = distribution
  const [showAllDeviations, setShowAllDeviations] = useState(false)
  const split = splitFindings(quality.findings)
  const spreads: Record<string, string> = {
    hours: spreadLabel(summary.hours, "h"),
    nights: spreadLabel(summary.nights, "Dienste"),
    saturdays: spreadLabel(summary.saturdays, "Dienste"),
    sundays: spreadLabel(summary.sundays, "Dienste"),
    holidays: summary.holidays ? spreadLabel(summary.holidays, "Dienste") : "–",
    positions: `${summary.positions.length} Positionen`,
  }
  const plannable = summary.plannableEmployees
  const holidaysInMonth = team.holidaysInMonth ?? []
  const withBlocks = (id: string) => quality.nightBlocks.filter((block) => block.employeeId === id)
  const blockCount = (recovery: "violation" | "minimum" | "comfortable") =>
    quality.nightBlocks.filter((block) => block.recovery === recovery).length
  const comparablePositions = (employee: EmployeeQuality) => employee.positions.filter((p) => p.permitted || p.count > 0)

  return (
    <>
      {/* 1. Teamqualität */}
      <section className="gen-card">
        <div className="gen-card-head">
          <h2>Qualitätsanalyse – Teamqualität</h2>
          <span className="gen-muted">reine Auswertung · es werden keine Dienste verändert</span>
        </div>
        <p className="q-headline">{teamHeadline(team)}</p>
        <div className="q-chips">
          <Chip tone={team.violations > 0 ? "bad" : "ok"} title="Harte Fehler der unabhängigen Validierung">
            Regelverletzungen: {team.violations}
          </Chip>
          <Chip tone={team.openPositions > 0 ? "warn" : "ok"} title="Positionen unter ihrem Bedarf">
            Offene Positionen: {team.openPositions}
          </Chip>
          <Chip tone={team.notable > 0 ? "warn" : "ok"} title="Zulässig, aber stark belastend (weiches Ziel)">
            Ergonomische Auffälligkeiten: {team.notable}
          </Chip>
          <Chip tone="info" title="Zulässig, nur weniger günstig (weiches Ziel)">
            Weniger günstige Dienstfolgen: {team.unfavourable}
          </Chip>
          <Chip tone={team.flaggedEmployees > 0 ? "warn" : "ok"} title="Mitarbeiter mit deutlicher Abweichung vom fairen Anteil – kein Fehler">
            Deutliche Abweichungen: {team.flaggedEmployees} Mitarbeiter
          </Chip>
        </div>

        {holidaysInMonth.length > 0 && (
          <p className="gen-muted">
            Gesetzliche Feiertage im Monat ({holidaysInMonth.length}):{" "}
            {holidaysInMonth.map((h) => `${h.date.slice(8, 10)}.${h.date.slice(5, 7)}. ${h.name}`).join(" · ")}. Feiertagsdienste
            werden wie Sonntage gewichtet und als eigene Kategorie fair verteilt.
          </p>
        )}

        <div className="dist-cards">
          {team.dimensions.map((dimension) => (
            <div key={dimension.key} className="dist-card" title="Typische Abweichung vom fairen Anteil im Team">
              <strong>{DIMENSION_LABEL[dimension.key]}</strong>
              <span className={levelClass(dimension.members > 0 ? dimension.level : null)}>
                {dimension.members > 0 ? `${rmsText(dimension.rmsDeviation)} · ${levelLabel(dimension.level)}` : "keine Vergleichsgruppe"}
              </span>
              <small className="gen-muted">
                {spreads[dimension.key]}
                {dimension.key !== "positions" && dimension.key !== "hours" ? ` · ${dimension.members} von ${plannable} verglichen` : ""}
                {dimension.key === "hours" ? ` · ${dimension.members} von ${plannable} verglichen` : ""}
                {dimension.flagged > 0 ? ` · ${dimension.flagged} deutlich` : ""}
              </small>
            </div>
          ))}
        </div>
        <details className="q-details q-notes">
          <summary>Erläuterungen zur Bewertung</summary>
          <ul className="dist-notes">
            {[...quality.notes, ...distribution.notes].map((note) => (
              <li key={note} className="gen-muted">
                {note}
              </li>
            ))}
          </ul>
        </details>
      </section>

      {/* 2. Stundenverteilung (bestehende Tabelle) */}
      <PositionHoursTable stats={hoursStats} onFocusEmployee={onFocusEmployee} />

      {/* 3. Nacht- und Wochenendbelastung */}
      <section className="gen-card">
        <div className="gen-card-head">
          <h2>Nacht- und Wochenendbelastung</h2>
          <span className="gen-muted">
            Ist (Soll = fairer Anteil · Abweichung) · Samstag, Sonntag und Feiertag getrennt; ein Feiertagsdienst am
            Sonntag erscheint in beiden Spalten, zählt als Dienst aber nur einmal
          </span>
        </div>
        <div className="gen-table-scroll">
          <table className="gen-table">
            <thead>
              <tr>
                <th>Mitarbeiter</th>
                <th>Nacht</th>
                <th>Samstag</th>
                <th>Sonntag</th>
                {holidaysInMonth.length > 0 && <th>Feiertag</th>}
              </tr>
            </thead>
            <tbody>
              {quality.employees.map((employee) => (
                <tr key={employee.employeeId} className={employee.plannable ? undefined : "row-muted"}>
                  <td>
                    <button type="button" className="gen-link" onClick={() => onFocusEmployee(employee.employeeId)}>
                      {employee.name}
                    </button>
                  </td>
                  <DeviationCell deviation={employee.nights} reason="Keine Nachtberechtigung bzw. nicht verfügbar – nicht verglichen" />
                  <DeviationCell deviation={employee.saturdays} reason="Keine Position mit Samstagsbedarf berechtigt bzw. nicht verfügbar – nicht verglichen" />
                  <DeviationCell deviation={employee.sundays} reason="Keine Position mit Sonntagsbedarf berechtigt bzw. nicht verfügbar – nicht verglichen" />
                  {holidaysInMonth.length > 0 && (
                    <DeviationCell
                      deviation={employee.holidays ?? null}
                      reason="Keine Position mit Feiertagsbedarf berechtigt bzw. nicht verfügbar – nicht verglichen"
                    />
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* 4. Positionsverteilung */}
      <section className="gen-card">
        <div className="gen-card-head">
          <h2>Positionsverteilung</h2>
          <span className="gen-muted">faire Anteile je berechtigter Position · Details je Mitarbeiter aufklappbar</span>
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
        <div className="q-list">
          {quality.employees.map((employee) => {
            const rows = comparablePositions(employee)
            return (
              <details key={employee.employeeId} className="q-details">
                <summary>
                  <span>{employee.name}</span>
                  <span className={levelClass(employee.positionsLevel)}>
                    {rows.length === 0 ? "keine Einsatzberechtigung – nicht vergleichbar" : levelLabel(employee.positionsLevel)}
                  </span>
                </summary>
                {rows.length > 0 && (
                  <table className="gen-table gen-compact">
                    <thead>
                      <tr>
                        <th>Position</th>
                        <th>Ist (Soll · Abweichung)</th>
                      </tr>
                    </thead>
                    <tbody>
                      {rows.map((position) => (
                        <tr key={position.code}>
                          <td>{position.code}</td>
                          <td className={levelClass(position.deviation?.level)}>
                            {position.deviation ? deviationText(position.deviation) : `${position.count} (nicht berechtigt)`}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </details>
            )
          })}
        </div>
      </section>

      {/* 5. Ergonomie und Dienstfolgen */}
      <section className="gen-card">
        <div className="gen-card-head">
          <h2>Ergonomie und Dienstfolgen</h2>
          <span className="gen-muted">weiche Ziele – keine Regelverletzungen</span>
        </div>
        <p className="gen-muted">
          <strong>Auffälligkeit</strong>: zulässig, aber stark belastend (einzelne oder dritte Nacht, sechster Arbeitstag, Wechsel Nacht ↔ Tag).{" "}
          <strong>Weniger günstig</strong>: zulässige Wechsel und Lücken. Echte Regelverletzungen stehen unten in Abschnitt 6.
        </p>
        {quality.nightBlocks.length > 0 && (
          <details className="q-details">
            <summary>
              <span>Nachtblöcke und Erholung ({quality.nightBlocks.length})</span>
              <span>
                <Chip tone={blockCount("violation") > 0 ? "bad" : "ok"}>{blockCount("violation")} Regelverletzung</Chip>{" "}
                <Chip tone="warn">{blockCount("minimum")} Mindestpause</Chip>{" "}
                <Chip tone="ok">{blockCount("comfortable")} ausreichend</Chip>
              </span>
            </summary>
            <div className="gen-table-scroll">
            <table className="gen-table gen-compact">
              <thead>
                <tr>
                  <th>Nachtblock</th>
                  <th>Zeitraum</th>
                  <th>Nächte</th>
                  <th>Freie Tage danach</th>
                  <th>Erholung</th>
                </tr>
              </thead>
              <tbody>
                {quality.nightBlocks.map((block) => (
                  <tr key={`${block.employeeId}-${block.start}`}>
                    <td>{block.name}</td>
                    <td>
                      {formatDay(block.start)}
                      {block.end !== block.start ? ` – ${formatDay(block.end)}` : ""}
                    </td>
                    <td>{block.length}</td>
                    <td>
                      {block.freeDaysAfter}
                      {block.followedByDuty ? "" : "+"} <span className="gen-muted">(mind. {block.requiredFreeDays})</span>
                    </td>
                    <td>
                      <Chip tone={block.recovery === "violation" ? "bad" : block.recovery === "minimum" ? "warn" : "ok"}>
                        {recoveryLabel(block.recovery)}
                      </Chip>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            </div>
          </details>
        )}
        <div className="q-list">
          {quality.employees
            .filter((employee) => employee.sequence.length > 0)
            .map((employee) => {
              const notable = employee.sequence.filter((entry) => entry.notable).length
              return (
                <details key={employee.employeeId} className="q-details">
                  <summary>
                    <span>{employee.name}</span>
                    <span>
                      {notable > 0 && <Chip tone="warn">{notable} Auffälligkeit{notable === 1 ? "" : "en"}</Chip>}{" "}
                      <Chip tone="info">{employee.sequence.length - notable} weniger günstig</Chip>
                      {withBlocks(employee.employeeId).length > 0 && (
                        <span className="gen-muted"> · {withBlocks(employee.employeeId).length} Nachtblock</span>
                      )}
                    </span>
                  </summary>
                  {withBlocks(employee.employeeId).length > 0 && (
                    <div className="q-group">
                      <strong>Nachtblöcke ({withBlocks(employee.employeeId).length})</strong>
                      <span className="gen-muted">
                        {withBlocks(employee.employeeId)
                          .map(
                            (block) =>
                              `${formatDay(block.start)}${block.end !== block.start ? ` – ${formatDay(block.end)}` : ""}: ${block.length} ${block.length === 1 ? "Nacht" : "Nächte"}, danach ${block.freeDaysAfter}${block.followedByDuty ? "" : "+"} frei (${recoveryLabel(block.recovery)})`,
                          )
                          .join(" · ")}
                      </span>
                    </div>
                  )}
                  {groupSequence(employee.sequence).map((group) => (
                    <div key={group.kind} className="q-group">
                      <strong className={group.notable ? "q-slight" : undefined}>
                        {group.label} ({group.entries.length}){group.notable ? " – Auffälligkeit" : ""}
                      </strong>
                      <span className="gen-muted">{group.entries.map((entry) => formatDay(entry.date)).join(" · ")}</span>
                    </div>
                  ))}
                </details>
              )
            })}
        </div>
      </section>

      {/* 6. Auffälligkeiten und Regelverletzungen */}
      <section className="gen-card">
        <div className="gen-card-head">
          <h2>Auffälligkeiten und Regelverletzungen</h2>
        </div>
        <div className="q-box q-box-violation">
          <strong>Regelverletzungen (harte Fehler)</strong>
          {split.violations.length === 0 ? (
            <p className="q-ok-text">Keine Regelverletzungen.</p>
          ) : (
            <ul>
              {split.violations.map((finding, index) => (
                <li key={index}>
                  {finding.employeeId ? (
                    <button type="button" className="gen-link" onClick={() => onFocusEmployee(finding.employeeId!)}>
                      {finding.message}
                    </button>
                  ) : (
                    finding.message
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="q-box q-box-soft">
          <strong>Auffälligkeiten (keine Regelverletzung)</strong>
          {split.notable.length + split.deviations.length === 0 ? (
            <p className="gen-muted">Keine Auffälligkeiten.</p>
          ) : (
            <ul>
              {split.notable.map((finding, index) => (
                <li key={`n${index}`}>
                  <Chip tone="warn">Ergonomie</Chip>{" "}
                  <button type="button" className="gen-link" onClick={() => finding.employeeId && onFocusEmployee(finding.employeeId)}>
                    {finding.message}
                  </button>
                </li>
              ))}
              {(showAllDeviations ? split.deviations : split.deviations.slice(0, FINDINGS_SHOWN)).map((finding, index) => (
                <li key={`d${index}`}>
                  <Chip tone="info">Abweichung</Chip>{" "}
                  <button type="button" className="gen-link" onClick={() => finding.employeeId && onFocusEmployee(finding.employeeId)}>
                    {finding.message}
                  </button>
                </li>
              ))}
            </ul>
          )}
          {split.deviations.length > FINDINGS_SHOWN && (
            <button type="button" className="secondary-button" onClick={() => setShowAllDeviations((value) => !value)}>
              {showAllDeviations ? "Weniger anzeigen" : `Alle ${split.deviations.length} Abweichungen anzeigen`}
            </button>
          )}
        </div>
        {split.notices.length > 0 && (
          <div className="q-box q-box-notice">
            <strong>Hinweise</strong>
            <ul>
              {split.notices.map((finding, index) => (
                <li key={index} className="gen-muted">
                  {finding.message}
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>
    </>
  )
}

export default QualityAnalysis
