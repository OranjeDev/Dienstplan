import type { MonthView } from "../../types/schedule"
import { readableTextColor } from "./scheduleHelpers"

/** Legende aus dem aktuellen Katalog (keine fest verdrahteten Kürzel). */
function ScheduleLegend({ view }: { view: MonthView }) {
  return (
    <div className="sched-legend">
      {view.positions
        .filter((row) => row.active)
        .map((row) => (
          <span
            key={row.positionId}
            className="sched-position-chip"
            style={row.color ? { background: row.color, color: readableTextColor(row.color) } : undefined}
            title={`${row.code} · ${row.shiftName}`}
          >
            {row.code}
          </span>
        ))}
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-free">frei</span> Frei
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-vacation">Url</span> Urlaub genehmigt
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-planned">vorm.</span> Urlaub vorgemerkt
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-swatch-holiday">F</span> Feiertag
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-swatch-bank">B/V</span> Bank-/Versicherungsfeiertag
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-sick">Krk</span> Krank
      </span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-legacy">alt</span> Altdienst ohne Position (zählt nicht)
      </span>
      <span className="sched-legend-item">🌴 Wunschfrei</span>
      <span className="sched-legend-item">
        <span className="sched-legend-swatch sched-cell-conflict" /> Konflikt mit Wunschfrei
      </span>
    </div>
  )
}

export default ScheduleLegend
