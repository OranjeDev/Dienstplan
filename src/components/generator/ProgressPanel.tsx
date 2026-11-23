import type { GenerationProgress } from "../../types/planning"

const PHASES: Record<string, string> = {
  laden: "Daten laden",
  machbarkeit: "Machbarkeit prüfen",
  konstruktion: "Dienste verteilen",
  optimierung: "Verteilung optimieren",
  abschluss: "Ergebnis zusammenstellen",
  validierung: "Unabhängige Validierung",
  speichern: "Entwurf speichern",
  fertig: "Fertig",
}

function ProgressPanel({ progress }: { progress: GenerationProgress | null }) {
  const percent = Math.max(0, Math.min(100, progress?.percent ?? 0))
  return (
    <section className="gen-card gen-progress" aria-live="polite">
      <div className="gen-progress-head">
        <strong>{progress ? PHASES[progress.phase] ?? progress.phase : "Generierung wird gestartet"}</strong>
        <span>{percent} %</span>
      </div>
      <div className="gen-progress-track" role="progressbar" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}>
        <div className="gen-progress-bar" style={{ width: `${percent}%` }} />
      </div>
      <small>{progress?.message ?? "Bitte warten …"}</small>
    </section>
  )
}

export default ProgressPanel
