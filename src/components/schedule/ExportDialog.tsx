import { useState } from "react"
import { revealItemInDir } from "@tauri-apps/plugin-opener"
import { saveSchedulePdf, saveScheduleXlsx } from "../../api/export"
import { getMonthReleases } from "../../api/release"
import {
  buildMonthExport,
  buildPersonalExport,
  exportFileName,
  monthLabel,
  releaseStatusText,
  type ExportFormat,
  type ExportScope,
} from "../../lib/scheduleExport"
import { monthPdf, personalPdf, renderPdf } from "../../lib/schedulePdf"
import { monthWorkbook, personalWorkbook } from "../../lib/scheduleWorkbook"
import type { MonthView } from "../../types/schedule"
import type { MatrixEmployee } from "./MonthMatrix"

type Props = {
  view: MonthView
  employees: MatrixEmployee[]
  onClose: () => void
}

type Option<T> = { value: T; label: string; hint: string }

const SCOPES: Option<ExportScope>[] = [
  { value: "month", label: "Monatsplan", hint: "alle Mitarbeiter und Dienste" },
  { value: "employee", label: "Persönlicher Dienstplan", hint: "ein ausgewählter Mitarbeiter" },
]
const FORMATS: Option<ExportFormat>[] = [
  { value: "xlsx", label: "Excel", hint: ".xlsx zum Weiterbearbeiten" },
  { value: "pdf", label: "PDF", hint: "druckfertig, A4" },
]

type OptionGroupProps<T> = {
  legend: string
  name: string
  options: Option<T>[]
  value: T
  disabled: boolean
  onChange: (value: T) => void
}

function OptionGroup<T extends string>({ legend, name, options, value, disabled, onChange }: OptionGroupProps<T>) {
  return (
    <fieldset className="sched-export-group" disabled={disabled}>
      <legend>{legend}</legend>
      {options.map((option) => (
        <label key={option.value} className={`sched-export-option ${value === option.value ? "active" : ""}`}>
          <input type="radio" name={name} checked={value === option.value} onChange={() => onChange(option.value)} />
          <span>
            <strong>{option.label}</strong>
            <small>{option.hint}</small>
          </span>
        </label>
      ))}
    </fieldset>
  )
}

/** Export des angezeigten Monats; liest nur vorhandene Plandaten. */
function ExportDialog({ view, employees, onClose }: Props) {
  const [scope, setScope] = useState<ExportScope>("month")
  const [format, setFormat] = useState<ExportFormat>("pdf")
  const [employeeId, setEmployeeId] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [savedPath, setSavedPath] = useState("")

  const employee = employees.find((item) => item.id === employeeId)
  const incomplete = scope === "employee" && !employee

  const resetResult = () => {
    setError("")
    setSavedPath("")
  }

  const runExport = async () => {
    setBusy(true)
    resetResult()
    try {
      // Ein nicht lesbarer Freigabestatus wird im Export als solcher ausgewiesen.
      const releases = await getMonthReleases(view.year, view.month).catch(() => null)
      const input = { view, employees, releaseStatus: releaseStatusText(releases), createdAt: new Date() }

      let path: string | null
      if (scope === "employee") {
        const data = buildPersonalExport(input, employeeId)
        const fileName = exportFileName(view, format, employee?.name)
        path =
          format === "xlsx"
            ? await saveScheduleXlsx(fileName, personalWorkbook(data))
            : await saveSchedulePdf(fileName, await renderPdf(personalPdf(data)))
      } else {
        const data = buildMonthExport(input)
        const fileName = exportFileName(view, format)
        path =
          format === "xlsx"
            ? await saveScheduleXlsx(fileName, monthWorkbook(data))
            : await saveSchedulePdf(fileName, await renderPdf(monthPdf(data)))
      }
      setSavedPath(path ?? "")
    } catch (cause) {
      console.error("Export fehlgeschlagen:", cause)
      setError(cause instanceof Error ? cause.message : String(cause))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div
      className="sched-modal-backdrop"
      role="presentation"
      onMouseDown={(event) => event.currentTarget === event.target && !busy && onClose()}
    >
      <section className="sched-modal" role="dialog" aria-modal="true" aria-labelledby="sched-export-title">
        <div className="sched-modal-head">
          <div>
            <div className="sched-eyebrow">EXPORT</div>
            <h2 id="sched-export-title">Dienstplan {monthLabel(view.year, view.month)}</h2>
          </div>
          <button className="sched-modal-close" type="button" onClick={onClose} disabled={busy} aria-label="Schließen">
            ×
          </button>
        </div>

        <OptionGroup
          legend="Ansicht"
          name="export-scope"
          options={SCOPES}
          value={scope}
          disabled={busy}
          onChange={(value) => {
            setScope(value)
            resetResult()
          }}
        />

        {scope === "employee" && (
          <label className="sched-export-employee">
            Mitarbeiter
            <select
              value={employeeId}
              disabled={busy}
              onChange={(event) => {
                setEmployeeId(event.target.value)
                resetResult()
              }}
            >
              <option value="">Bitte auswählen …</option>
              {employees.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                  {item.inactive ? " (inaktiv)" : ""}
                </option>
              ))}
            </select>
          </label>
        )}

        <OptionGroup
          legend="Format"
          name="export-format"
          options={FORMATS}
          value={format}
          disabled={busy}
          onChange={(value) => {
            setFormat(value)
            resetResult()
          }}
        />

        {error && (
          <div className="sched-error" role="alert">
            {error}
          </div>
        )}
        {savedPath && (
          <div className="sched-export-saved" role="status">
            <span>Gespeichert: {savedPath}</span>
            <button
              type="button"
              className="secondary-button"
              onClick={() => void revealItemInDir(savedPath).catch((cause) => setError(String(cause)))}
            >
              Im Ordner anzeigen
            </button>
          </div>
        )}

        <div className="sched-modal-actions">
          <button className="secondary-button" type="button" disabled={busy} onClick={onClose}>
            {savedPath ? "Schließen" : "Abbrechen"}
          </button>
          <button
            className="primary-button sched-export-run"
            type="button"
            disabled={busy || incomplete}
            onClick={() => void runExport()}
          >
            {busy ? "Bitte warten …" : "Exportieren"}
          </button>
        </div>
      </section>
    </div>
  )
}

export default ExportDialog
