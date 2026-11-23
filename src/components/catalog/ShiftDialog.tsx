import { useState } from "react"
import {
  WEEKDAY_LABELS,
  WORKDAYS_ALL,
  formatTime,
  type ShiftDefinition,
  type ShiftOverview,
} from "../../types/catalog"
import { minutesFromTime, durationLabel } from "./time"

type Props = {
  initial: ShiftOverview | null
  nextSortOrder: number
  busy: boolean
  error: string
  /** `critical` = Zeiten, Arbeitstage oder Nachtregeln einer bestehenden Schicht geändert */
  onSave: (shift: ShiftDefinition, critical: boolean) => void
  onCancel: () => void
}

/** Neutrale Vorbelegung für eine neue Schicht (keine Schicht-/Positionsfarbe). */
const NEW_SHIFT_COLOR = "#d6d0c5"

function ShiftDialog({ initial, nextSortOrder, busy, error, onSave, onCancel }: Props) {
  const [name, setName] = useState(initial?.name ?? "")
  const [color, setColor] = useState(initial?.color ?? NEW_SHIFT_COLOR)
  const [start, setStart] = useState(formatTime(initial?.startMin ?? 360))
  const [end, setEnd] = useState(formatTime(initial?.endMin ?? 840))
  const [workdays, setWorkdays] = useState(initial?.workdays ?? WORKDAYS_ALL)
  const [nightRules, setNightRules] = useState(initial?.nightRules ?? false)
  const [nightTouched, setNightTouched] = useState(initial !== null)
  const [active, setActive] = useState(initial?.active ?? true)
  const [sortOrder, setSortOrder] = useState(initial?.sortOrder ?? nextSortOrder)

  const startMin = minutesFromTime(start)
  const endMin = minutesFromTime(end)
  const timesValid = startMin !== null && endMin !== null && startMin !== endMin
  const crossesMidnight = timesValid && endMin! <= startMin!
  const colorValid = /^#[0-9a-fA-F]{6}$/.test(color)
  const valid = name.trim() !== "" && timesValid && colorValid && (workdays & WORKDAYS_ALL) !== 0

  const critical =
    initial !== null &&
    (initial.startMin !== startMin ||
      initial.endMin !== endMin ||
      initial.workdays !== workdays ||
      initial.nightRules !== nightRules)

  const changeTime = (setter: (value: string) => void, value: string, other: string, isStart: boolean) => {
    setter(value)
    // Neue Schicht über Mitternacht: Nachtregeln vorbelegen (E4), solange nicht manuell gewählt.
    const s = minutesFromTime(isStart ? value : other)
    const e = minutesFromTime(isStart ? other : value)
    if (!nightTouched && s !== null && e !== null && s !== e) setNightRules(e <= s)
  }

  const save = () => {
    if (!valid) return
    onSave(
      {
        id: initial?.id ?? "",
        name: name.trim(),
        color: color.toLowerCase(),
        startMin: startMin!,
        endMin: endMin!,
        workdays,
        nightRules,
        active,
        sortOrder: Number.isFinite(sortOrder) ? sortOrder : 0,
      },
      critical,
    )
  }

  return (
    <div className="gen-modal-backdrop" role="presentation" onMouseDown={(e) => e.currentTarget === e.target && !busy && onCancel()}>
      <section className="gen-modal cat-modal" role="dialog" aria-modal="true" aria-label="Schicht">
        <div className="gen-modal-eyebrow">{initial ? "SCHICHT BEARBEITEN" : "NEUE SCHICHT"}</div>
        <h2>{initial ? initial.name : "Schicht anlegen"}</h2>

        <div className="cat-form">
          <label>
            Name
            <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Früh" autoFocus />
          </label>

          <div className="cat-form-row">
            <label>
              Beginn
              <input type="time" value={start} onChange={(e) => changeTime(setStart, e.target.value, end, true)} />
            </label>
            <label>
              Ende
              <input type="time" value={end} onChange={(e) => changeTime(setEnd, e.target.value, start, false)} />
            </label>
            <div className="cat-duration">
              <span>Dauer</span>
              <strong>{timesValid ? durationLabel(startMin!, endMin!) : "—"}</strong>
              {crossesMidnight && <small>endet am Folgetag</small>}
            </div>
          </div>
          {!timesValid && <small className="cat-field-error">Beginn und Ende dürfen nicht gleich sein.</small>}

          <div className="cat-field">
            <span className="cat-field-title">Arbeitstage</span>
            <div className="cat-weekdays">
              {WEEKDAY_LABELS.map((label, index) => {
                const bit = 1 << index
                const checked = (workdays & bit) !== 0
                return (
                  <label key={label} className={`cat-weekday ${checked ? "checked" : ""}`}>
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => setWorkdays((current) => current ^ bit)}
                    />
                    {label}
                  </label>
                )
              })}
            </div>
            {(workdays & WORKDAYS_ALL) === 0 && <small className="cat-field-error">Mindestens ein Arbeitstag.</small>}
          </div>

          <div className="cat-field">
            <span className="cat-field-title">Farbe</span>
            <div className="cat-color-input">
              <input type="color" value={colorValid ? color : NEW_SHIFT_COLOR} onChange={(e) => setColor(e.target.value)} />
              <input value={color} onChange={(e) => setColor(e.target.value.trim())} maxLength={7} aria-label="Hex-Wert" />
              <span className="cat-color-preview" style={{ background: colorValid ? color : "transparent" }}>
                {name || "Vorschau"}
              </span>
            </div>
            {!colorValid && <small className="cat-field-error">Farbe im Format #rrggbb.</small>}
          </div>

          <label className="toggle-row">
            <span>
              <strong>Nachtregeln anwenden</strong>
              <small>Max. Nächte am Stück und freie Tage nach einem Nachtblock.</small>
            </span>
            <input
              type="checkbox"
              checked={nightRules}
              onChange={(e) => {
                setNightTouched(true)
                setNightRules(e.target.checked)
              }}
            />
          </label>

          <div className="cat-form-row">
            <label className="toggle-row cat-inline-toggle">
              <span>
                <strong>Aktiv</strong>
                <small>Inaktive Schichten werden nicht geplant.</small>
              </span>
              <input type="checkbox" checked={active} onChange={(e) => setActive(e.target.checked)} />
            </label>
            <label>
              Sortierung
              <input type="number" value={sortOrder} onChange={(e) => setSortOrder(Number(e.target.value))} />
            </label>
          </div>

          {critical && (
            <div className="gen-callout warning">
              <span>
                Zeiten, Arbeitstage oder Nachtregeln werden geändert. Offene Entwürfe werden dadurch veraltet;
                bereits eingetragene Dienste behalten ihre gespeicherten Zeiten.
              </span>
            </div>
          )}
          {error && <div className="gen-callout error"><span>{error}</span></div>}
        </div>

        <div className="gen-modal-actions">
          <button className="secondary-button" type="button" onClick={onCancel} disabled={busy}>
            Abbrechen
          </button>
          <button className="primary-button" type="button" onClick={save} disabled={!valid || busy}>
            {busy ? "Speichern …" : initial ? "Speichern" : "Schicht anlegen"}
          </button>
        </div>
      </section>
    </div>
  )
}

export default ShiftDialog
