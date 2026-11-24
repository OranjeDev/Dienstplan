import { useCallback, useEffect, useMemo, useState } from "react"
import "./VacationPlanning.css"
import {
  addSpecialDay,
  cancelVacationEntry,
  createVacationEntry,
  deleteSpecialDay,
  getVacationOverview,
  previewVacation,
  setEmployeeWorkWeek,
  setHolidaySettings,
  setVacationEntitlement,
  updateVacationEntry,
} from "../api/vacation"
import { formatLongDate, toIsoDate } from "./schedule/scheduleHelpers"
import {
  FEDERAL_STATES,
  STATUS_LABEL,
  WEEKDAYS,
  formatDays,
  isWorkday,
  parseDays,
  setupSummary,
  summarizeDays,
  toggleWorkday,
} from "../lib/vacationView"
import type {
  EmployeeVacation,
  EntryInput,
  HolidayOptions,
  VacationOverview,
  VacationPreview,
  VacationStatus,
} from "../types/vacation"

type Props = { onBack: () => void }

const errorText = (error: unknown) => (typeof error === "string" ? error : error instanceof Error ? error.message : "Unbekannter Fehler")

type Draft = EntryInput & { isNew: boolean }

function VacationPlanning({ onBack }: Props) {
  const [year, setYear] = useState(() => new Date().getFullYear())
  const [overview, setOverview] = useState<VacationOverview | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [draft, setDraft] = useState<Draft | null>(null)
  const [specialDate, setSpecialDate] = useState("")
  const [specialName, setSpecialName] = useState("")

  const run = useCallback(async (task: () => Promise<VacationOverview>) => {
    setBusy(true)
    try {
      setOverview(await task())
      setError(null)
      return true
    } catch (cause) {
      setError(errorText(cause))
      return false
    } finally {
      setBusy(false)
    }
  }, [])

  useEffect(() => {
    void run(() => getVacationOverview(year))
  }, [year, run])

  const selected = useMemo(
    () => overview?.employees.find((employee) => employee.employeeId === selectedId) ?? null,
    [overview, selectedId],
  )

  const setup = useMemo(() => (overview ? setupSummary(overview) : null), [overview])

  function openNew(employee: EmployeeVacation) {
    const today = toIsoDate(new Date())
    setDraft({ id: "", isNew: true, employeeId: employee.employeeId, start: today, end: today, status: "planned", note: "" })
  }

  function openEdit(employee: EmployeeVacation, entryId: string) {
    const item = employee.entries.find((view) => view.entry.id === entryId)
    if (item) setDraft({ ...item.entry, isNew: false })
  }

  if (!overview) {
    return (
      <main className="employee-page vac-page">
        <div className="employee-page-header">
          <h1>Urlaubsplanung</h1>
          <div className="employee-page-actions">
            <button className="secondary-button" onClick={onBack}>
              ← Zurück
            </button>
          </div>
        </div>
        {error ? <p className="vac-error" role="alert">{error}</p> : <p>Wird geladen …</p>}
      </main>
    )
  }

  if (!setup) return null
  const options = overview.settings.options
  const setState = (state: string | null, next: HolidayOptions) => run(() => setHolidaySettings(year, state, next))

  return (
    <main className="employee-page vac-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">PERSONALVERWALTUNG</span>
          <h1>Urlaubsplanung</h1>
          <p>
            Urlaubstage werden nach der vertraglichen Arbeitswoche des Mitarbeiters berechnet – nie aus dem Dienstplan
            eines Monats. Genehmigter Urlaub ist eine feste Abwesenheit: Der Generator plant in dieser Zeit keine
            Dienste, und jeder gezählte Urlaubstag wird mit 8 Stunden gutgeschrieben (Monatsziel 176 h bleibt
            unverändert). Vorgemerkter Urlaub ist nur eine Anzeige ohne Wirkung auf die Planung.
          </p>
        </div>
        <div className="employee-page-actions">
          <button className="secondary-button" onClick={() => setYear(year - 1)} disabled={busy}>
            ‹
          </button>
          <strong className="vac-year">{year}</strong>
          <button className="secondary-button" onClick={() => setYear(year + 1)} disabled={busy}>
            ›
          </button>
          <button className="secondary-button" onClick={onBack}>
            ← Zurück
          </button>
        </div>
      </div>

      {error && (
        <p className="vac-error" role="alert">
          {error}
        </p>
      )}

      <section className="vac-card" aria-label="Einrichtung">
        <h2>Einrichtung</h2>
        <p>
          <strong>
            {setup.complete} von {setup.active}
          </strong>{" "}
          aktiven Mitarbeitern sind vollständig eingerichtet. Es werden keine Werte geraten oder automatisch ergänzt.
        </p>
        <ul className="vac-setup">
          <li className={setup.regionMissing ? "vac-setup-missing" : "vac-setup-ok"}>
            <strong>
              {setup.regionMissing
                ? "Feiertagsregion fehlt"
                : "Feiertagsregion: " + (overview.settings.stateName ?? overview.settings.state)}
            </strong>
            {setup.regionMissing && (
              <span>
                {" "}
                – Ohne Bundesland gibt es keine gesetzlichen Feiertage; Urlaubstage auf Feiertagen würden fälschlich
                mitgezählt. Bitte unten das Bundesland des Betriebs wählen.
              </span>
            )}
          </li>
          {setup.groups.map((group) => (
            <li key={group.key} className="vac-setup-missing">
              <strong>
                {group.title} ({group.names.length})
              </strong>{" "}
              – {group.explanation}
              <div className="vac-setup-names">{group.names.join(", ")}</div>
            </li>
          ))}
          {!setup.regionMissing && setup.groups.length === 0 && (
            <li className="vac-setup-ok">
              <strong>Vollständig eingerichtet</strong>
            </li>
          )}
        </ul>
      </section>

      {overview.issues.length > 0 && (
        <section className="vac-card vac-issues" aria-label="Konsistenzprüfung">
          <h2>Auffälligkeiten ({overview.issues.length})</h2>
          <ul>
            {overview.issues.map((issue, index) => (
              <li key={index}>
                <strong>{overview.employees.find((e) => e.employeeId === issue.employeeId)?.name ?? "—"}:</strong>{" "}
                {issue.message}
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="vac-card" aria-label="Feiertage">
        <h2>Feiertage</h2>
        <div className="vac-row">
          <label>
            Bundesland des Betriebs
            <select
              value={overview.settings.state ?? ""}
              disabled={busy}
              onChange={(event) => void setState(event.target.value || null, options)}
            >
              <option value="">nicht festgelegt</option>
              {FEDERAL_STATES.map((state) => (
                <option key={state.code} value={state.code}>
                  {state.name}
                </option>
              ))}
            </select>
          </label>
          {(
            [
              ["augsburgPeaceFestival", "Augsburger Friedensfest (nur Stadt Augsburg)", "BY"],
              ["bavariaAssumption", "Mariä Himmelfahrt (Bayern, Gemeinden mit überwiegend katholischer Bevölkerung)", "BY"],
              ["corpusChristiRegional", "Fronleichnam (Gemeinden in Sachsen/Thüringen)", ["SN", "TH"]],
            ] as [keyof HolidayOptions, string, string | string[]][]
          ).map(([key, label, states]) => {
            const relevant = overview.settings.state != null && [states].flat().includes(overview.settings.state)
            return (
              <label key={key} className={`vac-check ${relevant ? "" : "vac-disabled"}`}>
                <input
                  type="checkbox"
                  checked={options[key]}
                  disabled={busy || !relevant}
                  onChange={(event) => void setState(overview.settings.state, { ...options, [key]: event.target.checked })}
                />
                {label}
              </label>
            )
          })}
        </div>
        <p className="vac-hint">
          Die Feiertage werden regelbasiert berechnet (Ostersonntag nach gültiger Formel, Landesregeln mit Gültigkeit ab
          Einführungsjahr; unterstützt 2017–2100). Regionale Feiertage gelten nur, wenn der Betrieb in einer solchen
          Gemeinde liegt – daher standardmäßig aus.
        </p>

        {overview.holidays.length > 0 && (
          <ul className="vac-holidays">
            {overview.holidays.map((holiday) => (
              <li key={holiday.date + holiday.key} className="vac-holiday">
                <span className="vac-holiday-date">{formatLongDate(holiday.date)}</span> {holiday.name}
                {holiday.regional && <small> (regional)</small>}
              </li>
            ))}
          </ul>
        )}

        <h3>Betriebliche Sondertage</h3>
        <p className="vac-hint">
          Eigene Sondertage (z. B. einmalige Feiertage oder Betriebsruhetage) sind von gesetzlichen Feiertagen getrennt
          und werden nicht vom Urlaub abgezogen oder in der Feiertagsfairness gezählt.
        </p>
        <ul className="vac-holidays">
          {overview.specialDays.map((day) => (
            <li key={day.id}>
              <span className="vac-holiday-date">{formatLongDate(day.date)}</span> {day.name}{" "}
              <button
                className="vac-link"
                disabled={busy}
                onClick={() => void run(() => deleteSpecialDay(year, day.id))}
              >
                entfernen
              </button>
            </li>
          ))}
        </ul>
        <div className="vac-row">
          <input type="date" value={specialDate} onChange={(event) => setSpecialDate(event.target.value)} aria-label="Datum des Sondertags" />
          <input
            type="text"
            value={specialName}
            placeholder="Bezeichnung"
            onChange={(event) => setSpecialName(event.target.value)}
            aria-label="Bezeichnung des Sondertags"
          />
          <button
            className="secondary-button"
            disabled={busy || !specialDate || !specialName.trim()}
            onClick={async () => {
              if (await run(() => addSpecialDay(year, specialDate, specialName.trim(), ""))) {
                setSpecialDate("")
                setSpecialName("")
              }
            }}
          >
            Sondertag hinzufügen
          </button>
        </div>
      </section>

      <section className="vac-card" aria-label="Jahresübersicht">
        <h2>Jahresübersicht {year}</h2>
        <div className="vac-scroll">
          <table className="vac-table">
            <thead>
              <tr>
                <th scope="col">Mitarbeiter</th>
                <th scope="col">Vertrag</th>
                <th scope="col">Arbeitstage je Woche</th>
                <th scope="col">Anspruch</th>
                <th scope="col">Übertrag</th>
                <th scope="col">genommen</th>
                <th scope="col">genehmigt (kommend)</th>
                <th scope="col">vorgemerkt</th>
                <th scope="col">Rest</th>
                <th scope="col" />
              </tr>
            </thead>
            <tbody>
              {overview.employees.map((employee) => (
                <EmployeeRow
                  key={employee.employeeId}
                  employee={employee}
                  year={year}
                  busy={busy}
                  selected={employee.employeeId === selectedId}
                  onSelect={() => setSelectedId(employee.employeeId === selectedId ? null : employee.employeeId)}
                  onNew={() => openNew(employee)}
                  run={run}
                />
              ))}
            </tbody>
          </table>
        </div>
        <p className="vac-hint">
          Rest = Anspruch + Übertrag − genommen − genehmigter kommender Urlaub. Vorgemerkter Urlaub wird nicht
          abgezogen. „–“ bedeutet: nicht berechenbar, weil der Anspruch nicht eingetragen ist.
        </p>
      </section>

      {selected && (
        <section className="vac-card" aria-label={`Urlaubseinträge ${selected.name}`}>
          <h2>
            Urlaubseinträge – {selected.name} <small>({selected.workWeekLabel || "Arbeitswoche nicht festgelegt"})</small>
          </h2>
          {selected.entries.length === 0 && <p>Keine Einträge in diesem Jahr.</p>}
          {selected.entries.map((item) => {
            const summary = summarizeDays(item.days)
            return (
              <details key={item.entry.id} className={`vac-entry vac-status-${item.entry.status}`}>
                <summary>
                  <strong>
                    {formatLongDate(item.entry.start)} – {formatLongDate(item.entry.end)}
                  </strong>{" "}
                  · <span className="vac-badge">{STATUS_LABEL[item.entry.status]}</span> ·{" "}
                  {item.counted == null ? "nicht berechenbar" : `${formatDays(item.counted)} Urlaubstage`}
                  {item.error && <span className="vac-error"> · {item.error}</span>}
                </summary>
                <p className="vac-hint">
                  {summary.counted} gezählt · {summary.holidayOnWorkday} Feiertag(e) auf Arbeitstag (nicht abgezogen) ·{" "}
                  {summary.notWorkday} arbeitsfrei laut Vertrag · {summary.holidayOnFreeDay} Feiertag(e) auf freiem Tag
                </p>
                <ul className="vac-days">
                  {item.days.map((day) => (
                    <li key={day.date} className={day.counted ? "vac-day-counted" : "vac-day-skipped"}>
                      <span className="vac-day-date">{formatLongDate(day.date)}</span>{" "}
                      <span>{day.counted ? "zählt" : "zählt nicht"}</span> – {day.explanation}
                    </li>
                  ))}
                </ul>
                <div className="vac-row">
                  <button className="secondary-button" disabled={busy} onClick={() => openEdit(selected, item.entry.id)}>
                    Bearbeiten
                  </button>
                  {item.entry.status !== "cancelled" && (
                    <button
                      className="secondary-button"
                      disabled={busy}
                      onClick={() => {
                        if (window.confirm("Diesen Urlaub stornieren? Die Abwesenheit entfällt im Dienstplan.")) {
                          void run(() => cancelVacationEntry(year, item.entry.id))
                        }
                      }}
                    >
                      Stornieren
                    </button>
                  )}
                </div>
              </details>
            )
          })}
        </section>
      )}

      {draft && (
        <EntryDialog
          draft={draft}
          employeeName={overview.employees.find((e) => e.employeeId === draft.employeeId)?.name ?? ""}
          onChange={setDraft}
          onClose={() => setDraft(null)}
          onSave={async () => {
            const input: EntryInput = { ...draft }
            const ok = await run(() => (draft.isNew ? createVacationEntry(year, input) : updateVacationEntry(year, input)))
            if (ok) setDraft(null)
          }}
          error={error}
          busy={busy}
        />
      )}
    </main>
  )
}

type RowProps = {
  employee: EmployeeVacation
  year: number
  busy: boolean
  selected: boolean
  onSelect: () => void
  onNew: () => void
  run: (task: () => Promise<VacationOverview>) => Promise<boolean>
}

function EmployeeRow({ employee, year, busy, selected, onSelect, onNew, run }: RowProps) {
  const [entitlement, setEntitlement] = useState(employee.balance.entitlement == null ? "" : String(employee.balance.entitlement))
  const [carry, setCarry] = useState(employee.balance.carryOver == null ? "" : String(employee.balance.carryOver))
  useEffect(() => {
    setEntitlement(employee.balance.entitlement == null ? "" : String(employee.balance.entitlement))
    setCarry(employee.balance.carryOver == null ? "" : String(employee.balance.carryOver))
  }, [employee.balance.entitlement, employee.balance.carryOver, year])

  const save = () => {
    const parsedEntitlement = parseDays(entitlement)
    const parsedCarry = parseDays(carry)
    if (parsedEntitlement === undefined || parsedCarry === undefined) return
    if (parsedEntitlement === employee.balance.entitlement && parsedCarry === employee.balance.carryOver) return
    void run(() => setVacationEntitlement(year, employee.employeeId, parsedEntitlement, parsedCarry))
  }

  const balance = employee.balance
  return (
    <tr className={`${employee.active ? "" : "vac-inactive"} ${selected ? "vac-selected" : ""}`}>
      <th scope="row">
        <button className="vac-link" onClick={onSelect} aria-expanded={selected}>
          {employee.name}
        </button>
        {!employee.active && <small> (inaktiv)</small>}
      </th>
      <td>
        {employee.contractType}
        <small> · {formatDays(employee.weeklyHours)} h</small>
      </td>
      <td>
        <div className="vac-weekdays" role="group" aria-label={`Arbeitstage ${employee.name}`}>
          {WEEKDAYS.map((label, index) => (
            <button
              key={label}
              type="button"
              className={`vac-weekday ${isWorkday(employee.workWeek, index) ? "on" : ""}`}
              aria-pressed={isWorkday(employee.workWeek, index)}
              disabled={busy}
              onClick={() => {
                const next = toggleWorkday(employee.workWeek, index)
                void run(() => setEmployeeWorkWeek(year, employee.employeeId, next === 0 ? null : next))
              }}
            >
              {label}
            </button>
          ))}
        </div>
        {!employee.workWeekSet && <small className="vac-missing">nicht festgelegt</small>}
      </td>
      <td>
        <input
          className="vac-number"
          inputMode="decimal"
          value={entitlement}
          onChange={(event) => setEntitlement(event.target.value)}
          onBlur={save}
          aria-label={`Urlaubsanspruch ${employee.name}`}
          placeholder="–"
          disabled={busy}
        />
      </td>
      <td>
        <input
          className="vac-number"
          inputMode="decimal"
          value={carry}
          onChange={(event) => setCarry(event.target.value)}
          onBlur={save}
          aria-label={`Resturlaub aus dem Vorjahr ${employee.name}`}
          placeholder="–"
          disabled={busy}
        />
      </td>
      <td>{balance.taken}</td>
      <td>{balance.approvedUpcoming}</td>
      <td>{balance.planned}</td>
      <td className={balance.remaining != null && balance.remaining < 0 ? "vac-negative" : undefined}>
        <strong>{formatDays(balance.remaining)}</strong>
      </td>
      <td>
        <button className="secondary-button" onClick={onNew} disabled={busy || !employee.workWeekSet}
          title={employee.workWeekSet ? "Urlaub eintragen" : "Zuerst die Arbeitstage festlegen"}>
          + Urlaub
        </button>
      </td>
    </tr>
  )
}

type DialogProps = {
  draft: Draft
  employeeName: string
  onChange: (draft: Draft) => void
  onClose: () => void
  onSave: () => void
  error: string | null
  busy: boolean
}

function EntryDialog({ draft, employeeName, onChange, onClose, onSave, error, busy }: DialogProps) {
  const [preview, setPreview] = useState<VacationPreview | null>(null)
  const [previewError, setPreviewError] = useState<string | null>(null)

  useEffect(() => {
    if (!draft.start || !draft.end) return
    let cancelled = false
    previewVacation(draft.employeeId, draft.start, draft.end, draft.isNew ? null : draft.id)
      .then((result) => {
        if (!cancelled) {
          setPreview(result)
          setPreviewError(null)
        }
      })
      .catch((cause) => {
        if (!cancelled) {
          setPreview(null)
          setPreviewError(errorText(cause))
        }
      })
    return () => {
      cancelled = true
    }
  }, [draft.employeeId, draft.start, draft.end, draft.id, draft.isNew])

  const summary = preview ? summarizeDays(preview.calculation.days) : null
  const approvalBlocked = draft.status === "approved" && (preview?.conflicts.length ?? 0) > 0
  const blocked = previewError != null || (preview?.overlaps.length ?? 0) > 0 || approvalBlocked

  return (
    <div className="vac-backdrop" role="presentation">
      <div className="vac-dialog" role="dialog" aria-modal="true" aria-label="Urlaub erfassen">
        <h2>{draft.isNew ? "Urlaub eintragen" : "Urlaub bearbeiten"} – {employeeName}</h2>
        <div className="vac-row">
          <label>
            Von
            <input
              type="date"
              value={draft.start}
              onChange={(event) => onChange({ ...draft, start: event.target.value, end: draft.end < event.target.value ? event.target.value : draft.end })}
            />
          </label>
          <label>
            Bis
            <input type="date" value={draft.end} min={draft.start} onChange={(event) => onChange({ ...draft, end: event.target.value })} />
          </label>
          <label>
            Status
            <select value={draft.status} onChange={(event) => onChange({ ...draft, status: event.target.value as VacationStatus })}>
              <option value="planned">vorgemerkt (nur Anzeige)</option>
              <option value="approved">genehmigt (feste Abwesenheit)</option>
              {!draft.isNew && draft.status === "cancelled" && <option value="cancelled">storniert</option>}
            </select>
          </label>
        </div>
        <label className="vac-block">
          Notiz
          <input type="text" value={draft.note} onChange={(event) => onChange({ ...draft, note: event.target.value })} />
        </label>

        {previewError && <p className="vac-error" role="alert">{previewError}</p>}
        {preview && summary && (
          <div className="vac-preview" aria-live="polite">
            <p>
              <strong>{preview.calculation.counted} Urlaubstage</strong> bei {preview.workWeekLabel} · {summary.holidayOnWorkday} Feiertag(e) auf
              Arbeitstag, {summary.notWorkday} arbeitsfreie Tage, {summary.holidayOnFreeDay} Feiertag(e) auf freiem Tag (nicht
              gezählt). Gutschrift im Dienstplan: {preview.calculation.counted} × 8 h.
            </p>
            {!preview.holidaysConfigured && (
              <p className="vac-warning">Kein Bundesland festgelegt – Feiertage sind in dieser Berechnung nicht berücksichtigt.</p>
            )}
            {preview.overlaps.length > 0 && (
              <p className="vac-error" role="alert">
                Überschneidung mit vorhandenem Urlaub: {preview.overlaps.map((o) => `${formatLongDate(o.start)}–${formatLongDate(o.end)}`).join(", ")}
              </p>
            )}
            {preview.conflicts.length > 0 && (
              <div className="vac-warning">
                Bereits eingetragene Dienste/Abwesenheiten im Zeitraum –{" "}
                {draft.status === "approved"
                  ? "so kann der Urlaub nicht genehmigt werden. Bitte diese Einträge zuerst im Dienstplan ändern oder löschen (es wird nichts automatisch gelöscht) oder den Urlaub nur vormerken:"
                  : "als „vorgemerkt“ möglich; genehmigt werden kann der Urlaub erst ohne diese Einträge:"}
                <ul>{preview.conflicts.map((conflict) => <li key={conflict}>{conflict}</li>)}</ul>
              </div>
            )}
            <ul className="vac-days">
              {preview.calculation.days.map((day) => (
                <li key={day.date} className={day.counted ? "vac-day-counted" : "vac-day-skipped"}>
                  <span className="vac-day-date">{formatLongDate(day.date)}</span> {day.counted ? "zählt" : "zählt nicht"} – {day.explanation}
                </li>
              ))}
            </ul>
          </div>
        )}

        {error && (
          <p className="vac-error" role="alert">
            {error}
          </p>
        )}
        <div className="vac-row vac-actions">
          <button className="secondary-button" onClick={onClose}>
            Abbrechen
          </button>
          <button className="primary-button" onClick={onSave} disabled={busy || blocked || !preview}>
            Speichern
          </button>
        </div>
      </div>
    </div>
  )
}

export default VacationPlanning
