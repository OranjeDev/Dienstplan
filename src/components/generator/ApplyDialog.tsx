import { useState } from "react"
import type { DraftDetail } from "../../types/planning"
import ConfirmDialog from "./ConfirmDialog"
import { formatDay, monthLabel } from "./format"

type Props = {
  detail: DraftDetail
  busy: boolean
  onConfirm: (acknowledgedIncomplete: boolean) => void
  onCancel: () => void
}

function ApplyDialog({ detail, busy, onConfirm, onCancel }: Props) {
  const plan = detail.report.plan
  const incomplete = plan.status === "Incomplete"
  const [acknowledged, setAcknowledged] = useState(false)
  // Positionsbasiert: offene Positionen; Übergangsmodell: offene Schichtplätze.
  const openLabels = detail.report.position
    ? (detail.report.positionUnfilled ?? []).map((slot) => `${formatDay(slot.date)} ${slot.code} (−${slot.missing})`)
    : plan.openSlots.map((slot) => `${formatDay(slot.date)} ${slot.shift} (−${slot.missing})`)

  return (
    <ConfirmDialog
      title={`Entwurf in den Dienstplan ${monthLabel(detail.draft.year, detail.draft.month)} übernehmen?`}
      eyebrow="ÜBERNAHME"
      confirmLabel="Übernehmen"
      confirmDisabled={incomplete && !acknowledged}
      busy={busy}
      onConfirm={() => onConfirm(incomplete && acknowledged)}
      onCancel={onCancel}
    >
      <p>
        <strong>{plan.summary.draftSlots}</strong> Entwurfsdienste werden in den produktiven Dienstplan
        eingetragen. Bestehende Einträge werden nicht überschrieben; die Übernahme erfolgt vollständig oder gar
        nicht.
      </p>
      <p className="gen-muted">
        Vor der Übernahme werden die Ausgangsdaten (Fingerprint) und alle Regeln erneut geprüft.
      </p>

      {incomplete && (
        <div className="gen-callout warning">
          <strong>{plan.summary.openSlots} Schichtplätze bleiben unbesetzt:</strong>
          <span>
            {openLabels.slice(0, 12).join(" · ")}
            {openLabels.length > 12 ? ` · … ${openLabels.length - 12} weitere` : ""}
          </span>
          <label className="gen-check">
            <input
              type="checkbox"
              checked={acknowledged}
              onChange={(event) => setAcknowledged(event.target.checked)}
            />
            Ich habe die offenen Besetzungen zur Kenntnis genommen und übernehme den unvollständigen Plan bewusst.
          </label>
        </div>
      )}
    </ConfirmDialog>
  )
}

export default ApplyDialog
