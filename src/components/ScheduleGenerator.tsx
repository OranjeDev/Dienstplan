import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import "./ScheduleGenerator.css"
import * as api from "../api/planning"
import { getCatalogOverview } from "../api/catalog"
import { getPermissionMatrix } from "../api/permissions"
import type {
  DraftDetail,
  DraftSummary,
  FeasibilityReport,
  GenerationProgress,
  PositionDraftChange,
  ShiftKind,
} from "../types/planning"
import ApplyDialog from "./generator/ApplyDialog"
import ReleasePanel from "./generator/ReleasePanel"
import CellEditor from "./generator/CellEditor"
import ConfirmDialog from "./generator/ConfirmDialog"
import ConflictList from "./generator/ConflictList"
import DraftGrid, { type CellFocus } from "./generator/DraftGrid"
import DraftList from "./generator/DraftList"
import PositionCellEditor, { type PositionEditTarget } from "./generator/PositionCellEditor"
import PositionDraftGrid from "./generator/PositionDraftGrid"
import type { PositionContext } from "./generator/positionHelpers"
import { PLANNING_MODEL_POSITIONS, PLANNING_MODEL_TRANSITIONAL } from "../types/planning"
import FeasibilityPanel from "./generator/FeasibilityPanel"
import HoursTable from "./generator/HoursTable"
import PositionHoursTable from "./generator/PositionHoursTable"
import QualityAnalysis from "./generator/QualityAnalysis"
import ProgressPanel from "./generator/ProgressPanel"
import SummaryCards from "./generator/SummaryCards"
import WishList from "./generator/WishList"
import { formatTimestamp, monthLabel } from "./generator/format"

type Props = {
  initialYear: number
  initialMonth: number
  onBack: () => void
  /** Wird nach erfolgreicher Übernahme aufgerufen (Dienstplan neu laden). */
  onApplied: () => Promise<unknown>
  /** Wechselt in den Dienstplan des angegebenen Monats. */
  onEditSchedule: (year: number, month: number) => void
}

type Notice = { kind: "success" | "warning" | "error" | "info"; text: string }
type Dialog = "regenerate" | "apply" | "discard" | "delete" | null

const MONTHS = Array.from({ length: 12 }, (_, index) =>
  new Date(2000, index, 1).toLocaleDateString("de-DE", { month: "long" }),
)

