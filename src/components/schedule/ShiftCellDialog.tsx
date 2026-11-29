import type { CatalogOverview, PermissionMatrix, PositionOverview, ShiftOverview } from "../../types/catalog"
import { ABSENCE_TYPES } from "../../types/catalog"
import type { FreeRequest } from "../FreeRequests"
import type { ViewCell } from "../../types/schedule"
import { isPermitted, shiftRunsOn, shiftTimeLabel } from "../generator/positionHelpers"
import { CELL_KIND_LABEL, cellTimeLabel, formatLongDate, readableTextColor } from "./scheduleHelpers"
import SicknessRange from "./SicknessRange"

type Props = {
  employeeName: string
  employeeId: string
  /** Inaktive Mitarbeiter können keine Position übernehmen. */
  employeeActive: boolean
  date: string
  bankHoliday?: string | null
  cell: ViewCell | undefined
  wish: FreeRequest | undefined
  catalog: CatalogOverview | null
  matrix: PermissionMatrix | null
  busy: boolean
  error: string
  onSelectPosition: (positionId: string) => void
  onSelectAbsence: (type: (typeof ABSENCE_TYPES)[number]) => void
  onRemove: () => void
  onClose: () => void
  onBusyChange: (busy: boolean) => void
  onSicknessSaved: () => Promise<void>
}

const ABSENCE_KIND: Record<(typeof ABSENCE_TYPES)[number], ViewCell["kind"]> = {
  Frei: "free",
  Urlaub: "vacation",
  Krank: "sick",
}

/** Aktive Schichten mit ihren Positionen (Katalogreihenfolge). */
function positionGroups(catalog: CatalogOverview) {
  const groups: { shift: ShiftOverview; positions: PositionOverview[] }[] = []
  for (const shift of catalog.shifts) {
    if (!shift.active) continue
    const positions = catalog.positions.filter((position) => position.shiftId === shift.id)
    if (positions.length > 0) groups.push({ shift, positions })
  }
  return groups
}

/**
 * Manuelle Bearbeitung einer Planzelle: Position (gruppiert nach Schicht),
 * Frei/Urlaub/Krank oder Entfernen. Kürzel und historische Zeiten setzt das
 * Backend beim Speichern aus dem Katalog.
 */
