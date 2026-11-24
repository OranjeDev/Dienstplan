import { useEffect, useMemo, useState } from "react"
import "./ShiftPositionManagement.css"
import * as api from "../api/catalog"
import type {
  CatalogOverview,
  PositionInput,
  PositionOverview,
  ShiftDefinition,
  ShiftOverview,
} from "../types/catalog"
import ConfirmDialog from "./generator/ConfirmDialog"
import PositionDialog from "./catalog/PositionDialog"
import ShiftDialog from "./catalog/ShiftDialog"
import { durationLabel, timeRangeLabel } from "./catalog/time"

type Props = {
  onBack: () => void
}

type EditDialog =
  | { type: "shift"; initial: ShiftOverview | null }
  | { type: "position"; initial: PositionOverview | null; shiftId: string }

type Confirm =
  | { type: "shift-critical"; shift: ShiftDefinition }
  | { type: "shift-active"; shift: ShiftOverview; active: boolean }
  | { type: "shift-delete"; shift: ShiftOverview }
  | { type: "position-active"; position: PositionOverview; active: boolean }
  | { type: "position-delete"; position: PositionOverview }

function ShiftPositionManagement({ onBack }: Props) {
  const [overview, setOverview] = useState<CatalogOverview | null>(null)
  const [loadError, setLoadError] = useState("")
  const [notice, setNotice] = useState<{ kind: "success" | "error"; text: string } | null>(null)
  const [dialog, setDialog] = useState<EditDialog | null>(null)
  const [dialogError, setDialogError] = useState("")
  const [confirm, setConfirm] = useState<Confirm | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    api
      .getCatalogOverview()
      .then(setOverview)
      .catch((error) => setLoadError(String(error)))
  }, [])

  const positionsByShift = useMemo(() => {
    const map = new Map<string, PositionOverview[]>()
    for (const position of overview?.positions ?? []) {
      map.set(position.shiftId, [...(map.get(position.shiftId) ?? []), position])
    }
    return map
  }, [overview])

  const shifts = useMemo(
    () => [...(overview?.shifts ?? [])].sort((a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name, "de")),
    [overview],
  )

  /** Führt eine Änderung aus; das Backend liefert die neue Übersicht. */
  const run = async (task: () => Promise<CatalogOverview>, success: string, inDialog = false) => {
    setBusy(true)
    setDialogError("")
    setNotice(null)
    try {
      setOverview(await task())
      setNotice({ kind: "success", text: success })
      setDialog(null)
      setConfirm(null)
    } catch (error) {
      if (inDialog) setDialogError(String(error))
      else {
        setNotice({ kind: "error", text: String(error) })
        setConfirm(null)
      }
    } finally {
      setBusy(false)
    }
  }

  const saveShift = (shift: ShiftDefinition, critical: boolean) => {
    if (critical) {
      setConfirm({ type: "shift-critical", shift })
      return
    }
    void persistShift(shift)
  }

  const persistShift = (shift: ShiftDefinition) =>
    run(
      () => (shift.id ? api.updateShift(shift) : api.createShift(shift)),
      shift.id
        ? `Schicht „${shift.name}“ gespeichert.`
        : `Schicht „${shift.name}“ angelegt. Für Planung und Einsatzberechtigungen wird noch mindestens eine Position benötigt.`,
      dialog !== null,
    )

  const savePosition = (position: PositionInput) =>
    run(
      () => (position.id ? api.updatePosition(position) : api.createPosition(position)),
      position.id ? `Position „${position.code}“ gespeichert.` : `Position „${position.code}“ angelegt.`,
      true,
    )

  const nextShiftSort = Math.max(0, ...shifts.map((shift) => shift.sortOrder)) + 10
  const nextPositionSort = (shiftId: string) =>
    Math.max(0, ...(positionsByShift.get(shiftId) ?? []).map((position) => position.sortOrder)) + 10

  if (loadError) {
    return (
      <main className="employee-page">
        <section className="empty-schedule">
          <div className="empty-icon">!</div>
          <h2>Schichten konnten nicht geladen werden</h2>
          <p>{loadError}</p>
          <button className="secondary-button" onClick={onBack}>
            ← Dienstplan
          </button>
        </section>
      </main>
    )
  }

  return (
    <main className="employee-page cat-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">PLANUNGSGRUNDLAGEN</span>
          <h1>Schichten &amp; Positionen</h1>
          <p>
            Schichten mit Zeiten, Arbeitstagen und Farben sowie die zugehörigen Positionen mit ihrem Personalbedarf
            verwalten. Frei, Urlaub und Krank sind feste Abwesenheitsarten und werden hier nicht verwaltet.
          </p>
        </div>
        <div className="employee-page-actions">
          <button className="secondary-button" onClick={onBack}>
            ← Dienstplan
          </button>
          <button
            className="primary-button"
            onClick={() => {
              setDialogError("")
              setDialog({ type: "shift", initial: null })
            }}
            disabled={!overview}
          >
            ＋ Schicht
          </button>
        </div>
      </div>

      {notice && (
        <div className={`gen-callout ${notice.kind}`} role="status">
          <span>{notice.text}</span>
          <button type="button" className="gen-callout-close" onClick={() => setNotice(null)} aria-label="Hinweis schließen">
            ×
          </button>
        </div>
      )}

      {!overview ? (
        <section className="empty-schedule">
          <h2>Schichten werden geladen …</h2>
        </section>
      ) : shifts.length === 0 ? (
        <section className="empty-schedule">
          <h2>Noch keine Schichten</h2>
          <p>Lege zuerst eine Schicht an und ordne ihr anschließend Positionen zu.</p>
        </section>
      ) : (
        <div className="cat-list">
          {shifts.map((shift) => {
            const positions = positionsByShift.get(shift.id) ?? []
            return (
              <section key={shift.id} className={`cat-shift-card ${shift.active ? "" : "inactive"}`} style={{ borderLeftColor: shift.color }}>
                <header className="cat-shift-head">
                  <div className="cat-shift-title">
                    <span className="cat-swatch large" style={{ background: shift.color }} title={shift.color} />
                    <div>
                      <h2>
                        {shift.name}
                        {!shift.active && <span className="active-badge inactive">Inaktiv</span>}
                        {shift.nightRules && <span className="cat-badge night">Nachtregeln</span>}
                      </h2>
                      <div className="cat-shift-meta">
                        <span>{timeRangeLabel(shift.startMin, shift.endMin)}</span>
                        <span>{durationLabel(shift.startMin, shift.endMin)}</span>
                        <span>{shift.workdaysLabel}</span>
                        <span className="cat-hex">{shift.color}</span>
                        {shift.crossesMidnight && <span className="cat-badge">endet am Folgetag</span>}
                      </div>
                    </div>
                  </div>

                  <div className="cat-shift-demand" title="Summe der Bedarfe der aktiven Positionen">
                    <strong>{shift.demand}</strong>
                    <span>Bedarf je Arbeitstag</span>
                  </div>

                  <div className="row-actions cat-actions">
                    <button
                      onClick={() => {
                        setDialogError("")
                        setDialog({ type: "shift", initial: shift })
                      }}
                    >
                      Bearbeiten
                    </button>
                    <button onClick={() => setConfirm({ type: "shift-active", shift, active: !shift.active })}>
                      {shift.active ? "Deaktivieren" : "Aktivieren"}
                    </button>
                    <button className="danger" onClick={() => setConfirm({ type: "shift-delete", shift })}>
                      Löschen
                    </button>
                  </div>
                </header>

                <div className="cat-positions">
                  <div className="cat-positions-head">
                    <span>Positionen ({positions.length})</span>
                    <button
                      className="cat-add-position"
                      onClick={() => {
                        setDialogError("")
                        setDialog({ type: "position", initial: null, shiftId: shift.id })
                      }}
                    >
                      ＋ Position
                    </button>
                  </div>

                  {positions.length === 0 ? (
                    <p className="gen-muted cat-empty">Dieser Schicht sind keine Positionen zugeordnet.</p>
                  ) : (
                    <table className="gen-table cat-position-table">
                      <thead>
                        <tr>
                          <th>Kürzel</th>
                          <th>Name</th>
                          <th>Farbe</th>
                          <th>Bedarf</th>
                          <th>Status</th>
                          <th>Verwendung</th>
                          <th />
                        </tr>
                      </thead>
                      <tbody>
                        {positions.map((position) => (
                          <tr key={position.id} className={position.active ? undefined : "row-muted"}>
                            <td>
                              <span className="cat-code" style={{ background: position.effectiveColor }}>
                                {position.code}
                              </span>
                            </td>
                            <td>{position.name || "—"}</td>
                            <td>
                              <span className="cat-swatch" style={{ background: position.effectiveColor }} />
                              <span className="cat-hex">{position.effectiveColor}</span>
                              {position.inheritsColor && <small className="gen-muted"> (Schichtfarbe)</small>}
                            </td>
                            <td>{position.demand}</td>
                            <td>
                              <span className={`active-badge ${position.active ? "active" : "inactive"}`}>
                                {position.active ? "Aktiv" : "Inaktiv"}
                              </span>
                              {position.active && !position.plannable && (
                                <small className="gen-muted"> Schicht inaktiv</small>
                              )}
                            </td>
                            <td className="gen-muted">
                              {position.dependencies.shifts} Dienste · {position.dependencies.draftAssignments} Entwurf ·{" "}
                              {position.dependencies.permissions} Berecht.
                            </td>
                            <td>
                              <div className="row-actions">
                                <button
                                  onClick={() => {
                                    setDialogError("")
                                    setDialog({ type: "position", initial: position, shiftId: position.shiftId })
                                  }}
                                >
                                  Bearbeiten
                                </button>
                                <button
                                  onClick={() => setConfirm({ type: "position-active", position, active: !position.active })}
                                >
                                  {position.active ? "Deaktivieren" : "Aktivieren"}
                                </button>
                                <button className="danger" onClick={() => setConfirm({ type: "position-delete", position })}>
                                  Löschen
                                </button>
                              </div>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </section>
            )
          })}
        </div>
      )}

      {dialog?.type === "shift" && (
        <ShiftDialog
          initial={dialog.initial}
          nextSortOrder={nextShiftSort}
          busy={busy}
          error={dialogError}
          onSave={saveShift}
          onCancel={() => setDialog(null)}
        />
      )}

      {dialog?.type === "position" && overview && (
        <PositionDialog
          initial={dialog.initial}
          shifts={shifts}
          defaultShiftId={dialog.shiftId}
          nextSortOrder={nextPositionSort(dialog.shiftId)}
          existingCodes={overview.positions.map((position) => position.code)}
          busy={busy}
          error={dialogError}
          onSave={(position) => void savePosition(position)}
          onCancel={() => setDialog(null)}
        />
      )}

      {confirm && renderConfirm(confirm)}
    </main>
  )

  function renderConfirm(current: Confirm) {
    const close = () => setConfirm(null)
    switch (current.type) {
      case "shift-critical":
        return (
          <ConfirmDialog
            title={`Schicht „${current.shift.name}“ ändern?`}
            eyebrow="KRITISCHE ÄNDERUNG"
            confirmLabel="Ändern"
            busy={busy}
            onConfirm={() => void persistShift(current.shift)}
            onCancel={close}
          >
            <p>
              Zeiten, Arbeitstage oder Nachtregeln ändern sich. Alle offenen Entwürfe werden dadurch veraltet und
              müssen erneut geprüft werden. Bereits eingetragene Dienste behalten ihre gespeicherten Zeiten.
            </p>
            {dialogError && <div className="gen-callout error"><span>{dialogError}</span></div>}
          </ConfirmDialog>
        )
      case "shift-active":
        return (
          <ConfirmDialog
            title={`Schicht „${current.shift.name}“ ${current.active ? "aktivieren" : "deaktivieren"}?`}
            confirmLabel={current.active ? "Aktivieren" : "Deaktivieren"}
            busy={busy}
            onConfirm={() =>
              void run(
                () => api.setShiftActive(current.shift.id, current.active),
                `Schicht „${current.shift.name}“ ${current.active ? "aktiviert" : "deaktiviert"}.`,
              )
            }
            onCancel={close}
          >
            <p>
              {current.active
                ? "Die Schicht und ihre aktiven Positionen werden wieder geplant."
                : "Die Schicht und ihre Positionen werden nicht mehr geplant. Bestehende Dienste, Positionen und Berechtigungen bleiben erhalten."}{" "}
              Offene Entwürfe werden veraltet.
            </p>
          </ConfirmDialog>
        )
      case "shift-delete":
        return current.shift.positionCount > 0 ? (
          <ConfirmDialog
            title={`Schicht „${current.shift.name}“ kann nicht gelöscht werden`}
            confirmLabel={current.shift.active ? "Stattdessen deaktivieren" : "Schließen"}
            busy={busy}
            onConfirm={() =>
              current.shift.active
                ? void run(() => api.setShiftActive(current.shift.id, false), `Schicht „${current.shift.name}“ deaktiviert.`)
                : close()
            }
            onCancel={close}
          >
            <p>
              Der Schicht sind noch {current.shift.positionCount} Position(en) zugeordnet. Eine Schicht kann nur gelöscht
              werden, wenn keine Positionen mehr zugeordnet sind.
              {current.shift.active ? " Du kannst sie stattdessen deaktivieren." : " Sie ist bereits deaktiviert."}
            </p>
          </ConfirmDialog>
        ) : (
          <ConfirmDialog
            title={`Schicht „${current.shift.name}“ löschen?`}
            confirmLabel="Löschen"
            danger
            busy={busy}
            onConfirm={() => void run(() => api.deleteShift(current.shift.id), `Schicht „${current.shift.name}“ gelöscht.`)}
            onCancel={close}
          >
            <p>Die Schicht wird endgültig gelöscht. Ihr sind keine Positionen zugeordnet.</p>
          </ConfirmDialog>
        )
      case "position-active":
        return (
          <ConfirmDialog
            title={`Position „${current.position.code}“ ${current.active ? "aktivieren" : "deaktivieren"}?`}
            confirmLabel={current.active ? "Aktivieren" : "Deaktivieren"}
            busy={busy}
            onConfirm={() =>
              void run(
                () => api.setPositionActive(current.position.id, current.active),
                `Position „${current.position.code}“ ${current.active ? "aktiviert" : "deaktiviert"}.`,
              )
            }
            onCancel={close}
          >
            <p>
              {current.active
                ? "Die Position wird wieder geplant und kann neu zugewiesen werden."
                : "Die Position wird nicht mehr geplant und kann nicht neu zugewiesen werden. Bestehende Dienste und gespeicherte Berechtigungen bleiben erhalten."}{" "}
              Offene Entwürfe werden veraltet.
            </p>
          </ConfirmDialog>
        )
      case "position-delete": {
        const deps = current.position.dependencies
        const blocked = deps.shifts > 0 || deps.draftAssignments > 0
        return blocked ? (
          <ConfirmDialog
            title={`Position „${current.position.code}“ kann nicht gelöscht werden`}
            confirmLabel={current.position.active ? "Stattdessen deaktivieren" : "Schließen"}
            busy={busy}
            onConfirm={() =>
              current.position.active
                ? void run(
                    () => api.setPositionActive(current.position.id, false),
                    `Position „${current.position.code}“ deaktiviert.`,
                  )
                : close()
            }
            onCancel={close}
          >
            <p>
              Die Position wird in {deps.shifts} Dienst(en) und {deps.draftAssignments} Entwurfsdienst(en) verwendet.
              {current.position.active ? " Du kannst sie stattdessen deaktivieren." : " Sie ist bereits deaktiviert."}
            </p>
          </ConfirmDialog>
        ) : (
          <ConfirmDialog
            title={`Position „${current.position.code}“ löschen?`}
            confirmLabel="Löschen"
            danger
            busy={busy}
            onConfirm={() =>
              void run(() => api.deletePosition(current.position.id), `Position „${current.position.code}“ gelöscht.`)
            }
            onCancel={close}
          >
            <p>
              Die Position wird endgültig gelöscht.
              {deps.permissions > 0 ? ` ${deps.permissions} gespeicherte Einsatzberechtigung(en) werden mit entfernt.` : ""}
            </p>
          </ConfirmDialog>
        )
      }
    }
  }
}

export default ShiftPositionManagement
