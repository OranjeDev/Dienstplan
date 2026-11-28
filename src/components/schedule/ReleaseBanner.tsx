import { useEffect, useState } from "react"
import { getMonthReleases } from "../../api/release"
import { actorLabel, formatTimestamp } from "../../lib/releaseView"
import type { MonthReleases } from "../../types/release"

type Props = {
  year: number
  month: number
  /** Ändert sich nach jeder Änderung an Diensten (lädt den Status neu) */
  refreshKey: unknown
}

/** Zeigt den Freigabestatus des angezeigten Monats; ohne Freigabehistorie nichts. */
function ReleaseBanner({ year, month, refreshKey }: Props) {
  const [info, setInfo] = useState<MonthReleases | null>(null)

  useEffect(() => {
    let cancelled = false
    getMonthReleases(year, month)
      .then((loaded) => {
        if (!cancelled) setInfo(loaded)
      })
      .catch(() => {
        if (!cancelled) setInfo(null)
      })
    return () => {
      cancelled = true
    }
  }, [year, month, refreshKey])

  if (!info || info.history.length === 0) return null
  const active = info.active
  if (active) {
    return (
      <div className="sched-release sched-release-active" role="status">
        <strong>Freigegeben</strong> – Version {active.version} von{" "}
        {actorLabel(active.approvedBy, active.approvedByRole, active.identityVerified)}, {formatTimestamp(active.approvedAt)}. Der
        Dienstplan ist gesperrt (Änderungen über Generator → Freigabe → Zurückziehen).
        {info.impact.length > 0 && (
          <span className="sched-release-impact"> · {info.impact.length} Abweichung(en) seit der Freigabe</span>
        )}
      </div>
    )
  }
  const last = info.history[0]
  return (
    <div className="sched-release sched-release-withdrawn" role="status">
      <strong>Nicht freigegeben</strong> – Version {last.version} wurde von{" "}
      {actorLabel(
        last.withdrawnBy ?? "",
        last.withdrawnByRole,
        last.identityVerified && last.withdrawnByRole !== null,
      )}{" "}
      zurückgezogen
      {last.withdrawnAt ? ` (${formatTimestamp(last.withdrawnAt)})` : ""}. Der Plan ist bearbeitbar und gilt nicht als offiziell.
    </div>
  )
}

export default ReleaseBanner
