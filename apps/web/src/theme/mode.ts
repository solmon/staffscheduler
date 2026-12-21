export type ThemeMode = "light" | "dark" | "system";

export const THEME_STORAGE_KEY = "ss-theme-mode";

/** Resolve the effective appearance for a mode and the OS preference. */
export function resolveMode(mode: ThemeMode, systemPrefersDark: boolean): "light" | "dark" {
  return mode === "system" ? (systemPrefersDark ? "dark" : "light") : mode;
}

export function parseMode(value: string | null): ThemeMode {
  return value === "light" || value === "dark" || value === "system" ? value : "system";
}

export const ACCENTS = ["default", "indigo", "blue", "teal", "rose", "amber"] as const;
export type Accent = (typeof ACCENTS)[number];
export const ACCENT_STORAGE_KEY = "ss-accent";
/** "default" is the built-in accent (no data-accent attribute). */
export function parseAccent(value: string | null): Accent {
  return (ACCENTS as readonly string[]).includes(value ?? "") ? (value as Accent) : "default";
}
