// Zustand der Update-Funktion, ohne Tauri und ohne React (per node --test prüfbar).
// Die Anbindung an das Tauri-Updater-Plugin steht in `api/update.ts`.

export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" }

/** Ausschnitt der `Update`-Klasse des Plugins. `download` prüft die Signatur. */
export type PendingUpdate = {
  version: string
  body?: string
  date?: string
  download: (onEvent: (event: DownloadEvent) => void) => Promise<void>
  install: () => Promise<void>
  close: () => Promise<void>
}

export type UpdateBackend = {
  getInstalledVersion: () => Promise<string>
  check: () => Promise<PendingUpdate | null>
}

export type PreferenceStorage = {
  getItem: (key: string) => string | null
  setItem: (key: string, value: string) => void
}

export type UpdateStatus = "idle" | "checking" | "upToDate" | "available" | "downloading" | "installing" | "error"

export type AvailableUpdate = { version: string; notes: string; date: string }

export type UpdateState = {
  installedVersion: string
  status: UpdateStatus
  available: AvailableUpdate | null
  progress: { downloaded: number; total: number | null }
  error: { message: string; detail: string } | null
  autoCheck: boolean
  /** `false` in `tauri dev`: Dort gibt es keine Installation, die ersetzt werden könnte. */
  canInstall: boolean
}

export const AUTO_CHECK_KEY = "dienstplan.updates.autoCheck"

export type UpdatePhase = "check" | "download" | "install"

/** Verständliche Meldung zu einem Fehlertext des Plugins; das Original bleibt als Detail erhalten. */
export function describeUpdateError(error: unknown, phase: UpdatePhase): { message: string; detail: string } {
  const detail = error instanceof Error ? error.message : String(error)
  const text = detail.toLowerCase()
  const has = (...parts: string[]) => parts.some((part) => text.includes(part))

  let message: string
  if (has("signature", "signed for version", "minisign", "public key", "base64", "invalid encoding", "different key")) {
    message =
      "Die Signatur des Updates konnte nicht bestätigt werden. Aus Sicherheitsgründen wurde nichts installiert. Bitte die Person informieren, die die Updates veröffentlicht."
  } else if (has("could not fetch a valid release json")) {
    message =
      "Es wurden keine Update-Informationen gefunden. Möglicherweise ist noch keine Version veröffentlicht, oder GitHub ist gerade nicht erreichbar."
  } else if (has("platform", "fallback platforms")) {
    message = "Die veröffentlichte Version enthält keine Installationsdatei für dieses System."
  } else if (has("error sending request", "timed out", "timeout", "dns", "connection", "network", "error decoding response body", "status:")) {
    message =
      phase === "download"
        ? "Der Download wurde unterbrochen. Bitte die Internetverbindung prüfen und erneut versuchen."
        : "Der Update-Server ist nicht erreichbar. Bitte die Internetverbindung prüfen und erneut versuchen."
  } else if (phase === "check") {
    message = "Die Suche nach Updates ist fehlgeschlagen."
  } else if (phase === "download") {
    message = "Das Update konnte nicht heruntergeladen werden."
  } else {
    message = "Die Installation konnte nicht gestartet werden. Die installierte Version bleibt unverändert."
  }
  return { message, detail }
}

export function progressPercent(progress: UpdateState["progress"]): number | null {
  if (!progress.total) return null
  return Math.min(100, Math.floor((progress.downloaded / progress.total) * 100))
}

export function formatMegabytes(bytes: number): string {
  return `${(bytes / 1024 / 1024).toLocaleString("de-DE", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} MB`
}

function readAutoCheck(storage: PreferenceStorage | null): boolean {
  try {
    return storage?.getItem(AUTO_CHECK_KEY) !== "false"
  } catch {
    return true
  }
}

export function createUpdateStore(options: {
  backend: UpdateBackend
  storage: PreferenceStorage | null
  canInstall: boolean
}) {
  const { backend, storage, canInstall } = options
  const listeners = new Set<() => void>()
  let pending: PendingUpdate | null = null
  let startupChecked = false

  let state: UpdateState = {
    installedVersion: "",
    status: "idle",
    available: null,
    progress: { downloaded: 0, total: null },
    error: null,
    autoCheck: readAutoCheck(storage),
    canInstall,
  }

  const set = (patch: Partial<UpdateState>) => {
    state = { ...state, ...patch }
    listeners.forEach((listener) => listener())
  }

  const busy = () => state.status === "checking" || state.status === "downloading" || state.status === "installing"

  const discard = async () => {
    const old = pending
    pending = null
    try {
      await old?.close()
    } catch {
      // Die Ressource ist dann bereits freigegeben.
    }
  }

  const loadInstalledVersion = async () => {
    try {
      set({ installedVersion: await backend.getInstalledVersion() })
    } catch {
      set({ installedVersion: "unbekannt" })
    }
  }

  const check = async () => {
    if (busy()) return
    set({ status: "checking", error: null })
    await discard()
    try {
      pending = await backend.check()
      set(
        pending
          ? {
              status: "available",
              available: { version: pending.version, notes: pending.body?.trim() ?? "", date: pending.date ?? "" },
            }
          : { status: "upToDate", available: null },
      )
    } catch (error) {
      set({ status: "error", available: null, error: describeUpdateError(error, "check") })
    }
  }

  /** Nur nach ausdrücklicher Zustimmung aufrufen. Unter Windows beendet sich das Programm. */
  const install = async () => {
    const update = pending
    if (!update || !canInstall || busy()) return
    let phase: UpdatePhase = "download"
    set({ status: "downloading", error: null, progress: { downloaded: 0, total: null } })
    try {
      await update.download((event) => {
        if (event.event === "Started") {
          set({ progress: { downloaded: 0, total: event.data.contentLength ?? null } })
        } else if (event.event === "Progress") {
          set({ progress: { ...state.progress, downloaded: state.progress.downloaded + event.data.chunkLength } })
        }
      })
      phase = "install"
      set({ status: "installing" })
      await update.install()
    } catch (error) {
      // `available` bleibt gesetzt, damit ein neuer Versuch möglich ist.
      set({ status: "error", error: describeUpdateError(error, phase) })
    }
  }

  const setAutoCheck = (autoCheck: boolean) => {
    try {
      storage?.setItem(AUTO_CHECK_KEY, String(autoCheck))
    } catch {
      // Ohne Speicher gilt die Wahl nur bis zum Programmende.
    }
    set({ autoCheck })
  }

  /** Automatische Suche beim Programmstart; höchstens einmal, nie mit Installation. */
  const startupCheck = async () => {
    if (startupChecked) return
    startupChecked = true
    if (state.autoCheck && canInstall) await check()
  }

  return {
    getState: () => state,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    loadInstalledVersion,
    check,
    install,
    setAutoCheck,
    startupCheck,
  }
}
