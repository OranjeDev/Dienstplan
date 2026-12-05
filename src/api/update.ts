import { useSyncExternalStore } from "react"
import { getVersion } from "@tauri-apps/api/app"
import { check } from "@tauri-apps/plugin-updater"
import { createUpdateStore, type UpdateState } from "../lib/updateStore"

const CHECK_TIMEOUT_MS = 30_000
const DOWNLOAD_TIMEOUT_MS = 15 * 60_000

function browserStorage() {
  try {
    return window.localStorage
  } catch {
    return null
  }
}

/** Ein Zustand für das ganze Programm: Ein Download läuft auch beim Ansichtswechsel weiter. */
export const updateStore = createUpdateStore({
  storage: browserStorage(),
  canInstall: !import.meta.env.DEV,
  backend: {
    getInstalledVersion: getVersion,
    check: async () => {
      const update = await check({ timeout: CHECK_TIMEOUT_MS })
      if (!update) return null
      return {
        version: update.version,
        body: update.body,
        date: update.date,
        download: (onEvent) => update.download(onEvent, { timeout: DOWNLOAD_TIMEOUT_MS }),
        install: () => update.install(),
        close: () => update.close(),
      }
    },
  },
})

export function useUpdateState(): UpdateState {
  return useSyncExternalStore(updateStore.subscribe, updateStore.getState)
}
