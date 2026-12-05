// Referenzmodell der Prüfsummen (Konzept, kein Anwendungscode).
//
// v1      = Byte-genaue Nachbildung von `fingerprint` / `fingerprint_for_model`
//           (Modell 2) aus src-tauri/src/scheduler/repository.rs.
// scope   = Eingrenzung des Datenbestands auf ein Objekt.
// v2      = Vorschlag: eindeutige, objektgebundene Kodierung.
// seal    = Vorschlag: schlüsselgebundenes Siegel gegen Manipulation.
//
// Beschreibung: ../checksum-design.md

import { createHash, createHmac } from "node:crypto"

/** Regelkennung aus targets.rs (POSITION_TARGET_RULE). */
export const POSITION_TARGET_RULE = "dienstziel-v3-feb20-21-sonst25-26-min173-frei1.5-2-rueckblick12"

const FIELD = "\x1f"
const RECORD = "\x1e"

const sha256 = (text) => createHash("sha256").update(text, "utf8").digest("hex")
/** Binärsortierung wie SQLite BINARY und Rust `str::cmp` (nie `localeCompare`). */
const bytes = (a, b) => Buffer.compare(Buffer.from(a, "utf8"), Buffer.from(b, "utf8"))
const by = (...keys) => (a, b) => {
  for (const key of keys) {
    const result = bytes(String(a[key] ?? ""), String(b[key] ?? ""))
    if (result !== 0) return result
  }
  return 0
}

const addDays = (iso, days) => new Date(Date.parse(`${iso}T00:00:00Z`) + days * 86_400_000).toISOString().slice(0, 10)

/** Ladefenster: Monat plus je 7 Tage (calendar.rs). */
export function window(year, month) {
  const first = new Date(Date.UTC(year, month - 1, 1)).toISOString().slice(0, 10)
  const last = new Date(Date.UTC(year, month, 0)).toISOString().slice(0, 10)
  return { first, last, start: addDays(first, -7), end: addDays(last, 7) }
}

const inWindow = (date, w) => date >= w.start && date <= w.end

/** serde_json schreibt f64 immer mit Nachkommastelle (184 → "184.0"). */
const float = (value) => (Number.isInteger(value) ? `${value}.0` : String(value))
const optional = (value) => (value === null || value === undefined ? "null" : String(value))

/**
 * SHA-256 der Planungseinstellungen wie `PlanningSettings::hash`: Es wird nicht
 * der gespeicherte Text gehasht, sondern die neu serialisierte Struktur mit
 * ergänzten Standardwerten in fester Feldreihenfolge.
 */
export function settingsHash(stored) {
  const range = (r) => `{"min":${r.min},"max":${r.max}}`
  const s = {
    dutyTargetFebruary: { min: 20, max: 21 },
    dutyTargetOtherMonths: { min: 25, max: 26 },
    maxMonthlyHours: 184,
    minMonthlyHours: 173,
    freeDaysPerWeek: { min: 1.5, max: 2 },
    fairnessHistoryMonths: 12,
    staffing: [],
    ...stored,
  }
  const staffing = [...s.staffing]
    .sort(by("positionId"))
    .map(
      (e) =>
        `{"positionId":${JSON.stringify(e.positionId)},"weekday":${optional(e.weekday)},"saturday":${optional(e.saturday)},` +
        `"sunday":${optional(e.sunday)},"holiday":${optional(e.holiday)}}`,
    )
  return sha256(
    `{"dutyTargetFebruary":${range(s.dutyTargetFebruary)},"dutyTargetOtherMonths":${range(s.dutyTargetOtherMonths)},` +
      `"maxMonthlyHours":${float(s.maxMonthlyHours)},"minMonthlyHours":${float(s.minMonthlyHours)},` +
      `"freeDaysPerWeek":{"min":${float(s.freeDaysPerWeek.min)},"max":${float(s.freeDaysPerWeek.max)}},` +
      `"fairnessHistoryMonths":${s.fairnessHistoryMonths},"staffing":[${staffing.join(",")}]}`,
  )
}

function v1Base(data, w) {
  let out = `${w.start}..${w.end}\n`
  const shifts = data.shifts.filter((s) => inWindow(s.shift_date, w))
  for (const s of [...shifts].sort(by("employee_id", "shift_date", "shift_type"))) {
    out += s.employee_id + FIELD + s.shift_date + FIELD + s.shift_type + RECORD
  }
  const rows = [
    ...shifts.map((s) => ["P", `${s.employee_id}|${s.shift_date}|${s.position_id ?? ""}`]),
    ...data.shiftDefinitions.map((d) => [
      "S",
      `${d.id}|${d.name}|${d.color}|${d.start_min}|${d.end_min}|${d.workdays}|${d.night_rules}|${d.active}`,
    ]),
    ...data.positions.map((p) => ["O", `${p.id}|${p.code}|${p.shift_id}|${p.color ?? ""}|${p.demand}|${p.active}`]),
  ].sort((a, b) => bytes(a[0], b[0]) || bytes(a[1], b[1]))
  for (const [kind, value] of rows) out += kind + value + RECORD

  const vacation = data.vacationDays.filter((d) => inWindow(d.date, w))
  if (vacation.length) {
    out += "V"
    // Reihenfolge wie load_entries: Mitarbeiter, dann Beginn (hier: Datum).
    for (const d of [...vacation].sort(by("employee_id", "date"))) out += `${d.employee_id}|${d.date}|${d.counted}${RECORD}`
  }
  const bank = data.bankHolidays.filter((date) => inWindow(date, w)).sort(bytes)
  if (bank.length) out += "K" + bank.map((date) => date + RECORD).join("")
  return sha256(out)
}

