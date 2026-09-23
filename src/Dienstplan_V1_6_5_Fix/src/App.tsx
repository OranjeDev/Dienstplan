import { useEffect, useMemo, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import "./App.css"
import EmployeeManagement, {
  type Employee,
} from "./components/EmployeeManagement"
import FreeRequests, {
  type FreeRequest,
} from "./components/FreeRequests"

type Shift = {
  id: string
  employeeId: string
  date: string
  shiftType: string
  note: string
}

type FreeRequestDisplay = {
  id: string
  employeeId: string
  requestDate: string
  requestType: string
  priority: string
  note: string
}

const SHIFT_TYPES = ["Früh", "Spät", "Nacht", "Frei", "Urlaub", "Krank"] as const

const SHIFT_COLORS: Record<string, string> = {
  Früh: "#f2c65f",
  Spät: "#df9b55",
  Nacht: "#b7a9d6",
  Frei: "#e7e4de",
  Urlaub: "#a9cda4",
  Krank: "#e4a4a0",
}

type View = "schedule" | "employees" | "requests"

function App() {
  const [view, setView] = useState<View>("schedule")
  const [currentDate, setCurrentDate] = useState(new Date())
  const [employees, setEmployees] = useState<Employee[]>([])
  const [freeRequests, setFreeRequests] = useState<FreeRequest[]>([])
  const [shifts, setShifts] = useState<Shift[]>([])
  const [selectedShift, setSelectedShift] = useState<{ employeeId: string; date: string } | null>(null)
  const [databaseLoading, setDatabaseLoading] = useState(true)
  const [databaseError, setDatabaseError] = useState("")

  const loadEmployees = async (showLoading = false) => {
    if (showLoading) {
      setDatabaseLoading(true)
    }

    try {
      const loadedEmployees = await invoke<Employee[]>(
        "get_employees_command",
      )
      setEmployees(loadedEmployees)
      setDatabaseError("")
    } catch (error) {
      console.error("Mitarbeiter konnten nicht geladen werden:", error)
      setDatabaseError(String(error))
    } finally {
      setDatabaseLoading(false)
    }
  }

  const loadShifts = async (): Promise<Shift[]> => {
    try {
      const loadedShifts = await invoke<Shift[]>("get_shifts_command")
      setShifts(loadedShifts)
      return loadedShifts
    } catch (error) {
      console.error("Dienste konnten nicht geladen werden:", error)
      setDatabaseError(String(error))
      return []
    }
  }

  const loadFreeRequests = async (): Promise<FreeRequest[]> => {
    try {
      const loadedRequests = await invoke<FreeRequest[]>(
        "get_free_requests_command",
      )
      setFreeRequests(loadedRequests)
      return loadedRequests
    } catch (error) {
      console.error("Freiwünsche konnten nicht geladen werden:", error)
      setDatabaseError(String(error))
      return []
    }
  }

  const applyAutomaticFreeDays = async (
    requests: FreeRequest[],
    existingShifts: Shift[],
  ) => {
    const automaticRequests = requests.filter(
      (request) =>
        request.requestType === "Frei" &&
        (request.priority === "Wichtig" || request.priority === "Fest") &&
        !existingShifts.some(
          (shift) =>
            shift.employeeId === request.employeeId &&
            shift.date === request.requestDate,
        ),
    )

    if (automaticRequests.length === 0) {
      return existingShifts
    }

    const createdShifts: Shift[] = []

    for (const request of automaticRequests) {
      const shift: Shift = {
        id: crypto.randomUUID(),
        employeeId: request.employeeId,
        date: request.requestDate,
        shiftType: "Frei",
        note: request.note
          ? `Automatisch aus Freiwunsch: ${request.note}`
          : "Automatisch aus Freiwunsch",
      }

      try {
        const createdShift = await invoke<Shift>("create_shift_command", {
          shift,
        })
        createdShifts.push(createdShift)
      } catch (error) {
        console.error(
          "Freiwunsch konnte nicht automatisch in den Dienstplan übernommen werden:",
          error,
        )
        setDatabaseError(String(error))
      }
    }

    const mergedShifts = [...existingShifts, ...createdShifts]
    setShifts(mergedShifts)
    return mergedShifts
  }

  useEffect(() => {
    const initializePlanning = async () => {
      await loadEmployees(true)
      const [requests, loadedShifts] = await Promise.all([
        loadFreeRequests(),
        loadShifts(),
      ])
      await applyAutomaticFreeDays(requests, loadedShifts)
    }

    void initializePlanning()
  }, [])

  const monthLabel = currentDate.toLocaleDateString("de-DE", {
    month: "long",
    year: "numeric",
  })

  const days = useMemo(() => {
    const year = currentDate.getFullYear()
    const month = currentDate.getMonth()
    const count = new Date(year, month + 1, 0).getDate()

    return Array.from({ length: count }, (_, index) => {
      const date = new Date(year, month, index + 1)

      return {
        day: index + 1,
        weekday: date.toLocaleDateString("de-DE", {
          weekday: "short",
        }),
        weekend: date.getDay() === 0 || date.getDay() === 6,
      }
    })
  }, [currentDate])

  const changeMonth = (offset: number) => {
    setCurrentDate(
      (previous) =>
        new Date(
          previous.getFullYear(),
          previous.getMonth() + offset,
          1,
        ),
    )
  }

  const formatDate = (day: number) => {
    const year = currentDate.getFullYear()
    const month = String(currentDate.getMonth() + 1).padStart(2, "0")
    const date = String(day).padStart(2, "0")
    return `${year}-${month}-${date}`
  }

  const getShift = (employeeId: string, date: string) =>
    shifts.find((shift) => shift.employeeId === employeeId && shift.date === date)

  const getFreeRequest = (employeeId: string, date: string) =>
    freeRequests.find(
      (request) =>
        request.employeeId === employeeId &&
        request.requestDate === date,
    ) as FreeRequestDisplay | undefined

  const getFreeRequestStyle = (priority: string) => {
    if (priority === "Fest") {
      return {
        background: "#d96b61",
        color: "#ffffff",
        borderColor: "#c85a50",
      }
    }

    if (priority === "Wichtig") {
      return {
        background: "#e6a24c",
        color: "#ffffff",
        borderColor: "#d88f38",
      }
    }

    return {
      background: "#eee7dc",
      color: "#705f4b",
      borderColor: "#d9cdbd",
    }
  }

  const openShiftEditor = (employeeId: string, date: string) => {
    setSelectedShift({ employeeId, date })
    setDatabaseError("")
  }

  const saveShift = async (shiftType: string) => {
    if (!selectedShift) return

    const existingShift = getShift(selectedShift.employeeId, selectedShift.date)
    const shift: Shift = {
      id: existingShift?.id ?? crypto.randomUUID(),
      employeeId: selectedShift.employeeId,
      date: selectedShift.date,
      shiftType,
      note: existingShift?.note ?? "",
    }

    try {
      if (existingShift) {
        await invoke<Shift>("update_shift_command", { shift })
      } else {
        await invoke<Shift>("create_shift_command", { shift })
      }

      await loadShifts()
      setSelectedShift(null)
    } catch (error) {
      console.error("Dienst konnte nicht gespeichert werden:", error)
      setDatabaseError(String(error))
    }
  }

  const deleteShift = async () => {
    if (!selectedShift) return

    const existingShift = getShift(selectedShift.employeeId, selectedShift.date)
    if (!existingShift) {
      setSelectedShift(null)
      return
    }

    try {
      await invoke("delete_shift_command", { shiftId: existingShift.id })
      await loadShifts()
      setSelectedShift(null)
    } catch (error) {
      console.error("Dienst konnte nicht gelöscht werden:", error)
      setDatabaseError(String(error))
    }
  }

  const addEmployee = async (employee: Employee) => {
    try {
      await invoke<Employee>("create_employee_command", { employee })
      await loadEmployees()
    } catch (error) {
      console.error("Mitarbeiter konnte nicht angelegt werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const updateEmployee = async (employee: Employee) => {
    try {
      await invoke<Employee>("update_employee_command", { employee })
      await loadEmployees()
    } catch (error) {
      console.error("Mitarbeiter konnte nicht gespeichert werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const deleteEmployee = async (id: string) => {
    try {
      await invoke("delete_employee_command", { employeeId: id })
      await Promise.all([loadEmployees(), loadFreeRequests()])
    } catch (error) {
      console.error("Mitarbeiter konnte nicht gelöscht werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const applyFreeRequestToSchedule = async (
    request: FreeRequest,
    currentShifts: Shift[],
  ) => {
    if (
      request.requestType !== "Frei" ||
      (request.priority !== "Wichtig" && request.priority !== "Fest")
    ) {
      return currentShifts
    }

    const existingShift = currentShifts.find(
      (shift) =>
        shift.employeeId === request.employeeId &&
        shift.date === request.requestDate,
    )

    if (existingShift) {
      return currentShifts
    }

    const shift: Shift = {
      id: crypto.randomUUID(),
      employeeId: request.employeeId,
      date: request.requestDate,
      shiftType: "Frei",
      note: request.note
        ? `Automatisch aus Freiwunsch: ${request.note}`
        : "Automatisch aus Freiwunsch",
    }

    try {
      const createdShift = await invoke<Shift>("create_shift_command", {
        shift,
      })
      const nextShifts = [...currentShifts, createdShift]
      setShifts(nextShifts)
      return nextShifts
    } catch (error) {
      console.error(
        "Freiwunsch konnte nicht automatisch in den Dienstplan übernommen werden:",
        error,
      )
      setDatabaseError(String(error))
      return currentShifts
    }
  }

  const addFreeRequest = async (request: FreeRequest) => {
    try {
      await invoke<FreeRequest>("create_free_request_command", { request })
      const requests = await loadFreeRequests()
      const currentShifts = await loadShifts()
      await applyAutomaticFreeDays(requests, currentShifts)
      await applyFreeRequestToSchedule(request, currentShifts)
    } catch (error) {
      console.error("Freiwunsch konnte nicht angelegt werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const updateFreeRequest = async (request: FreeRequest) => {
    try {
      await invoke<FreeRequest>("update_free_request_command", { request })
      const requests = await loadFreeRequests()
      const currentShifts = await loadShifts()
      await applyAutomaticFreeDays(requests, currentShifts)
      await applyFreeRequestToSchedule(request, currentShifts)
    } catch (error) {
      console.error("Freiwunsch konnte nicht gespeichert werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const deleteFreeRequest = async (id: string) => {
    try {
      await invoke("delete_free_request_command", { requestId: id })
      await loadFreeRequests()
    } catch (error) {
      console.error("Freiwunsch konnte nicht gelöscht werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  if (view === "employees") {
    return (
      <EmployeeManagement
        employees={employees}
        onAdd={addEmployee}
        onUpdate={updateEmployee}
        onDelete={deleteEmployee}
        onBack={() => setView("schedule")}
      />
    )
  }

  if (view === "requests") {
    return (
      <FreeRequests
        employees={employees}
        requests={freeRequests}
        onAdd={addFreeRequest}
        onUpdate={updateFreeRequest}
        onDelete={deleteFreeRequest}
        onBack={() => setView("schedule")}
      />
    )
  }

  return (
    <div className="app-shell">
      <header className="app-header">
        <div className="app-brand">
          <div className="brand-icon">▣</div>
          <div>
            <div className="brand-title">Dienstplan</div>
            <div className="brand-version">V1.6.5</div>
          </div>
        </div>

        <nav className="main-nav">
          <button
            className={`nav-button ${view === "schedule" ? "active" : ""}`}
            onClick={() => setView("schedule")}
          >
            <span className="nav-icon">▣</span>
            Dienstplan
          </button>

          <button
            className={`nav-button ${view === "employees" ? "active" : ""}`}
            onClick={() => setView("employees")}
          >
            <span className="nav-icon">♙</span>
            Mitarbeiter
          </button>

          <button
            className={`nav-button ${view === "requests" ? "active" : ""}`}
            onClick={() => setView("requests")}
          >
            <span className="nav-icon">□</span>
            Freiwünsche
          </button>
        </nav>

        <div className="sidebar-footer">
          <span className="footer-icon">▱</span>
          <span>Planen. Organisieren. Gemeinsam stark.</span>
        </div>
      </header>

      <main className="app-content">
        <div className="page-heading">
          <div>
            <h1>Dienstplan</h1>
            <p>Monatsübersicht und Schichtplanung</p>
          </div>

          <div className="page-actions">
            <button
              className="primary-button"
              onClick={() => setView("requests")}
            >
              + Freiwunsch
            </button>

            <button
              className="secondary-button"
              onClick={() => setView("employees")}
            >
              Mitarbeiter
            </button>
          </div>
        </div>

        {databaseLoading ? (
          <section className="empty-schedule">
            <div className="empty-icon">…</div>
            <h2>Daten werden geladen</h2>
            <p>Mitarbeiter, Freiwünsche und Dienste werden aus der SQLite-Datenbank geladen.</p>
          </section>
        ) : databaseError ? (
          <section className="empty-schedule">
            <div className="empty-icon">!</div>
            <h2>Datenbankfehler</h2>
            <p>{databaseError}</p>
            <button
              className="primary-button"
              onClick={() => window.location.reload()}
            >
              Erneut versuchen
            </button>
          </section>
        ) : (
          <>
            <div className="month-toolbar">
              <button
                className="month-button"
                onClick={() => changeMonth(-1)}
                aria-label="Vorheriger Monat"
              >
                ←
              </button>

              <strong>{monthLabel}</strong>

              <button
                className="month-button"
                onClick={() => changeMonth(1)}
                aria-label="Nächster Monat"
              >
                →
              </button>
            </div>

            {employees.length === 0 ? (
              <section className="empty-schedule">
                <div className="empty-icon">☷</div>
                <h2>Noch keine Mitarbeiter vorhanden</h2>
                <p>
                  Lege zuerst Mitarbeiter an, damit der Dienstplan aufgebaut
                  werden kann.
                </p>
                <button
                  className="primary-button"
                  onClick={() => setView("employees")}
                >
                  Mitarbeiter verwalten
                </button>
              </section>
            ) : (
              <>
                <section className="schedule-card">
                  <div
                    className="schedule-grid schedule-header"
                    style={{
                      gridTemplateColumns: `155px repeat(${days.length}, minmax(36px, 1fr))`,
                    }}
                  >
                    <div className="employee-header">Mitarbeiter</div>

                    {days.map((day) => (
                      <div
                        className={`day-header ${day.weekend ? "weekend" : ""}`}
                        key={day.day}
                      >
                        <span>{day.weekday}</span>
                        <strong>{day.day}</strong>
                      </div>
                    ))}
                  </div>

                  {employees.map((employee) => (
                    <div
                      className="schedule-grid schedule-row"
                      style={{
                        gridTemplateColumns: `155px repeat(${days.length}, minmax(36px, 1fr))`,
                      }}
                      key={employee.id}
                    >
                      <div className="employee-cell">
                        <span className="employee-avatar">
                          {employee.firstName.charAt(0)}
                          {employee.lastName.charAt(0)}
                        </span>

                        <span className="employee-name">
                          {employee.firstName} {employee.lastName}
                        </span>
                      </div>

                      {days.map((day) => {
                        const date = formatDate(day.day)
                        const shift = getShift(employee.id, date)
                        const freeRequest = getFreeRequest(employee.id, date)
                        const freeRequestStyle = freeRequest
                          ? getFreeRequestStyle(freeRequest.priority)
                          : undefined

                        return (
                          <button
                            className={`shift-cell ${day.weekend ? "weekend" : ""}`}
                            key={day.day}
                            type="button"
                            style={{
                              background: shift
                                ? SHIFT_COLORS[shift.shiftType] ?? "#e7e4de"
                                : undefined,
                              position: "relative",
                            }}
                            onClick={() => openShiftEditor(employee.id, date)}
                            aria-label={`${employee.firstName} ${employee.lastName}, ${day.day}. ${shift?.shiftType ?? "kein Dienst"}${freeRequest ? `. Freiwunsch: ${freeRequest.priority}` : ""}`}
                            title={
                              freeRequest
                                ? `Freiwunsch: ${freeRequest.priority}${freeRequest.note ? ` – ${freeRequest.note}` : ""}`
                                : shift?.shiftType ?? "Dienst auswählen"
                            }
                          >
                            {shift?.shiftType ?? "—"}

                            {freeRequest && (
                              <span
                                style={{
                                  position: "absolute",
                                  right: "3px",
                                  bottom: "3px",
                                  display: "inline-flex",
                                  alignItems: "center",
                                  justifyContent: "center",
                                  minWidth: "14px",
                                  height: "14px",
                                  padding: "0 3px",
                                  border: `1px solid ${freeRequestStyle?.borderColor}`,
                                  borderRadius: "999px",
                                  background: freeRequestStyle?.background,
                                  color: freeRequestStyle?.color,
                                  fontSize: "9px",
                                  fontWeight: 800,
                                  lineHeight: 1,
                                  boxSizing: "border-box",
                                  pointerEvents: "none",
                                }}
                              >
                                F
                              </span>
                            )}
                          </button>
                        )
                      })}
                    </div>
                  ))}

                  <button
                    className="add-employee-row"
                    onClick={() => setView("employees")}
                  >
                    <span className="add-employee-icon">+</span>
                    Mitarbeiter hinzufügen
                  </button>
                </section>

                <div className="schedule-legend">
                  <div>
                    <span className="legend-dot early" />
                    Früh
                  </div>
                  <div>
                    <span className="legend-dot late" />
                    Spät
                  </div>
                  <div>
                    <span className="legend-dot night" />
                    Nacht
                  </div>
                  <div>
                    <span className="legend-dot free" />
                    Frei
                  </div>
                  <div>
                    <span className="legend-dot other" />
                    Sonstiges
                  </div>
                </div>
              </>
            )}
          </>
        )}
      </main>

      {selectedShift && (
        <div
          className="shift-modal-backdrop"
          role="presentation"
          onMouseDown={(event) => {
            if (event.currentTarget === event.target) setSelectedShift(null)
          }}
        >
          <section className="shift-modal" role="dialog" aria-modal="true" aria-labelledby="shift-dialog-title">
            <div className="shift-modal-header">
              <div>
                <div className="shift-modal-eyebrow">DIENSTPLAN</div>
                <h2 id="shift-dialog-title">Dienst auswählen</h2>
              </div>
              <button className="shift-modal-close" type="button" onClick={() => setSelectedShift(null)} aria-label="Schließen">
                ×
              </button>
            </div>

            <p className="shift-modal-date">{selectedShift.date}</p>

            <div className="shift-options">
              {SHIFT_TYPES.map((shiftType) => {
                const current = getShift(selectedShift.employeeId, selectedShift.date)
                const active = current?.shiftType === shiftType

                return (
                  <button
                    key={shiftType}
                    type="button"
                    className={`shift-option ${active ? "active" : ""}`}
                    style={{ background: SHIFT_COLORS[shiftType] }}
                    onClick={() => void saveShift(shiftType)}
                  >
                    {shiftType}
                  </button>
                )
              })}
            </div>

            {getShift(selectedShift.employeeId, selectedShift.date) && (
              <button className="shift-delete-button" type="button" onClick={() => void deleteShift()}>
                Dienst entfernen
              </button>
            )}

            <button className="shift-cancel-button" type="button" onClick={() => setSelectedShift(null)}>
              Abbrechen
            </button>
          </section>
        </div>
      )}
    </div>
  )
}

export default App
