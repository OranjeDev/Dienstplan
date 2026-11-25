import { invoke } from "@tauri-apps/api/core"
import type { AuthStatus, SessionView, SetupChallenge, UserRecord } from "../types/auth"

// Alle Aufrufe gehen an das Rust-Backend. Passwörter werden nur als Argument
// übergeben und nirgends im Frontend gespeichert.

export const authStatus = () => invoke<AuthStatus>("auth_status_command")

export const beginSetup = (username: string, password: string, confirm: string) =>
  invoke<SetupChallenge>("auth_begin_setup_command", { username, password, confirm })

export const completeSetup = (answers: string[]) => invoke<SessionView>("auth_complete_setup_command", { answers })

export const login = (username: string, password: string) =>
  invoke<SessionView>("auth_login_command", { username, password })

export const recover = (recoveryKey: string, newPassword: string, confirm: string) =>
  invoke<void>("auth_recover_command", { recoveryKey, newPassword, confirm })

export const logout = () => invoke<void>("auth_logout_command")

/** Verlängert die Sitzung nach Bedienaktivität. */
export const touch = () => invoke<void>("auth_touch_command")

export const changePassword = (oldPassword: string, newPassword: string, confirm: string) =>
  invoke<void>("auth_change_password_command", { oldPassword, newPassword, confirm })

export const listUsers = () => invoke<UserRecord[]>("auth_list_users_command")

export const createUser = (username: string, password: string, confirm: string) =>
  invoke<UserRecord>("auth_create_user_command", { username, password, confirm })

export const deactivateUser = (userId: string) => invoke<void>("auth_deactivate_user_command", { userId })

export const resetPassword = (userId: string, newPassword: string, confirm: string) =>
  invoke<void>("auth_reset_password_command", { userId, newPassword, confirm })
