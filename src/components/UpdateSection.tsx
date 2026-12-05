import { useEffect, useState } from "react"
import "./ShiftPositionManagement.css"
import "./PlanningSettingsView.css"
import "./UpdateSection.css"
import { updateStore, useUpdateState } from "../api/update"
import { formatMegabytes, progressPercent } from "../lib/updateStore"
import ConfirmDialog from "./generator/ConfirmDialog"

/** Bereich „Updates“ der Einstellungsseite. Installiert wird nur nach Bestätigung. */
function UpdateSection() {
  const state = useUpdateState()
  const [confirming, setConfirming] = useState(false)

  useEffect(() => {
    void updateStore.loadInstalledVersion()
  }, [])

  const { status, available, progress, error } = state
  const checking = status === "checking"
  const downloading = status === "downloading"
  const installing = status === "installing"
  const busy = checking || downloading || installing
  const percent = progressPercent(progress)
  const releaseDate = available?.date ? new Date(available.date.slice(0, 10)) : null

  const availableText = available
    ? available.version
    : status === "upToDate"
      ? "Keine neuere Version"
      : checking
        ? "Wird gesucht …"
        : "Noch nicht geprüft"

  return (
    <section className="cat-shift-card set-card set-wide upd-card" aria-labelledby="upd-title">
      <header className="set-card-head">
        <h2 id="upd-title">Updates</h2>
        <p className="gen-muted">
          Ein Update ersetzt nur das Programm. Datenbank und Einstellungen bleiben erhalten.
        </p>
      </header>

      <dl className="upd-versions">
        <div>
          <dt>Installierte Version</dt>
          <dd>{state.installedVersion || "…"}</dd>
        </div>
        <div>
          <dt>Verfügbare Version</dt>
          <dd>{availableText}</dd>
        </div>
      </dl>

      <div aria-live="polite">
        {status === "upToDate" && <div className="gen-callout success">Das Programm ist auf dem neuesten Stand.</div>}
        {status === "available" && available && (
          <div className="gen-callout info">Version {available.version} ist verfügbar.</div>
        )}
        {installing && (
          <div className="gen-callout info">
            Download geprüft. Die Installation startet, das Programm wird beendet und neu geöffnet …
          </div>
        )}
      </div>

      {status === "error" && error && (
        <div className="gen-callout error" role="alert">
          <span>
            {error.message}
            <small className="upd-detail">Technische Meldung: {error.detail}</small>
          </span>
        </div>
      )}

      {downloading && (
        <div className="upd-progress">
          <progress max={100} value={percent ?? undefined} aria-label="Download-Fortschritt" />
          <span>
            {percent === null ? "Wird heruntergeladen …" : `${percent} %`} · {formatMegabytes(progress.downloaded)}
            {progress.total ? ` von ${formatMegabytes(progress.total)}` : ""}
          </span>
        </div>
      )}

      {available && (
        <div className="upd-notes">
          <h3>
            Neu in Version {available.version}
            {releaseDate && !Number.isNaN(releaseDate.getTime()) && ` (${releaseDate.toLocaleDateString("de-DE")})`}
          </h3>
          {/* Bewusst reiner Text: Inhalte aus dem Netz werden nie als HTML dargestellt. */}
          <p>{available.notes || "Zu dieser Version gibt es keine Beschreibung."}</p>
        </div>
      )}

      <div className="set-actions">
        <button type="button" className="secondary-button" disabled={busy} onClick={() => void updateStore.check()}>
          {checking ? "Suche läuft …" : "Nach Updates suchen"}
        </button>
        {available && (
          <button
            type="button"
            className="primary-button"
            disabled={busy || !state.canInstall}
            onClick={() => setConfirming(true)}
          >
            Update installieren
          </button>
        )}
        <span className="set-spacer" />
        <label className="upd-auto">
          <input
            type="checkbox"
            checked={state.autoCheck}
            onChange={(event) => updateStore.setAutoCheck(event.target.checked)}
          />
          Beim Programmstart automatisch nach Updates suchen
        </label>
      </div>

      {!state.canInstall && (
        <p className="set-note">
          Entwicklungsmodus: Suchen ist möglich, Installation und automatische Suche gibt es nur im installierten Programm.
        </p>
      )}

      {confirming && available && (
        <ConfirmDialog
          eyebrow="UPDATE"
          title={`Version ${available.version} installieren?`}
          confirmLabel="Herunterladen und installieren"
          onCancel={() => setConfirming(false)}
          onConfirm={() => {
            setConfirming(false)
            void updateStore.install()
          }}
        >
          <p>
            Nach dem Download wird das Programm beendet, aktualisiert und neu gestartet. Nicht gespeicherte Eingaben und
            laufende Planungen gehen dabei verloren. Gespeicherte Daten bleiben erhalten.
          </p>
        </ConfirmDialog>
      )}
    </section>
  )
}

export default UpdateSection
