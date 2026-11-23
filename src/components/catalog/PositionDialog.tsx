import { useState } from "react"
import type { PositionInput, PositionOverview, ShiftOverview } from "../../types/catalog"

type Props = {
  initial: PositionOverview | null
  shifts: ShiftOverview[]
  defaultShiftId: string
  nextSortOrder: number
  existingCodes: string[]
  busy: boolean
  error: string
  onSave: (position: PositionInput) => void
  onCancel: () => void
}

function PositionDialog({
  initial,
  shifts,
  defaultShiftId,
  nextSortOrder,
  existingCodes,
  busy,
  error,
  onSave,
  onCancel,
}: Props) {
  const [code, setCode] = useState(initial?.code ?? "")
  const [name, setName] = useState(initial?.name ?? "")
  const [shiftId, setShiftId] = useState(initial?.shiftId ?? defaultShiftId)
  const [ownColor, setOwnColor] = useState(Boolean(initial?.color))
  const [color, setColor] = useState(initial?.color ?? initial?.effectiveColor ?? "#d6d0c5")
  const [demand, setDemand] = useState(initial?.demand ?? 1)
  const [active, setActive] = useState(initial?.active ?? true)
  const [sortOrder, setSortOrder] = useState(initial?.sortOrder ?? nextSortOrder)

  const shift = shifts.find((item) => item.id === shiftId)
  const trimmed = code.trim()
  const duplicate = existingCodes.some(
    (existing) => existing.toLowerCase() === trimmed.toLowerCase() && existing.toLowerCase() !== initial?.code.toLowerCase(),
  )
  const codeValid = trimmed !== "" && trimmed.length <= 12 && !/\s/.test(trimmed) && !duplicate
  const colorValid = !ownColor || /^#[0-9a-fA-F]{6}$/.test(color)
  const demandValid = Number.isInteger(demand) && demand >= 0
  const valid = codeValid && colorValid && demandValid && Boolean(shift)
  const previewColor = ownColor ? (colorValid ? color : "transparent") : shift?.color ?? "transparent"

  const save = () => {
    if (!valid) return
    onSave({
      id: initial?.id ?? "",
      code: trimmed,
      name: name.trim(),
      shiftId,
      color: ownColor ? color.toLowerCase() : null,
      demand,
      active,
      sortOrder: Number.isFinite(sortOrder) ? sortOrder : 0,
    })
  }

  return (
    <div className="gen-modal-backdrop" role="presentation" onMouseDown={(e) => e.currentTarget === e.target && !busy && onCancel()}>
      <section className="gen-modal cat-modal" role="dialog" aria-modal="true" aria-label="Position">
        <div className="gen-modal-eyebrow">{initial ? "POSITION BEARBEITEN" : "NEUE POSITION"}</div>
        <h2>{initial ? initial.code : "Position anlegen"}</h2>

        <div className="cat-form">
          <div className="cat-form-row">
            <label>
              Kürzel
              <input value={code} onChange={(e) => setCode(e.target.value)} placeholder="z. B. LF" maxLength={12} autoFocus />
            </label>
            <label className="cat-grow">
              Name
              <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Optional" />
            </label>
          </div>
          {trimmed !== "" && !codeValid && (
            <small className="cat-field-error">
              {duplicate ? "Dieses Kürzel ist bereits vergeben." : "Höchstens 12 Zeichen, keine Leerzeichen."}
            </small>
          )}

          <div className="cat-form-row">
            <label className="cat-grow">
              Schicht
              <select value={shiftId} onChange={(e) => setShiftId(e.target.value)}>
                {shifts.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                    {item.active ? "" : " (inaktiv)"}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Personalbedarf
              <input type="number" min={0} step={1} value={demand} onChange={(e) => setDemand(Number(e.target.value))} />
            </label>
          </div>
          {!demandValid && <small className="cat-field-error">Der Bedarf muss eine ganze Zahl ≥ 0 sein.</small>}

          <div className="cat-field">
            <span className="cat-field-title">Farbe</span>
            <label className="check-row cat-check">
              <span>Farbe der Schicht übernehmen{shift ? ` (${shift.color})` : ""}</span>
              <input type="checkbox" checked={!ownColor} onChange={(e) => setOwnColor(!e.target.checked)} />
            </label>
            {ownColor && (
              <div className="cat-color-input">
                <input type="color" value={colorValid ? color : "#d6d0c5"} onChange={(e) => setColor(e.target.value)} />
                <input value={color} onChange={(e) => setColor(e.target.value.trim())} maxLength={7} aria-label="Hex-Wert" />
              </div>
            )}
            <span className="cat-color-preview" style={{ background: previewColor }}>
              {trimmed || "Vorschau"}
            </span>
            {!colorValid && <small className="cat-field-error">Farbe im Format #rrggbb.</small>}
          </div>

          <div className="cat-form-row">
            <label className="toggle-row cat-inline-toggle">
              <span>
                <strong>Aktiv</strong>
                <small>Inaktive Positionen werden nicht eingeplant.</small>
              </span>
              <input type="checkbox" checked={active} onChange={(e) => setActive(e.target.checked)} />
            </label>
            <label>
              Sortierung
              <input type="number" value={sortOrder} onChange={(e) => setSortOrder(Number(e.target.value))} />
            </label>
          </div>

          {!initial && (
            <p className="gen-hint">
              Neue Positionen sind für alle Mitarbeiter zunächst nicht freigegeben (Einsatzberechtigung „Nein“).
            </p>
          )}
          {initial && (
            <p className="gen-hint">Änderungen lassen offene Entwürfe veralten. Gespeicherte Berechtigungen bleiben erhalten.</p>
          )}
          {error && <div className="gen-callout error"><span>{error}</span></div>}
        </div>

        <div className="gen-modal-actions">
          <button className="secondary-button" type="button" onClick={onCancel} disabled={busy}>
            Abbrechen
          </button>
          <button className="primary-button" type="button" onClick={save} disabled={!valid || busy}>
            {busy ? "Speichern …" : initial ? "Speichern" : "Position anlegen"}
          </button>
        </div>
      </section>
    </div>
  )
}

export default PositionDialog
