import { useMemo } from "react"
import type { DraftDetail, FixedCell, PositionAssignment, Severity } from "../../types/planning"
import type { CellFocus } from "./DraftGrid"
import { daysOfMonth, formatDay, initials } from "./format"
import { positionById, shiftById, shiftTimeLabel, type PositionContext } from "./positionHelpers"

type Props = {
  detail: DraftDetail
  context: PositionContext
  editable: boolean
  focus: CellFocus | null
  onCellClick: (employeeId: string, date: string) => void
  onOpenSlot: (date: string, positionId: string) => void
}

const SEVERITY_RANK: Record<Severity, number> = { Error: 3, Warning: 2, Info: 1 }

/** Abwesenheiten bleiben feste Eintragungsarten mit eigener Darstellung. */
const ABSENCE_COLORS: Record<string, string> = { Frei: "#e7e4de", Urlaub: "#a9cda4", Krank: "#e4a4a0" }

/** Entwurfsraster für positionsbasierte Entwürfe (Planungsmodell 2). */
function PositionDraftGrid({ detail, context, editable, focus, onCellClick, onOpenSlot }: Props) {
  const { draft } = detail
  const days = useMemo(() => daysOfMonth(draft.year, draft.month), [draft.year, draft.month])
  const assignments = detail.positionAssignments ?? []

  const fixedMap = useMemo(() => {
    const map = new Map<string, FixedCell>()
    for (const cell of detail.fixed) map.set(`${cell.employeeId}|${cell.date}`, cell)
    return map
  }, [detail.fixed])

  const assignmentMap = useMemo(() => {
    const map = new Map<string, PositionAssignment>()
    for (const assignment of assignments) map.set(`${assignment.employeeId}|${assignment.date}`, assignment)
    return map
  }, [assignments])

  const conflictMap = useMemo(() => {
    const map = new Map<string, Severity>()
    for (const conflict of detail.report.plan.conflicts) {
      if (!conflict.employeeId || !conflict.date || conflict.severity === "Info") continue
      const key = `${conflict.employeeId}|${conflict.date}`
      const current = map.get(key)
      if (!current || SEVERITY_RANK[conflict.severity] > SEVERITY_RANK[current]) map.set(key, conflict.severity)
    }
    return map
  }, [detail.report.plan.conflicts])

  const wishMap = useMemo(() => {
    const fulfilled = new Map(detail.report.plan.wishes.map((outcome) => [outcome.wishId, outcome.fulfilled]))
    const map = new Map<string, { priority: string; fulfilled: boolean | undefined }>()
    for (const wish of detail.wishes) {
      map.set(`${wish.employeeId}|${wish.date}`, { priority: wish.priority, fulfilled: fulfilled.get(wish.id) })
    }
    return map
  }, [detail.wishes, detail.report.plan.wishes])

  const coverageMap = useMemo(() => {
    const map = new Map<string, { required: number; assigned: number }>()
    for (const item of detail.report.position?.coverage ?? []) {
      map.set(`${item.positionId}|${item.date}`, { required: item.required, assigned: item.assigned })
    }
    return map
  }, [detail.report.position])

  const rows = detail.employees.filter(
    (employee) =>
      employee.active ||
      detail.fixed.some((cell) => cell.employeeId === employee.id) ||
      assignments.some((assignment) => assignment.employeeId === employee.id),
  )
  const coveragePositions = context.catalog.positions.filter(
    (position) => position.plannable || (detail.report.position?.coverage ?? []).some((item) => item.positionId === position.id),
  )
  const columns = `170px repeat(${days.length}, minmax(38px, 1fr))`

  return (
    <section className="gen-card gen-grid-card">
      <div className="gen-card-head">
        <h2>Positionsentwurf</h2>
        <div className="gen-grid-legend">
          <span><span className="lg-wish">🌴</span> Wunschfrei (nur Markierung)</span>
          <span><i className="lg-fixed" /> fixiert (unverändert)</span>
          <span><i className="lg-manual" /> manuell geändert</span>
          <span><i className="lg-error" /> Fehler</span>
          <span><i className="lg-warning" /> Warnung</span>
        </div>
      </div>

      <div className="gen-grid-scroll">
        <div className="gen-grid">
          <div className="gen-grid-row gen-grid-header" style={{ gridTemplateColumns: columns }}>
            <div className="gen-grid-name">Mitarbeiter</div>
            {days.map((day) => (
              <div key={day.iso} className={`gen-grid-day ${day.weekend ? "weekend" : ""}`}>
                <span>{day.weekday}</span>
                <strong>{day.day}</strong>
              </div>
            ))}
          </div>

          {rows.map((employee) => (
            <div
              key={employee.id}
              className={`gen-grid-row ${employee.excluded ? "excluded" : ""} ${!employee.plannable ? "not-plannable" : ""}`}
              style={{ gridTemplateColumns: columns }}
            >
              <div className="gen-grid-name" title={employee.exclusionNote || undefined}>
                <span className="employee-avatar">{initials(employee.name)}</span>
                <span className="gen-grid-name-text">
                  <strong>{employee.name}</strong>
                  {employee.excluded ? (
                    <small className="gen-excluded-badge">Nicht auto-geplant</small>
                  ) : !employee.active ? (
                    <small>inaktiv</small>
                  ) : null}
                </span>
              </div>

              {days.map((day) => {
                const key = `${employee.id}|${day.iso}`
                const fixed = fixedMap.get(key)
                const assignment = assignmentMap.get(key)
                const position = assignment ? positionById(context, assignment.positionId) : undefined
                const shift = position ? shiftById(context, position.shiftId) : undefined
                const severity = conflictMap.get(key)
                const wish = wishMap.get(key)
                const focused =
                  focus &&
                  (focus.employeeId === null || focus.employeeId === employee.id) &&
                  (focus.date === null || focus.date === day.iso) &&
                  (focus.employeeId !== null || focus.date !== null)
                const clickable = editable && !fixed && !employee.excluded
                const fixedPosition = fixed ? context.catalog.positions.find((item) => item.code === fixed.label) : undefined
                const label = fixed?.label ?? (assignment ? position?.code ?? "?" : "")
                const background = fixed
                  ? ABSENCE_COLORS[fixed.label] ?? fixedPosition?.effectiveColor ?? "#e7e4de"
                  : position?.effectiveColor

                const classes = [
                  "gen-cell",
                  "gen-cell-stack",
                  day.weekend ? "weekend" : "",
                  fixed ? "fixed" : "",
                  assignment?.source === "manuell" ? "manual" : "",
                  severity === "Error" ? "has-error" : severity === "Warning" ? "has-warning" : "",
                  focused ? "focused" : "",
                  clickable ? "clickable" : "",
                ]
                  .filter(Boolean)
                  .join(" ")

                const title = [
                  `Mitarbeiter: ${employee.name}`,
                  `Tag: ${formatDay(day.iso)}`,
                  fixed
                    ? `Eintrag: ${fixed.label} (fixiert${fixed.autoFromWish ? ", aus Freiwunsch" : ""})`
                    : assignment
                      ? `Position: ${position?.code ?? assignment.positionId}${position?.name && position.name !== position.code ? ` (${position.name})` : ""} · Schicht: ${shift?.name ?? "?"} · Dienstzeit: ${shiftTimeLabel(shift)} · ${assignment.source}`
                      : "kein Dienst",
                  wish ? `🌴 Wunschfrei (${wish.priority})${wish.fulfilled === false ? " – nicht erfüllt" : wish.fulfilled ? " – erfüllt" : ""}` : "",
                ]
                  .filter(Boolean)
                  .join("\n")

                return (
                  <button
                    key={day.iso}
                    id={`gen-cell-${employee.id}-${day.iso}`}
                    type="button"
                    className={classes}
                    style={{ background }}
                    title={title}
                    aria-label={title.replace(/\n/g, ", ")}
                    disabled={!clickable}
                    onClick={() => onCellClick(employee.id, day.iso)}
                  >
                    {wish && (
                      <span className={`gen-cell-wish-top ${wish.fulfilled === false ? "violated" : ""}`} aria-hidden="true">
                        🌴
                      </span>
                    )}
                    <span className="gen-cell-label">{label || "·"}</span>
                    {fixed && <span className="gen-cell-lock">🔒</span>}
                    {assignment?.source === "manuell" && <span className="gen-cell-manual">M</span>}
                  </button>
                )
              })}
            </div>
          ))}

          {coveragePositions.map((position) => (
            <div key={position.id} className="gen-grid-row gen-coverage-row" style={{ gridTemplateColumns: columns }}>
              <div className="gen-grid-name" title={`${position.code} · ${shiftById(context, position.shiftId)?.name ?? ""}`}>
                <span className="gen-coverage-dot" style={{ background: position.effectiveColor }} />
                {position.code}
              </div>
              {days.map((day) => {
                const coverage = coverageMap.get(`${position.id}|${day.iso}`) ?? { required: 0, assigned: 0 }
                const missing = coverage.required - coverage.assigned
                const focused = focus?.employeeId === null && focus?.date === day.iso
                const openSlot = editable && missing > 0
                return (
                  <button
                    key={day.iso}
                    type="button"
                    className={`gen-coverage-cell ${missing > 0 ? "missing" : missing < 0 ? "over" : "ok"} ${focused ? "focused" : ""} ${openSlot ? "clickable" : ""}`}
                    title={`${formatDay(day.iso)} ${position.code}: ${coverage.assigned} von ${coverage.required} besetzt${openSlot ? " – klicken zum Besetzen" : ""}`}
                    disabled={!openSlot}
                    onClick={() => onOpenSlot(day.iso, position.id)}
                  >
                    {coverage.required === 0 && coverage.assigned === 0 ? "" : `${coverage.assigned}/${coverage.required}`}
                  </button>
                )
              })}
            </div>
          ))}
        </div>
      </div>
    </section>
  )
}

export default PositionDraftGrid
