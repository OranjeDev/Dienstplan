import { useCallback, useEffect, useState } from "react"
import "./ReleasePanel.css"
import * as api from "../../api/release"
import { useSession } from "../auth/SessionContext"
import {
  STATE_LABEL,
  actorLabel,
  formatTimestamp,
  groupFindings,
  percentLabel,
  isArchivedState,
  releaseVerdict,
  stateTone,
} from "../../lib/releaseView"
import type { MonthReleases, ReleaseCheck, ReleaseFinding } from "../../types/release"
import ConfirmDialog from "./ConfirmDialog"

type Props = {
  year: number
  month: number
  /** Aktuell gewählter Entwurf (null: kein Entwurf gewählt) */
  draftId: string | null
  /** Nur offene Entwürfe lassen sich freigeben */
  draftOpen: boolean
  busy: boolean
  /** Nach Freigabe/Zurückziehen: Entwurf, Liste und Dienstplan neu laden */
  onChanged: (message: string) => Promise<void>
}

type Mode = "draft" | "plan"
type Dialog = "approve" | "withdraw" | null

const errorText = (error: unknown) => (typeof error === "string" ? error : error instanceof Error ? error.message : "Unbekannter Fehler")


function FindingList({ title, tone, findings }: { title: string; tone: string; findings: ReleaseFinding[] }) {
  const grouped = groupFindings(findings)
  if (grouped.length === 0) return null
  return (
    <details className={`rel-findings rel-${tone}`} open={tone === "blocking"}>
      <summary>
        {title} ({findings.length})
      </summary>
      <ul>
        {grouped.map((item) => (
          <li key={item.code + item.message}>
            {item.message}
            {item.count > 1 && <span className="rel-count"> ×{item.count}</span>}
          </li>
        ))}
      </ul>
    </details>
  )
}

/**
 * Freigabebereich: zeigt Status, Prüfergebnis (blockierend/Warnung/Information),
 * Besetzungsgrad und Qualität und führt Freigabe, Zurückziehen und Korrekturversion
 * aus. Die Prüfung selbst läuft vollständig im Backend (bestehende Validierung
 * und Qualitätsanalyse); die Oberfläche zeigt nur deren Ergebnis.
 */
