import { invoke } from "@tauri-apps/api/core"
import type { AuthStatus, CardChange, CardRecord, FlowView, SessionView } from "../types/auth"

export const authStatus = () => invoke<AuthStatus>("auth_status_command")

/** Reicht die gelesene Kartenkennung unverändert an das Backend weiter. */
export const cardLogin = (cardId: string) => invoke<SessionView>("auth_card_login_command", { cardId })

export const logout = () => invoke<void>("auth_logout_command")

/** Verlängert die Sitzung nach Bedienaktivität. */
export const touch = () => invoke<void>("auth_touch_command")

// Erstzugang: Das alte Passwort wird nur als Argument übergeben und nirgends gespeichert.
export const enrollmentBegin = (password: string) => invoke<FlowView>("enrollment_begin_command", { password })
export const enrollmentScan = (cardId: string) => invoke<FlowView>("enrollment_scan_command", { cardId })
export const enrollmentConfirm = (answers: string[]) => invoke<FlowView>("enrollment_confirm_command", { answers })
export const enrollmentCancel = () => invoke<void>("enrollment_cancel_command")

// Kartenverwaltung (Backend: nur Objektleiter)
export const listCards = () => invoke<CardRecord[]>("cards_list_command")
export const cardChangeBegin = (change: CardChange) => invoke<FlowView>("card_change_begin_command", { change })
export const cardChangeScan = (cardId: string) => invoke<FlowView>("card_change_scan_command", { cardId })
export const cardChangeCancel = () => invoke<void>("card_change_cancel_command")