/** Prüfsumme v1 für Planungsmodell 2 über den übergebenen Datenbestand. */
export function fingerprintV1(data, year, month) {
  const w = window(year, month)
  let out = v1Base(data, w) + POSITION_TARGET_RULE + RECORD
  if (data.settingsHash) out += "S" + data.settingsHash + RECORD
  const rows = [
    ...data.permissions.map((p) => ["B", `${p.employee_id}|${p.position_id}|${p.allowed}`]),
    ...data.employees.map((e) => ["M", `${e.id}|${e.active}|${e.exclude_from_auto_planning}`]),
  ].sort((a, b) => bytes(a[0], b[0]) || bytes(a[1], b[1]))
  for (const [kind, value] of rows) out += kind + value + RECORD
  const holidays = data.holidays.filter((h) => inWindow(h.date, w)).sort(by("date"))
  if (holidays.length) out += "H" + holidays.map((h) => `${h.date}|${h.key}${RECORD}`).join("")
  return sha256(out)
}

/**
 * Datenbestand eines Objekts. Alles, was nicht zum Objekt gehört, ist für die
 * Prüfsumme unsichtbar. Mitarbeiter zählen über ihre Objektzuordnung.
 */
export function scope(central, siteId) {
  const site = central.sites.find((s) => s.id === siteId)
  if (!site) throw new Error(`Unbekanntes Objekt ${siteId}`)
  const members = new Set(central.assignments.filter((a) => a.site_id === siteId).map((a) => a.employee_id))
  const positions = central.positions.filter((p) => p.site_id === siteId)
  const positionIds = new Set(positions.map((p) => p.id))
  return {
    siteId,
    shifts: central.shifts.filter((s) => s.site_id === siteId),
    shiftDefinitions: central.shiftDefinitions.filter((d) => d.site_id === siteId),
    positions,
    employees: central.employees.filter((e) => members.has(e.id)),
    permissions: central.permissions.filter((p) => positionIds.has(p.position_id) && members.has(p.employee_id)),
    vacationDays: central.vacationDays.filter((d) => members.has(d.employee_id)),
    bankHolidays: site.bankHolidays,
    holidays: site.holidays,
    settingsHash: site.settingsHash,
  }
}

/**
 * Dienste gemeinsam eingesetzter Mitarbeiter an anderen Objekten. Bewusst NICHT
 * Teil der Prüfsumme; wird bei Übernahme und Freigabe in derselben Transaktion
 * geprüft.
 */
export function crossSiteConflicts(central, siteId, plannedAssignments) {
  const busy = new Set(
    central.shifts.filter((s) => s.site_id !== siteId).map((s) => `${s.employee_id}|${s.shift_date}`),
  )
  return plannedAssignments.filter((a) => busy.has(`${a.employee_id}|${a.shift_date}`))
}

/** Längenpräfix statt Trennzeichen: Feldinhalte können die Struktur nicht fälschen. */
function encode(value) {
  if (value === null || value === undefined) return "n;"
  if (Array.isArray(value)) return `l${value.length};${value.map(encode).join("")}`
  const text = String(value)
  return `s${Buffer.byteLength(text, "utf8")}:${text};`
}

const section = (name, rows) => encode([name, ...rows.map(encode).sort(bytes)])

export function fingerprintV2(data, year, month, ruleId = POSITION_TARGET_RULE) {
  const w = window(year, month)
  const shifts = data.shifts.filter((s) => inWindow(s.shift_date, w))
  return sha256(
    [
      encode(["dienstplan:basis", 2, data.siteId, year, month, ruleId, data.settingsHash ?? null]),
      section("shift", shifts.map((s) => [s.employee_id, s.shift_date, s.shift_type, s.position_id])),
      section("shiftDefinition", data.shiftDefinitions.map((d) => [d.id, d.name, d.color, d.start_min, d.end_min, d.workdays, d.night_rules, d.active])),
      section("position", data.positions.map((p) => [p.id, p.code, p.shift_id, p.color, p.demand, p.active])),
      section("employee", data.employees.map((e) => [e.id, e.active, e.exclude_from_auto_planning])),
      section("permission", data.permissions.map((p) => [p.employee_id, p.position_id, p.allowed])),
      section("vacation", data.vacationDays.filter((d) => inWindow(d.date, w)).map((d) => [d.employee_id, d.date, d.counted])),
      section("bankHoliday", data.bankHolidays.filter((d) => inWindow(d, w)).map((d) => [d])),
      section("holiday", data.holidays.filter((h) => inWindow(h.date, w)).map((h) => [h.date, h.key])),
    ].join(""),
  )
}

/** `content_hash` einer Freigabe wie in release.rs. */
export function contentHashV1(items) {
  const lines = items.map((i) => `${i.employee_id}|${i.date}|${i.label}|${i.position_id ?? ""}`).sort(bytes)
  return sha256(lines.map((line) => line + RECORD).join(""))
}

/** Siegel über Kopf und Positionen einer Freigabe, verkettet mit der Vorversion. */
export function sealRelease(key, release, items, previousSeal = null) {
  const message =
    encode(["dienstplan:freigabe", 2, release.id, release.site_id, release.year, release.month, release.version, release.approved_by_user_id, release.approved_at, previousSeal]) +
    section("item", items.map((i) => [i.employee_id, i.employee_name, i.date, i.label, i.position_id]))
  return createHmac("sha256", key).update(message, "utf8").digest("hex")
}
