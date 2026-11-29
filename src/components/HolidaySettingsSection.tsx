import { useEffect, useState } from "react"
import { getBankHolidaySettings, setBankHolidaySettings } from "../api/bankHolidays"
import { getVacationOverview, setHolidaySettings } from "../api/vacation"
import { FEDERAL_STATES } from "../lib/vacationView"
import type { BankHolidaySettings } from "../types/bankHolidays"
import type { VacationOverview } from "../types/vacation"
import { formatLongDate } from "./schedule/scheduleHelpers"

type Props = { onStateChange: (configured: boolean) => void }

/**
 * Bundesland (gesetzliche Feiertage, dieselbe Einstellung wie in der
 * Urlaubsplanung) und Bank-/Versicherungsfeiertage. Speichert sofort.
 */
function HolidaySettingsSection({ onStateChange }: Props) {
  const [overview, setOverview] = useState<VacationOverview | null>(null)
  const [bank, setBank] = useState<BankHolidaySettings | null>(null)
  const [error, setError] = useState("")
  const [busy, setBusy] = useState(false)
  const year = new Date().getFullYear()

  useEffect(() => {
    Promise.all([getVacationOverview(year), getBankHolidaySettings()])
      .then(([loaded, settings]) => {
        setOverview(loaded)
        setBank(settings)
      })
      .catch((cause) => setError(String(cause)))
  }, [year])

  const run = async (task: () => Promise<void>) => {
    setBusy(true)
    setError("")
    try {
      await task()
    } catch (cause) {
      setError(String(cause))
    } finally {
      setBusy(false)
    }
  }

  const changeState = (state: string | null) =>
    overview &&
    run(async () => {
      setOverview(await setHolidaySettings(year, state, overview.settings.options))
      onStateChange(state != null)
    })

  const changeBank = (next: BankHolidaySettings) => run(async () => setBank(await setBankHolidaySettings(next)))

  return (
    <section className="cat-shift-card set-card">
      <header className="set-card-head">
        <h2>Feiertage</h2>
        <p className="gen-muted">
          Änderungen hier werden sofort gespeichert und gelten für beide Planungsmodelle. „Auf Standardwerte
          zurücksetzen“ betrifft sie nicht.
        </p>
      </header>

      {error && (
        <div className="gen-callout error" role="alert">
          <span>{error}</span>
        </div>
      )}

      {overview && bank && (
        <div className="cat-form set-grid">
          <label>
            Bundesland (gesetzliche Feiertage)
            <select
              value={overview.settings.state ?? ""}
              disabled={busy}
              onChange={(event) => void changeState(event.target.value || null)}
            >
              <option value="">nicht festgelegt</option>
              {FEDERAL_STATES.map((state) => (
                <option key={state.code} value={state.code}>
                  {state.name}
                </option>
              ))}
            </select>
            <small className="gen-muted">Regionale Feiertage werden in der Urlaubsplanung gewählt.</small>
          </label>

          <fieldset className="set-range set-bank">
            <legend>Bank-/Versicherungsfeiertage (keine gesetzlichen Feiertage)</legend>
            <label>
              <input
                type="checkbox"
                checked={bank.christmasEve}
                disabled={busy}
                onChange={(event) => void changeBank({ ...bank, christmasEve: event.target.checked })}
              />
              24.12. (Heiligabend)
            </label>
            <label>
              <input
                type="checkbox"
                checked={bank.newYearsEve}
                disabled={busy}
                onChange={(event) => void changeBank({ ...bank, newYearsEve: event.target.checked })}
              />
              31.12. (Silvester)
            </label>
            {overview.specialDays.map((day) => (
              <label key={day.id}>
                <input
                  type="checkbox"
                  checked={bank.specialDayIds.includes(day.id)}
                  disabled={busy}
                  onChange={(event) =>
                    void changeBank({
                      ...bank,
                      specialDayIds: event.target.checked
                        ? [...bank.specialDayIds, day.id]
                        : bank.specialDayIds.filter((id) => id !== day.id),
                    })
                  }
                />
                {formatLongDate(day.date)} {day.name}
              </label>
            ))}
            <small className="gen-muted">
              Besetzung und Fairness wie an einem Sonntag; Urlaubszählung unverändert. Fällt ein Tag auf einen
              gesetzlichen Feiertag, gilt dieser. Weitere Sondertage legen Sie in der Urlaubsplanung an.
            </small>
          </fieldset>
        </div>
      )}
    </section>
  )
}

export default HolidaySettingsSection
