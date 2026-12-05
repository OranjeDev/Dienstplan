// Prüft vor einem Release, ob alles zusammenpasst. Ändert nichts.
//
//   node scripts/release/check-release.mjs            nur Versionsnummern
//   node scripts/release/check-release.mjs v1.2.3     zusätzlich Tag, Signaturschlüssel und Release-Notizen

import fs from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"

export const RELEASE_REPO = "OranjeDev/Dienstplan-Releases"
export const ENDPOINT = `https://github.com/${RELEASE_REPO}/releases/latest/download/latest.json`

export const notesPath = (version) => `release-notes/v${version}.md`

function cargoVersion(text, pattern, file) {
  const match = text.replace(/\r\n/g, "\n").match(pattern)
  if (!match) throw new Error(`Keine Version in ${file} gefunden.`)
  return match[1]
}

export function readVersions(root) {
  const read = (file) => fs.readFileSync(path.join(root, file), "utf8")
  const json = (file) => JSON.parse(read(file))
  const lock = json("package-lock.json")
  return {
    "package.json": json("package.json").version,
    "package-lock.json": lock.version,
    "package-lock.json (Wurzelpaket)": lock.packages?.[""]?.version,
    "src-tauri/tauri.conf.json": json("src-tauri/tauri.conf.json").version,
    "src-tauri/Cargo.toml": cargoVersion(
      read("src-tauri/Cargo.toml"),
      /\[package\]\n(?:(?!\[).*\n)*?version = "([^"]+)"/,
      "Cargo.toml",
    ),
    "src-tauri/Cargo.lock": cargoVersion(
      read("src-tauri/Cargo.lock"),
      /name = "dienstplan"\nversion = "([^"]+)"/,
      "Cargo.lock",
    ),
  }
}

/** Alle Probleme auf einmal; eine leere Liste bedeutet „freigabefähig“. */
export function checkRelease(root, tag) {
  const problems = []
  const versions = readVersions(root)
  const version = versions["src-tauri/tauri.conf.json"]

  if (new Set(Object.values(versions)).size !== 1) {
    const list = Object.entries(versions).map(([file, value]) => `  ${file}: ${value}`)
    problems.push(`Die Versionsnummern stimmen nicht überein:\n${list.join("\n")}`)
  }
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    problems.push(`Version "${version}" hat nicht die Form 1.2.3.`)
  }
  if (tag === undefined) return { version, problems }

  if (tag !== `v${version}`) problems.push(`Tag "${tag}" passt nicht zur Version ${version} (erwartet: v${version}).`)

  const config = JSON.parse(fs.readFileSync(path.join(root, "src-tauri/tauri.conf.json"), "utf8"))
  const updater = config.plugins?.updater ?? {}
  if (!updater.pubkey) problems.push("In tauri.conf.json fehlt der öffentliche Signaturschlüssel (plugins.updater.pubkey).")
  if (updater.requireSignedVersion !== true) problems.push("plugins.updater.requireSignedVersion muss true sein.")
  if (JSON.stringify(updater.endpoints) !== JSON.stringify([ENDPOINT])) {
    problems.push(`plugins.updater.endpoints muss genau ${ENDPOINT} enthalten.`)
  }

  const notes = path.join(root, notesPath(version))
  if (!fs.existsSync(notes) || !fs.readFileSync(notes, "utf8").trim()) {
    problems.push(`Die Release-Notizen ${notesPath(version)} fehlen oder sind leer.`)
  }
  return { version, problems }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { version, problems } = checkRelease(process.cwd(), process.argv[2])
  for (const problem of problems) console.error(`FEHLER: ${problem}`)
  if (problems.length === 0) console.log(`Prüfung bestanden: Version ${version}.`)
  process.exit(problems.length > 0 ? 1 : 0)
}
