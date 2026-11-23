import type { ReactNode } from "react"

type Props = {
  title: string
  eyebrow?: string
  children: ReactNode
  confirmLabel: string
  cancelLabel?: string
  danger?: boolean
  confirmDisabled?: boolean
  busy?: boolean
  onConfirm: () => void
  onCancel: () => void
}

function ConfirmDialog({
  title,
  eyebrow = "GENERATOR",
  children,
  confirmLabel,
  cancelLabel = "Abbrechen",
  danger = false,
  confirmDisabled = false,
  busy = false,
  onConfirm,
  onCancel,
}: Props) {
  return (
    <div
      className="gen-modal-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.currentTarget === event.target && !busy) onCancel()
      }}
    >
      <section className="gen-modal" role="dialog" aria-modal="true" aria-label={title}>
        <div className="gen-modal-eyebrow">{eyebrow}</div>
        <h2>{title}</h2>
        <div className="gen-modal-body">{children}</div>
        <div className="gen-modal-actions">
          <button className="secondary-button" type="button" onClick={onCancel} disabled={busy}>
            {cancelLabel}
          </button>
          <button
            className={danger ? "gen-danger-button" : "primary-button"}
            type="button"
            onClick={onConfirm}
            disabled={confirmDisabled || busy}
          >
            {busy ? "Bitte warten …" : confirmLabel}
          </button>
        </div>
      </section>
    </div>
  )
}

export default ConfirmDialog
