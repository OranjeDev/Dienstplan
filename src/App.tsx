import { useEffect, useMemo, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import "./App.css"
import EmployeeManagement, {
  type Employee,
} from "./components/EmployeeManagement"
import FreeRequests, {
  type FreeRequest,
} from "./components/FreeRequests"
import ScheduleGenerator from "./components/ScheduleGenerator"
import ShiftPositionManagement from "./components/ShiftPositionManagement"
import PermissionMatrixView from "./components/PermissionMatrixView"
import {
  SHIFT_COLORS,
  SHIFT_DEMAND,
  SHIFT_HOURS,
  SHIFT_TYPES,
  WORK_SHIFTS,
  dailyDemandOn,
  demandOn,
} from "./constants/shifts"

type Shift = {
  id: string
  employeeId: string
  date: string
  shiftType: string
  note: string
}

const WORKTIME_WARNING_RATIO = 0.9

type View = "schedule" | "employees" | "requests" | "generator" | "catalog" | "permissions"

function App() {
  const [view, setView] = useState<View>("schedule")
  const [currentDate, setCurrentDate] = useState(new Date())
  const [employees, setEmployees] = useState<Employee[]>([])
  const [freeRequests, setFreeRequests] = useState<FreeRequest[]>([])
  const [shifts, setShifts] = useState<Shift[]>([])
  const [selectedShift, setSelectedShift] = useState<{ employeeId: string; date: string } | null>(null)
  const [databaseLoading, setDatabaseLoading] = useState(true)
  const [databaseError, setDatabaseError] = useState("")

  // Eigene Funktion, damit TypeScript den Vergleich nicht durch die frühen
  // Returns weiter unten auf "schedule" einengt.
  const isActive = (target: View): boolean => view === target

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
  ): Promise<Shift[]> => {
    const nextShifts = [...existingShifts]

    for (const request of requests) {
      if (
        request.type !== "Frei" ||
        (request.priority !== "Wichtig" && request.priority !== "Fest")
      ) {
        continue
      }

      const alreadyPlanned = nextShifts.some(
        (shift) =>
          shift.employeeId === request.employeeId &&
          shift.date === request.date,
      )

      if (alreadyPlanned) {
        continue
      }

      const shift: Shift = {
        id: crypto.randomUUID(),
        employeeId: request.employeeId,
        date: request.date,
        shiftType: "Frei",
        note: request.note
          ? `Automatisch aus Freiwunsch: ${request.note}`
          : "Automatisch aus Freiwunsch",
      }

      try {
        const createdShift = await invoke<Shift>("create_shift_command", {
          shift,
        })
        nextShifts.push(createdShift)
      } catch (error) {
        console.error(
          "Freiwunsch konnte nicht automatisch in den Dienstplan übernommen werden:",
          error,
        )
        setDatabaseError(String(error))
      }
    }

    setShifts(nextShifts)
    return nextShifts
  }

  useEffect(() => {
    const initializePlanning = async () => {
      await loadEmployees(true)

      const [requests, existingShifts] = await Promise.all([
        loadFreeRequests(),
        loadShifts(),
      ])

      await applyAutomaticFreeDays(requests, existingShifts)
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
      (request) => request.employeeId === employeeId && request.date === date,
    )

  const getFreeRequestConflict = (employeeId: string, date: string) => {
    const request = getFreeRequest(employeeId, date)
    const shift = getShift(employeeId, date)

    if (!request || !shift) return false

    return (
      request.priority === "Wichtig" || request.priority === "Fest"
    ) && shift.shiftType !== "Frei"
  }

  const getShiftHours = (shiftType: string) => SHIFT_HOURS[shiftType] ?? 0

  /** Besetzung eines Tages je Arbeitsschicht (alle Mitarbeiter, live aus `shifts`). */
  const getDayCoverage = (date: string) =>
    WORK_SHIFTS.map((shiftType) => ({
      shiftType,
      assigned: shifts.filter(
        (shift) => shift.date === date && shift.shiftType === shiftType,
      ).length,
      required: demandOn(shiftType, date),
    }))

  const getWeekStart = (referenceDate: Date) => {
    const start = new Date(referenceDate)
    const day = start.getDay()
    start.setDate(start.getDate() + (day === 0 ? -6 : 1 - day))
    start.setHours(0, 0, 0, 0)
    return start
  }

  const getWeekEnd = (referenceDate: Date) => {
    const end = getWeekStart(referenceDate)
    end.setDate(end.getDate() + 6)
    end.setHours(23, 59, 59, 999)
    return end
  }

  const formatWeekRange = (referenceDate: Date) => {
    const start = getWeekStart(referenceDate)
    const end = getWeekEnd(referenceDate)

    const format = (date: Date) =>
      date.toLocaleDateString("de-DE", {
        day: "2-digit",
        month: "2-digit",
      })

    return `${format(start)} – ${format(end)}`
  }

  const getWeeklyHours = (employeeId: string, referenceDate = currentDate) => {
    const start = getWeekStart(referenceDate)
    const end = new Date(start)
    end.setDate(end.getDate() + 7)

    return shifts
      .filter((shift) => {
        if (shift.employeeId !== employeeId) return false
        const shiftDate = new Date(`${shift.date}T12:00:00`)
        return shiftDate >= start && shiftDate < end
      })
      .reduce((total, shift) => total + getShiftHours(shift.shiftType), 0)
  }

  const getWorktimeStatus = (employee: Employee) => {
    const target = Number(employee.weeklyHours) || 0
    const hours = getWeeklyHours(employee.id)

    if (target <= 0) {
      return { hours, target, status: "unknown" as const }
    }

    if (hours > target) {
      return { hours, target, status: "over" as const }
    }

    if (hours / target >= WORKTIME_WARNING_RATIO) {
      return { hours, target, status: "warning" as const }
    }

    return { hours, target, status: "ok" as const }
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

  const addFreeRequest = async (request: FreeRequest) => {
    try {
      await invoke<FreeRequest>("create_free_request_command", { request })

      const [requests, existingShifts] = await Promise.all([
        loadFreeRequests(),
        loadShifts(),
      ])

      await applyAutomaticFreeDays(requests, existingShifts)
    } catch (error) {
      console.error("Freiwunsch konnte nicht angelegt werden:", error)
      setDatabaseError(String(error))
      throw error
    }
  }

  const updateFreeRequest = async (request: FreeRequest) => {
    try {
      await invoke<FreeRequest>("update_free_request_command", { request })

      const [requests, existingShifts] = await Promise.all([
        loadFreeRequests(),
        loadShifts(),
      ])

      await applyAutomaticFreeDays(requests, existingShifts)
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
        onOpenMatrix={() => setView("permissions")}
      />
    )
  }

  if (view === "permissions") {
    return <PermissionMatrixView onBack={() => setView("employees")} />
  }

  if (view === "catalog") {
    return <ShiftPositionManagement onBack={() => setView("schedule")} />
  }

  if (view === "generator") {
    return (
      <ScheduleGenerator
        initialYear={currentDate.getFullYear()}
        initialMonth={currentDate.getMonth() + 1}
        onBack={() => setView("schedule")}
        onApplied={loadShifts}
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
            <div className="brand-version">V1.7.2</div>
          </div>
        </div>

        <nav className="main-nav">
          <button
            className={`nav-button ${isActive("schedule") ? "active" : ""}`}
            onClick={() => setView("schedule")}
          >
            <span className="nav-icon">▣</span>
            Dienstplan
          </button>

          <button
            className={`nav-button ${isActive("employees") ? "active" : ""}`}
            onClick={() => setView("employees")}
          >
            <span className="nav-icon">♙</span>
            Mitarbeiter
          </button>

          <button
            className={`nav-button ${isActive("requests") ? "active" : ""}`}
            onClick={() => setView("requests")}
          >
            <span className="nav-icon">□</span>
            Freiwünsche
          </button>

          <button
            className={`nav-button ${isActive("generator") ? "active" : ""}`}
            onClick={() => setView("generator")}
          >
            <span className="nav-icon">✦</span>
            Generator
          </button>

          <button
            className={`nav-button ${isActive("catalog") ? "active" : ""}`}
            onClick={() => setView("catalog")}
          >
            <span className="nav-icon">◧</span>
            Schichten &amp; Positionen
          </button>

          <button
            className={`nav-button ${isActive("permissions") ? "active" : ""}`}
            onClick={() => setView("permissions")}
          >
            <span className="nav-icon">▦</span>
            Berechtigungsmatrix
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
              className="secondary-button"
              onClick={() => setView("generator")}
              title="Automatischen Planungsentwurf für den angezeigten Monat erstellen"
            >
              ✦ Automatisch planen
            </button>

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
                <section
                  className="weekly-hours-overview"
                  style={{
                    marginBottom: "10px",
                    padding: "8px 12px",
                    border: "1px solid #e4ddd2",
                    borderRadius: "10px",
                    background: "#fffdf9",
                  }}
                >
                  <div
                    style={{
                      marginBottom: "7px",
                      fontSize: "11px",
                      fontWeight: 800,
                      color: "#5f5549",
                      textTransform: "uppercase",
                      letterSpacing: "0.04em",
                    }}
                  >
                    Arbeitszeit · Woche {formatWeekRange(currentDate)}
                  </div>

                  <div
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      gap: "5px",
                    }}
                  >
                    {employees.map((employee) => {
                      const status = getWorktimeStatus(employee)

                      const background =
                        status.status === "over"
                          ? "#fff0ef"
                          : status.status === "warning"
                            ? "#fff7e7"
                            : status.status === "ok"
                              ? "#eef8f0"
                              : "#f7f3ec"

                      const border =
                        status.status === "over"
                          ? "#e3aaa5"
                          : status.status === "warning"
                            ? "#e8c98e"
                            : status.status === "ok"
                              ? "#b9d8bf"
                              : "#e4ddd2"

                      return (
                        <div
                          key={employee.id}
                          className="weekly-hours-item"
                          style={{
                            display: "inline-flex",
                            alignItems: "center",
                            gap: "7px",
                            padding: "4px 7px",
                            border: `1px solid ${border}`,
                            borderRadius: "7px",
                            background,
                            fontSize: "11px",
                            lineHeight: 1.2,
                          }}
                        >
                          <span style={{ fontWeight: 700 }}>
                            {employee.firstName} {employee.lastName}
                          </span>

                          <strong>
                            {status.target > 0
                              ? `${status.hours} / ${status.target} h`
                              : "—"}
                          </strong>
                        </div>
                      )
                    })}
                  </div>
                </section>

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
                        const request = getFreeRequest(employee.id, date)
                        const conflict = getFreeRequestConflict(employee.id, date)

                        return (
                          <button
                            className={`shift-cell ${day.weekend ? "weekend" : ""}`}
                            key={day.day}
                            type="button"
                            style={{
                              position: "relative",
                              background: shift ? SHIFT_COLORS[shift.shiftType] ?? "#e7e4de" : undefined,
                              boxShadow: conflict ? "inset 0 0 0 2px #c85a50" : undefined,
                            }}
                            onClick={() => openShiftEditor(employee.id, date)}
                            aria-label={`${employee.firstName} ${employee.lastName}, ${day.day}. ${shift?.shiftType ?? "kein Dienst"}${request ? `. Freiwunsch ${request.priority}` : ""}${conflict ? ". Konflikt" : ""}`}
                            title={
                              request
                                ? `${request.priority}: Frei${request.note ? ` – ${request.note}` : ""}${conflict ? " – KONFLIKT: bestehender Dienst" : ""}`
                                : shift?.shiftType ?? "Dienst auswählen"
                            }
                          >
                            {shift?.shiftType ?? "—"}

                            {request && (
                              <span
                                style={{
                                  position: "absolute",
                                  right: "3px",
                                  bottom: "3px",
                                  minWidth: "14px",
                                  height: "14px",
                                  display: "inline-flex",
                                  alignItems: "center",
                                  justifyContent: "center",
                                  padding: "0 3px",
                                  borderRadius: "999px",
                                  background:
                                    request.priority === "Fest"
                                      ? "#d96b61"
                                      : request.priority === "Wichtig"
                                        ? "#e6a24c"
                                        : "#eee7dc",
                                  color: request.priority === "Normal" ? "#705f4b" : "#ffffff",
                                  fontSize: "9px",
                                  fontWeight: 800,
                                  lineHeight: 1,
                                  pointerEvents: "none",
                                }}
                              >
                                F
                              </span>
                            )}

                            {conflict && (
                              <span
                                style={{
                                  position: "absolute",
                                  top: "2px",
                                  right: "2px",
                                  width: "7px",
                                  height: "7px",
                                  borderRadius: "50%",
                                  background: "#c85a50",
                                  border: "1px solid #ffffff",
                                  pointerEvents: "none",
                                }}
                              />
                            )}
                          </button>
                        )
                      })}
                    </div>
                  ))}

                  <div
                    className="schedule-grid coverage-row"
                    style={{
                      gridTemplateColumns: `155px repeat(${days.length}, minmax(36px, 1fr))`,
                    }}
                  >
                    <div
                      className="coverage-label"
                      title={`Tagesbedarf: Früh ${SHIFT_DEMAND["Früh"]} · Tag ${SHIFT_DEMAND["Tag"]} (nur Mo–Fr) · Spät ${SHIFT_DEMAND["Spät"]} · Nacht ${SHIFT_DEMAND["Nacht"]}`}
                    >
                      Besetzung
                      <small>Soll 9 Mo–Fr · 8 Sa/So</small>
                    </div>

                    {days.map((day) => {
                      const date = formatDate(day.day)
                      const coverage = getDayCoverage(date)
                      const assigned = coverage.reduce(
                        (sum, item) => sum + Math.min(item.assigned, item.required),
                        0,
                      )
                      const missing = coverage.filter(
                        (item) => item.assigned < item.required,
                      )
                      const over = coverage.some(
                        (item) => item.assigned > item.required,
                      )
                      const detail = coverage
                        .map(
                          (item) =>
                            `${item.shiftType} ${item.assigned}/${item.required}`,
                        )
                        .join(" · ")

                      return (
                        <div
                          key={day.day}
                          className={`coverage-cell ${missing.length > 0 ? "missing" : over ? "over" : "ok"}`}
                          title={`${day.day}. – ${detail}${missing.length > 0 ? ` – offen: ${missing.map((item) => `${item.shiftType} −${item.required - item.assigned}`).join(", ")}` : ""}`}
                          aria-label={`Besetzung ${day.day}.: ${detail}`}
                        >
                          {assigned}/{dailyDemandOn(date)}
                        </div>
                      )
                    })}
                  </div>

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
                    <span className="legend-dot day" />
                    Tag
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
                  <div style={{ marginLeft: "12px", fontWeight: 700 }}>
                    F = Freiwunsch
                  </div>
                  <div style={{ marginLeft: "12px", fontWeight: 700 }}>
                    ● = Konflikt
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

            {(() => {
              const request = getFreeRequest(selectedShift.employeeId, selectedShift.date)
              const current = getShift(selectedShift.employeeId, selectedShift.date)
              const conflict = getFreeRequestConflict(selectedShift.employeeId, selectedShift.date)

              if (!request) return null

              return (
                <div
                  style={{
                    marginBottom: "16px",
                    padding: "12px 14px",
                    borderRadius: "12px",
                    border: `1px solid ${conflict ? "#c85a50" : "#ded5c8"}`,
                    background: conflict ? "#fff0ee" : "#faf7f2",
                  }}
                >
                  <strong>Freiwunsch</strong>
                  <div style={{ marginTop: "4px" }}>
                    <b>{request.priority}</b> · Frei
                  </div>
                  {request.note && (
                    <div style={{ marginTop: "4px" }}>{request.note}</div>
                  )}
                  {conflict && (
                    <div style={{ marginTop: "8px", fontWeight: 700, color: "#b24b42" }}>
                      ⚠ Konflikt: Für diesen Tag ist bereits „{current?.shiftType}“ eingetragen.
                    </div>
                  )}
                </div>
              )
            })()}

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
