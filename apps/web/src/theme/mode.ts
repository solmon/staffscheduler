export type ThemeMode = "light" | "dark" | "system";

export const THEME_STORAGE_KEY = "ss-theme-mode";

/** Resolve the effective appearance for a mode and the OS preference. */
export function resolveMode(mode: ThemeMode, systemPrefersDark: boolean): "light" | "dark" {
  return mode === "system" ? (systemPrefersDark ? "dark" : "light") : mode;
}

export function parseMode(value: string | null): ThemeMode {
  return value === "light" || value === "dark" || value === "system" ? value : "system";
}
