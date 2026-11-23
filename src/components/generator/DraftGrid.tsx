import { useMemo } from "react"
import { SHIFT_COLORS, WORK_SHIFTS } from "../../constants/shifts"
import type { Assignment, DraftDetail, FixedCell, Severity } from "../../types/planning"
import { daysOfMonth, formatDay, initials } from "./format"

export type CellFocus = { employeeId: string | null; date: string | null }

type Props = {
  detail: DraftDetail
  editable: boolean
  focus: CellFocus | null
  onCellClick: (employeeId: string, date: string) => void
}

const SEVERITY_RANK: Record<Severity, number> = { Error: 3, Warning: 2, Info: 1 }

function DraftGrid({ detail, editable, focus, onCellClick }: Props) {
  const { draft } = detail
  const days = useMemo(() => daysOfMonth(draft.year, draft.month), [draft.year, draft.month])

  const fixedMap = useMemo(() => {
    const map = new Map<string, FixedCell>()
    for (const cell of detail.fixed) map.set(`${cell.employeeId}|${cell.date}`, cell)
    return map
  }, [detail.fixed])

  const assignmentMap = useMemo(() => {
    const map = new Map<string, Assignment>()
    for (const assignment of detail.assignments) map.set(`${assignment.employeeId}|${assignment.date}`, assignment)
    return map
  }, [detail.assignments])

  const conflictMap = useMemo(() => {
    const map = new Map<string, Severity>()
    for (const conflict of detail.report.plan.conflicts) {
      if (!conflict.employeeId || !conflict.date || conflict.severity === "Info") continue
      const key = `${conflict.employeeId}|${conflict.date}`
      const current = map.get(key)
      if (!current || SEVERITY_RANK[conflict.severity] > SEVERITY_RANK[current]) {
        map.set(key, conflict.severity)
      }
    }
    return map
  }, [detail.report.plan.conflicts])

  // Wunschfrei-Markierung (🌴): rein visuell, unabhängig von der Erfüllung.
  const wishMap = useMemo(() => {
    const fulfilled = new Map(detail.report.plan.wishes.map((outcome) => [outcome.wishId, outcome.fulfilled]))
    const map = new Map<string, { priority: string; fulfilled: boolean | undefined }>()
    for (const wish of detail.wishes) {
      map.set(`${wish.employeeId}|${wish.date}`, { priority: wish.priority, fulfilled: fulfilled.get(wish.id) })
    }
    return map
  }, [detail.wishes, detail.report.plan.wishes])

  const coverageMap = useMemo(
    () => new Map(detail.report.plan.coverage.map((day) => [day.date, day])),
    [detail.report.plan.coverage],
  )

  const rows = detail.employees.filter(
    (employee) =>
      employee.active ||
      detail.fixed.some((cell) => cell.employeeId === employee.id) ||
      detail.assignments.some((assignment) => assignment.employeeId === employee.id),
  )

  const columns = `170px repeat(${days.length}, minmax(34px, 1fr))`

  return (
    <section className="gen-card gen-grid-card">
      <div className="gen-card-head">
        <h2>Entwurf</h2>
        <div className="gen-grid-legend">
          <span><span className="lg-wish">🌴</span> Wunschfrei (nur Markierung, kein Dienst)</span>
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
                  ) : !employee.plannable ? (
                    <small>0 Wochenstunden</small>
                  ) : null}
                </span>
              </div>

              {days.map((day) => {
                const key = `${employee.id}|${day.iso}`
                const fixed = fixedMap.get(key)
                const assignment = assignmentMap.get(key)
                const severity = conflictMap.get(key)
                const wish = wishMap.get(key)
                const wishText = wish
                  ? ` · 🌴 Wunschfrei (${wish.priority})${
                      wish.fulfilled === undefined ? "" : wish.fulfilled ? " – erfüllt" : " – nicht erfüllt"
                    }`
                  : ""
                const focused =
                  focus &&
                  (focus.employeeId === null || focus.employeeId === employee.id) &&
                  (focus.date === null || focus.date === day.iso) &&
                  (focus.employeeId !== null || focus.date !== null)
                const clickable = editable && !fixed && !employee.excluded
                const label = fixed?.label ?? assignment?.shift ?? ""
                const background = label ? SHIFT_COLORS[label] ?? "#e7e4de" : undefined

                const classes = [
                  "gen-cell",
                  day.weekend ? "weekend" : "",
                  fixed ? "fixed" : "",
                  assignment?.source === "manuell" ? "manual" : "",
                  severity === "Error" ? "has-error" : severity === "Warning" ? "has-warning" : "",
                  focused ? "focused" : "",
                  clickable ? "clickable" : "",
                ]
                  .filter(Boolean)
                  .join(" ")

                const title =
                  (fixed
                    ? `${employee.name}, ${formatDay(day.iso)}: ${fixed.label} (fixiert${fixed.autoFromWish ? ", aus Freiwunsch" : ""})`
                    : assignment
                      ? `${employee.name}, ${formatDay(day.iso)}: ${assignment.shift} (${assignment.source})`
                      : `${employee.name}, ${formatDay(day.iso)}: kein Dienst`) + wishText

                return (
                  <button
                    key={day.iso}
                    id={`gen-cell-${employee.id}-${day.iso}`}
                    type="button"
                    className={classes}
                    style={{ background }}
                    title={title}
                    aria-label={title}
                    disabled={!clickable}
                    onClick={() => onCellClick(employee.id, day.iso)}
                  >
                    {label ? shortLabel(label) : "·"}
                    {wish && (
                      <span
                        className={`gen-cell-wish ${wish.fulfilled === false ? "violated" : ""}`}
                        aria-hidden="true"
                      >
                        🌴
                      </span>
                    )}
                    {fixed && <span className="gen-cell-lock">🔒</span>}
                    {assignment?.source === "manuell" && <span className="gen-cell-manual">M</span>}
                  </button>
                )
              })}
            </div>
          ))}

          {WORK_SHIFTS.map((shift, index) => (
            <div key={shift} className="gen-grid-row gen-coverage-row" style={{ gridTemplateColumns: columns }}>
              <div className="gen-grid-name">
                <span className="gen-coverage-dot" style={{ background: SHIFT_COLORS[shift] }} />
                Besetzung {shift}
              </div>
              {days.map((day) => {
                const coverage = coverageMap.get(day.iso)
                const assigned = coverage?.assigned[index] ?? 0
                const required = coverage?.required[index] ?? 0
                const missing = required - assigned
                const focused = focus?.employeeId === null && focus?.date === day.iso
                return (
                  <div
                    key={day.iso}
                    className={`gen-coverage-cell ${missing > 0 ? "missing" : missing < 0 ? "over" : "ok"} ${focused ? "focused" : ""}`}
                    title={`${formatDay(day.iso)} ${shift}: ${assigned} von ${required} besetzt`}
                  >
                    {missing > 0 ? `−${missing}` : `${assigned}`}
                  </div>
                )
              })}
            </div>
          ))}
        </div>
      </div>
    </section>
  )
}

function shortLabel(label: string) {
  switch (label) {
    case "Früh":
      return "F"
    case "Tag":
      return "T"
    case "Spät":
      return "S"
    case "Nacht":
      return "N"
    case "Frei":
      return "Frei"
    case "Urlaub":
      return "U"
    case "Krank":
      return "K"
    default:
      return label.slice(0, 3)
  }
}

export default DraftGrid
