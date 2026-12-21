import { Monitor, Moon, Sun } from "lucide-react";
import { useTheme } from "../theme/ThemeProvider";
import type { ThemeMode } from "../theme/mode";

const OPTIONS: { mode: ThemeMode; label: string; Icon: typeof Sun }[] = [
  { mode: "light", label: "Light theme", Icon: Sun },
  { mode: "dark", label: "Dark theme", Icon: Moon },
  { mode: "system", label: "Use system theme", Icon: Monitor },
];

/** Segmented light / dark / system switch (FR-UI-001). */
export function ThemeToggle() {
  const { mode, setMode } = useTheme();
  return (
    <div role="radiogroup" aria-label="Appearance" className="flex rounded-full border border-border bg-surface p-1">
      {OPTIONS.map(({ mode: m, label, Icon }) => (
        <button
          key={m}
          type="button"
          role="radio"
          aria-checked={mode === m}
          aria-label={label}
          title={label}
          onClick={() => setMode(m)}
          className={`grid size-8 place-items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-focus ${
            mode === m ? "bg-accent text-accent-foreground shadow-sm" : "text-muted hover:text-foreground"
          }`}
        >
          <Icon aria-hidden size={16} />
        </button>
      ))}
    </div>
  );
}
