import { memo, useMemo, useState } from "react"
import type { DayTotal, MonthView, ViewCell, ViewDay, ViewWish } from "../../types/schedule"
import {
  CELL_KIND_LABEL,
  cellKey,
  cellShortLabel,
  cellTimeLabel,
  formatShortDate,
  indexMonthView,
  readableTextColor,
} from "./scheduleHelpers"

export type MatrixEmployee = {
  id: string
  name: string
  initials: string
  inactive: boolean
}

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
  onCellClick: (employeeId: string, date: string) => void
}

type CellProps = {
  employeeId: string
  employeeName: string
  day: ViewDay
  cell: ViewCell | undefined
  wish: ViewWish | undefined
  planned: boolean
  onCellClick: (employeeId: string, date: string) => void
}

/** Eine Planzelle; memoisiert, damit Änderungen nur betroffene Zellen neu zeichnen. */
const ScheduleCell = memo(function ScheduleCell({ employeeId, employeeName, day, cell, wish, planned, onCellClick }: CellProps) {
  const conflict = Boolean(wish && wish.priority !== "Normal" && cell && cell.kind !== "free")
  const style: React.CSSProperties | undefined =
    cell?.kind === "position" && cell.color ? { background: cell.color, color: readableTextColor(cell.color) } : undefined

  const description = cell
    ? cell.kind === "position"
      ? `Position ${cell.label}${cell.shiftName ? ` · ${cell.shiftName}` : ""} · ${cellTimeLabel(cell)}`
      : cell.kind === "legacy"
        ? `Altdienst „${cell.label}“ ohne Position – zählt nicht zur Besetzung · ${cellTimeLabel(cell)}`
        : CELL_KIND_LABEL[cell.kind] + (cell.kind === "other" ? ` „${cell.label}“` : "")
    : planned
      ? "Urlaub vorgemerkt (noch nicht genehmigt, ohne Wirkung auf die Planung)"
      : "kein Dienst"
  const holidayText = day.holiday
    ? ` · Feiertag: ${day.holiday}`
    : day.bankHoliday
      ? ` · Bank-/Versicherungsfeiertag: ${day.bankHoliday}`
      : ""
  const wishText = wish ? ` · Wunschfrei (${wish.priority})` : ""
  const conflictText = conflict ? " · KONFLIKT mit Wunschfrei" : ""

  return (
    <td className={`sched-td sched-day-${day.kind}${day.holiday ? " sched-day-holiday" : ""}${day.bankHoliday ? " sched-day-bank" : ""}`}>
      <button
        type="button"
        className={[
          "sched-cell",
          cell ? `sched-cell-${cell.kind}` : "sched-cell-empty",
          cell?.kind === "position" && !cell.color ? "sched-cell-neutral" : "",
          conflict ? "sched-cell-conflict" : "",
          !cell && planned ? "sched-cell-planned" : "",
        ].join(" ")}
        style={style}
        onClick={() => onCellClick(employeeId, day.date)}
        title={`${employeeName}, ${formatShortDate(day.date)}: ${description}${holidayText}${wishText}${conflictText}`}
        aria-label={`${employeeName}, ${day.day}.: ${description}${holidayText}${wishText}${conflictText}`}
      >
        {wish && (
          <span className={`sched-palm sched-palm-${wish.priority.toLowerCase()}`} aria-hidden="true">
            🌴
          </span>
        )}
        <span className="sched-cell-label">{cell ? cellShortLabel(cell) : planned ? "vorm." : ""}</span>
      </button>
    </td>
  )
})

function totalClass(total: DayTotal | undefined) {
  if (!total || (total.required === 0 && total.over === 0)) return "none"
  if (total.open > 0) return "missing"
  if (total.over > 0) return "over"
  return "ok"
}

