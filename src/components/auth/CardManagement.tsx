import { useCallback, useEffect, useState } from "react"
import * as api from "../../api/auth"
import { displayError, scanPrompt } from "../../lib/authView"
import { formatTimestamp } from "../../lib/releaseView"
import type { CardChange, CardRecord, FlowView } from "../../types/auth"
import { useCardScan } from "./useCardScan"

type Props = {
  onBack: () => void
  /** Nach Sperren oder Ersetzen der eigenen Karte endet die Sitzung. */
  onSessionMayHaveEnded: () => void
}

/** Eigene Ausweise des Objektleiters: Zweitkarte, Ersetzen, Sperren. */
function CardManagement({ onBack, onSessionMayHaveEnded }: Props) {
  const [cards, setCards] = useState<CardRecord[]>([])
  const [flow, setFlow] = useState<FlowView | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

  const load = useCallback(async () => {
    try {
      setCards(await api.listCards())
    } catch (cause) {
      setError(displayError(cause))
    }
  }, [])

  useEffect(() => {
    void load()
    return () => void api.cardChangeCancel().catch(() => undefined)
  }, [load])

  const start = async (change: CardChange) => {
    setError(null)
    setNotice(null)
    try {
      setFlow(await api.cardChangeBegin(change))
    } catch (cause) {
      setError(displayError(cause))
    }
  }

  useCardScan(flow !== null, async (card) => {
    setError(null)
    try {
      const next = await api.cardChangeScan(card)
      if (next.stage === "done") {
        setFlow(null)
        setNotice("Die Änderung wurde gespeichert.")
        onSessionMayHaveEnded()
        await load()
      } else {
        setFlow(next)
      }
    } catch (cause) {
      setError(displayError(cause))
    }
  })

  const active = cards.filter((card) => card.active)

  return (
    <div className="auth-admin">
      <div className="auth-admin-head">
        <div>
          <h1>Ausweise</h1>
          <p>Höchstens zwei aktive Karten. Empfohlen ist eine Zweitkarte für den Verlustfall.</p>
        </div>
        <button className="secondary-button" onClick={onBack}>
          Zurück
        </button>
      </div>
      {error && (
        <p className="auth-error" role="alert">
          {error}
        </p>
      )}
      {notice && <p className="auth-notice">{notice}</p>}

      {flow ? (
        <section className="auth-panel">
          {flow.mismatch && <p className="auth-warning">Die beiden Lesungen waren nicht gleich. Bitte von vorn.</p>}
          <p className="auth-prompt" role="status">
            {scanPrompt(flow.stage)}
          </p>
          <button
            className="secondary-button"
            onClick={() => {
              void api.cardChangeCancel().catch(() => undefined)
              setFlow(null)
            }}
          >
            Abbrechen
          </button>
        </section>
      ) : (
        <>
          <section className="auth-panel">
            <table className="auth-table">
              <thead>
                <tr>
                  <th>Karte</th>
                  <th>Status</th>
                  <th>Registriert</th>
                  <th>Gesperrt</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {cards.map((card, index) => (
                  <tr key={card.id} className={card.active ? undefined : "auth-inactive"}>
                    <td>Karte {index + 1}</td>
                    <td>{card.active ? "aktiv" : card.revokeReason === "ersetzt" ? "ersetzt" : "gesperrt"}</td>
                    <td>{formatTimestamp(card.createdAt)}</td>
                    <td>{card.revokedAt ? formatTimestamp(card.revokedAt) : "–"}</td>
                    <td>
                      {card.active && (
                        <div className="auth-row-actions">
                          <button className="secondary-button" onClick={() => void start({ kind: "replace", cardRecordId: card.id })}>
                            Ersetzen …
                          </button>
                          <button
                            className="secondary-button"
                            disabled={active.length <= 1}
                            title={active.length <= 1 ? "Die letzte Karte kann nicht gesperrt werden" : undefined}
                            onClick={() => void start({ kind: "revoke", cardRecordId: card.id })}
                          >
                            Sperren …
                          </button>
                        </div>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
          <div>
            <button className="primary-button" disabled={active.length >= 2} onClick={() => void start({ kind: "add" })}>
              Zweitkarte anlernen …
            </button>
          </div>
        </>
      )}
    </div>
  )
}

export default CardManagement
