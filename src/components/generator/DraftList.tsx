import type { DraftSummary } from "../../types/planning"
import { formatTimestamp } from "./format"

type Props = {
  drafts: DraftSummary[]
  selectedId: string | null
  onSelect: (id: string) => void
}

function DraftList({ drafts, selectedId, onSelect }: Props) {
  return (
    <section className="gen-card gen-draft-list">
      <div className="gen-card-head">
        <h2>Gespeicherte Entwürfe</h2>
        <span>{drafts.length}</span>
      </div>

      {drafts.length === 0 ? (
        <p className="gen-muted">Für diesen Monat gibt es noch keinen Entwurf.</p>
      ) : (
        <ul>
          {drafts.map((draft) => (
            <li key={draft.id}>
              <button
                type="button"
                className={`gen-draft-item ${draft.id === selectedId ? "active" : ""}`}
                onClick={() => onSelect(draft.id)}
              >
                <span className="gen-draft-title">
                  <strong>{draft.title || "Entwurf"}</strong>
                  <small>{formatTimestamp(draft.createdAt)}</small>
                </span>
                <span className="gen-draft-tags">
                  <span
                    className={`gen-tag lifecycle-${draft.status === "Entwurf" ? "draft" : draft.status === "Übernommen" ? "applied" : "discarded"}`}
                  >
                    {draft.status}
                  </span>
                  {draft.planStatus && (
                    <span className={`gen-tag status-${draft.planStatus.toLowerCase()}`}>{draft.planStatus}</span>
                  )}
                  {draft.isStale && draft.status === "Entwurf" && <span className="gen-tag stale">Veraltet</span>}
                  {draft.openSlots > 0 && <span className="gen-tag open">{draft.openSlots} offen</span>}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

export default DraftList
