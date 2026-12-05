import { useCallback, useEffect, useMemo, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import "./App.css"
import EmployeeManagement, { type Employee } from "./components/EmployeeManagement"
import FreeRequests, {
  type FreeRequest,
} from "./components/FreeRequests"
import ScheduleGenerator from "./components/ScheduleGenerator"
import ShiftPositionManagement from "./components/ShiftPositionManagement"
import PermissionMatrixView from "./components/PermissionMatrixView"
import VacationPlanning from "./components/VacationPlanning"
import PlanningSettingsView from "./components/PlanningSettingsView"
import MonthMatrix, { type MatrixEmployee } from "./components/schedule/MonthMatrix"
import CoverageSummary from "./components/schedule/CoverageSummary"
import HoursSummary from "./components/schedule/HoursSummary"
import FairnessSummary from "./components/schedule/FairnessSummary"
import ScheduleLegend from "./components/schedule/ScheduleLegend"
import ExportDialog from "./components/schedule/ExportDialog"
import ShiftCellDialog from "./components/schedule/ShiftCellDialog"
import { cellKey, indexMonthView } from "./components/schedule/scheduleHelpers"
import { sortEmployeesByName } from "./lib/employeeOrder"
import "./components/schedule/MonthSchedule.css"
import { getMonthSchedule } from "./api/schedule"
import { updateStore, useUpdateState } from "./api/update"
import "./components/UpdateSection.css"
import ReleaseBanner from "./components/schedule/ReleaseBanner"
import { getCatalogOverview } from "./api/catalog"
import { getPermissionMatrix } from "./api/permissions"
import type { MonthView } from "./types/schedule"
import type { CatalogOverview, PermissionMatrix } from "./types/catalog"

type Shift = {
  id: string
  employeeId: string
  date: string
  shiftType: string
  note: string
  /** Position eines Arbeitsdienstes; Kürzel und Zeiten setzt das Backend. */
  positionId?: string | null
}

type View = "schedule" | "employees" | "requests" | "generator" | "catalog" | "permissions" | "vacation" | "settings"

function Planner() {
  const [view, setView] = useState<View>("schedule")
  // Rücksprung aus der Berechtigungsmatrix (Mitarbeiter oder Einstellungen).
  const [matrixBack, setMatrixBack] = useState<View>("employees")
  const [currentDate, setCurrentDate] = useState(new Date())
  const [employees, setEmployees] = useState<Employee[]>([])
  const [freeRequests, setFreeRequests] = useState<FreeRequest[]>([])
  const [shifts, setShifts] = useState<Shift[]>([])
  const [selectedShift, setSelectedShift] = useState<{ employeeId: string; date: string } | null>(null)
  const [databaseLoading, setDatabaseLoading] = useState(true)
  const [databaseError, setDatabaseError] = useState("")
  const [monthView, setMonthView] = useState<MonthView | null>(null)
  const [monthError, setMonthError] = useState("")
  const [catalog, setCatalog] = useState<CatalogOverview | null>(null)
  const [matrix, setMatrix] = useState<PermissionMatrix | null>(null)
  const [exportOpen, setExportOpen] = useState(false)
  const [cellBusy, setCellBusy] = useState(false)
  const [cellError, setCellError] = useState("")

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

  const updates = useUpdateState()

  // Sucht nur; installiert wird ausschließlich in den Einstellungen nach Bestätigung.
  useEffect(() => {
    void updateStore.startupCheck()
  }, [])

  useEffect(() => {
    const initializePlanning = async () => {
      try {
        const startupError = await invoke<string | null>("database_startup_error_command")
        if (startupError) {
          setDatabaseError(startupError)
          setDatabaseLoading(false)
          return
        }
      } catch (error) {
        setDatabaseError(String(error))
        setDatabaseLoading(false)
        return
      }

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
  const viewYear = currentDate.getFullYear()
  const viewMonth = currentDate.getMonth() + 1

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

  const goToCurrentMonth = () => setCurrentDate(new Date())

  // Monatsansicht: ein Backend-Aufruf je Monat bzw. nach jeder Änderung an
  // Diensten, Wünschen oder Mitarbeitern.
  useEffect(() => {
    if (view !== "schedule" || databaseLoading) return
    let cancelled = false
    getMonthSchedule(viewYear, viewMonth)
      .then((loaded) => {
        if (cancelled) return
        setMonthView(loaded)
        setMonthError("")
      })
      .catch((error) => {
        if (cancelled) return
        console.error("Monatsansicht konnte nicht geladen werden:", error)
        setMonthError(String(error))
      })
    return () => {
      cancelled = true
    }
  }, [view, databaseLoading, viewYear, viewMonth, shifts, freeRequests, employees])

  // Katalog und Berechtigungen für den Zelldialog (Positionsauswahl).
  useEffect(() => {
    if (view !== "schedule") return
    let cancelled = false
    Promise.all([getCatalogOverview(), getPermissionMatrix()])
      .then(([loadedCatalog, loadedMatrix]) => {
        if (cancelled) return
        setCatalog(loadedCatalog)
        setMatrix(loadedMatrix)
      })
      .catch((error) => console.error("Katalog konnte nicht geladen werden:", error))
    return () => {
      cancelled = true
    }
  }, [view])

  /** Zeilen: aktive Mitarbeiter sowie inaktive mit Einträgen im Monat. */
  const matrixEmployees = useMemo<MatrixEmployee[]>(() => {
    const withEntries = new Set(monthView?.cells.map((cell) => cell.employeeId))
    // Einheitliche Reihenfolge für alle Mitarbeiterbereiche des Dashboards
    // (Matrix, Wochenleiste, Soll/Ist): Familienname, Vorname, de-DE.
    return sortEmployeesByName(employees)
      .filter((employee) => employee.active || withEntries.has(employee.id))
      .map((employee) => ({
        id: employee.id,
        name: `${employee.firstName} ${employee.lastName}`.trim(),
        initials: `${employee.firstName.charAt(0)}${employee.lastName.charAt(0)}`,
        inactive: !employee.active,
      }))
  }, [employees, monthView])

  const monthIndex = useMemo(() => (monthView ? indexMonthView(monthView) : null), [monthView])

  // Nur der vollständig geladene, angezeigte Monat ist exportierbar.
  const exportReady =
    !monthError && matrixEmployees.length > 0 && monthView?.year === viewYear && monthView.month === viewMonth

  const getShift = (employeeId: string, date: string) =>
    shifts.find((shift) => shift.employeeId === employeeId && shift.date === date)

  const getFreeRequest = (employeeId: string, date: string) =>
    freeRequests.find(
      (request) => request.employeeId === employeeId && request.date === date,
    )

  const openShiftEditor = useCallback((employeeId: string, date: string) => {
    setSelectedShift({ employeeId, date })
    setCellError("")
  }, [])

  const closeShiftEditor = () => {
    if (cellBusy) return
    setSelectedShift(null)
    setCellError("")
  }

  /** Speichert Position oder Abwesenheit; Kürzel und Zeiten setzt das Backend. */
  const saveShift = async (shiftType: string, positionId: string | null) => {
    if (!selectedShift) return

    const existingShift = getShift(selectedShift.employeeId, selectedShift.date)
    const shift: Shift = {
      id: existingShift?.id ?? crypto.randomUUID(),
      employeeId: selectedShift.employeeId,
      date: selectedShift.date,
      shiftType,
      note: existingShift?.note ?? "",
      positionId,
    }

    setCellBusy(true)
    setCellError("")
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
      setCellError(String(error))
    } finally {
      setCellBusy(false)
    }
  }

  const deleteShift = async () => {
    if (!selectedShift) return

    const existingShift = getShift(selectedShift.employeeId, selectedShift.date)
    if (!existingShift) {
      setSelectedShift(null)
      return
    }

    setCellBusy(true)
    setCellError("")
    try {
      await invoke("delete_shift_command", { shiftId: existingShift.id })
      await loadShifts()
      setSelectedShift(null)
    } catch (error) {
      console.error("Dienst konnte nicht gelöscht werden:", error)
      setCellError(String(error))
    } finally {
      setCellBusy(false)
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
        onOpenMatrix={() => {
          setMatrixBack("employees")
          setView("permissions")
        }}
      />
    )
  }

  if (view === "permissions") {
    return <PermissionMatrixView onBack={() => setView(matrixBack)} />
  }

  if (view === "settings") {
    return (
      <PlanningSettingsView
        onBack={() => setView("schedule")}
        onOpenMatrix={() => {
          setMatrixBack("settings")
          setView("permissions")
        }}
      />
    )
  }

  if (view === "vacation") {
    return <VacationPlanning onBack={() => setView("schedule")} />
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
        onEditSchedule={(year, month) => {
          setCurrentDate(new Date(year, month - 1, 1))
          setView("schedule")
        }}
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
            className={`nav-button ${isActive("vacation") ? "active" : ""}`}
            onClick={() => setView("vacation")}
          >
            <span className="nav-icon">☀</span>
            Urlaubsplanung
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
            onClick={() => {
              setMatrixBack("employees")
              setView("permissions")
            }}
          >
            <span className="nav-icon">▦</span>
            Positionsfreigaben
          </button>

          <button
            className={`nav-button ${isActive("settings") ? "active" : ""}`}
            onClick={() => setView("settings")}
          >
            <span className="nav-icon">⚙</span>
            Einstellungen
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

        {updates.status === "available" && updates.available && (
          <div className="gen-callout info upd-banner" role="status">
            <span>Version {updates.available.version} ist verfügbar.</span>
            <button type="button" className="secondary-button" onClick={() => setView("settings")}>
              Ansehen
            </button>
          </div>
        )}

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
            <div className="sched-month-toolbar">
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

              <button className="secondary-button" onClick={goToCurrentMonth}>
                Aktueller Monat
              </button>

              <button
                className="secondary-button sched-export-open"
                onClick={() => setExportOpen(true)}
                disabled={!exportReady}
                title="Angezeigten Monat als Excel oder PDF exportieren"
              >
                ⤓ Exportieren
              </button>
            </div>

            <ReleaseBanner year={viewYear} month={viewMonth} refreshKey={shifts} />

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
            ) : monthError ? (
              <section className="empty-schedule">
                <div className="empty-icon">!</div>
                <h2>Monatsansicht konnte nicht geladen werden</h2>
                <p>{monthError}</p>
              </section>
            ) : !monthView ||
              monthView.year !== viewYear ||
              monthView.month !== viewMonth ? (
              <section className="empty-schedule">
                <div className="empty-icon">…</div>
                <h2>Monat wird geladen</h2>
              </section>
            ) : (
              <>
                <section className="sched-card">
                  <MonthMatrix
                    view={monthView}
                    employees={matrixEmployees}
                    onCellClick={openShiftEditor}
                  />

                  <button
                    className="add-employee-row"
                    onClick={() => setView("employees")}
                  >
                    <span className="add-employee-icon">+</span>
                    Mitarbeiter hinzufügen
                  </button>
                </section>

                <ScheduleLegend view={monthView} />

                <div className="sched-panels">
                  <CoverageSummary view={monthView} />
                  <HoursSummary view={monthView} employees={matrixEmployees} />
                  <FairnessSummary view={monthView} employees={matrixEmployees} />
                </div>
              </>
            )}
          </>
        )}
      </main>

      {exportOpen && exportReady && monthView && (
        <ExportDialog view={monthView} employees={matrixEmployees} onClose={() => setExportOpen(false)} />
      )}

      {selectedShift && (
        <ShiftCellDialog
          employeeId={selectedShift.employeeId}
          employeeActive={
            employees.find((employee) => employee.id === selectedShift.employeeId)?.active ?? false
          }
          employeeName={
            matrixEmployees.find((employee) => employee.id === selectedShift.employeeId)?.name ??
            selectedShift.employeeId
          }
          date={selectedShift.date}
          bankHoliday={monthView?.days.find((day) => day.date === selectedShift.date)?.bankHoliday}
          cell={monthIndex?.cells.get(cellKey(selectedShift.employeeId, selectedShift.date))}
          wish={getFreeRequest(selectedShift.employeeId, selectedShift.date)}
          catalog={catalog}
          matrix={matrix}
          busy={cellBusy}
          error={cellError}
          onSelectPosition={(positionId) => void saveShift("", positionId)}
          onSelectAbsence={(type) => void saveShift(type, null)}
          onRemove={() => void deleteShift()}
          onClose={closeShiftEditor}
          onBusyChange={setCellBusy}
          onSicknessSaved={async () => {
            await loadShifts()
            setSelectedShift(null)
          }}
        />
      )}
    </div>
  )
}

function App() {
  return <Planner />
}

export default App