function ShiftCellDialog({
  employeeName,
  employeeId,
  employeeActive,
  date,
  bankHoliday,
  cell,
  wish,
  catalog,
  matrix,
  busy,
  error,
  onSelectPosition,
  onSelectAbsence,
  onRemove,
  onClose,
  onBusyChange,
  onSicknessSaved,
}: Props) {
  const conflict = Boolean(wish && wish.priority !== "Normal" && cell && cell.kind !== "free")
  const current = cell
    ? cell.kind === "position"
      ? `Position ${cell.label}${cell.shiftName ? ` · ${cell.shiftName}` : ""} · ${cellTimeLabel(cell)}`
      : cell.kind === "legacy"
        ? `Altdienst „${cell.label}“ ohne Position · ${cellTimeLabel(cell)}`
        : cell.kind === "other"
          ? `${CELL_KIND_LABEL.other} „${cell.label}“`
          : CELL_KIND_LABEL[cell.kind]
    : "kein Dienst"

  return (
    <div
      className="sched-modal-backdrop"
      role="presentation"
      onMouseDown={(event) => event.currentTarget === event.target && !busy && onClose()}
    >
      <section className="sched-modal" role="dialog" aria-modal="true" aria-labelledby="sched-dialog-title">
        <div className="sched-modal-head">
          <div>
            <div className="sched-eyebrow">DIENSTPLAN</div>
            <h2 id="sched-dialog-title">{employeeName}</h2>
          </div>
          <button className="sched-modal-close" type="button" onClick={onClose} disabled={busy} aria-label="Schließen">
            ×
          </button>
        </div>

        <dl className="sched-facts">
          <dt>Tag</dt>
          <dd>
            {formatLongDate(date)}
            {bankHoliday && ` · Bank-/Versicherungsfeiertag: ${bankHoliday} (Besetzung wie Sonntag)`}
          </dd>
          <dt>Aktuell</dt>
          <dd>{current}</dd>
        </dl>

        {wish && (
          <div className={`sched-wish-box ${conflict ? "conflict" : ""}`}>
            <strong>🌴 Wunschfrei · {wish.priority}</strong>
            {wish.note && <div>{wish.note}</div>}
            {conflict && <div className="sched-wish-conflict">⚠ Konflikt: An diesem Tag ist „{cell?.label}“ eingetragen.</div>}
          </div>
        )}

        <div className="sched-field-title">Position</div>
        <p className="sched-hint">
          {employeeActive
            ? "Auswählbar sind nur Positionen, für die eine Einsatzberechtigung besteht und die an diesem Tag stattfinden. Gesperrte Positionen nennen den Grund."
            : `${employeeName} ist inaktiv und kann keine Position übernehmen.`}
        </p>
        {!catalog || !matrix ? (
          <p className="sched-muted">Katalog und Berechtigungen werden geladen …</p>
        ) : (
          positionGroups(catalog).map(({ shift, positions }) => {
            const runs = shiftRunsOn(shift, date, Boolean(bankHoliday))
            return (
              <div key={shift.id} className="sched-pos-group">
                <div className="sched-pos-group-head">
                  <span className="sched-dot" style={{ background: shift.color }} />
                  {shift.name} · {shiftTimeLabel(shift)}
                  {!runs && <small className="sched-muted"> · an diesem Tag nicht vorgesehen</small>}
                </div>
                <div className="sched-pos-options">
                  {positions.map((position) => {
                    const permitted = isPermitted({ catalog, matrix }, employeeId, position.id)
                    const isCurrent = cell?.kind === "position" && cell.positionId === position.id
                    // Dieselben Regeln wie im Backend (check_manual_assignment).
                    const lockReason = !employeeActive
                      ? "Mitarbeiter inaktiv"
                      : !position.active
                        ? "Position inaktiv"
                        : !runs
                          ? "kein Arbeitstag"
                          : !permitted
                            ? "keine Berechtigung"
                            : ""
                    return (
                      <button
                        key={position.id}
                        type="button"
                        className={`sched-pos-option ${isCurrent ? "active" : ""} ${lockReason ? "locked" : ""}`}
                        style={{ background: position.effectiveColor, color: readableTextColor(position.effectiveColor) }}
                        disabled={busy || isCurrent || Boolean(lockReason)}
                        aria-disabled={Boolean(lockReason) || isCurrent}
                        title={
                          lockReason
                            ? `${position.code} gesperrt: ${lockReason}`
                            : `Position ${position.code} · ${shift.name} · ${shiftTimeLabel(shift)}`
                        }
                        onClick={() => onSelectPosition(position.id)}
                      >
                        <strong>
                          {lockReason && !isCurrent && <span aria-hidden="true">🔒 </span>}
                          {position.code}
                        </strong>
                        <small>
                          {lockReason
                            ? `gesperrt: ${lockReason}`
                            : position.name && position.name !== position.code
                              ? position.name
                              : shift.name}
                        </small>
                      </button>
                    )
                  })}
                </div>
              </div>
            )
          })
        )}

        <div className="sched-field-title">Abwesenheit</div>
        <div className="sched-pos-options">
          {ABSENCE_TYPES.map((type) => {
            const isCurrent = cell?.kind === ABSENCE_KIND[type]
            return (
              <button
                key={type}
                type="button"
                className={`sched-absence-option sched-cell-${ABSENCE_KIND[type]} ${isCurrent ? "active" : ""}`}
                disabled={busy || isCurrent}
                onClick={() => onSelectAbsence(type)}
              >
                {type}
              </button>
            )
          })}
        </div>

        <SicknessRange
          employeeId={employeeId}
          employeeName={employeeName}
          date={date}
          busy={busy}
          onBusyChange={onBusyChange}
          onSaved={onSicknessSaved}
        />

        {error && <div className="sched-error">{error}</div>}

        <div className="sched-modal-actions">
          {cell && (
            <button className="sched-danger-button" type="button" disabled={busy} onClick={onRemove}>
              Eintrag entfernen
            </button>
          )}
          <button className="secondary-button" type="button" disabled={busy} onClick={onClose}>
            Abbrechen
          </button>
        </div>
      </section>
    </div>
  )
}

export default ShiftCellDialog
