import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { ACCENT_STORAGE_KEY, parseAccent, parseMode, resolveMode, THEME_STORAGE_KEY, type Accent, type ThemeMode } from "./mode";

interface ThemeContextValue {
  mode: ThemeMode;
  resolved: "light" | "dark";
  setMode: (mode: ThemeMode) => void;
  accent: Accent;
  setAccent: (accent: Accent) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);
const darkQuery = () => window.matchMedia("(prefers-color-scheme: dark)");

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [mode, setMode] = useState<ThemeMode>(() => parseMode(localStorage.getItem(THEME_STORAGE_KEY)));
  const [accent, setAccent] = useState<Accent>(() => parseAccent(localStorage.getItem(ACCENT_STORAGE_KEY)));
  const [systemDark, setSystemDark] = useState(() => darkQuery().matches);

  useEffect(() => {
    const q = darkQuery();
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    q.addEventListener("change", onChange);
    return () => q.removeEventListener("change", onChange);
  }, []);

  const resolved = resolveMode(mode, systemDark);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle("dark", resolved === "dark");
    root.dataset.theme = resolved;
    localStorage.setItem(THEME_STORAGE_KEY, mode); // preference only — never workforce data
  }, [mode, resolved]);

  useEffect(() => {
    const root = document.documentElement;
    if (accent === "default") delete root.dataset.accent;
    else root.dataset.accent = accent;
    localStorage.setItem(ACCENT_STORAGE_KEY, accent);
  }, [accent]);

  return <ThemeContext.Provider value={{ mode, resolved, setMode, accent, setAccent }}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used inside <ThemeProvider>");
  return ctx;
}
