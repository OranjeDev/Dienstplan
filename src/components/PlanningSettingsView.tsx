import { useEffect, useMemo, useState } from "react"
import "./ShiftPositionManagement.css"
import "./PlanningSettingsView.css"
import * as api from "../api/settings"
import type { PlanningSettings, PlanningSettingsOverview } from "../types/settings"
import ConfirmDialog from "./generator/ConfirmDialog"
import HolidaySettingsSection from "./HolidaySettingsSection"
import UpdateSection from "./UpdateSection"
import {
  DAY_KEYS,
  DAY_LABEL,
  type DayKey,
  type SettingsForm,
  eligibilityHint,
  freeDaysLabel,
  fromForm,
  liveMaxDemand,
  ruleConflicts,
  sameSettings,
  toForm,
} from "../lib/settingsView"

type Props = {
  onBack: () => void
  onOpenMatrix: () => void
}

type Pending = { kind: "save"; settings: PlanningSettings } | { kind: "reset" }

const formatHours = (hours: number) => `${hours.toLocaleString("de-DE", { maximumFractionDigits: 2 })} h`

/** Einstellungsseite: Planungseinstellungen des positionsbasierten Modells 2. */
function PlanningSettingsView({ onBack, onOpenMatrix }: Props) {
  const [overview, setOverview] = useState<PlanningSettingsOverview | null>(null)
  const [form, setForm] = useState<SettingsForm | null>(null)
  const [loadError, setLoadError] = useState("")
  const [notice, setNotice] = useState<{ kind: "success" | "error"; text: string } | null>(null)
  const [pending, setPending] = useState<Pending | null>(null)
  const [busy, setBusy] = useState(false)

  const adopt = (loaded: PlanningSettingsOverview) => {
    setOverview(loaded)
    setForm(toForm(loaded))
  }

  useEffect(() => {
    api
      .getPlanningSettings()
      .then(adopt)
      .catch((error) => setLoadError(String(error)))
  }, [])

  // Live-Auswertung des Formulars: Fehler oder die resultierenden Einstellungen.
  const parsed = useMemo(() => {
    if (!form || !overview) return null
    try {
      return { settings: fromForm(form, overview.positions, overview.maxStaffing), error: "" }
    } catch (error) {
      return { settings: null, error: error instanceof Error ? error.message : String(error) }
    }
  }, [form, overview])

  const dirty = Boolean(overview && parsed?.settings && !sameSettings(parsed.settings, overview.settings))
  const formChanged = Boolean(overview && form && JSON.stringify(form) !== JSON.stringify(toForm(overview)))

  const update = (patch: Partial<SettingsForm>) => setForm((previous) => (previous ? { ...previous, ...patch } : previous))

  const updateStaffing = (positionId: string, key: DayKey, value: string) =>
    setForm((previous) =>
      previous
        ? {
            ...previous,
            staffing: { ...previous.staffing, [positionId]: { ...previous.staffing[positionId], [key]: value } },
          }
        : previous,
    )

  const run = async (task: () => Promise<PlanningSettingsOverview>, success: string) => {
    setBusy(true)
    setNotice(null)
    try {
      adopt(await task())
      setNotice({ kind: "success", text: success })
    } catch (error) {
      setNotice({ kind: "error", text: String(error) })
    } finally {
      setBusy(false)
      setPending(null)
    }
  }

  if (loadError) {
    return (
      <main className="employee-page">
        <section className="empty-schedule">
          <div className="empty-icon">!</div>
          <h2>Einstellungen konnten nicht geladen werden</h2>
          <p>{loadError}</p>
          <div className="set-actions">
            <button className="secondary-button" onClick={onBack}>
              ← Dienstplan
            </button>
            <button
              className="secondary-button"
              disabled={busy}
              onClick={() => {
                setBusy(true)
                api
                  .resetPlanningSettings()
                  .then((loaded) => {
                    adopt(loaded)
                    setLoadError("")
                    setNotice({ kind: "success", text: "Standardwerte wiederhergestellt." })
                  })
                  .catch((error) => setLoadError(String(error)))
                  .finally(() => setBusy(false))
              }}
            >
              Auf Standardwerte zurücksetzen
            </button>
          </div>
        </section>
        <UpdateSection />
      </main>
    )
  }

  const defaults = overview?.defaults

  return (
    <main className="employee-page cat-page set-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">PLANUNGSGRUNDLAGEN</span>
          <h1>Einstellungen</h1>
          <p>
            Planungsregeln für die positionsbasierte Planung (Modell 2); Höchststunden und Feiertage gelten auch für das Übergangsmodell.
            Ohne gespeicherte Änderungen gelten die bisherigen Standardwerte.
          </p>
        </div>
        <div className="employee-page-actions">
          <button className="secondary-button" onClick={onBack}>
            ← Dienstplan
          </button>
        </div>
      </div>

      {notice && (
        <div className={`gen-callout ${notice.kind}`} role="status">
          <span>{notice.text}</span>
          <button type="button" className="gen-callout-close" onClick={() => setNotice(null)} aria-label="Hinweis schließen">
            ×
          </button>
        </div>
      )}

      {!overview || !form || !defaults ? (
        <section className="empty-schedule">
          <h2>Einstellungen werden geladen …</h2>
        </section>
      ) : (
        <>
          <div className="gen-callout info">
            <span>
              <strong>Auswirkungen:</strong> Eine Änderung lässt offene Modell-2-Entwürfe veralten (Höchststunden auch Übergangsentwürfe); sie müssen danach erneut
              geprüft oder neu generiert werden. Freigegebene Dienstpläne und bereits eingetragene Dienste bleiben unverändert.
              {overview.isDefault ? " Derzeit gelten die Standardwerte." : " Derzeit gelten angepasste Einstellungen."}
            </span>
          </div>

          <div className="set-tiles">
          <section className="cat-shift-card set-card">
            <header className="set-card-head">
              <h2>Dienst-Zielbereich je Person</h2>
              <p className="gen-muted">
                Weicher Zielbereich für alle aktiven Mitarbeitenden (keine individuellen Ziele). Unter dem Bereich erscheint
                ein Hinweis, darüber eine Warnung; beides blockiert weder Plan noch Freigabe.
              </p>
            </header>
            <div className="cat-form set-grid">
              <fieldset className="set-range">
                <legend>Februar</legend>
                <label>
                  von
                  <input inputMode="numeric" value={form.febMin} onChange={(event) => update({ febMin: event.target.value })} />
                </label>
                <label>
                  bis
                  <input inputMode="numeric" value={form.febMax} onChange={(event) => update({ febMax: event.target.value })} />
                </label>
                <small className="gen-muted">
                  Standard {defaults.dutyTargetFebruary.min}–{defaults.dutyTargetFebruary.max} Dienste
                  {parsed?.settings &&
                    ` · frei: ${freeDaysLabel(parsed.settings.dutyTargetFebruary.min, parsed.settings.dutyTargetFebruary.max, 28)} Tage (28 Tage), ${freeDaysLabel(parsed.settings.dutyTargetFebruary.min, parsed.settings.dutyTargetFebruary.max, 29)} Tage (29 Tage)`}
                </small>
              </fieldset>
              <fieldset className="set-range">
                <legend>Übrige Monate</legend>
                <label>
                  von
                  <input inputMode="numeric" value={form.otherMin} onChange={(event) => update({ otherMin: event.target.value })} />
                </label>
                <label>
                  bis
                  <input inputMode="numeric" value={form.otherMax} onChange={(event) => update({ otherMax: event.target.value })} />
                </label>
                <small className="gen-muted">
                  Standard {defaults.dutyTargetOtherMonths.min}–{defaults.dutyTargetOtherMonths.max} Dienste
                  {parsed?.settings &&
                    ` · frei: ${freeDaysLabel(parsed.settings.dutyTargetOtherMonths.min, parsed.settings.dutyTargetOtherMonths.max, 30)} Tage (30 Tage), ${freeDaysLabel(parsed.settings.dutyTargetOtherMonths.min, parsed.settings.dutyTargetOtherMonths.max, 31)} Tage (31 Tage)`}
                </small>
              </fieldset>
            </div>
          </section>

          <HolidaySettingsSection
            onStateChange={(configured) =>
              setOverview((previous) => (previous ? { ...previous, holidaysConfigured: configured } : previous))
            }
          />

          <section className="cat-shift-card set-card">
            <header className="set-card-head">
              <h2>Monatsstunden</h2>
              <p className="gen-muted">
                Gearbeitete Stunden plus Gutschrift für Urlaub/Krankheit je aktivem Mitarbeiter und Monat.
              </p>
            </header>
            <div className="cat-form set-grid">
              <label className="set-hours">
                Höchstens (Stunden)
                <input inputMode="decimal" value={form.maxHours} onChange={(event) => update({ maxHours: event.target.value })} />
                <small className="gen-muted">
                  Harte Grenze: Der Generator vergibt keinen Dienst darüber. Standard {formatHours(defaults.maxMonthlyHours)}.
                </small>
              </label>
              <label className="set-hours">
                Mindestens (Stunden)
                <input inputMode="decimal" value={form.minHours} onChange={(event) => update({ minHours: event.target.value })} />
                <small className="gen-muted">
                  Weiche Untergrenze: Nie mehr Dienste als Bedarf; Fehlstunden werden fair verteilt und blockieren nichts. 0
                  schaltet sie ab. Standard {formatHours(defaults.minMonthlyHours)}.
                </small>
              </label>
            </div>
          </section>

          <section className="cat-shift-card set-card">
            <header className="set-card-head">
              <h2>Freie Tage je Woche</h2>
              <p className="gen-muted">
                Durchschnitt über den Monat; einzelne Wochen dürfen abweichen. Frei ist ein Tag ohne Dienst (auch „Frei“ und
                Wunschfrei ohne Dienst). Urlaub und Krankheit zählen weder als frei noch zum Bezugszeitraum.
              </p>
            </header>
            <div className="cat-form set-grid">
              <fieldset className="set-range">
                <legend>Zielbereich</legend>
                <label>
                  von
                  <input inputMode="decimal" value={form.freeMin} onChange={(event) => update({ freeMin: event.target.value })} />
                </label>
                <label>
                  bis
                  <input inputMode="decimal" value={form.freeMax} onChange={(event) => update({ freeMax: event.target.value })} />
                </label>
                <small className="gen-muted">
                  Weich: Besetzung, Ruhezeiten, Dienstfolgen und die Stundenobergrenze gehen vor. Zu wenige freie Tage erscheinen als
                  Warnung. Standard {defaults.freeDaysPerWeek.min.toLocaleString("de-DE")}–
                  {defaults.freeDaysPerWeek.max.toLocaleString("de-DE")}.
                </small>
              </fieldset>
              <label className="set-hours">
                Rückblick Sonntage/Feiertage (Monate)
                <input inputMode="numeric" value={form.historyMonths} onChange={(event) => update({ historyMonths: event.target.value })} />
                <small className="gen-muted">
                  Sonntags- und Feiertagsdienste der übernommenen Vormonate werden ausgeglichen (getrennt gezählt; ein Feiertag am
                  Sonntag zählt für beides). 0 schaltet den Ausgleich ab. Standard {defaults.fairnessHistoryMonths}.
                </small>
              </label>
            </div>
            {parsed?.settings &&
              (() => {
                const settings = parsed.settings
                const messages = [
                  ...ruleConflicts(settings, 2, 28).map((text) => `Februar: ${text}`),
                  ...ruleConflicts(settings, 1, 31).map((text) => `31-Tage-Monat: ${text}`),
                ]
                return messages.length > 0 ? (
                  <div className="gen-callout warning" role="status">
                    <span>
                      <strong>Regeln widersprechen sich:</strong> {messages.join(" ")} Der Generator besetzt trotzdem zuerst den Bedarf
                      und hält die harten Regeln ein; die Abweichung wird im Prüfbericht gezeigt.
                    </span>
                  </div>
                ) : null
              })()}
          </section>
          </div>

          <section className="cat-shift-card set-card set-wide">
            <header className="set-card-head">
              <h2>Besetzung je Position</h2>
              <p className="gen-muted">
                Abweichende Anzahl je Tagestyp. Leere Felder übernehmen den Bedarf aus „Schichten &amp; Positionen“. Ein
                Feiertag ohne eigenen Wert nutzt den Wert seines Wochentags. Die Einstellung gilt nur an Arbeitstagen der
                Schicht und ersetzt keine Einsatzberechtigung.
              </p>
              {!overview.holidaysConfigured && (
                <p className="set-note">
                  Kein Bundesland festgelegt: Feiertagswerte wirken erst, wenn oben ein Bundesland gewählt ist.
                </p>
              )}
            </header>

            {overview.positions.length === 0 ? (
              <p className="gen-muted cat-empty">Noch keine Positionen angelegt.</p>
            ) : (
              <div className="set-table-wrap">
                <table className="gen-table set-table">
                  <thead>
                    <tr>
                      <th>Position</th>
                      <th>Schicht</th>
                      <th className="num">Katalog</th>
                      {DAY_KEYS.map((key) => (
                        <th key={key} className="num">
                          {DAY_LABEL[key]}
                        </th>
                      ))}
                      <th>Berechtigte aktive Mitarbeiter</th>
                    </tr>
                  </thead>
                  <tbody>
                    {overview.positions.map((row) => {
                      const values = form.staffing[row.positionId]
                      const demand = liveMaxDemand(row, values, overview.holidaysConfigured)
                      const hint = eligibilityHint(row.eligibleActive, row.eligiblePlannable, demand)
                      const runs: Record<DayKey, boolean> = {
                        weekday: row.runsOn.weekday,
                        saturday: row.runsOn.saturday,
                        sunday: row.runsOn.sunday,
                        holiday: row.runsOn.weekday || row.runsOn.saturday || row.runsOn.sunday,
                      }
                      return (
                        <tr key={row.positionId} className={row.plannable ? "" : "set-inactive"}>
                          <td>
                            <span className="cat-code">{row.code}</span>
                            {row.name && <span className="set-name">{row.name}</span>}
                            {!row.plannable && <span className="active-badge inactive">Inaktiv</span>}
                          </td>
                          <td>
                            {row.shiftName}
                            <span className="set-name">{row.workdaysLabel}</span>
                          </td>
                          <td className="num">{row.catalogDemand}</td>
                          {DAY_KEYS.map((key) => (
                            <td key={key} className="num">
                              {runs[key] ? (
                                <input
                                  className="set-staffing-input"
                                  inputMode="numeric"
                                  aria-label={`${row.code} ${DAY_LABEL[key]}`}
                                  placeholder={String(row.catalogDemand)}
                                  value={values?.[key] ?? ""}
                                  disabled={!row.plannable}
                                  onChange={(event) => updateStaffing(row.positionId, key, event.target.value)}
                                />
                              ) : (
                                <span className="gen-muted" title="Die Schicht arbeitet an diesem Tagestyp nicht.">
                                  —
                                </span>
                              )}
                            </td>
                          ))}
                          <td>
                            <strong>{row.eligibleActive}</strong>
                            {row.eligiblePlannable !== row.eligibleActive && (
                              <span className="gen-muted"> · davon planbar {row.eligiblePlannable}</span>
                            )}
                            {row.plannable && hint && (
                              <p className="set-hint" role="note">
                                {hint}{" "}
                                <button type="button" className="set-link" onClick={onOpenMatrix}>
                                  „Positionsfreigaben“ öffnen
                                </button>
                              </p>
                            )}
                          </td>
                        </tr>
                      )
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>

          {parsed?.error && formChanged && (
            <div className="gen-callout error" role="alert">
              <span>{parsed.error}</span>
            </div>
          )}

          <div className="set-actions">
            <button className="secondary-button" disabled={busy || overview.isDefault} onClick={() => setPending({ kind: "reset" })}>
              Auf Standardwerte zurücksetzen
            </button>
            <span className="set-spacer" />
            <button className="secondary-button" disabled={busy || !formChanged} onClick={() => setForm(toForm(overview))}>
              Änderungen verwerfen
            </button>
            <button
              className="primary-button"
              disabled={busy || !dirty || !parsed?.settings}
              onClick={() => parsed?.settings && setPending({ kind: "save", settings: parsed.settings })}
            >
              Speichern
            </button>
          </div>
        </>
      )}

      <UpdateSection />

      {pending && (
        <ConfirmDialog
          eyebrow="EINSTELLUNGEN"
          title={pending.kind === "save" ? "Einstellungen speichern?" : "Auf Standardwerte zurücksetzen?"}
          confirmLabel={pending.kind === "save" ? "Speichern" : "Zurücksetzen"}
          busy={busy}
          onCancel={() => setPending(null)}
          onConfirm={() =>
            pending.kind === "save"
              ? void run(() => api.savePlanningSettings(pending.settings), "Einstellungen gespeichert.")
              : void run(() => api.resetPlanningSettings(), "Standardwerte wiederhergestellt.")
          }
        >
          <p>
            Offene Entwürfe der positionsbasierten Planung werden dadurch als veraltet markiert und müssen erneut geprüft oder
            neu generiert werden. Freigegebene Dienstpläne und eingetragene Dienste bleiben unverändert.
          </p>
        </ConfirmDialog>
      )}
    </main>
  )
}

export default PlanningSettingsView