function MonthMatrix({ view, employees, onCellClick }: Props) {
  const [showPositions, setShowPositions] = useState(false)
  const index = useMemo(() => indexMonthView(view), [view])
  const totals = useMemo(() => new Map(view.dayTotals.map((total) => [total.date, total])), [view])
  const positionRows = useMemo(
    () =>
      view.positions.map((row) => ({
        row,
        days: new Map(row.days.map((day) => [day.date, day])),
      })),
    [view],
  )

  return (
    <div className="sched-scroll">
      <table className="sched-table">
        <thead>
          <tr>
            <th className="sched-corner" scope="col">
              Mitarbeiter
            </th>
            {view.days.map((day) => (
              <th key={day.date} scope="col" className={`sched-day-head sched-day-${day.kind}${day.holiday ? " sched-day-holiday" : ""}${day.bankHoliday ? " sched-day-bank" : ""}`}
                title={
                  day.holiday
                    ? `${day.date} · Feiertag: ${day.holiday}`
                    : day.bankHoliday
                      ? `${day.date} · Bank-/Versicherungsfeiertag: ${day.bankHoliday}`
                      : day.date
                }
              >
                <span className="sched-weekday">{day.weekday}</span>
                <span className="sched-date">{formatShortDate(day.date)}</span>
                {day.bankHoliday && <span className="sched-bank-mark">B/V</span>}
              </th>
            ))}
          </tr>
        </thead>

        <tbody>
          {employees.map((employee) => (
            <tr key={employee.id} className={employee.inactive ? "sched-row-inactive" : undefined}>
              <th scope="row" className="sched-employee">
                <span className="sched-avatar">{employee.initials}</span>
                <span className="sched-employee-name" title={employee.name}>
                  {employee.name}
                  {employee.inactive && <small> (inaktiv)</small>}
                </span>
              </th>
              {view.days.map((day) => {
                const key = cellKey(employee.id, day.date)
                return (
                  <ScheduleCell
                    key={day.date}
                    employeeId={employee.id}
                    employeeName={employee.name}
                    day={day}
                    cell={index.cells.get(key)}
                    wish={index.wishes.get(key)}
                    planned={index.planned.has(key)}
                    onCellClick={onCellClick}
                  />
                )
              })}
            </tr>
          ))}
        </tbody>

        <tfoot>
          <tr className="sched-coverage-total">
            <th scope="row" className="sched-employee sched-coverage-label">
              <button
                type="button"
                className="sched-coverage-toggle"
                onClick={() => setShowPositions((value) => !value)}
                aria-expanded={showPositions}
              >
                {showPositions ? "▾" : "▸"} Besetzung
              </button>
              <small>besetzt / Bedarf</small>
            </th>
            {view.days.map((day) => {
              const total = totals.get(day.date)
              const state = totalClass(total)
              return (
                <td
                  key={day.date}
                  className={`sched-coverage-cell sched-coverage-${state}`}
                  title={
                    total
                      ? `${formatShortDate(day.date)}: Bedarf ${total.required} · besetzt ${total.filled} · offen ${total.open}${total.over > 0 ? ` · überbesetzt ${total.over}` : ""}`
                      : undefined
                  }
                >
                  {total && total.required > 0 ? `${total.filled}/${total.required}` : "—"}
                  {total && total.over > 0 && <sup>+{total.over}</sup>}
                </td>
              )
            })}
          </tr>

          {showPositions &&
            positionRows.map(({ row, days }) => (
              <tr key={row.positionId} className="sched-coverage-position">
                <th scope="row" className="sched-employee sched-coverage-label">
                  <span
                    className="sched-position-chip"
                    style={row.color ? { background: row.color, color: readableTextColor(row.color) } : undefined}
                  >
                    {row.code}
                  </span>
                  <small>
                    {row.shiftName}
                    {!row.active && " · inaktiv"}
                  </small>
                </th>
                {view.days.map((day) => {
                  const item = days.get(day.date)
                  if (!item) {
                    return <td key={day.date} className="sched-coverage-cell sched-coverage-none" />
                  }
                  const state =
                    item.assigned < item.required ? "missing" : item.assigned > item.required ? "over" : "ok"
                  return (
                    <td
                      key={day.date}
                      className={`sched-coverage-cell sched-coverage-${state}`}
                      title={`${row.code} ${formatShortDate(day.date)}: Bedarf ${item.required} · besetzt ${item.assigned}`}
                    >
                      {item.assigned}/{item.required}
                    </td>
                  )
                })}
              </tr>
            ))}
        </tfoot>
      </table>
    </div>
  )
}

export default MonthMatrix
