import { useState } from "react"
import { recordSickness } from "../../api/sickness"
import { CONFLICT_EFFECT_LABEL, calendarDayCount, sicknessRangeError } from "../../lib/sicknessView"
import type { SicknessConflict, SicknessResult } from "../../types/sickness"
import { formatLongDate } from "./scheduleHelpers"

type Props = {
  employeeId: string
  employeeName: string
  /** Vorbelegung des ersten Krankheitstags. */
  date: string
  busy: boolean
  onBusyChange: (busy: boolean) => void
  onSaved: () => Promise<void>
}

type Pending = Exclude<SicknessResult, { status: "saved" }>

/** Krankheitszeitraum eintragen; bei Konflikten erst nach Bestätigung. */
function SicknessRange({ employeeId, employeeName, date, busy, onBusyChange, onSaved }: Props) {
  const [start, setStart] = useState(date)
  const [end, setEnd] = useState("")
  const [pending, setPending] = useState<Pending | null>(null)
  const [error, setError] = useState("")
  const rangeError = sicknessRangeError(start, end)

  const submit = async (confirmed: SicknessConflict[] | null) => {
    onBusyChange(true)
    setError("")
    try {
      const result = await recordSickness(employeeId, start, end, confirmed)
      if (result.status === "saved") {
        setPending(null)
        await onSaved()
      } else {
        setPending(result)
      }
    } catch (cause) {
      console.error("Krankmeldung konnte nicht gespeichert werden:", cause)
      setPending(null)
      setError(String(cause))
    } finally {
      onBusyChange(false)
    }
  }

  return (
    <>
      <div className="sched-field-title">Krankheitszeitraum</div>
      <p className="sched-hint">Trägt alle Kalendertage ein, auch Wochenenden und freie Tage.</p>
      <div className="sched-range">
        <label>
          Erster Krankheitstag
          <input type="date" value={start} disabled={busy} onChange={(event) => setStart(event.target.value)} />
        </label>
        <label>
          Letzter Krankheitstag
          <input type="date" value={end} min={start} disabled={busy} onChange={(event) => setEnd(event.target.value)} />
        </label>
        <button
          className="secondary-button"
          type="button"
          disabled={busy || Boolean(rangeError)}
          onClick={() => void submit(null)}
        >
          Zeitraum eintragen
        </button>
      </div>
      {start && end && rangeError && <div className="sched-error">{rangeError}</div>}
      {error && <div className="sched-error" role="alert">{error}</div>}

      {pending && (
        <div className="sched-modal-backdrop" role="presentation">
          <section className="sched-modal" role="alertdialog" aria-modal="true" aria-labelledby="sched-sick-title">
            <h2 id="sched-sick-title">
              {pending.status === "blocked" ? "Krankmeldung nicht möglich" : "Vorhandene Abwesenheiten und Einträge"}
            </h2>
            <p>
              {employeeName}: {formatLongDate(start)} bis {formatLongDate(end)} ({calendarDayCount(start, end)}{" "}
              Kalendertage)
            </p>
            <ul className="sched-range-conflicts">
              {pending.conflicts.map((conflict) => (
                <li key={`${conflict.date}|${conflict.label}`}>
                  {formatLongDate(conflict.date)}: <strong>{conflict.label}</strong> –{" "}
                  {CONFLICT_EFFECT_LABEL[conflict.effect]}
                </li>
              ))}
            </ul>
            <p className="sched-hint">
              {pending.status === "blocked"
                ? "Es wurde nichts geändert. Bitte den genehmigten Urlaub zuerst in der Urlaubsplanung ändern oder stornieren."
                : "Beim Fortfahren wird der gesamte Zeitraum als krank eingetragen. Ersetzte Dienste verlieren Position und Zeiten."}
            </p>
            <div className="sched-modal-actions">
              <button className="secondary-button" type="button" disabled={busy} onClick={() => setPending(null)}>
                {pending.status === "blocked" ? "Schließen" : "Abbrechen"}
              </button>
              {pending.status === "needsConfirmation" && (
                <button
                  className="primary-button"
                  type="button"
                  disabled={busy}
                  onClick={() => void submit(pending.conflicts)}
                >
                  Bestätigen und fortfahren
                </button>
              )}
            </div>
          </section>
        </div>
      )}
    </>
  )
}

export default SicknessRange
