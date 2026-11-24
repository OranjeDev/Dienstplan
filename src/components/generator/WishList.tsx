import type { DraftEmployee, WishOutcome } from "../../types/planning"
import { wishStatusLabel } from "../../lib/wishStatus"
import { formatDay } from "./format"

type Props = {
  wishes: WishOutcome[]
  employees: DraftEmployee[]
  onFocus: (employeeId: string, date: string) => void
}

function WishList({ wishes, employees, onFocus }: Props) {
  const name = (id: string) => employees.find((employee) => employee.id === id)?.name ?? id
  const fulfilled = wishes.filter((wish) => wish.fulfilled).length

  return (
    <section className="gen-card">
      <div className="gen-card-head">
        <h2>Freiwünsche</h2>
        <span className="gen-muted">
          {fulfilled} von {wishes.length} erfüllt
        </span>
      </div>
      {wishes.length === 0 ? (
        <p className="gen-muted">Keine Freiwünsche in diesem Monat.</p>
      ) : (
        <ul className="gen-wish-list">
          {wishes.map((wish) => (
            <li key={wish.wishId}>
              <button type="button" className="gen-link" onClick={() => onFocus(wish.employeeId, wish.date)}>
                <span aria-hidden="true">🌴 </span>
                {formatDay(wish.date)} · {name(wish.employeeId)}
              </button>
              <span className={`priority-badge ${wish.priority.toLowerCase()}`}>{wish.priority}</span>
              {wish.fulfilled ? (
                <span className="gen-tag status-complete">erfüllt</span>
              ) : (
                <span className="gen-tag status-invalid">
                  {wishStatusLabel(wish)}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

export default WishList
