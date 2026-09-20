import { FormEvent, useMemo, useState } from "react"
import "./FreeRequests.css"
import type { Employee } from "./EmployeeManagement"

export type WishPriority = "Normal" | "Wichtig" | "Fest"

export type FreeRequest = {
  id: string
  employeeId: string
  date: string
  type: "Frei"
  priority: WishPriority
  note: string
}

interface FreeRequestsProps {
  employees: Employee[]
  requests: FreeRequest[]
  onAdd: (request: FreeRequest) => void
  onUpdate: (request: FreeRequest) => void
  onDelete: (id: string) => void
  onBack: () => void
}

const emptyForm = {
  employeeId: "",
  date: "",
  priority: "Normal" as WishPriority,
  note: "",
}

function formatDate(date: string) {
  if (!date) return "—"

  return new Date(`${date}T00:00:00`).toLocaleDateString("de-DE", {
    weekday: "short",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  })
}

function FreeRequests({
  employees,
  requests,
  onAdd,
  onUpdate,
  onDelete,
  onBack,
}: FreeRequestsProps) {
  const [form, setForm] = useState(emptyForm)
  const [editingId, setEditingId] = useState<string | null>(null)

  const activeEmployees = useMemo(
    () => employees.filter((employee) => employee.active),
    [employees],
  )

  const sortedRequests = useMemo(
    () =>
      [...requests].sort((a, b) => {
        if (a.date !== b.date) return a.date.localeCompare(b.date)
        return a.employeeId.localeCompare(b.employeeId)
      }),
    [requests],
  )

  const resetForm = () => {
    setForm(emptyForm)
    setEditingId(null)
  }

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()

    if (!form.employeeId || !form.date) {
      return
    }

    const request: FreeRequest = {
      id: editingId ?? crypto.randomUUID(),
      employeeId: form.employeeId,
      date: form.date,
      type: "Frei",
      priority: form.priority,
      note: form.note.trim(),
    }

    if (editingId) {
      onUpdate(request)
    } else {
      onAdd(request)
    }

    resetForm()
  }

  const handleEdit = (request: FreeRequest) => {
    setEditingId(request.id)
    setForm({
      employeeId: request.employeeId,
      date: request.date,
      priority: request.priority,
      note: request.note,
    })

    window.scrollTo({ top: 0, behavior: "smooth" })
  }

  const employeeName = (employeeId: string) => {
    const employee = employees.find((item) => item.id === employeeId)

    return employee
      ? `${employee.firstName} ${employee.lastName}`
      : "Mitarbeiter nicht gefunden"
  }

  return (
    <div className="employee-page free-requests-page">
      <header className="employee-page-header">
        <div>
          <button className="back-button" onClick={onBack}>
            ← Zurück zum Dienstplan
          </button>
          <h1>Freiwünsche</h1>
          <p>
            Wünsche für freie Tage verwalten und für die spätere
            Dienstplanung vorbereiten.
          </p>
        </div>

        <div className="request-count">
          <span>{requests.length}</span>
          <small>Freiwünsche</small>
        </div>
      </header>

      <div className="free-request-layout">
        <section className="request-form-card">
          <div className="section-heading">
            <div>
              <h2>{editingId ? "Freiwunsch bearbeiten" : "Freiwunsch anlegen"}</h2>
              <p>Ein Wunsch gilt aktuell ausschließlich für einen freien Tag.</p>
            </div>
          </div>

          {activeEmployees.length === 0 ? (
            <div className="request-form-empty">
              <strong>Keine aktiven Mitarbeiter vorhanden</strong>
              <span>
                Lege zuerst einen aktiven Mitarbeiter in der
                Mitarbeiterverwaltung an.
              </span>
            </div>
          ) : (
            <form onSubmit={handleSubmit}>
              <div className="form-grid">
                <label className="form-field">
                  <span>Mitarbeiter *</span>
                  <select
                    value={form.employeeId}
                    onChange={(event) =>
                      setForm((previous) => ({
                        ...previous,
                        employeeId: event.target.value,
                      }))
                    }
                    required
                  >
                    <option value="">Mitarbeiter auswählen</option>
                    {activeEmployees.map((employee) => (
                      <option value={employee.id} key={employee.id}>
                        {employee.firstName} {employee.lastName}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="form-field">
                  <span>Datum *</span>
                  <input
                    type="date"
                    value={form.date}
                    onChange={(event) =>
                      setForm((previous) => ({
                        ...previous,
                        date: event.target.value,
                      }))
                    }
                    required
                  />
                </label>

                <label className="form-field">
                  <span>Wunsch</span>
                  <select value="Frei" disabled>
                    <option value="Frei">Frei</option>
                  </select>
                </label>

                <label className="form-field">
                  <span>Priorität</span>
                  <select
                    value={form.priority}
                    onChange={(event) =>
                      setForm((previous) => ({
                        ...previous,
                        priority: event.target.value as WishPriority,
                      }))
                    }
                  >
                    <option value="Normal">Normal</option>
                    <option value="Wichtig">Wichtig</option>
                    <option value="Fest">Fest</option>
                  </select>
                </label>

                <label className="form-field full-width">
                  <span>Notiz</span>
                  <textarea
                    value={form.note}
                    onChange={(event) =>
                      setForm((previous) => ({
                        ...previous,
                        note: event.target.value,
                      }))
                    }
                    placeholder="Optionale Notiz zum Freiwunsch..."
                    rows={4}
                  />
                </label>
              </div>

              <div className="form-actions">
                {editingId && (
                  <button
                    type="button"
                    className="secondary-button"
                    onClick={resetForm}
                  >
                    Abbrechen
                  </button>
                )}

                <button type="submit" className="primary-button">
                  {editingId ? "Änderungen speichern" : "Freiwunsch hinzufügen"}
                </button>
              </div>
            </form>
          )}
        </section>

        <section className="requests-list-card">
          <div className="section-heading">
            <div>
              <h2>Offene Freiwünsche</h2>
              <p>{requests.length} Einträge</p>
            </div>
          </div>

          {sortedRequests.length === 0 ? (
            <div className="request-empty">
              <div className="request-empty-icon">☆</div>
              <h3>Noch keine Freiwünsche</h3>
              <p>
                Sobald ein Mitarbeiter einen freien Tag wünscht, erscheint
                dieser hier.
              </p>
            </div>
          ) : (
            <div className="request-list">
              {sortedRequests.map((request) => (
                <article className="request-item" key={request.id}>
                  <div className="request-date">
                    <strong>
                      {new Date(`${request.date}T00:00:00`).getDate()}
                    </strong>
                    <span>
                      {new Date(`${request.date}T00:00:00`).toLocaleDateString(
                        "de-DE",
                        { month: "short" },
                      )}
                    </span>
                  </div>

                  <div className="request-main">
                    <div className="request-topline">
                      <strong>{employeeName(request.employeeId)}</strong>
                      <span className={`priority-badge ${request.priority.toLowerCase()}`}>
                        {request.priority}
                      </span>
                    </div>

                    <div className="request-meta">
                      <span>Frei</span>
                      <span>{formatDate(request.date)}</span>
                    </div>

                    {request.note && (
                      <p className="request-note">{request.note}</p>
                    )}
                  </div>

                  <div className="request-actions">
                    <button
                      className="icon-button"
                      onClick={() => handleEdit(request)}
                      title="Bearbeiten"
                    >
                      ✎
                    </button>
                    <button
                      className="icon-button danger"
                      onClick={() => onDelete(request.id)}
                      title="Löschen"
                    >
                      ×
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  )
}

export default FreeRequests