function ReleasePanel({ year, month, draftId, draftOpen, busy, onChanged }: Props) {
  const [months, setMonths] = useState<MonthReleases | null>(null)
  const [check, setCheck] = useState<ReleaseCheck | null>(null)
  const [mode, setMode] = useState<Mode>("draft")
  const [dialog, setDialog] = useState<Dialog>(null)
  const session = useSession()
  // Nur Anzeige; das Backend lässt Freigabe und Rücknahme ausschließlich dem Objektleiter zu.
  const canRelease = session?.permissions.release === true
  const [reason, setReason] = useState("")
  const [confirmed, setConfirmed] = useState(false)
  const [working, setWorking] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const load = useCallback(async () => {
    try {
      const info = await api.getMonthReleases(year, month)
      setMonths(info)
      const wantPlan = mode === "plan" && !info.locked
      if (wantPlan) setCheck(await api.checkPlanRelease(year, month))
      else if (draftId) setCheck(await api.checkDraftRelease(draftId))
      else setCheck(null)
      setError(null)
    } catch (cause) {
      setError(errorText(cause))
    }
  }, [year, month, draftId, mode])

  useEffect(() => {
    void load()
  }, [load, draftOpen])

  // Beim Wechsel von Monat/Entwurf zurück zum Entwurfsmodus.
  useEffect(() => {
    setMode("draft")
  }, [year, month, draftId])

  const run = async (task: () => Promise<string | null>) => {
    setWorking(true)
    setError(null)
    try {
      const message = await task()
      if (message != null) {
        setDialog(null)
        setConfirmed(false)
        setReason("")
        await onChanged(message)
      }
      await load()
    } catch (cause) {
      setError(errorText(cause))
    } finally {
      setWorking(false)
    }
  }

  const approve = () =>
    run(async () => {
      const outcome =
        mode === "plan"
          ? await api.approvePlanRelease(year, month, confirmed)
          : await api.approveDraftRelease(draftId ?? "", confirmed)
      if (outcome.outcome === "released") return outcome.message
      setCheck(outcome.check)
      setDialog(null)
      setError(outcome.message)
      return null
    })

  const withdraw = () =>
    run(async () => {
      if (!months?.active) return null
      await api.withdrawRelease(months.active.id, reason, confirmed)
      return "Die Freigabe wurde zurückgezogen. Der Dienstplan ist wieder bearbeitbar; die Version bleibt in der Historie erhalten."
    })

  if (!months) {
    return error ? (
      <section className="gen-card rel-panel">
        <p className="rel-error" role="alert">
          {error}
        </p>
      </section>
    ) : null
  }

  const active = months.active
  const hasHistory = months.history.length > 0
  const showCheck = check && !active
  const tone = check ? stateTone(check.state) : "info"
  const canStart = Boolean(showCheck && check.canRelease && (mode === "plan" || draftOpen))

  return (
    <section className="gen-card rel-panel" aria-label="Freigabe">
      <div className="gen-card-head">
        <h2>Freigabe</h2>
        {check && !active && (
          <span className={`rel-badge rel-badge-${tone}`}>
            {mode === "plan" ? "Aktueller Dienstplan" : STATE_LABEL[check.state]}
          </span>
        )}
        {active && <span className="rel-badge rel-badge-ok">Freigegeben · Version {active.version}</span>}
      </div>

      {error && (
        <p className="rel-error" role="alert">
          {error}
        </p>
      )}

      {active ? (
        <>
          <p>
            Der Dienstplan {month}/{year} ist <strong>freigegeben</strong> (Version {active.version}, {active.duties} Dienste) von{" "}
            <strong>{active.approvedBy}</strong> am {formatTimestamp(active.approvedAt)}. Er ist gesperrt: Dienste, Urlaub,
            Neugenerierung und andere Entwürfe können ihn nicht verändern.
          </p>
          {months.impact.length > 0 && (
            <details className="rel-findings rel-warning" open>
              <summary>Auswirkungen seit der Freigabe ({months.impact.length})</summary>
              <p className="gen-muted">
                Die freigegebene Version bleibt unverändert; die folgenden Punkte weichen vom heutigen Stand ab.
              </p>
              <ul>
                {months.impact.map((item) => (
                  <li key={item.kind + item.employeeId + item.message}>{item.message}</li>
                ))}
              </ul>
            </details>
          )}
          {canRelease ? (
            <div className="gen-actions">
              <button
                className="secondary-button"
                disabled={busy || working}
                onClick={() => {
                  setConfirmed(false)
                  setDialog("withdraw")
                }}
              >
                Zurückziehen …
              </button>
            </div>
          ) : (
            <p className="gen-muted">Nur der Objektleiter kann eine Freigabe zurückziehen.</p>
          )}
        </>
      ) : check && mode === "draft" && isArchivedState(check.state) ? (
        <>
          <p className="rel-verdict rel-verdict-neutral">
            {check.state === "zurueckgezogen"
              ? "Die Freigabe dieses Entwurfs wurde zurückgezogen. Der Monat ist bearbeitbar und gilt nicht mehr als offiziell. Für eine neue Version den aktuellen Dienstplan als Korrekturversion prüfen."
              : check.state === "verworfen"
                ? "Dieser Entwurf wurde verworfen und kann nicht freigegeben werden."
                : "Dieser Entwurf ist bereits freigegeben."}
          </p>
          {hasHistory && (
            <div className="gen-actions">
              <button className="secondary-button" disabled={working} onClick={() => setMode("plan")}>
                Aktuellen Dienstplan als Korrekturversion prüfen
              </button>
            </div>
          )}
        </>
      ) : check ? (
        <>
          <p className={`rel-verdict rel-verdict-${check.canRelease ? "ok" : "bad"}`}>{releaseVerdict(check)}</p>
          <div className="rel-counts">
            <span className={check.blocking.length > 0 ? "rel-chip rel-chip-bad" : "rel-chip rel-chip-ok"}>
              Blockierende Fehler: {check.blocking.length}
            </span>
            <span className={check.warnings.length > 0 ? "rel-chip rel-chip-warn" : "rel-chip rel-chip-ok"}>
              Warnungen: {check.warnings.length}
            </span>
            <span className="rel-chip rel-chip-info">Informationen: {check.infos.length}</span>
            <span className="rel-chip rel-chip-info">
              Besetzung: {check.coverage.filled}/{check.coverage.required} ({percentLabel(check.coverage.ratePercent)})
              {check.coverage.open > 0 ? ` · ${check.coverage.open} offen` : ""}
            </span>
            <span className="rel-chip rel-chip-info">
              {check.duties} Dienste · {check.employeesInPlan} Mitarbeiter
            </span>
            {check.quality && (
              <span className="rel-chip rel-chip-info" title="Ergebnis der bestehenden Qualitätsanalyse">
                Qualität: {check.quality.notable} ergonomische Auffälligkeiten · {check.quality.flaggedEmployees} deutliche Abweichungen
              </span>
            )}
          </div>
          <p className="gen-muted">Letzte Prüfung: {formatTimestamp(check.checkedAt)}</p>
          <FindingList title="Blockierende Fehler" tone="blocking" findings={check.blocking} />
          <FindingList title="Warnungen" tone="warning" findings={check.warnings} />
          <FindingList title="Informationen" tone="info" findings={check.infos} />
          {!canRelease && (
            <p className="rel-verdict rel-verdict-neutral">
              Sie können den Prüfbericht lesen. Freigeben darf nur der Objektleiter.
            </p>
          )}
          <div className="gen-actions">
            <button
              className="primary-button"
              disabled={!canStart || !canRelease || busy || working}
              title={
                !canRelease
                  ? "Nur der Objektleiter darf freigeben"
                  : canStart
                    ? "Prüfen, übernehmen und sperren"
                    : "Die Freigabe ist nur ohne blockierende Fehler möglich"
              }
              onClick={() => {
                setConfirmed(false)
                setDialog("approve")
              }}
            >
              {mode === "plan" ? "Dienstplan freigeben …" : "Freigeben …"}
            </button>
            <button className="secondary-button" disabled={working} onClick={() => void load()}>
              Prüfung wiederholen
            </button>
            {hasHistory && mode === "draft" && (
              <button className="secondary-button" disabled={working} onClick={() => setMode("plan")}>
                Aktuellen Dienstplan als Korrekturversion prüfen
              </button>
            )}
            {mode === "plan" && draftId && (
              <button className="secondary-button" disabled={working} onClick={() => setMode("draft")}>
                Zurück zum Entwurf
              </button>
            )}
          </div>
        </>
      ) : (
        <>
          <p className="gen-muted">
            Wählen Sie einen Entwurf, um die Freigabeprüfung zu sehen.
          </p>
          {hasHistory && (
            <div className="gen-actions">
              <button className="secondary-button" onClick={() => setMode("plan")} disabled={working}>
                Aktuellen Dienstplan als Korrekturversion prüfen
              </button>
            </div>
          )}
        </>
      )}

      {hasHistory && (
        <details className="rel-history">
          <summary>Freigabehistorie ({months.history.length} Version{months.history.length === 1 ? "" : "en"})</summary>
          <ul>
            {months.history.map((record) => (
              <li key={record.id}>
                <strong>Version {record.version}</strong> · {record.status === "freigegeben" ? "freigegeben" : "zurückgezogen"} ·{" "}
                {record.duties} Dienste · {record.source === "plan" ? "aus dem Dienstplan" : "aus Entwurf"}
                <div className="gen-muted">
                  Freigabe: {actorLabel(record.approvedBy, record.approvedByRole, record.identityVerified)},{" "}
                  {formatTimestamp(record.approvedAt)}
                  {record.withdrawnAt && (
                    <>
                      {" "}
                      · Zurückgezogen:{" "}
                      {actorLabel(record.withdrawnBy ?? "", record.withdrawnByRole, record.identityVerified)},{" "}
                      {formatTimestamp(record.withdrawnAt)}
                      {record.withdrawReason ? ` – Grund: ${record.withdrawReason}` : ""}
                    </>
                  )}
                  {record.previousReleaseId && (
                    <>
                      {" "}
                      · Vorgänger: Version {months.history.find((r) => r.id === record.previousReleaseId)?.version ?? "?"}
                    </>
                  )}
                </div>
              </li>
            ))}
          </ul>
        </details>
      )}

      {dialog === "approve" && check && (
        <ConfirmDialog
          title={mode === "plan" ? "Dienstplan freigeben?" : "Entwurf freigeben?"}
          eyebrow="FREIGABE"
          confirmLabel="Freigeben"
          confirmDisabled={!confirmed}
          busy={working}
          onConfirm={() => void approve()}
          onCancel={() => setDialog(null)}
        >
          <p>
            Vor der Freigabe werden die Prüfung und die Qualitätsanalyse erneut ausgeführt (zuletzt: {check.warnings.length}{" "}
            Warnung(en), keine blockierenden Fehler). Danach gilt der Plan {month}/{year} als offiziell und ist gesperrt.
            {mode === "draft" ? " Die Dienste werden dabei in den Dienstplan übernommen." : ""}
          </p>
          <p className="gen-muted">
            Freigabe als <strong>{session?.username}</strong> ({session?.roleLabel}). Die Identität stammt aus der Anmeldung.
          </p>
          <label className="rel-confirm">
            <input type="checkbox" checked={confirmed} onChange={(event) => setConfirmed(event.target.checked)} />
            Ich habe die Prüfung gelesen und gebe diesen Dienstplan ausdrücklich frei.
          </label>
        </ConfirmDialog>
      )}

      {dialog === "withdraw" && active && (
        <ConfirmDialog
          title="Freigabe zurückziehen?"
          eyebrow="FREIGABE"
          danger
          confirmLabel="Zurückziehen"
          confirmDisabled={!confirmed}
          busy={working}
          onConfirm={() => void withdraw()}
          onCancel={() => setDialog(null)}
        >
          <p>
            Version {active.version} wird als zurückgezogen archiviert und ist nicht mehr der offizielle Plan. Die Dienste bleiben
            unverändert; der Monat wird bearbeitbar. Danach kann eine Korrekturversion aus dem Dienstplan erneut geprüft und
            freigegeben werden.
          </p>
          <p className="gen-muted">
            Zurückziehen als <strong>{session?.username}</strong> ({session?.roleLabel}).
          </p>
          <label className="rel-field">
            Grund (optional)
            <input value={reason} onChange={(event) => setReason(event.target.value)} maxLength={500} />
          </label>
          <label className="rel-confirm">
            <input type="checkbox" checked={confirmed} onChange={(event) => setConfirmed(event.target.checked)} />
            Ich möchte diese Freigabe zurückziehen.
          </label>
        </ConfirmDialog>
      )}
    </section>
  )
}

export default ReleasePanel
