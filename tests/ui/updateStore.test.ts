// Zustand der Update-Funktion. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  AUTO_CHECK_KEY,
  createUpdateStore,
  describeUpdateError,
  progressPercent,
  type PendingUpdate,
  type PreferenceStorage,
} from "../../src/lib/updateStore.ts"

function memoryStorage(initial: Record<string, string> = {}): PreferenceStorage {
  const values = new Map(Object.entries(initial))
  return {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      values.set(key, value)
    },
  }
}

function fakeUpdate(calls: string[], overrides: Partial<PendingUpdate> = {}): PendingUpdate {
  return {
    version: "0.2.0",
    body: "  Neu: Updates  ",
    date: "2026-03-01T10:00:00Z",
    download: async (onEvent) => {
      calls.push("download")
      onEvent({ event: "Started", data: { contentLength: 200 } })
      onEvent({ event: "Progress", data: { chunkLength: 50 } })
      onEvent({ event: "Progress", data: { chunkLength: 150 } })
      onEvent({ event: "Finished" })
    },
    install: async () => {
      calls.push("install")
    },
    close: async () => {
      calls.push("close")
    },
    ...overrides,
  }
}

function setup(options: {
  update?: PendingUpdate | null
  check?: () => Promise<PendingUpdate | null>
  storage?: PreferenceStorage | null
  canInstall?: boolean
}) {
  let checks = 0
  const store = createUpdateStore({
    storage: options.storage === undefined ? memoryStorage() : options.storage,
    canInstall: options.canInstall ?? true,
    backend: {
      getInstalledVersion: async () => "0.1.0",
      check: async () => {
        checks += 1
        return options.check ? options.check() : (options.update ?? null)
      },
    },
  })
  return { store, checks: () => checks }
}

test("installierte Version wird geladen", async () => {
  const { store } = setup({})
  await store.loadInstalledVersion()
  assert.equal(store.getState().installedVersion, "0.1.0")
})

test("ohne neuere Version: auf dem neuesten Stand", async () => {
  const { store } = setup({ update: null })
  await store.check()
  assert.equal(store.getState().status, "upToDate")
  assert.equal(store.getState().available, null)
})

test("gefundenes Update zeigt Version und Notizen, lädt aber nichts", async () => {
  const calls: string[] = []
  const { store } = setup({ update: fakeUpdate(calls) })
  await store.check()
  assert.equal(store.getState().status, "available")
  assert.deepEqual(store.getState().available, { version: "0.2.0", notes: "Neu: Updates", date: "2026-03-01T10:00:00Z" })
  assert.deepEqual(calls, [])
})

test("Installation meldet den Fortschritt und lädt vor dem Installieren", async () => {
  const calls: string[] = []
  const { store } = setup({ update: fakeUpdate(calls) })
  await store.check()
  const percents: (number | null)[] = []
  store.subscribe(() => {
    if (store.getState().status === "downloading") percents.push(progressPercent(store.getState().progress))
  })
  await store.install()
  assert.deepEqual(calls, ["download", "install"])
  assert.deepEqual(percents, [null, 0, 25, 100])
  assert.equal(store.getState().status, "installing")
})

test("fehlgeschlagene Signaturprüfung installiert nichts", async () => {
  const calls: string[] = []
  const { store } = setup({
    update: fakeUpdate(calls, {
      download: async () => {
        throw "The signature verification failed"
      },
    }),
  })
  await store.check()
  await store.install()
  assert.deepEqual(calls, [])
  assert.equal(store.getState().status, "error")
  assert.match(store.getState().error?.message ?? "", /Signatur .* nichts installiert/)
  assert.equal(store.getState().available?.version, "0.2.0")
})

test("im Entwicklungsmodus wird nie installiert und nicht automatisch gesucht", async () => {
  const calls: string[] = []
  const { store, checks } = setup({ update: fakeUpdate(calls), canInstall: false })
  await store.startupCheck()
  assert.equal(checks(), 0)
  await store.check()
  await store.install()
  assert.deepEqual(calls, [])
})

test("während einer Suche startet keine zweite", async () => {
  let finish: (value: null) => void = () => {}
  const { store, checks } = setup({ check: () => new Promise<null>((resolve) => (finish = resolve)) })
  const first = store.check()
  await new Promise((resolve) => setImmediate(resolve))
  await store.check()
  finish(null)
  await first
  assert.equal(checks(), 1)
})

test("eine neue Suche gibt das alte Update frei", async () => {
  const calls: string[] = []
  const { store } = setup({ update: fakeUpdate(calls) })
  await store.check()
  await store.check()
  assert.deepEqual(calls, ["close"])
})

test("Startsuche: standardmäßig an, genau einmal, ohne Installation", async () => {
  const calls: string[] = []
  const { store, checks } = setup({ update: fakeUpdate(calls) })
  assert.equal(store.getState().autoCheck, true)
  await store.startupCheck()
  await store.startupCheck()
  assert.equal(checks(), 1)
  assert.deepEqual(calls, [])
})

test("abgeschaltete Startsuche bleibt gespeichert", async () => {
  const storage = memoryStorage()
  setup({ storage }).store.setAutoCheck(false)
  assert.equal(storage.getItem(AUTO_CHECK_KEY), "false")
  const next = setup({ storage })
  assert.equal(next.store.getState().autoCheck, false)
  await next.store.startupCheck()
  assert.equal(next.checks(), 0)
})

test("ohne nutzbaren Speicher funktioniert die Suche trotzdem", async () => {
  const broken: PreferenceStorage = {
    getItem: () => {
      throw new Error("gesperrt")
    },
    setItem: () => {
      throw new Error("gesperrt")
    },
  }
  const { store } = setup({ storage: broken })
  store.setAutoCheck(false)
  assert.equal(store.getState().autoCheck, false)
})

test("Fehlertexte sind verständlich und behalten das Original", () => {
  assert.match(describeUpdateError("error sending request for url (…)", "check").message, /nicht erreichbar/)
  assert.match(describeUpdateError("Could not fetch a valid release JSON from the remote", "check").message, /keine Update-Informationen/)
  assert.match(describeUpdateError("`Download request failed with status: 404 Not Found`", "download").message, /Download wurde unterbrochen/)
  assert.match(describeUpdateError("The update was signed for version 0.1.0 …", "download").message, /nichts installiert/)
  assert.match(describeUpdateError(new Error("os error 5"), "install").message, /bleibt unverändert/)
  assert.equal(describeUpdateError(new Error("os error 5"), "install").detail, "os error 5")
})

test("Fortschritt ohne bekannte Gesamtgröße bleibt unbestimmt", () => {
  assert.equal(progressPercent({ downloaded: 10, total: null }), null)
  assert.equal(progressPercent({ downloaded: 300, total: 200 }), 100)
})
