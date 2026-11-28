import type { DraftDetail } from "../../types/planning"
import { STATUS_TEXT, formatTimestamp, monthLabel } from "./format"

function SummaryCards({ detail }: { detail: DraftDetail }) {
  const { draft } = detail
  const plan = detail.report.plan
  const summary = plan.summary
  const status = STATUS_TEXT[plan.status]

  return (
    <section className="gen-summary">
      <div className={`gen-status-card status-${plan.status.toLowerCase()}`}>
        <span className="gen-label">Status · {monthLabel(draft.year, draft.month)}</span>
        <strong>{status.label}</strong>
        <small>{status.hint}</small>
        <div className="gen-status-tags">
          <span className={`gen-tag lifecycle-${draft.status === "Entwurf" ? "draft" : draft.status === "Übernommen" ? "applied" : "discarded"}`}>
            {draft.status}
          </span>
          {draft.isStale && draft.status === "Entwurf" && <span className="gen-tag stale">Veraltet</span>}
          {detail.settingsSnapshot && !detail.settingsSnapshot.isDefault && (
            <span className="gen-tag" title="Dieser Entwurf wurde mit angepassten Planungseinstellungen erstellt bzw. zuletzt geprüft.">
              Angepasste Einstellungen
            </span>
          )}
        </div>
      </div>

      <div className="gen-kpi">
        <span className="gen-label">Benötigte Schichtplätze</span>
        <strong>{summary.requiredSlots}</strong>
        <small>
          davon fixiert {summary.fixedSlots} · Entwurf {summary.draftSlots}
        </small>
      </div>

      <div className="gen-kpi">
        <span className="gen-label">Besetzt</span>
        <strong>{summary.filledSlots}</strong>
        <small>{Math.round((summary.filledSlots / Math.max(1, summary.requiredSlots)) * 100)} % des Bedarfs</small>
      </div>

      <div className={`gen-kpi ${summary.openSlots > 0 ? "alert" : "ok"}`}>
        <span className="gen-label">Offen</span>
        <strong>{summary.openSlots}</strong>
        <small>{summary.openSlots > 0 ? "unbesetzte Schichtplätze" : "keine offenen Plätze"}</small>
      </div>

      <div className="gen-kpi">
        <span className="gen-label">Mitarbeiter</span>
        <strong>{summary.plannableEmployees}</strong>
        <small>
          planbar · {summary.activeEmployees} aktiv · {summary.excludedEmployees} ausgeschlossen
        </small>
      </div>

      <div className="gen-kpi">
        <span className="gen-label">Prüfbericht</span>
        <strong className="gen-kpi-triple">
          <span className="sev-error">{summary.errors}</span>
          <span className="sev-warning">{summary.warnings}</span>
          <span className="sev-info">{summary.infos}</span>
        </strong>
        <small>Fehler · Warnungen · Hinweise · geprüft {formatTimestamp(draft.validatedAt)}</small>
      </div>
    </section>
  )
}

export default SummaryCards