function ScheduleGenerator({ initialYear, initialMonth, onBack, onApplied, onEditSchedule }: Props) {
  const [year, setYear] = useState(initialYear)
  const [month, setMonth] = useState(initialMonth)
  const [drafts, setDrafts] = useState<DraftSummary[]>([])
  const [detail, setDetail] = useState<DraftDetail | null>(null)
  const [feasibility, setFeasibility] = useState<FeasibilityReport | null>(null)
  const [loading, setLoading] = useState(false)
  const [generating, setGenerating] = useState(false)
  const [progress, setProgress] = useState<GenerationProgress | null>(null)
  const [busyAction, setBusyAction] = useState<string | null>(null)
  const [notice, setNotice] = useState<Notice | null>(null)
  const [dialog, setDialog] = useState<Dialog>(null)
  const [editCell, setEditCell] = useState<{ employeeId: string; date: string } | null>(null)
  const [editError, setEditError] = useState("")
  const [focus, setFocus] = useState<CellFocus | null>(null)
  const [planningModel, setPlanningModel] = useState(PLANNING_MODEL_POSITIONS)
  const [positionContext, setPositionContext] = useState<PositionContext | null>(null)
  const [positionEdit, setPositionEdit] = useState<PositionEditTarget | null>(null)
  const generatingRef = useRef(false)

  const openDrafts = drafts.filter((draft) => draft.status === "Entwurf")

  const refreshList = useCallback(async () => {
    const list = await api.listDrafts(year, month)
    setDrafts(list)
    return list
  }, [year, month])

  const openDraft = useCallback(async (draftId: string) => {
    setLoading(true)
    try {
      const loaded = await api.getDraft(draftId)
      setDetail(loaded)
      setFocus(null)
      return loaded
    } finally {
      setLoading(false)
    }
  }, [])

  // Monat gewechselt: Entwürfe laden, neuesten offenen Entwurf öffnen.
  useEffect(() => {
    let cancelled = false
    setDetail(null)
    setFeasibility(null)
    setNotice(null)
    setFocus(null)
    setLoading(true)

    api
      .listDrafts(year, month)
      .then(async (list) => {
        if (cancelled) return
        setDrafts(list)
        const preferred = list.find((draft) => draft.status === "Entwurf") ?? list[0]
        if (preferred) {
          const loaded = await api.getDraft(preferred.id)
          if (!cancelled) setDetail(loaded)
          // Beim Öffnen kann der Entwurf als veraltet markiert worden sein.
          if (!cancelled && loaded.draft.isStale !== preferred.isStale) {
            setDrafts(await api.listDrafts(year, month))
          }
        }
      })
      .catch((error) => !cancelled && setNotice({ kind: "error", text: String(error) }))
      .finally(() => !cancelled && setLoading(false))

    return () => {
      cancelled = true
    }
  }, [year, month])

  const changeMonth = (offset: number) => {
    const date = new Date(year, month - 1 + offset, 1)
    setYear(date.getFullYear())
    setMonth(date.getMonth() + 1)
  }

  // ---------------------------------------------------------------------
  // Generieren
  // ---------------------------------------------------------------------

  const requestGenerate = () => {
    if (generatingRef.current) return
    if (openDrafts.length > 0) {
      setDialog("regenerate")
      return
    }
    void runGenerate()
  }

  const runGenerate = async () => {
    if (generatingRef.current) return
    generatingRef.current = true
    setDialog(null)
    setGenerating(true)
    setProgress(null)
    setNotice(null)
    try {
      const created = await api.generateDraft(year, month, planningModel, setProgress)
      setDetail(created)
      setFocus(null)
      await refreshList()
      const plan = created.report.plan
      if (plan.status === "Complete") {
        setNotice({
          kind: "success",
          text: `Entwurf erstellt: alle ${plan.summary.requiredSlots} Schichtplätze besetzt, keine Regelverletzung. Der Dienstplan wurde nicht verändert.`,
        })
      } else if (plan.status === "Incomplete") {
        setNotice({
          kind: "warning",
          text: `Entwurf erstellt, aber unvollständig: ${plan.summary.openSlots} Schichtplätze konnten nicht besetzt werden. Die Gründe stehen im Prüfbericht.`,
        })
      } else {
        setNotice({
          kind: "error",
          text: `Die unabhängige Validierung hat ${plan.summary.errors} Fehler gefunden. Der Entwurf ist ungültig und kann nicht übernommen werden.`,
        })
      }
    } catch (error) {
      setNotice({
        kind: "error",
        text: `Generierung fehlgeschlagen: ${String(error)} – der Dienstplan wurde nicht verändert.`,
      })
    } finally {
      generatingRef.current = false
      setGenerating(false)
    }
  }

  const runFeasibility = async () => {
    setBusyAction("feasibility")
    try {
      setFeasibility(await api.checkFeasibility(year, month))
    } catch (error) {
      setNotice({ kind: "error", text: `Machbarkeitsprüfung fehlgeschlagen: ${String(error)}` })
    } finally {
      setBusyAction(null)
    }
  }

  // ---------------------------------------------------------------------
  // Aktionen am Entwurf
  // ---------------------------------------------------------------------

  const withAction = async (name: string, task: () => Promise<void>) => {
    setBusyAction(name)
    setNotice(null)
    try {
      await task()
    } catch (error) {
      setNotice({ kind: "error", text: String(error) })
    } finally {
      setBusyAction(null)
    }
  }

  const applyCurrent = (acknowledgedIncomplete: boolean) =>
    withAction("apply", async () => {
      if (!detail) return
      const result = await api.applyDraft(detail.draft.id, acknowledgedIncomplete)
      setDialog(null)
      if (result.outcome === "applied") {
        await onApplied()
        setNotice({ kind: "success", text: result.message })
      } else if (result.outcome === "baseChanged" || result.outcome === "stale") {
        setNotice({ kind: "warning", text: result.message })
      } else {
        setNotice({ kind: "error", text: result.message })
      }
      await openDraft(detail.draft.id)
      await refreshList()
    })

  const revalidateCurrent = () =>
    withAction("revalidate", async () => {
      if (!detail) return
      const updated = await api.revalidateDraft(detail.draft.id)
      setDetail(updated)
      await refreshList()
      setNotice({
        kind: updated.report.plan.status === "Invalid" ? "error" : "info",
        text:
          updated.report.plan.status === "Invalid"
            ? "Erneut geprüft: Der Entwurf kollidiert mit den aktuellen Daten und ist ungültig. Betroffene Dienste bitte entfernen oder neu generieren."
            : `Erneut geprüft gegen die aktuellen Daten: ${updated.report.plan.status}.`,
      })
    })

  const discardCurrent = () =>
    withAction("discard", async () => {
      if (!detail) return
      await api.discardDraft(detail.draft.id)
      setDialog(null)
      await openDraft(detail.draft.id)
      await refreshList()
      setNotice({ kind: "info", text: "Entwurf verworfen. Er bleibt zur Ansicht gespeichert." })
    })

  const deleteCurrent = () =>
    withAction("delete", async () => {
      if (!detail) return
      await api.deleteDraft(detail.draft.id)
      setDialog(null)
      setDetail(null)
      const list = await refreshList()
      const next = list.find((draft) => draft.status === "Entwurf") ?? list[0]
      if (next) await openDraft(next.id)
      setNotice({ kind: "info", text: "Entwurf gelöscht." })
    })

  const selectShift = async (shift: ShiftKind | null) => {
    if (!detail || !editCell) return
    setBusyAction("edit")
    setEditError("")
    try {
      const updated = await api.updateDraftAssignment(detail.draft.id, editCell.employeeId, editCell.date, shift)
      setDetail(updated)
      setEditCell(null)
      await refreshList()
    } catch (error) {
      setEditError(String(error))
    } finally {
      setBusyAction(null)
    }
  }

  const focusCell = (employeeId: string | null, date: string | null) => {
    setFocus({ employeeId, date })
    const id = employeeId && date ? `gen-cell-${employeeId}-${date}` : null
    const element = id ? document.getElementById(id) : document.querySelector(".gen-grid-card")
    element?.scrollIntoView({ behavior: "smooth", block: "center", inline: "center" })
  }

  // ---------------------------------------------------------------------
  // Ableitungen
  // ---------------------------------------------------------------------

  const plan = detail?.report.plan
  const lifecycle = detail?.draft.status
  const isOpenDraft = lifecycle === "Entwurf"
  const isStale = Boolean(detail?.draft.isStale && isOpenDraft)
  const canApply = Boolean(detail && isOpenDraft && !isStale && plan?.status !== "Invalid")
  const applyBlockReason = !detail
    ? ""
    : !isOpenDraft
      ? `Status „${lifecycle}“`
      : isStale
        ? "Entwurf ist veraltet – zuerst erneut prüfen"
        : plan?.status === "Invalid"
          ? "Entwurf ist ungültig (Invalid)"
          : ""

  const isPositional = detail?.draft.planningModel === PLANNING_MODEL_POSITIONS

  // Katalog und Berechtigungen für positionsbasierte Entwürfe laden.
  useEffect(() => {
    if (!isPositional) return
    let cancelled = false
    Promise.all([getCatalogOverview(), getPermissionMatrix()])
      .then(([catalog, matrix]) => !cancelled && setPositionContext({ catalog, matrix }))
      .catch((error) => !cancelled && setNotice({ kind: "error", text: `Positionen konnten nicht geladen werden: ${String(error)}` }))
    return () => {
      cancelled = true
    }
  }, [isPositional, detail?.draft.id])

  /** Manuelle Änderung eines positionsbasierten Entwurfs (Prüfung im Backend). */
  const applyPositionChanges = async (changes: PositionDraftChange[]) => {
    if (!detail) return
    setBusyAction("edit")
    setEditError("")
    try {
      const updated = await api.updatePositionDraft(detail.draft.id, changes)
      setDetail(updated)
      setPositionEdit(null)
      await refreshList()
    } catch (error) {
      setEditError(String(error))
    } finally {
      setBusyAction(null)
    }
  }

  const editEmployee = useMemo(
    () => (editCell && detail ? detail.employees.find((employee) => employee.id === editCell.employeeId) : undefined),
    [editCell, detail],
  )

  const busy = generating || busyAction !== null

  return (
    <main className="employee-page gen-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">AUTOMATISCHE PLANUNG</span>
          <h1>Dienstplan-Generator</h1>
          <p>
            Erstellt einen Planungsentwurf aus Mitarbeitern, Positionsfreigaben, Freiwünschen und bestehenden Diensten. Der
            produktive Dienstplan wird erst nach ausdrücklicher Übernahme verändert.
          </p>
        </div>
        <div className="employee-page-actions">
          <button className="secondary-button" onClick={onBack} disabled={generating}>
            ← Dienstplan
          </button>
        </div>
      </div>

      <section className="gen-card gen-toolbar">
        <div className="gen-month-select">
          <button className="month-button" onClick={() => changeMonth(-1)} disabled={busy} aria-label="Vorheriger Monat">
            ←
          </button>
          <select
            value={month}
            onChange={(event) => setMonth(Number(event.target.value))}
            disabled={busy}
            aria-label="Monat"
          >
            {MONTHS.map((name, index) => (
              <option key={name} value={index + 1}>
                {name}
              </option>
            ))}
          </select>
          <input
            type="number"
            min={2000}
            max={2100}
            value={year}
            onChange={(event) => {
              const value = Number(event.target.value)
              if (value >= 2000 && value <= 2100) setYear(value)
            }}
            disabled={busy}
            aria-label="Jahr"
          />
          <button className="month-button" onClick={() => changeMonth(1)} disabled={busy} aria-label="Nächster Monat">
            →
          </button>
          <strong className="gen-month-label">{monthLabel(year, month)}</strong>
        </div>

        <div className="gen-toolbar-actions">
          <label className="gen-model-select" title="Planungsmodell der nächsten Generierung">
            <span>Planungsmodell</span>
            <select value={planningModel} onChange={(event) => setPlanningModel(Number(event.target.value))} disabled={busy}>
              <option value={PLANNING_MODEL_POSITIONS}>Positionsbasiert</option>
              <option value={PLANNING_MODEL_TRANSITIONAL}>Übergang (Schichttypen)</option>
            </select>
          </label>
          <button className="secondary-button" onClick={() => void runFeasibility()} disabled={busy || planningModel === PLANNING_MODEL_POSITIONS} title={planningModel === PLANNING_MODEL_POSITIONS ? "Die Machbarkeitsprüfung gilt für das Übergangsmodell; offene Positionen zeigt der Entwurf mit Begründung." : undefined}>
            {busyAction === "feasibility" ? "Prüfe …" : "Machbarkeit prüfen"}
          </button>
          <button className="primary-button gen-generate-button" onClick={requestGenerate} disabled={busy}>
            {generating ? "Generiere …" : openDrafts.length > 0 ? "Neu generieren" : "Generieren"}
          </button>
        </div>
      </section>

      {generating && <ProgressPanel progress={progress} />}

      {notice && (
        <div className={`gen-callout ${notice.kind}`} role="status">
          <span>{notice.text}</span>
          <button type="button" className="gen-callout-close" onClick={() => setNotice(null)} aria-label="Hinweis schließen">
            ×
          </button>
        </div>
      )}

      {feasibility && <FeasibilityPanel report={feasibility} title="Machbarkeitsprüfung (aktuell)" />}

      <div className="gen-layout">
        <aside className="gen-sidebar">
          <DraftList drafts={drafts} selectedId={detail?.draft.id ?? null} onSelect={(id) => void openDraft(id)} />
        </aside>

        <div className="gen-main">
          {loading && !detail ? (
            <section className="gen-card gen-empty">
              <h2>Entwürfe werden geladen …</h2>
            </section>
          ) : !detail ? (
            <>
            <section className="gen-card gen-empty">
              <div className="empty-icon">✦</div>
              <h2>Noch kein Entwurf für {monthLabel(year, month)}</h2>
              <p>
                Mit „Generieren“ wird ein vollständiger Planungsentwurf erstellt und gespeichert. Bestehende Dienste,
                Urlaub, Krankheit und Frei-Einträge bleiben unverändert.
              </p>
              <button className="primary-button" onClick={requestGenerate} disabled={busy}>
                Generieren
              </button>
            </section>
            <ReleasePanel
              onEditSchedule={() => onEditSchedule(year, month)}
              year={year}
              month={month}
              draftId={null}
              draftOpen={false}
              busy={busy}
              onChanged={async (message) => {
                await onApplied()
                await refreshList()
                setNotice({ kind: "success", text: message })
              }}
            />
            </>
          ) : (
            <>
              <SummaryCards detail={detail} />

              {isStale && (
                <div className="gen-callout warning">
                  <span>
                    <strong>Veraltet – Ausgangsdaten geändert.</strong> Der Dienstplan wurde seit
                    {detail.draft.staleSince ? ` ${formatTimestamp(detail.draft.staleSince)}` : " der Erstellung"}{" "}
                    geändert (Dienste, Stammdaten, Berechtigungen oder Planungseinstellungen). Vor einer Übernahme muss
                    der Entwurf erneut geprüft werden.
                  </span>
                </div>
              )}

              {lifecycle === "Übernommen" && (
                <div className="gen-callout success">
                  <span>
                    Übernommen am {formatTimestamp(detail.draft.appliedAt)}.
                    {plan && plan.summary.openSlots > 0
                      ? ` ${plan.summary.openSlots} Schichtplätze waren bei der Übernahme unbesetzt.`
                      : ""}
                  </span>
                </div>
              )}

              <ReleasePanel
                onEditSchedule={() => onEditSchedule(year, month)}
                year={year}
                month={month}
                draftId={detail.draft.id}
                draftOpen={isOpenDraft}
                busy={busy}
                onChanged={async (message) => {
                  await onApplied()
                  await refreshList()
                  await openDraft(detail.draft.id)
                  setNotice({ kind: "success", text: message })
                }}
              />

              <div className="gen-actions">
                <button
                  className="primary-button"
                  onClick={() => setDialog("apply")}
                  disabled={!canApply || busy}
                  title={applyBlockReason || "Entwurf in den Dienstplan übernehmen"}
                >
                  Übernehmen
                </button>
                <button
                  className="secondary-button"
                  onClick={() => void revalidateCurrent()}
                  disabled={!isOpenDraft || busy}
                >
                  {busyAction === "revalidate" ? "Prüfe …" : "Erneut prüfen"}
                </button>
                <button className="secondary-button" onClick={() => setDialog("discard")} disabled={!isOpenDraft || busy}>
                  Verwerfen
                </button>
                <button
                  className="gen-danger-outline"
                  onClick={() => setDialog("delete")}
                  disabled={lifecycle === "Übernommen" || busy}
                  title={lifecycle === "Übernommen" ? "Übernommene Entwürfe bleiben als Nachweis erhalten" : undefined}
                >
                  Löschen
                </button>
                {applyBlockReason && <span className="gen-muted">Übernahme nicht möglich: {applyBlockReason}</span>}
              </div>

              {isPositional ? (
                positionContext ? (
                  <PositionDraftGrid
                    detail={detail}
                    context={positionContext}
                    editable={isOpenDraft && !busy}
                    focus={focus}
                    onCellClick={(employeeId, date) => {
                      setEditError("")
                      setPositionEdit({ kind: "cell", employeeId, date })
                    }}
                    onOpenSlot={(date, positionId) => {
                      setEditError("")
                      setPositionEdit({ kind: "open", date, positionId })
                    }}
                  />
                ) : (
                  <section className="gen-card gen-empty">
                    <h2>Positionen werden geladen …</h2>
                  </section>
                )
              ) : (
                <DraftGrid
                  detail={detail}
                  editable={isOpenDraft && !busy}
                  focus={focus}
                  onCellClick={(employeeId, date) => {
                    setEditError("")
                    setEditCell({ employeeId, date })
                  }}
                />
              )}

              {isPositional && detail.report.position ? (
                detail.report.quality && detail.report.distribution ? (
                  <QualityAnalysis
                    quality={detail.report.quality}
                    distribution={detail.report.distribution}
                    hoursStats={detail.report.position.employees}
                    onFocusEmployee={(id) => focusCell(id, null)}
                  />
                ) : (
                  <>
                    <PositionHoursTable
                      stats={detail.report.position.employees}
                      onFocusEmployee={(id) => focusCell(id, null)}
                    />
                    <section className="gen-card">
                      <p className="gen-muted">
                        Für diesen Entwurf liegt keine Qualitätsanalyse vor (älterer oder veralteter Entwurf). Nach „Erneut prüfen“ wird sie
                        ergänzt. Der Plan wird dadurch nicht verändert.
                      </p>
                    </section>
                  </>
                )
              ) : (
                <HoursTable stats={detail.report.plan.employees} onFocusEmployee={(id) => focusCell(id, null)} />
              )}

              <div className="gen-two-columns">
                <ConflictList
                  conflicts={detail.report.plan.conflicts}
                  unfilled={detail.report.unfilled}
                  openPositions={isPositional ? detail.report.positionUnfilled ?? [] : undefined}
                  onFillPosition={
                    isPositional && isOpenDraft && !busy && positionContext
                      ? (date, positionId) => {
                          setEditError("")
                          setPositionEdit({ kind: "open", date, positionId })
                        }
                      : undefined
                  }
                  onFocus={focusCell}
                />
                <div className="gen-stack">
                  <WishList
                    wishes={detail.report.plan.wishes}
                    employees={detail.employees}
                    onFocus={(employeeId, date) => focusCell(employeeId, date)}
                  />
                  {detail.report.feasibility && (
                    <FeasibilityPanel report={detail.report.feasibility} title="Machbarkeit bei Erstellung" />
                  )}
                </div>
              </div>
            </>
          )}
        </div>
      </div>

      {dialog === "regenerate" && (
        <ConfirmDialog
          title="Neuen Entwurf generieren?"
          confirmLabel="Neu generieren"
          onConfirm={() => void runGenerate()}
          onCancel={() => setDialog(null)}
        >
          <p>
            Für {monthLabel(year, month)} {openDrafts.length === 1 ? "existiert bereits ein offener Entwurf" : `existieren bereits ${openDrafts.length} offene Entwürfe`}.
          </p>
          <p>
            Es wird ein <strong>zusätzlicher</strong> Entwurf erstellt. Bestehende Entwürfe bleiben unverändert
            gespeichert und können weiterhin geöffnet, verworfen oder gelöscht werden. Der Dienstplan wird nicht
            verändert.
          </p>
        </ConfirmDialog>
      )}

      {dialog === "apply" && detail && (
        <ApplyDialog
          detail={detail}
          busy={busyAction === "apply"}
          onConfirm={(acknowledged) => void applyCurrent(acknowledged)}
          onCancel={() => setDialog(null)}
        />
      )}

      {dialog === "discard" && detail && (
        <ConfirmDialog
          title="Entwurf verwerfen?"
          confirmLabel="Verwerfen"
          busy={busyAction === "discard"}
          onConfirm={() => void discardCurrent()}
          onCancel={() => setDialog(null)}
        >
          <p>Der Entwurf „{detail.draft.title}“ wird als verworfen markiert und kann danach nicht mehr übernommen oder bearbeitet werden. Er bleibt zur Ansicht gespeichert.</p>
        </ConfirmDialog>
      )}

      {dialog === "delete" && detail && (
        <ConfirmDialog
          title="Entwurf löschen?"
          confirmLabel="Löschen"
          danger
          busy={busyAction === "delete"}
          onConfirm={() => void deleteCurrent()}
          onCancel={() => setDialog(null)}
        >
          <p>Der Entwurf „{detail.draft.title}“ und alle seine Entwurfsdienste werden endgültig gelöscht. Der Dienstplan bleibt unverändert.</p>
        </ConfirmDialog>
      )}

      {positionEdit && detail && positionContext && (
        <PositionCellEditor
          target={positionEdit}
          detail={detail}
          context={positionContext}
          busy={busyAction === "edit"}
          error={editError}
          onApply={(changes) => void applyPositionChanges(changes)}
          onClose={() => setPositionEdit(null)}
        />
      )}

      {editCell && editEmployee && detail && (
        <CellEditor
          employee={editEmployee}
          date={editCell.date}
          current={
            detail.assignments.find(
              (assignment) => assignment.employeeId === editCell.employeeId && assignment.date === editCell.date,
            ) ?? null
          }
          conflicts={detail.report.plan.conflicts.filter(
            (conflict) =>
              conflict.employeeId === editCell.employeeId &&
              conflict.date === editCell.date &&
              conflict.severity !== "Info",
          )}
          busy={busyAction === "edit"}
          error={editError}
          onSelect={(shift) => void selectShift(shift)}
          onClose={() => setEditCell(null)}
        />
      )}
    </main>
  )
}

export default ScheduleGenerator
