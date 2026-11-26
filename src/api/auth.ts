import { invoke } from "@tauri-apps/api/core"
import type { AuthStatus, SessionView } from "../types/auth"

export const authStatus = () => invoke<AuthStatus>("auth_status_command")

/** Reicht die gelesene Kartenkennung unverändert an das Backend weiter. */
export const cardLogin = (cardId: string) => invoke<SessionView>("auth_card_login_command", { cardId })

export const logout = () => invoke<void>("auth_logout_command")

/** Verlängert die Sitzung nach Bedienaktivität. */
export const touch = () => invoke<void>("auth_touch_command")
